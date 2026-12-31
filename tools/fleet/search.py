"""Tries mounting places for the guns on the real mesh and prints what they see.

Run: blender -b --factory-startup -P tools/fleet/search.py -- swift|albatross|heron
"""
import os
import sys

sys.dont_write_bytecode = True
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import bpy
import numpy as np
from mathutils import Vector
from mathutils.bvhtree import BVHTree

import fleet
import guns


def tree_of(ship):
    bpy.context.view_layer.update()
    points, faces = [], []
    for o in ship.all_objects():
        n, m = len(points), o.matrix_world
        points += [m @ v.co for v in o.data.vertices]
        faces += [[n + i for i in p.vertices] for p in o.data.polygons]
    return BVHTree.FromPolygons(points, faces)


def main():
    name = fleet.arguments()[0]
    fleet.clear()
    _, ship = fleet.build(name)
    tree = tree_of(ship)
    d = guns.directions(3000)
    limit = ship.mounts[0]["forward_limit"]
    ahead = None if limit is None else d[:, 0] >= np.cos(np.radians(limit))
    views = [guns.seen_mesh(tree, m, d) for m in ship.mounts]
    for m, v in zip(ship.mounts, views):
        print(f"MOUNT {m['name']}: {[round(c, 2) for c in m['pos']]} alone {v.mean():.4f}")
    print("SHARES all", [round(x, 4) for x in guns.shares(views)],
          "ahead" if limit else "", [round(x, 4) for x in guns.shares(views, ahead)] if limit else "")


if __name__ == "__main__":
    main()
