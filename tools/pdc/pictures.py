"""Cycles pictures of the finished pdc.glb: close up, elevations, and on the ship.

Dark space, one hard sun and a weak fill; `tools/ship/render.py` supplies sky,
lamps and Cycles settings.

Run: blender -b --factory-startup -P tools/pdc/pictures.py -- --out DIR
        [--views close,elevations,far,on-ship-1,on-ship-2,on-ship-3] [--samples 64]
"""
import argparse
import json
import math
import os
import sys

import bpy
from mathutils import Matrix, Vector

sys.dont_write_bytecode = True
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.path.insert(0, os.path.join(HERE, "..", "ship"))

import render as studio

ASSETS = os.path.join(HERE, "..", "..", "crates", "game", "assets")
MOUNTS = os.path.join(HERE, "mounts.json")


def gun(matrix=Matrix(), yaw=0.0, elevation=0.0, spin=0.0):
    """Import pdc.glb once more, place its Base by `matrix` and pose it (degrees)."""
    before = set(bpy.data.objects)
    bpy.ops.import_scene.gltf(filepath=os.path.join(ASSETS, "pdc.glb"))
    parts = {o.name.split(".")[0]: o for o in set(bpy.data.objects) - before}
    for o in parts.values():
        o.rotation_mode = "XYZ"
    parts["Base"].matrix_world = matrix
    parts["Turret"].rotation_euler = (0, 0, math.radians(yaw))
    parts["Cradle"].rotation_euler = (0, -math.radians(elevation), 0)
    parts["Barrels"].rotation_euler = (math.radians(spin), 0, 0)
    return parts


def camera(eye, target, fov, up=(0, 0, 1)):
    """Place the camera at `eye`, looking at `target`, with horizontal field of view `fov`."""
    scene = bpy.context.scene
    if scene.camera is None:
        scene.camera = bpy.data.objects.new("Camera", bpy.data.cameras.new("Camera"))
        scene.collection.objects.link(scene.camera)
    eye, target = Vector(eye), Vector(target)
    forward = (target - eye).normalized()
    right = forward.cross(Vector(up)).normalized()
    scene.camera.location = eye
    scene.camera.rotation_euler = Matrix((right, right.cross(forward), -forward)).transposed().to_euler()
    scene.camera.data.sensor_fit = "HORIZONTAL"
    scene.camera.data.angle = math.radians(fov)
    scene.camera.data.clip_end = 5000


def lamps(sun, fill=0.45):
    """One hard sun from direction `sun` and a weak bluish fill from the other side."""
    s = Vector(sun).normalized()
    studio.add_sun(bpy.context.scene, "Sun", s, 4.8, (1.0, 0.95, 0.88), 0.5)
    other = Vector((-s.x, -s.y, 0.1)).normalized()
    studio.add_sun(bpy.context.scene, "Fill", (other + Vector((0.6, -0.4, 0))).normalized(), fill, (0.45, 0.6, 1.0), 20)


def deck(x=0.0):
    """A plain plate as the mounting surface under a gun at (x, 0, 0)."""
    bpy.ops.mesh.primitive_cylinder_add(vertices=8, radius=2.3, depth=0.7, location=(x, 0, -0.352))
    plate = bpy.context.object
    material = bpy.data.materials.new("Deck")
    material.use_nodes = True
    shader = material.node_tree.nodes["Principled BSDF"]
    shader.inputs["Base Color"].default_value = (0.05, 0.055, 0.065, 1)
    shader.inputs["Roughness"].default_value = 0.6
    plate.data.materials.append(material)


def view_close():
    """The gun from 8 m."""
    deck()
    gun(elevation=14, spin=10)
    lamps((0.45, -0.7, 0.55), 0.7)
    camera((9.3, -9.0, 6.0), (1.35, -0.1, 1.35), 36)


def view_far():
    """The gun from 100 m with the field of view of the game: does the silhouette read?"""
    gun(elevation=20)
    lamps((0.45, -0.7, 0.55), 0.7)
    camera((60, -75, 28), (0.5, 0, 1.3), 70)


def view_elevations():
    """Elevation -10, 30 and 85 degrees side by side, seen from the port side."""
    for x, elevation in ((-7.6, -10), (-0.2, 30), (6.6, 85)):
        deck(-x)
        gun(Matrix.Translation((-x, 0, 0)), elevation=elevation)
    lamps((-0.35, 0.75, 0.55), 0.7)
    camera((0, 40, 9.5), (0.9, 0, 2.5), 35)


VIEWS = {"close": view_close, "elevations": view_elevations, "far": view_far}
NAMES = {"close": "final-close", "elevations": "final-elevations", "far": "far"}

# eye, target, horizontal field of view, direction to the sun, up
SHIP_VIEWS = {
    "on-ship-1": ((86, -84, 46), (10, 0, 0), 42, (0.45, -0.55, 0.7), (0, 0, 1)),
    "on-ship-2": ((-44, 92, 50), (8, 0, 0), 46, (-0.3, 0.65, 0.7), (0, 0, 1)),
    "on-ship-3": ((74, -66, -62), (10, 0, -1), 45, (0.35, -0.65, -0.65), (0, 0, 1)),
}


def mount_matrix(mount):
    """Base transform of a mount: up along the hull, yaw 0 towards the bow as far as possible."""
    up = Vector(mount["up"]).normalized()
    forward = Vector((1, 0, 0)) - up * up.x
    forward.normalize()
    m = Matrix((forward, up.cross(forward), up)).transposed().to_4x4()
    m.translation = Vector(mount["position"])
    return m


def view_ship(name):
    """The Kestrel with the four guns of mounts.json."""
    bpy.ops.import_scene.gltf(filepath=os.path.join(ASSETS, "kestrel.glb"))
    with open(MOUNTS) as f:
        mounts = json.load(f)["mounts"]
    eye, target, fov, sun, up = SHIP_VIEWS[name]
    for k, mount in enumerate(mounts):
        gun(mount_matrix(mount), yaw=(25, -30, 160, 200)[k], elevation=(22, 12, 18, 30)[k])
    lamps(sun, 0.7)
    camera(eye, target, fov, up)


def main():
    """Command line entry point; see the module docstring."""
    p = argparse.ArgumentParser()
    p.add_argument("--out", required=True)
    p.add_argument("--views", default="close,elevations,on-ship-1,on-ship-2,on-ship-3")
    p.add_argument("--size", default="1600x900")
    p.add_argument("--samples", type=int, default=64)
    args = p.parse_args(sys.argv[sys.argv.index("--") + 1:])
    os.makedirs(args.out, exist_ok=True)
    for name in args.views.split(","):
        bpy.ops.wm.read_factory_settings(use_empty=True)
        scene = bpy.context.scene
        studio.setup(scene, args)
        studio.sky_world(scene)
        if name in VIEWS:
            VIEWS[name]()
        else:
            view_ship(name)
        scene.render.filepath = os.path.join(os.path.abspath(args.out), NAMES.get(name, name) + ".png")
        bpy.ops.render.render(write_still=True)
        print("IMAGE", scene.render.filepath, flush=True)


if __name__ == "__main__":
    main()
