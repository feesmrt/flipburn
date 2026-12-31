"""Builds the ship "Kestrel" (own design) in Blender.

Units are metres; nose +X, up +Z, starboard -Y; the ship spans x = -50 to +50.
The parts come from `drive`, `spine`, `hull` and `nose`, all made from the shells
of `geo`. Shells that can be seen from nowhere are left out again. `arrays` adds
the fixed mounts of the solar arrays and, in a child collection, the moving parts
with their node hierarchy, folded. This script only builds the untextured source scene; `export` bakes and
writes the model for the game.

Run: blender -b --factory-startup -P tools/ship/kestrel.py
"""
import os
import random
import sys

import bpy

sys.dont_write_bytecode = True
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import bmesh
import numpy as np

import arrays
import atlas
import check
import drive
import nose
import geo
import hull
import spine

COLLECTION = "Kestrel"
ARRAYS = "Arrays"  # child collection with the moving parts


def remove_previous():
    """Remove only what an earlier run created itself."""
    for s in [c for c in bpy.data.collections if c.get(geo.MARK)]:
        for obj in [o for o in s.all_objects if o.get(geo.MARK)]:
            bpy.data.objects.remove(obj)
        bpy.data.collections.remove(s)
    for data in (bpy.data.meshes, bpy.data.materials):
        for d in [d for d in data if d.get(geo.MARK) and d.users == 0]:
            data.remove(d)


def build(seed: int = 7, paired: bool = True) -> bpy.types.Collection:
    """Build the ship into a new collection and return it. `seed` fixes the random details.
    Without `paired` the panel mesh is left with one half, for baking."""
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
    prune(collection)
    arrays.mounts().to_object(collection, materials)
    moving = bpy.data.collections.new(ARRAYS)
    moving[geo.MARK] = True
    collection.children.link(moving)
    meshes = {}
    for number, (role, shells) in enumerate(arrays.moving().items()):
        holder = bpy.data.collections.new("Holder")
        meshes[role] = shells.to_object(holder, materials).data
        number_shells(meshes[role], 100_000 + 2000 * number)
        if role == "Panel" and paired:
            arrays.pair(meshes[role])
        bpy.data.objects.remove(holder.objects[0])
        bpy.data.collections.remove(holder)
    arrays.assemble(moving, meshes)
    return collection


def number_shells(mesh, first):
    """Give every shell of a moving mesh its own number (attribute _SCHALE, used by
    `check` to tell the shells of the exported file apart)."""
    points = np.array([v.co for v in mesh.vertices])
    faces = [list(p.vertices) for p in mesh.polygons]
    values = np.zeros(len(points), dtype=np.float32)
    for n, group in enumerate(check.components(points, faces)):
        values[sorted({i for k in group for i in faces[k]})] = first + n
    mesh.attributes.new("_SCHALE", "FLOAT", "POINT").data.foreach_set("value", values)


def prune(collection):
    """Delete the shells that are hidden from every side: they cost triangles and
    are never seen. Each object remembers which ones (property "removed", numbers
    in the order of `check.components`), so that the others keep their tone."""
    covered = atlas.hidden_faces(collection)
    for o in collection.objects:
        mesh = o.data
        points = np.array([v.co for v in mesh.vertices])
        faces = [list(p.vertices) for p in mesh.polygons]
        removed, dead = [], []
        for number, group in enumerate(check.components(points, faces)):
            if all(covered[o.name][k] for k in group):
                removed.append(number)
                dead.extend(group)
        o["removed"] = removed
        bm = bmesh.new()
        bm.from_mesh(mesh)
        bm.faces.ensure_lookup_table()
        bmesh.ops.delete(bm, geom=[bm.faces[k] for k in dead], context="FACES")
        bm.to_mesh(mesh)
        bm.free()


if __name__ == "__main__":
    s = build()
    print("Objects:", len(s.objects), "Triangles:",
          sum(len(p.vertices) - 2 for o in s.objects for p in o.data.polygons))
