"""Builds the stations in Blender.

Every station of `stations.STATIONS` is assembled by `kit` from its list of parts.
Metres; Blender axes: up +Z, the sun shines from +Z and the ring axis is +X.

Run: blender -b --factory-startup -P tools/station/build.py -- [--save FILE.blend]
"""
import argparse
import os
import sys

import bpy

sys.dont_write_bytecode = True
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import kit
import materials
from stations import STATIONS


def clear():
    """Empty the scene and the mesh cache of `kit`."""
    for o in list(bpy.data.objects):
        bpy.data.objects.remove(o)
    for c in list(bpy.data.collections):
        bpy.data.collections.remove(c)
    for data in (bpy.data.meshes, bpy.data.materials):
        for item in list(data):
            data.remove(item)
    kit.reset()


def build(names=None, rows_of=None):
    """Build into an empty scene. rows_of replaces a parts list (counter tests)."""
    clear()
    mats = materials.all_materials()
    result = {}
    for name in names or STATIONS:
        rows = (rows_of or {}).get(name) or STATIONS[name][0]()
        result[name] = kit.assemble(name, rows, mats)
    return result


def triangles(st):
    """Number of triangles of all pieces of a station."""
    return sum(len(p.vertices) - 2 for _, _, objs in st.parts.values() for o in objs for p in o.data.polygons)


def size(st):
    """World extent of a station: [(min, max)] for x, y, z in metres."""
    from mathutils import Vector
    pts = [o.matrix_world @ Vector(c) for _, _, objs in st.parts.values() for o in objs for c in o.bound_box]
    return [(min(p[i] for p in pts), max(p[i] for p in pts)) for i in range(3)]


if __name__ == "__main__":
    ap = argparse.ArgumentParser()
    ap.add_argument("--save")
    args = ap.parse_args(sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else [])
    for name, st in build().items():
        ext = size(st)
        meshes = {o.data.name for _, _, objs in st.parts.values() for o in objs}
        objects = sum(len(objs) for _, _, objs in st.parts.values())
        print(f"STATION {name}: {triangles(st)} triangles, {objects} pieces from {len(meshes)} meshes, size "
              + " x ".join(f"{b - a:.0f}" for a, b in ext) + " m, x " + f"{ext[0][0]:.0f}..{ext[0][1]:.0f}"
              + f", {len(st.docks)} docking ports")
    if args.save:
        bpy.ops.wm.save_as_mainfile(filepath=os.path.abspath(args.save))
