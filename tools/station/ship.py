"""The real Kestrel from its .glb and its pose at a docking port."""
import os

import bpy
from mathutils import Matrix, Vector

import geo
from kit import SHIP_DIR

GLB = os.path.normpath(os.path.join(SHIP_DIR, "..", "..", "crates", "game", "assets", "kestrel.glb"))
# ring face of the docking module, see `airlock` in tools/ship/hull.py
PORT = Vector((27.0, -6.8 - 2.6, 0.2))


def docked(dock, distance=0.0):
    """World matrix of the ship at the port `dock` (X = approach axis, Z = nose),
    `distance` metres before it on the axis."""
    out = dock.to_3x3().col[0].normalized()
    nose = dock.to_3x3().col[2].normalized()
    pos = dock.translation + out * distance
    return geo.frame_matrix(pos, nose, out, nose.cross(out)) @ Matrix.Translation(-PORT)


def load():
    """Import the ship; returns the mesh objects (world matrix = ship frame)."""
    before = set(bpy.data.objects)
    bpy.ops.import_scene.gltf(filepath=GLB)
    new = [o for o in bpy.data.objects if o not in before]
    meshes = [o for o in new if o.type == "MESH"]
    bpy.context.view_layer.update()
    for o in meshes:
        m = o.matrix_world.copy()
        o.parent = None
        o.data = o.data.copy()  # the arrays share their meshes
        o.data.transform(m)
        o.matrix_world = Matrix()
    for o in new:
        if o.type != "MESH":
            bpy.data.objects.remove(o)
    return meshes


def place(meshes, matrix, name="ship"):
    """Linked copy of the ship at a pose."""
    copies = []
    for o in meshes:
        c = o.copy()
        c.name = f"{name}.{o.name}"
        bpy.context.scene.collection.objects.link(c)
        c.matrix_world = matrix
        c.hide_render = False
        copies.append(c)
    return copies
