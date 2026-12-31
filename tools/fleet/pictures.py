"""Pictures of the exported ships, read back from the game's `.glb` files.

Run: blender -b --factory-startup -P tools/fleet/pictures.py -- DIR
        [--ships swift,albatross,heron] [--views ...] [--docked] [--lineup]
        [--size 1600x900] [--samples 48]
"""
import argparse
import json
import math
import os
import sys

sys.dont_write_bytecode = True
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

import bpy
import numpy as np
from mathutils import Matrix, Vector

import fleet
import geo
import glb
import guns
import studio

# direction of the camera from the ship, direction to the sun, field of view, arrays
VIEWS = {
    "hero": ((0.72, -0.62, 0.36), (0.45, -0.55, 0.7), 28, 1.0),
    "side": ((0.0, -1.0, 0.0), (0.35, -0.75, 0.55), 14, 0.0),
    "other": ((0.0, 1.0, 0.0), (0.35, 0.75, 0.55), 14, 0.0),
    "engines": ((-0.86, -0.42, 0.28), (-0.6, -0.35, 0.7), 28, 0.0),
    "close": (None, (0.4, -0.55, 0.72), 34, 0.0),
    "recess": (None, (0.55, -0.6, 0.55), 34, 0.13),  # on the way up, into the recess
    "folded": ((0.55, -0.62, 0.45), (0.3, -0.6, 0.72), 26, 0.0),
    "half": ((0.55, -0.62, 0.45), (0.3, -0.6, 0.72), 26, 0.5),
    "out": ((0.55, -0.62, 0.45), (0.3, -0.6, 0.72), 26, 1.0),
}
TITLES = {"swift": "Swift", "albatross": "Albatross", "heron": "Heron", "kestrel": "Kestrel"}


def add_guns(mounts):
    """`pdc.glb` on the mounts, scaled, at rest. `mounts` as in the data files.
    Returns the top objects."""
    tops = []
    for m in mounts:
        before = set(bpy.data.objects)
        bpy.ops.import_scene.gltf(filepath=os.path.join(fleet.ASSETS, "pdc.glb"))
        added = [o for o in bpy.data.objects if o not in before]
        up = Vector(m["up"]).normalized()
        forward = Vector(m["forward"])
        place = geo.frame_matrix(Vector(m["position"]), forward, up.cross(forward), up) @ Matrix.Scale(m["scale"], 4)
        for o in added:
            if o.name.startswith("Turret") and m["rest_yaw_degrees"]:
                o.rotation_mode = "XYZ"
                o.rotation_euler.z = math.radians(m["rest_yaw_degrees"])
            if o.parent is None:
                o.matrix_basis = place @ o.matrix_basis
                tops.append(o)
    return tops


def mount_records(ship):
    """The mounts of a source ship in the form of the data files."""
    return [dict(position=list(m["pos"]), up=list(m["up"]), forward=list(guns.forward_of(m["up"])), scale=m["scale"],
                 rest_yaw_degrees=0.0 if m["forward_limit"] is not None else 180.0) for m in ship.mounts]


def picture(lights, module, fold, points, view, path):
    """One view of a ship that `fold(share)` poses and `points()` measures."""
    direction, sun, fov, share = VIEWS[view]
    # "folded", "half" and "out" keep one framing, that of the arrays out
    fold(1.0 if view in ("folded", "half", "out") else share)
    cloud = points()
    fold(share)
    margin = 1.07
    if view in ("close", "recess"):
        target, radius, direction = module.CLOSE
        cloud, margin = studio.around(target, radius), 1.0
    studio.shoot(lights, cloud, direction, sun, fov, path, margin)


def parse():
    p = argparse.ArgumentParser()
    p.add_argument("out")
    p.add_argument("--ships", default=",".join(fleet.SHIPS))
    p.add_argument("--views", default=",".join(v for v in VIEWS if v != "recess"))
    p.add_argument("--docked", action="store_true")
    p.add_argument("--lineup", action="store_true")
    p.add_argument("--size", default="1600x900")
    p.add_argument("--samples", type=int, default=48)
    return p.parse_args(fleet.arguments())


def fresh(args, ambient=False):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    return studio.studio(args.size, args.samples)


def docked(args, name, station, file, node, dock_count, path):
    """The Swift on the adapter at a port of a station."""
    lights = fresh(args)
    before = set(bpy.data.objects)
    bpy.ops.import_scene.gltf(filepath=os.path.join(fleet.ASSETS, file))
    bpy.context.view_layer.update()
    dock = bpy.data.objects[node].matrix_world.copy()
    out, nose = (dock.to_3x3().col[i].normalized() for i in (0, 2))
    up = nose.cross(out)
    ship = glb.load(name)
    hatch = ship.hatch
    ship.fold(0.0)
    for o in add_guns(ship.data["guns"]["mounts"]):
        ship.roots.append((o, None))
        ship.rest[o.name] = o.matrix_basis.copy()
    ship.place(geo.frame_matrix(dock.translation, nose, out, up) @ Matrix.Translation(-hatch))
    glb.load_adapter(geo.frame_matrix(dock.translation, out, nose, out.cross(nose)))
    for suffix, away, direction, radius in (("docked", 0.0, nose * 0.5 + up * 0.75 + out * 0.3, 12.0),
                                            ("docked_side", 0.0, up + out * 0.04, 11.0),
                                            ("adapter", 7.0, out * 0.62 + nose * 0.6 + up * 0.5, 4.5)):
        ship.place(Matrix.Translation(out * away) @ geo.frame_matrix(dock.translation, nose, out, up)
                   @ Matrix.Translation(-hatch))
        if away:
            points = studio.around(dock.translation + out * away * 0.4, radius * 1.6)
        else:
            points = np.array([np.array(dock.translation + nose * (x * radius) + out * (y * radius * 0.5)
                                        + up * (z * 2.5)) for x in (-1, 1) for y in (-1, 1) for z in (-1, 1)])
        sun = (out * 0.45 + up * 0.65 + nose * 0.4).normalized()
        studio.shoot(lights, points, direction, sun, 30, path.replace("docked", suffix), 1.0,
                     up=up if suffix != "docked_side" else out)


def label(text, at, size):
    curve = bpy.data.curves.new(text, "FONT")
    curve.body, curve.size = text, size
    o = bpy.data.objects.new(text, curve)
    bpy.context.scene.collection.objects.link(o)
    o.location = at
    o.visible_shadow = False  # or its shadow writes on the ship below
    o.rotation_euler = (math.radians(90), 0, 0)
    m = bpy.data.materials.new(text)
    m.use_nodes = True
    n = m.node_tree.nodes
    n.clear()
    out, e = n.new("ShaderNodeOutputMaterial"), n.new("ShaderNodeEmission")
    e.inputs["Color"].default_value = (0.45, 0.47, 0.5, 1)
    m.node_tree.links.new(e.outputs[0], out.inputs["Surface"])
    curve.materials.append(m)


def lineup(args, path):
    """All four ships to one scale from the hatch side."""
    lights = fresh(args)
    top, cloud = 0.0, []
    for name in ("swift", "kestrel", "heron", "albatross"):
        before = set(bpy.data.objects)
        if name == "kestrel":
            bpy.ops.import_scene.gltf(filepath=os.path.join(fleet.ASSETS, "kestrel.glb"))
            with open(os.path.join(HERE, "..", "pdc", "mounts.json")) as f:
                mounts = json.load(f)["mounts"]
            add_guns([dict(position=m["position"], up=m["up"], forward=list(guns.forward_of(m["up"])), scale=1.0,
                           rest_yaw_degrees=180.0) for m in mounts])
        else:
            ship = glb.load(name)
            ship.fold(0.0)
            add_guns(ship.data["guns"]["mounts"])
        added = [o for o in bpy.data.objects if o not in before]
        bpy.context.view_layer.update()
        p = np.array([o.matrix_world @ v.co for o in added if o.type == "MESH" for v in o.data.vertices])
        shift = Vector((-float(p[:, 0].min()), 0, top - float(p[:, 2].max())))
        for o in added:
            if o.parent is None:
                o.matrix_world = Matrix.Translation(shift) @ o.matrix_world
        p = p + np.array(shift)
        middle = (p[:, 2].min() + p[:, 2].max()) / 2
        length = np.ptp(p[:, 0])
        label(f"{TITLES[name]}  {length:.0f} m", (length + 5, -30, middle - 1.2), 4.0)
        cloud += [p, np.array([(length + 45.0, 0, middle)])]
        top = float(p[:, 2].min()) - 8.0
    cloud = np.concatenate(cloud)
    camera = bpy.data.objects.new("Camera", bpy.data.cameras.new("Camera"))
    bpy.context.scene.collection.objects.link(camera)
    bpy.context.scene.camera = camera
    camera.data.type = "ORTHO"
    camera.data.clip_end = 20000
    lo, hi = cloud.min(axis=0), cloud.max(axis=0)
    scene = bpy.context.scene
    aspect = scene.render.resolution_x / scene.render.resolution_y
    camera.data.ortho_scale = float(max(hi[0] - lo[0], (hi[2] - lo[2]) * aspect)) * 1.04
    camera.location = ((lo[0] + hi[0]) / 2, -2000, (lo[2] + hi[2]) / 2)
    camera.rotation_euler = (math.radians(90), 0, 0)
    studio.aim(lights, (0.35, -0.65, 0.68), (0, -1, 0))
    scene.render.filepath = path
    bpy.ops.render.render(write_still=True)
    print("IMAGE", path, flush=True)


def main():
    args = parse()
    out = os.path.abspath(args.out)
    os.makedirs(out, exist_ok=True)
    for name in [n for n in args.ships.split(",") if n]:
        views = [v for v in args.views.split(",") if v]
        if not views:
            continue
        lights = fresh(args)
        ship = glb.load(name)
        add_guns(ship.data["guns"]["mounts"])
        module = fleet.module(name)
        for view in views:
            picture(lights, module, ship.fold, ship.points, view, os.path.join(out, f"{name}_{view}.png"))
    if args.docked:
        for station, file, node, count in (("depot", "depot2.glb", "depot.dock_1", 2),
                                           ("harbor", "hafen1.glb", "hub.dock_1", 4)):
            docked(args, "swift", station, file, node, count, os.path.join(out, f"swift_docked_{station}.png"))
    if args.lineup:
        lineup(args, os.path.join(out, "lineup.png"))


if __name__ == "__main__":
    main()
