"""Baut das Schiff „Kestrel“ (eigener Entwurf). Nase +X, Meter.

Aufruf: blender -b --factory-startup -P tools/ship/kestrel.py
"""
import os
import random
import sys

import bpy

sys.dont_write_bytecode = True
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import antrieb
import bug
import geo
import rumpf
import spant

SAMMLUNG = "Kestrel"


def entferne():
    """Entfernt nur, was ein früherer Lauf selbst angelegt hat."""
    for s in [c for c in bpy.data.collections if c.get(geo.MARKE)]:
        for obj in [o for o in s.all_objects if o.get(geo.MARKE)]:
            bpy.data.objects.remove(obj)
        bpy.data.collections.remove(s)
    for daten in (bpy.data.meshes, bpy.data.materials):
        for d in [d for d in daten if d.get(geo.MARKE) and d.users == 0]:
            daten.remove(d)


def build(seed: int = 7) -> bpy.types.Collection:
    entferne()
    zufall = random.Random(seed)
    sammlung = bpy.data.collections.new(SAMMLUNG)
    sammlung[geo.MARKE] = True
    bpy.context.scene.collection.children.link(sammlung)
    materialien = [geo.material(n) for n in geo.MATERIALIEN]
    teile = []
    for modul in (antrieb, spant, rumpf, bug):
        teile.extend(modul.baue(zufall))
    for t in teile:
        t.objekt(sammlung, materialien)
    return sammlung


if __name__ == "__main__":
    s = build()
    print("Objekte:", len(s.objects), "Dreiecke:",
          sum(len(p.vertices) - 2 for o in s.objects for p in o.data.polygons))
