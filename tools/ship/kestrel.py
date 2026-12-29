"""Builds the ship "Kestrel" (own design) in Blender.

Units are metres; nose +X, up +Z, starboard -Y; the ship spans x = -50 to +50.
The parts come from `drive`, `spine`, `hull` and `nose`, all made from the shells
of `geo`. This script only builds the untextured source scene; `export` bakes and
writes the model for the game.

Run: blender -b --factory-startup -P tools/ship/kestrel.py
"""
import os
import random
import sys

import bpy

sys.dont_write_bytecode = True
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import drive
import nose
import geo
import hull
import spine

COLLECTION = "Kestrel"


def remove_previous():
    """Remove only what an earlier run created itself."""
    for s in [c for c in bpy.data.collections if c.get(geo.MARK)]:
        for obj in [o for o in s.all_objects if o.get(geo.MARK)]:
            bpy.data.objects.remove(obj)
        bpy.data.collections.remove(s)
    for data in (bpy.data.meshes, bpy.data.materials):
        for d in [d for d in data if d.get(geo.MARK) and d.users == 0]:
            data.remove(d)


def build(seed: int = 7) -> bpy.types.Collection:
    """Build the ship into a new collection and return it. `seed` fixes the random details."""
    remove_previous()
    rng = random.Random(seed)
    collection = bpy.data.collections.new(COLLECTION)
    collection[geo.MARK] = True
    bpy.context.scene.collection.children.link(collection)
    materials = [geo.material(n) for n in geo.MATERIALS]
    parts = []
    for module in (drive, spine, hull, nose):
        parts.extend(module.build(rng))
    for t in parts:
        t.to_object(collection, materials)
    return collection


if __name__ == "__main__":
    s = build()
    print("Objects:", len(s.objects), "Triangles:",
          sum(len(p.vertices) - 2 for o in s.objects for p in o.data.polygons))
