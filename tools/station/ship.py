"""Die echte Kestrel aus der .glb und ihre Lage an einem Andockplatz."""
import os

import bpy
from mathutils import Matrix, Vector

import geo
from kit import SHIP_DIR

GLB = os.path.normpath(os.path.join(SHIP_DIR, "..", "..", "crates", "game", "assets", "kestrel.glb"))
# Ringfläche des Andockmoduls, siehe tools/ship/rumpf.py `schleuse`
PORT = Vector((27.0, -6.8 - 2.6, 0.2))


def docked(dock, distance=0.0):
    """Weltmatrix des Schiffs am Platz `dock` (X = Anflugachse, Z = Nase),
    `distance` Meter davor auf der Achse."""
    out = dock.to_3x3().col[0].normalized()
    nose = dock.to_3x3().col[2].normalized()
    pos = dock.translation + out * distance
    return geo.rahmen(pos, nose, out, nose.cross(out)) @ Matrix.Translation(-PORT)


def load():
    """Liest das Schiff ein; liefert die Netzobjekte (Weltmatrix = Schiffsrahmen)."""
    before = set(bpy.data.objects)
    bpy.ops.import_scene.gltf(filepath=GLB)
    new = [o for o in bpy.data.objects if o not in before]
    meshes = [o for o in new if o.type == "MESH"]
    bpy.context.view_layer.update()
    for o in meshes:
        m = o.matrix_world.copy()
        o.parent = None
        o.data.transform(m)
        o.matrix_world = Matrix()
    for o in new:
        if o.type != "MESH":
            bpy.data.objects.remove(o)
    return meshes


def place(meshes, matrix, name="ship"):
    """Verknüpfte Kopie des Schiffs an einer Lage."""
    copies = []
    for o in meshes:
        c = o.copy()
        c.name = f"{name}.{o.name}"
        bpy.context.scene.collection.objects.link(c)
        c.matrix_world = matrix
        c.hide_render = False
        copies.append(c)
    return copies
