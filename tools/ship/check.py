"""Prüft das Schiff gegen die festen Vorgaben. Endet mit Code 1 bei Verletzung.

Aufruf: blender -b --factory-startup -P tools/ship/check.py -- [--leer]
  --leer       misst eine leere Sammlung (muss scheitern)
  --glb DATEI  prüft die exportierte Datei, in ein leeres Blender eingelesen
"""
import hashlib
import json
import math
import os
import struct
import sys

import bpy
import numpy as np
from mathutils import Vector
from mathutils.bvhtree import BVHTree

sys.dont_write_bytecode = True
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import duesen


def verschweisse(punkte, ecken, schalen):
    """Führt Ecken derselben Schale am selben Ort zusammen. Nötig für eine wieder
    eingelesene .glb: dort sind sie an UV-Nähten und scharfen Kanten getrennt.
    Über Schalen hinweg wird nichts verschmolzen (Attribut _SCHALE)."""
    schluessel = np.column_stack([np.round(punkte * 2000).astype(np.int64), schalen])
    _, erste, neu = np.unique(schluessel, axis=0, return_index=True, return_inverse=True)
    return punkte[erste], [[int(neu[i]) for i in f] for f in ecken]


def sammle(sammlung, schweissen=False):
    """Alle Dreiecke nach Anwendung der Modifikatoren, in Weltkoordinaten."""
    tiefe = bpy.context.evaluated_depsgraph_get()
    punkte, ecken, stoffe, namen, schalen = [], [], set(), [], []
    versatz = 0
    for obj in sorted(sammlung.all_objects, key=lambda o: o.name):
        if obj.type != "MESH":
            continue
        ev = obj.evaluated_get(tiefe)
        netz = ev.to_mesh()
        m = obj.matrix_world
        punkte.extend(tuple(m @ v.co) for v in netz.vertices)
        if schweissen:
            schalen.extend(int(round(d.value)) for d in netz.attributes["_SCHALE"].data)
        for p in netz.polygons:
            stoffe.add(netz.materials[p.material_index].name if netz.materials else "-")
            v = [versatz + i for i in p.vertices]
            ecken.append(v)
            namen.append(obj.name)
        versatz += len(netz.vertices)
        ev.to_mesh_clear()
    punkte = np.array(punkte, dtype=float).reshape(-1, 3)
    if schweissen:
        punkte, ecken = verschweisse(punkte, ecken, np.array(schalen))
    return punkte, ecken, stoffe, namen


class Vereinigung:
    def __init__(self, n):
        self.p = list(range(n))

    def finde(self, a):
        while self.p[a] != a:
            self.p[a] = self.p[self.p[a]]
            a = self.p[a]
        return a

    def verbinde(self, a, b):
        self.p[self.finde(a)] = self.finde(b)


def teile(punkte, flaechen):
    """Zerlegt in zusammenhängende Teile. Liefert Listen von Flächenindizes."""
    u = Vereinigung(len(punkte))
    for f in flaechen:
        for i in f[1:]:
            u.verbinde(f[0], i)
    gruppen = {}
    for k, f in enumerate(flaechen):
        gruppen.setdefault(u.finde(f[0]), []).append(k)
    return list(gruppen.values())


def offene_und_verkehrte(punkte, flaechen, gruppen):
    offen, verkehrt = [], []
    for nr, g in enumerate(gruppen):
        kanten = {}
        volumen = 0.0
        null = punkte[flaechen[g[0]][0]]
        for k in g:
            f = flaechen[k]
            for i, a in enumerate(f):
                b = f[(i + 1) % len(f)]
                kanten[(a, b)] = kanten.get((a, b), 0) + 1
            a = punkte[f[0]] - null
            for i in range(1, len(f) - 1):
                volumen += np.dot(a, np.cross(punkte[f[i]] - null, punkte[f[i + 1]] - null)) / 6
        # Geschlossen und einheitlich gewickelt: jede Kante genau einmal je Richtung.
        if any(n != 1 or kanten.get((b, a), 0) != 1 for (a, b), n in kanten.items()):
            offen.append(nr)
        elif volumen <= 0:
            verkehrt.append(nr)
    return offen, verkehrt


def schwebende(punkte, flaechen, gruppen, abstand=0.02):
    """Anzahl Haufen sich berührender Teile (1 = nichts schwebt)."""
    baeume, unten, oben, listen = [], [], [], []
    for g in gruppen:
        ids = sorted({i for k in g for i in flaechen[k]})
        neu = {a: b for b, a in enumerate(ids)}
        p = punkte[ids]
        baeume.append(BVHTree.FromPolygons([Vector(v) for v in p], [[neu[i] for i in flaechen[k]] for k in g]))
        unten.append(p.min(axis=0) - abstand)
        oben.append(p.max(axis=0) + abstand)
        listen.append(p)
    unten, oben = np.array(unten), np.array(oben)
    u = Vereinigung(len(gruppen))
    reihenfolge = np.argsort(unten[:, 0])
    for n, i in enumerate(reihenfolge):
        for j in reihenfolge[n + 1:]:
            if unten[j, 0] > oben[i, 0]:
                break
            if np.any(unten[i] > oben[j]) or np.any(unten[j] > oben[i]) or u.finde(i) == u.finde(j):
                continue
            nah = bool(baeume[i].overlap(baeume[j]))
            if not nah:
                for a, b in ((i, j), (j, i)):
                    for v in listen[a]:
                        if np.all(v >= unten[b]) and np.all(v <= oben[b]):
                            if baeume[b].find_nearest(Vector(v), abstand)[0] is not None:
                                nah = True
                                break
                    if nah:
                        break
            if nah:
                u.verbinde(i, j)
    haufen = {}
    for i in range(len(gruppen)):
        haufen.setdefault(u.finde(i), []).append(i)
    return sorted(haufen.values(), key=len, reverse=True)


def deckungsgleiche(punkte, flaechen, gruppen):
    """Paare gleichgerichteter Dreiecke verschiedener Teile in (fast) derselben Ebene,
    die sich überlappen: sie würden flimmern."""
    teil = {k: n for n, g in enumerate(gruppen) for k in g}
    dreiecke, herkunft = [], []
    for k, f in enumerate(flaechen):
        for i in range(1, len(f) - 1):
            dreiecke.append((f[0], f[i], f[i + 1]))
            herkunft.append(teil[k])
    t = punkte[np.array(dreiecke)]
    n = np.cross(t[:, 1] - t[:, 0], t[:, 2] - t[:, 0])
    laenge = np.linalg.norm(n, axis=1)
    gut = laenge > 1e-9
    n[gut] /= laenge[gut, None]
    d = np.einsum("ij,ij->i", n, t[:, 0])
    faecher = {}
    for i in np.nonzero(gut)[0]:
        schluessel = tuple(np.round(n[i] * 200).astype(int))
        faecher.setdefault(schluessel, []).append(i)
    funde = []
    for liste in faecher.values():
        if len(liste) < 2:
            continue
        liste.sort(key=lambda i: d[i])
        for a, i in enumerate(liste):
            for j in liste[a + 1:]:
                if d[j] - d[i] > 0.004:
                    break
                if herkunft[i] == herkunft[j] or np.dot(n[i], n[j]) < 0.9999:
                    continue
                if ueberlappt(t[i], t[j], n[i]):
                    funde.append((t[i].mean(axis=0), t[j].mean(axis=0)))
    return funde


def ueberlappt(a, b, normale):
    achse = int(np.argmax(np.abs(normale)))
    wahl = [k for k in range(3) if k != achse]
    a, b = a[:, wahl], b[:, wahl]
    for form in (a, b):
        for i in range(3):
            kante = form[(i + 1) % 3] - form[i]
            q = np.array([-kante[1], kante[0]])
            l = np.linalg.norm(q)
            if l < 1e-9:
                continue
            q /= l
            pa, pb = a @ q, b @ q
            if pa.max() <= pb.min() + 0.005 or pb.max() <= pa.min() + 0.005:
                return False
    return True


def abdruck(sammlung):
    punkte, flaechen, _, _ = sammle(sammlung)
    h = hashlib.sha256()
    h.update(np.round(punkte, 5).tobytes())
    h.update(str(flaechen).encode())
    return h.hexdigest()[:16]


STRAHL_LANG, STRAHL_WINKEL = 7.0, math.radians(12)


def strahltreffer(baum):
    """Düsen, deren Strahlkegel etwas trifft. Strahlen von der Mündungsmitte
    und vom Mündungsrand, bis zum halben und vollen Öffnungswinkel."""
    funde = []
    for d in duesen.tabelle():
        ort, r = d["ort"], d["richtung"]
        u = r.orthogonal().normalized()
        v = r.cross(u)
        strahlen = []
        for k in range(24):
            w = 2 * math.pi * k / 24
            quer = u * math.cos(w) + v * math.sin(w)
            for start, grad in ((0, 0), (0, 1), (1, 0), (1, 0.5), (1, 1)):
                strahlen.append((ort + r * 0.02 + quer * (start * duesen.INNEN),
                                 r * math.cos(grad * STRAHL_WINKEL) + quer * math.sin(grad * STRAHL_WINKEL)))
        for a, richtung in strahlen:
            treffer = baum.ray_cast(a, richtung, STRAHL_LANG)[0]
            if treffer is not None:
                funde.append((d["block"], d["art"], treffer))
                break
    return funde


def ohne_glocke(baum):
    """Düsen der Tabelle, an deren Ort keine Glocke sitzt: rückwärts muss der
    Hals zu treffen sein und quer der Mündungsrand."""
    fehlt = []
    for d in duesen.tabelle():
        ort, r = d["ort"], d["richtung"]
        tief = baum.ray_cast(ort + r * 0.05, -r, 2.0)[3]
        rand = baum.ray_cast(ort - r * 0.05, r.orthogonal().normalized(), 1.0)[3]
        if tief is None or not 0.6 < tief < 1.0 or rand is None or not 0.9 * duesen.INNEN < rand <= duesen.INNEN:
            fehlt.append((d["block"], d["art"]))
    return fehlt


def pruefe(sammlung, schweissen=False):
    """Gibt die Messwerte aus und liefert die Liste der Verletzungen."""
    fehler = []

    def soll(bedingung, text):
        print(("  ok     " if bedingung else "  FEHLER ") + text)
        if not bedingung:
            fehler.append(text)

    punkte, flaechen, stoffe, namen = sammle(sammlung, schweissen)
    if not flaechen:
        soll(False, "Sammlung enthält keine Geometrie")
        return fehler
    x = punkte[:, 0]
    radius = np.hypot(punkte[:, 1], punkte[:, 2])
    weit = np.linalg.norm(punkte, axis=1).max()
    soll(abs(x.min() + 50) < 0.005, f"Heck bei x = {x.min():.3f} (soll -50)")
    soll(abs(x.max() - 50) < 0.005, f"Bug bei x = {x.max():.3f} (soll +50)")
    soll(weit < 58, f"größter Abstand vom Ursprung {weit:.2f} m (unter 58)")
    mund = radius[x < -49.999].max()
    soll(abs(mund - 7.5) < 0.02, f"Düsenmund Radius {mund:.3f} (soll 7,5)")
    innen = radius[x < -49.0].min()
    soll(innen > 5.0, f"freier Radius am Strahlbeginn x<-49: {innen:.2f} m (über 5)")
    baum = BVHTree.FromPolygons([Vector(v) for v in punkte], flaechen)
    treffer = baum.ray_cast(Vector((-60, 0.01, 0.013)), Vector((1, 0, 0)))[0]
    soll(treffer is not None and treffer.x > -45, f"Düse innen offen bis x = {treffer.x if treffer else math.nan:.2f}")
    anzahl = len(duesen.tabelle())
    fehlt = ohne_glocke(baum)
    soll(not fehlt, f"Steuerdüsen: {anzahl - len(fehlt)} von {anzahl} Glocken am Ort der Tabelle")
    funde = strahltreffer(baum)
    soll(not funde, f"Steuerstrahlen (7 m, 12 Grad): {len(funde)} von {anzahl} treffen das Schiff")
    for b, art, ort in funde[:8]:
        print("         bei", b, art, [round(a, 2) for a in ort])
    dreiecke = sum(len(f) - 2 for f in flaechen)
    soll(100_000 <= dreiecke <= 200_000, f"Dreiecke {dreiecke} (100000 bis 200000)")
    soll(1 <= len(stoffe) <= 8 and "-" not in stoffe, f"Materialien {len(stoffe)}: {', '.join(sorted(stoffe))} (höchstens 8)")
    entartet = 0
    for f in flaechen:
        p = punkte[f] - punkte[f[0]]
        flaeche = sum(np.linalg.norm(np.cross(p[i], p[i + 1])) for i in range(1, len(f) - 1)) / 2
        entartet += flaeche < 1e-6
    soll(entartet == 0, f"entartete Flächen: {entartet}")
    gruppen = teile(punkte, flaechen)
    offen, verkehrt = offene_und_verkehrte(punkte, flaechen, gruppen)
    soll(not offen, f"offene oder uneinheitlich gewickelte Teile: {len(offen)} von {len(gruppen)}")
    soll(not verkehrt, f"geschlossene Teile mit Normalen nach innen: {len(verkehrt)}")
    for nr in (offen + verkehrt)[:5]:
        k = gruppen[nr][0]
        print("         bei", namen[k], np.round(punkte[flaechen[k][0]], 2))
    haufen = schwebende(punkte, flaechen, gruppen)
    soll(len(haufen) == 1, f"zusammenhängende Haufen: {len(haufen)} (1 = nichts schwebt, Toleranz 2 cm)")
    for h in haufen[1:9]:
        k = gruppen[h[0]][0]
        print("         lose:", namen[k], np.round(punkte[flaechen[k]].mean(axis=0), 2), f"({len(h)} Teile)")
    funde = deckungsgleiche(punkte, flaechen, gruppen)
    soll(not funde, f"deckungsgleiche, überlappende Flächenpaare: {len(funde)}")
    for a, b in funde[:8]:
        print("         bei", np.round(a, 2), np.round(b, 2))
    return fehler


def pruefe_datei(pfad):
    """Was nur an der .glb selbst zu sehen ist: Aufbau, UVs, Texturen."""
    fehler = []

    def soll(bedingung, text):
        print(("  ok     " if bedingung else "  FEHLER ") + text)
        if not bedingung:
            fehler.append(text)

    with open(pfad, "rb") as f:
        daten = f.read()
    laenge = struct.unpack_from("<I", daten, 12)[0]
    g = json.loads(daten[20:20 + laenge])
    soll(len(daten) < 80e6, f"Dateigröße {len(daten) / 1e6:.1f} MB (unter 80)")
    soll(not g.get("cameras") and "KHR_lights_punctual" not in g.get("extensionsUsed", []), "keine Kameras, keine Lampen")
    erlaubt = {"KHR_materials_emissive_strength", "KHR_materials_specular", "KHR_materials_ior"}
    soll(set(g.get("extensionsUsed", [])) <= erlaubt,
         f"Erweiterungen: {', '.join(g.get('extensionsUsed', [])) or 'keine'} (ohne Draco und Meshopt)")
    prim = [p for m in g["meshes"] for p in m["primitives"]]
    soll(all({"POSITION", "NORMAL", "TANGENT", "TEXCOORD_0"} <= set(p["attributes"]) for p in prim),
         f"{len(g['meshes'])} Netze, {len(prim)} Teile mit Ort, Normale, Tangente, UV")
    soll(len(g["materials"]) <= 8, f"Materialien in der Datei: {len(g['materials'])}")
    for m in g["materials"]:
        pbr = m.get("pbrMetallicRoughness", {})
        alle = ("baseColorTexture" in pbr and "metallicRoughnessTexture" in pbr and "normalTexture" in m
                and "occlusionTexture" in m and "emissiveTexture" in m)
        soll(alle, f"Material {m['name']}: Farbe, Rauheit/Metall, Normale, AO, Leuchten vorhanden")
    soll(all("bufferView" in i for i in g["images"]),
         "Bilder eingebettet: " + ", ".join(f"{i['name']} ({i['mimeType'].split('/')[1]})" for i in g["images"]))
    return fehler


def pruefe_bilder_und_uvs(objekte):
    fehler = []

    def soll(bedingung, text):
        print(("  ok     " if bedingung else "  FEHLER ") + text)
        if not bedingung:
            fehler.append(text)

    for o in objekte:
        uv = np.zeros(len(o.data.loops) * 2, dtype=np.float32)
        o.data.uv_layers.active.data.foreach_get("uv", uv)
        soll(uv.min() >= 0 and uv.max() <= 1, f"UVs von {o.name} in 0..1: {uv.min():.4f} bis {uv.max():.4f}")
    for img in bpy.data.images:
        if img.type != "IMAGE" or not img.size[0]:
            continue
        a = np.zeros(img.size[0] * img.size[1] * 4, dtype=np.float32)
        img.pixels.foreach_get(a)
        a = a.reshape(-1, 4)[:, :3]
        streuung = float(a.std(axis=0).max())
        soll(img.size[0] >= 1024 and streuung > 0.003 and a.max() > 0.05,
             f"Textur {img.name}: {img.size[0]}x{img.size[1]}, Mittel {a.mean():.3f}, Streuung {streuung:.3f}")
    return fehler


def main():
    args = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    if "--glb" in args:
        pfad = os.path.abspath(args[args.index("--glb") + 1])
        for o in list(bpy.data.objects):
            bpy.data.objects.remove(o)
        fehler = pruefe_datei(pfad)
        bpy.ops.import_scene.gltf(filepath=pfad)
        sammlung = bpy.context.scene.collection
        fehler += pruefe(sammlung, schweissen=True)
        fehler += pruefe_bilder_und_uvs([o for o in sammlung.all_objects if o.type == "MESH"])
    elif "--leer" in args:
        sammlung = bpy.data.collections.new("Kestrel")
        fehler = pruefe(sammlung)
    else:
        import kestrel
        erster = abdruck(kestrel.build(7))
        sammlung = kestrel.build(7)
        zweiter = abdruck(sammlung)
        fehler = pruefe(sammlung)
        gleich = erster == zweiter
        print(("  ok     " if gleich else "  FEHLER ") + f"zwei Läufe gleich: {erster} / {zweiter}")
        if not gleich:
            fehler.append("nicht reproduzierbar")
    print(f"ERGEBNIS: {'BESTANDEN' if not fehler else f'{len(fehler)} Verletzung(en)'}")
    sys.stdout.flush()
    sys.exit(1 if fehler else 0)


if __name__ == "__main__":
    main()
