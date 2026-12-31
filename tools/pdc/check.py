"""Checks pdc.glb against the requirements. Exits with code 1 on a violation.

Node tree and pivots, transforms, triangle and size budget, closed shells with
outward normals, no degenerate or coplanar faces, nothing floating within a part,
UVs and textures, and that no moving part runs through another one over the whole
range of elevation and spin. The geometry tests are those of `tools/ship/check.py`.

Run: blender -b --factory-startup -P tools/pdc/check.py -- [--glb FILE] [--selftest]
  --selftest   lets the barrels drop too low; the clearance test must then fail
"""
import json
import math
import os
import struct
import sys
import types

import bpy
import numpy as np
from mathutils import Matrix, Vector
from mathutils.bvhtree import BVHTree

sys.dont_write_bytecode = True
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.path.insert(0, os.path.join(HERE, "..", "ship"))

import check as ship
import model

TARGET = os.path.join(HERE, "..", "..", "crates", "game", "assets", "pdc.glb")
TRIANGLES, BYTES = 25_000, 6_000_000
HUB = 0.34  # radius around the trunnion axis within which parts may run into each other
errors = []


def expect(condition, text):
    """Print one result line and remember a failed condition."""
    print(("  ok     " if condition else "  FAILED ") + text)
    if not condition:
        errors.append(text)


def check_file(path):
    """What the .glb itself says: nodes, transforms, material, images, budget."""
    with open(path, "rb") as f:
        data = f.read()
    g = json.loads(data[20:20 + struct.unpack_from("<I", data, 12)[0]])
    expect(len(data) <= BYTES, f"file size {len(data) / 1e6:.2f} MB (at most {BYTES / 1e6:.0f})")
    triangles = sum(g["accessors"][p["indices"]]["count"] // 3 for m in g["meshes"] for p in m["primitives"])
    expect(triangles <= TRIANGLES, f"triangles {triangles} (at most {TRIANGLES})")
    nodes = {n["name"]: n for n in g["nodes"]}
    expect(set(nodes) == {*model.PARTS, "Muzzle"}, f"nodes: {', '.join(sorted(nodes))}")
    for name, children in (("Base", ["Turret"]), ("Turret", ["Cradle"]), ("Cradle", ["Barrels", "Muzzle"]),
                           ("Barrels", []), ("Muzzle", [])):
        found = sorted(g["nodes"][i]["name"] for i in nodes.get(name, {}).get("children", []))
        expect(found == children, f"children of {name}: {found}")
    expect(all(not ({"rotation", "scale", "matrix"} & set(n)) for n in g["nodes"]), "no node is rotated or scaled")
    local = {"Base": Vector(), "Turret": model.TURRET, "Cradle": model.TRUNNION - model.TURRET,
             "Barrels": model.SPIN - model.TRUNNION, "Muzzle": model.MUZZLE - model.TRUNNION}
    for name, at in local.items():
        x, y, z = nodes.get(name, {}).get("translation", (0, 0, 0))
        expect((Vector((x, -z, y)) - at).length < 1e-4, f"{name} at ({x:.3f}, {y:.3f}, {z:.3f}) in the file")
    expect(len(g["materials"]) == 1, f"materials: {len(g['materials'])}")
    m = g["materials"][0]
    pbr = m.get("pbrMetallicRoughness", {})
    expect("baseColorTexture" in pbr and "metallicRoughnessTexture" in pbr and "normalTexture" in m
           and "occlusionTexture" in m and "emissiveTexture" in m, "colour, ORM, normal, occlusion, emission present")
    attributes = [set(p["attributes"]) for mesh in g["meshes"] for p in mesh["primitives"]]
    expect(all({"POSITION", "NORMAL", "TANGENT", "TEXCOORD_0"} <= a for a in attributes),
           "position, normal, tangent and UV on every mesh")
    expect(not g.get("cameras") and "KHR_lights_punctual" not in g.get("extensionsUsed", []), "no cameras, no lamps")


def triangles_of(obj):
    """(points in world coordinates, triangles) of a mesh object."""
    mesh = obj.data
    mesh.calc_loop_triangles()
    points = [obj.matrix_world @ v.co for v in mesh.vertices]
    return points, [list(t.vertices) for t in mesh.loop_triangles]


def check_shells(objects):
    """Each part on its own: closed, outward, connected, no flat overlaps."""
    for name in model.PARTS:
        collection = types.SimpleNamespace(all_objects=[objects[name]])
        points, faces, _, _ = ship.gather(collection, welding=True)
        degenerate = 0
        for f in faces:
            p = points[f] - points[f[0]]
            degenerate += sum(np.linalg.norm(np.cross(p[i], p[i + 1])) for i in range(1, len(f) - 1)) < 2e-7
        groups = ship.components(points, faces)
        open_parts, inverted = ship.open_and_inverted(points, faces, groups)
        expect(not degenerate and not open_parts and not inverted,
               f"{name}: {len(groups)} shells, {degenerate} degenerate, {len(open_parts)} open, "
               f"{len(inverted)} inward")
        expect(len(ship.clusters(points, faces, groups)) == 1, f"{name}: nothing floats")
        finds = ship.coplanar_overlaps(points, faces, groups)
        expect(not finds, f"{name}: {len(finds)} coplanar overlaps")
        for a, b in finds[:5]:
            print("         at", np.round(a, 2), np.round(b, 2))


def pose(objects, yaw=0.0, elevation=0.0, spin=0.0):
    """Turn the three moving nodes (degrees); barrels raise towards +Z."""
    for name, angles in (("Turret", (0, 0, yaw)), ("Cradle", (0, -elevation, 0)), ("Barrels", (spin, 0, 0))):
        objects[name].rotation_mode = "XYZ"
        objects[name].rotation_euler = [math.radians(a) for a in angles]
    bpy.context.view_layer.update()


def collisions(objects, moving, still, ignore):
    """Triangle pairs of the two groups of parts that cut each other and are not ignored."""
    def tree(names):
        points, faces = [], []
        for name in names:
            p, f = triangles_of(objects[name])
            faces += [[len(points) + i for i in t] for t in f]
            points += p
        kept = [t for t in faces if not ignore([points[i] for i in t])]
        return BVHTree.FromPolygons(points, kept), points, kept

    a, pa, fa = tree(moving)
    b = tree(still)[0]
    return [sum((pa[i] for i in fa[k]), Vector()) / 3 for k, _ in a.overlap(b)]


def check_motion(objects, lowest):
    """Nothing runs through anything at any elevation; the barrels are free at any spin."""
    pivot = model.TRUNNION

    def in_hub(corners):
        return all(math.hypot(c.x - pivot.x, c.z - pivot.z) < HUB for c in corners)

    bad = {}
    for elevation in np.arange(lowest, model.ELEVATION[1] + 0.1, 2.5):
        pose(objects, elevation=elevation)
        hits = collisions(objects, ("Cradle", "Barrels"), ("Base", "Turret"), in_hub)
        if hits:
            bad[float(elevation)] = hits[0]
    expect(not bad, f"elevation {lowest:g} to {model.ELEVATION[1]:g} degrees: {len(bad)} steps with parts "
           f"running through each other")
    for e, at in list(bad.items())[:4]:
        print("         at", e, "degrees", [round(a, 2) for a in at])
    # the rotor sits inside the mantlet on purpose; in front of it the barrels must be free
    bad = 0
    for spin in range(0, 60, 10):
        pose(objects, spin=spin)
        bad += len(collisions(objects, ("Barrels",), ("Cradle", "Turret", "Base"),
                              lambda corners: all(c.x < 1.56 for c in corners)))
    expect(bad == 0, f"spin: {bad} cuts in front of the mantlet")
    pose(objects)


def check_images_and_uvs(objects):
    """UVs within 0..1 and textures that are large enough and not uniform."""
    for name in model.PARTS:
        data = objects[name].data
        uv = np.zeros(len(data.loops) * 2, dtype=np.float32)
        data.uv_layers.active.data.foreach_get("uv", uv)
        expect(uv.min() >= 0 and uv.max() <= 1, f"UVs of {name} in 0..1: {uv.min():.4f} to {uv.max():.4f}")
    for img in bpy.data.images:
        if img.type != "IMAGE" or not img.size[0]:
            continue
        a = np.zeros(img.size[0] * img.size[1] * 4, dtype=np.float32)
        img.pixels.foreach_get(a)
        a = a.reshape(-1, 4)[:, :3]
        expect(img.size[0] in (1024, 2048) and a.max() > 0.05 and float(a.std(axis=0).max()) > 0.003,
               f"texture {img.name}: {img.size[0]}x{img.size[1]}, mean {a.mean():.3f}")


def main():
    """Command line entry point; see the module docstring."""
    args = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    path = os.path.abspath(args[args.index("--glb") + 1]) if "--glb" in args else TARGET
    for o in list(bpy.data.objects):
        bpy.data.objects.remove(o)
    check_file(path)
    bpy.ops.import_scene.gltf(filepath=path)
    objects = {o.name: o for o in bpy.data.objects}
    check_shells(objects)
    muzzle = objects["Muzzle"].matrix_world.translation
    expect((muzzle - model.MUZZLE).length < 1e-3, f"muzzle at rest {[round(a, 3) for a in muzzle]}, barrels along +X")
    points = [p for name in model.PARTS for p in triangles_of(objects[name])[0]]
    low = min(p.z for p in points)
    expect(-0.7 < low <= 0.0, f"lowest point {low:.3f} m (only the plug reaches below the mounting surface)")
    check_motion(objects, -35.0 if "--selftest" in args else model.ELEVATION[0])
    check_images_and_uvs(objects)
    if "--selftest" in args:
        found = any("parts running through" in e for e in errors)
        print("RESULT:", "PASSED (the planted fault was found)" if found else "the planted fault was not found")
        sys.exit(0 if found else 1)
    print(f"RESULT: {'PASSED' if not errors else f'{len(errors)} violation(s)'}")
    sys.stdout.flush()
    sys.exit(1 if errors else 0)


if __name__ == "__main__":
    main()
