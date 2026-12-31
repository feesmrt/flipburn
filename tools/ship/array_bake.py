"""Unwraps and bakes the moving parts of the solar arrays into an atlas of their
own, "Segel". Every mesh is shared by the three arrays (and the panel mesh by all
48 panel pairs), so each is baked once, standing alone far from the ship.
"""
import math
import random

import bmesh
import bpy
import numpy as np
from mathutils import Matrix

import arrays
import atlas
import check
import geo
import surface

NAME = "Segel"   # atlas, material and image names in the .glb (German like the other two)
SIZE_SHARE = 2   # the atlas has half the edge length of the ship's
# share of the texel density per side of a panel and for the hardware
WEIGHT_CELLS, WEIGHT_BACK, WEIGHT_REST = 1.0, 0.45, 0.32


def stand(role):
    """Where a mesh stands while it is baked: far from the ship and from the others."""
    return (0.0, 200.0 + 25.0 * arrays.ROLES.index(role), 0.0)


def prepare(mesh, role, rng):
    """A copy of `mesh` for baking: moved to its stand, with the panel's two sides
    given their own materials and with the face values the paints read."""
    mesh = mesh.copy()
    if role == "Panel":
        names = [m.name for m in mesh.materials]
        dark = names.index("HullDark")
        for material in ("Cells", "Backing"):
            mesh.materials.append(bpy.data.materials[material])
        for p in mesh.polygons:
            if p.material_index == dark and abs(p.normal.y) > 0.9:
                p.material_index = len(names) + (0 if p.normal.y < 0 else 1)
    mesh.transform(Matrix.Translation(stand(role)))
    points = np.array([v.co for v in mesh.vertices])
    faces = [list(p.vertices) for p in mesh.polygons]
    values, sizes, widths = (np.zeros(len(faces), dtype=np.float32) for _ in range(3))
    for group in check.components(points, faces):
        extent, across = atlas.shell_measures(points, faces, group)
        z = rng.random()
        for k in group:
            values[k], sizes[k], widths[k] = z, extent, across
    for name, data in (("shell_random", values), ("shell_size", sizes), ("shell_width", widths)):
        mesh.attributes.new(name, "FLOAT", "FACE").data.foreach_set("value", data)
    mesh.attributes.new("uv_copy", "FLOAT", "FACE")
    part = mesh.attributes.new("role", "INT", "FACE")
    part.data.foreach_set("value", [arrays.ROLES.index(role)] * len(faces))
    mesh.uv_layers.new(name="UVMap")
    return mesh


def unwrap(objects):
    """Pack the charts of all meshes into one atlas; returns statistics."""
    charts, dims = [], []
    for role, obj in objects.items():
        mesh = obj.data
        corners = [v.co for v in mesh.vertices]
        hidden = np.zeros(len(mesh.polygons), dtype=bool)
        for n, chart, _ in atlas.islands(obj, hidden, {}):
            uv, extent = atlas.project(mesh, corners, n, chart)
            material = mesh.materials[mesh.polygons[chart[0]].material_index].name
            factor = {"Cells": WEIGHT_CELLS, "Backing": WEIGHT_BACK}.get(material, WEIGHT_REST)
            charts.append((obj, chart, uv * factor))
            dims.append(extent * factor)
    dims = np.array(dims)
    lower, upper = 1.0, 2000.0
    for _ in range(26):
        middle = (lower + upper) / 2
        if atlas.pack(dims, middle, atlas.GAP) is None:
            upper = middle
        else:
            lower = middle
    positions = atlas.pack(dims, lower, atlas.GAP)
    for (obj, chart, uv), p in zip(charts, positions):
        loft = obj.data.uv_layers["UVMap"].data
        k = 0
        for i in chart:
            for l in obj.data.polygons[i].loop_indices:
                loft[l].uv = (p + uv[k] * lower + 0.5) / 4096
                k += 1
    return {"cells_cm_per_pixel": 100.0 * SIZE_SHARE / lower, "charts": len(charts)}


def bake(collection, trees, size, folder, only=None):
    """Bake the array meshes of the source scene and put the results back onto the
    objects of `collection` (the arrays' own collection). Returns the image files."""
    holders = {role: [] for role in arrays.ROLES}
    meshes = {}
    for o in collection.objects:
        part = o.name[len("Array1"):]
        role = "Box" if not part else "Panel" if part.startswith("Panel") else part
        holders[role].append(o)
        meshes[role] = o.data
    for name in ("Cells", "Backing"):
        bpy.data.materials.new(name)
    origin = stand("Panel")
    trees = dict(trees, Cells=surface.cells(bpy.data.materials["Cells"], origin),
                 Backing=surface.backing(bpy.data.materials["Backing"], origin))

    rng = random.Random(23)
    scene = bpy.context.scene.collection
    standing = {}
    for role in arrays.ROLES:
        o = bpy.data.objects.new("Bake" + role, prepare(meshes[role], role, rng))
        scene.objects.link(o)
        standing[role] = o
    print("ATLAS", NAME, unwrap(standing), flush=True)

    bpy.ops.object.select_all(action="DESELECT")
    for o in standing.values():
        o.select_set(True)
    joined = standing[arrays.ROLES[0]]
    bpy.context.view_layer.objects.active = joined
    bpy.ops.object.join()
    bm = bmesh.new()
    bm.from_mesh(joined.data)
    bmesh.ops.triangulate(bm, faces=bm.faces)
    bm.to_mesh(joined.data)
    bm.free()
    joined.name = joined.data.name = NAME
    files = surface.bake({NAME: joined}, trees, size // SIZE_SHARE, folder, only, {"normal": "JPEG"})

    for number, role in enumerate(arrays.ROLES):
        mesh = joined.data.copy()
        bm = bmesh.new()
        bm.from_mesh(mesh)
        layer = bm.faces.layers.int["role"]
        bmesh.ops.delete(bm, geom=[f for f in bm.faces if f[layer] != number], context="FACES")
        bm.to_mesh(mesh)
        bm.free()
        mesh.transform(Matrix.Translation([-c for c in stand(role)]))
        mesh.attributes.remove(mesh.attributes["role"])
        mesh.name = "Array" + role
        if role == "Panel":
            arrays.pair(mesh)
        for o in holders[role]:
            o.data = mesh
    bpy.data.objects.remove(joined)
    return files
