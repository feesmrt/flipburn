"""Die Steuerdüsen: einzige Quelle für ihre Orte und Strahlrichtungen. Daraus
entstehen Geometrie (rumpf.py), Ruß (surface.py) und Prüfung (check.py).

Tabelle als JSON: blender -b --factory-startup -P tools/ship/duesen.py -- DATEI
"""
import json
import sys

from mathutils import Vector

sys.dont_write_bytecode = True

# Achsabstand der Blockmitten; vorn und hinten spiegelbildlich zum Schwerpunkt
X_BLOCK, R_BLOCK = 36.0, 10.0
WINKEL = (45, 135, 225, 315)
# halbe Maße des Gehäuses: längs, radial, tangential
HALB = (1.6, 1.0, 1.0)
LAENGE = 1.2  # Glocke ab Gehäusefläche
INNEN = 0.52  # lichter Radius an der Mündung


def block(sx, winkel):
    """Rahmen eines Blocks: lokal u = längs zum Schiffsende, v = radial nach
    außen, w = tangential. sx = +1 Bug, -1 Heck."""
    from geo import X, radial, rahmen
    u, e = X * sx, radial(winkel)
    return rahmen(Vector((sx * X_BLOCK, 0, 0)) + e * R_BLOCK, u, e, u.cross(e))


def lokal():
    """(Richtung im Blockrahmen, Ort der Mündung) der vier Düsen eines Blocks."""
    for d in (Vector((0, 0, 1)), Vector((0, 0, -1)), Vector((0, 1, 0)), Vector((1, 0, 0))):
        halb = sum(abs(a) * h for a, h in zip(d, HALB))
        yield d, d * (halb + LAENGE)


def tabelle():
    """Alle 32 Düsen in Blender-Koordinaten (Nase +X, Z oben)."""
    from geo import radial
    liste = []
    for sx, ende in ((1, "bug"), (-1, "heck")):
        for winkel in WINKEL:
            m = block(sx, winkel)
            for d, ort in lokal():
                richtung = m.to_3x3() @ d
                if abs(richtung.x) > 0.5:
                    art = "laengs"
                elif abs(richtung.dot(radial(winkel))) > 0.5:
                    art = "radial"
                else:
                    art = "tplus" if richtung.dot(radial(winkel + 90)) > 0 else "tminus"
                liste.append({"block": f"{ende}_{winkel:03}", "art": art, "ort": m @ ort, "richtung": richtung})
    return liste


def gltf(v):
    """Blender (x, y, z) -> glTF mit export_yup: (x, z, -y)."""
    return (v[0], v[2], -v[1])


def schreibe(pfad):
    def rund(v):
        return [round(float(a), 5) + 0.0 for a in v]

    daten = {
        "umrechnung": "gltf = (blender.x, blender.z, -blender.y), für Orte und Richtungen",
        "richtung": "Richtung des Strahls; die Kraft auf das Schiff wirkt entgegengesetzt",
        "duesen": [{"block": d["block"], "art": d["art"], "blender_ort": rund(d["ort"]),
                    "blender_richtung": rund(d["richtung"]), "gltf_ort": rund(gltf(d["ort"])),
                    "gltf_richtung": rund(gltf(d["richtung"]))} for d in tabelle()],
    }
    with open(pfad, "w") as f:
        json.dump(daten, f, indent=1, ensure_ascii=False)


if __name__ == "__main__":
    import os
    sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
    schreibe(sys.argv[sys.argv.index("--") + 1])
