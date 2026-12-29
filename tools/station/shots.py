"""Bilder der exportierten .glb (wieder eingelesen, nicht die Bauszene).

Aufruf: blender -b --factory-startup -P tools/station/shots.py -- --out DIR
        [--glb DATEI] [--views ...] [--size 1920x1080] [--samples 64]
"""
import argparse
import math
import os
import sys

import bpy
from mathutils import Matrix, Vector

sys.dont_write_bytecode = True
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import render
import ship

TARGET = os.path.normpath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "crates", "game",
                                       "assets", "hafen1.glb"))
SUN = render.SUN


def views(dock):
    """Name -> (Auge, Ziel, waagerechter Bildwinkel, Sonne, mit Schiff an Platz 2)."""
    def at(k, out, nose=0.0, side=0.0):
        m = dock[k]
        o, n = m.to_3x3().col[0], m.to_3x3().col[2]
        return m.translation + o * out + n * nose + o.cross(n) * side

    return {
        "gesamt": ((330, -400, 190), (5, 0, -5), 40, SUN, True),
        "dock150": (at(1, 150, 0, 0), at(1, -10), 62, (0.3, 0.55, 0.75), False),
        "dock40": (at(1, 40, -3, 5), at(1, -8), 50, (0.3, 0.55, 0.75), False),
        "ring": ((75, -125, 72), (25, -70, 58), 55, SUN, False),
        "schrift": ((75, -90, 25), (52, 0, 3), 55, (0.35, -0.75, 0.55), False),
        "schrift_oben": ((60, -25, 100), (58, 0, 5), 55, (0.3, -0.35, 0.9), False),
        "streiflicht": ((170, -75, 30), (110, 0, 0), 55, (-0.55, -0.80, 0.22), True),
    }


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", required=True)
    ap.add_argument("--glb", default=TARGET)
    ap.add_argument("--views")
    ap.add_argument("--size", default="1920x1080")
    ap.add_argument("--samples", type=int, default=64)
    args = ap.parse_args(sys.argv[sys.argv.index("--") + 1:])
    os.makedirs(args.out, exist_ok=True)
    for o in list(bpy.data.objects):
        bpy.data.objects.remove(o)
    scene = bpy.context.scene
    render.ship_render.richte(scene, args)
    scene.render.use_persistent_data = True
    render.ship_render.welt(scene)
    sun = render.ship_render.licht(scene, "sun", SUN, 4.6, (1.0, 0.95, 0.88), 0.5)
    render.ship_render.licht(scene, "earthshine", (-0.2, -0.3, -1), 0.9, (0.45, 0.6, 1.0), 40)
    render.earth(scene)
    cam = render.camera(scene)
    bpy.ops.import_scene.gltf(filepath=os.path.abspath(args.glb))
    bpy.context.view_layer.update()
    dock = {k: bpy.data.objects[f"hub.dock_{k}"].matrix_world.copy() for k in range(1, 5)}
    craft = ship.load()
    for o in craft:
        for c in list(o.users_collection):
            c.objects.unlink(o)
    placed = ship.place(craft, ship.docked(dock[2]))
    table = views(dock)
    for name in args.views.split(",") if args.views else table:
        eye, target, angle, toward, with_ship = table[name]
        for o in placed:
            o.hide_render = not with_ship
        sun.rotation_euler = Vector(toward).normalized().to_track_quat("Z", "Y").to_euler()
        cam.data.angle_x = math.radians(angle)
        if name.startswith("dock"):  # wie im Spiel: die Ringachse (+X) ist oben
            forward = (Vector(target) - Vector(eye)).normalized()
            right = forward.cross(Vector((1, 0, 0))).normalized()
            cam.location = eye
            cam.rotation_euler = Matrix((right, right.cross(forward), -forward)).transposed().to_euler()
        else:
            render.aim(cam, Vector(eye), Vector(target))
        scene.render.filepath = os.path.join(os.path.abspath(args.out), f"modell_{name}.png")
        bpy.ops.render.render(write_still=True)
        print("BILD", scene.render.filepath, flush=True)


if __name__ == "__main__":
    main()
