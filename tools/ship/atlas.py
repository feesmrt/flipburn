"""Zwei UV-Atlanten für das Schiff: verdeckte Flächen klein, baugleiche Teile
(Drehsymmetrie um die Schubachse) teilen sich ihren Platz, eigene Packung."""
import math
import random

import bmesh
import bpy
import numpy as np
from mathutils import Matrix, Vector
from mathutils.bvhtree import BVHTree
from mathutils.kdtree import KDTree

import check

ATLANTEN = {
    "Rumpf": ("Rumpf", "Gondel", "Aufbau", "Schleuse", "Steuerduesen", "Bug"),
    "Technik": ("Duese", "Schild", "Geruest", "Tanks", "Radiatoren"),
}
# Drehsymmetrie je Objekt: (Schrittweite, Beginn des Sektors, der die Fläche besitzt)
SYMMETRIE = {
    "Duese": (90.0, -2.0),
    "Schild": (120.0, -2.0),
    "Geruest": (120.0, -2.0),
    "Tanks": (120.0, -2.0),
    "Radiatoren": (120.0, 30.0),
    "Steuerduesen": (90.0, 0.0),
}
LUECKE = 8  # Pixel zwischen den Inseln bei 4096
STRAHLEN = 96


def merkmale(sammlung, seed=11):
    """Flächenattribute für die Materialien: Zufallswert und Größe je Schale.
    Die Radiatorklingen und ihre Rohre bekommen eigene Materialien."""
    zufall = random.Random(seed)
    radiator = bpy.data.materials.new("Radiator")
    rohr = bpy.data.materials.new("RadiatorRohr")
    schale = 0
    for obj in sorted(sammlung.objects, key=lambda o: o.name):
        netz = obj.data
        punkte = np.array([v.co for v in netz.vertices])
        flaechen = [list(p.vertices) for p in netz.polygons]
        wert = np.zeros(len(flaechen), dtype=np.float32)
        groesse = np.zeros(len(flaechen), dtype=np.float32)
        breite = np.zeros(len(flaechen), dtype=np.float32)
        nummer = np.zeros(len(punkte), dtype=np.float32)
        for g in check.teile(punkte, flaechen):
            schale += 1
            ids = sorted({i for k in g for i in flaechen[k]})
            mass = float(np.ptp(punkte[ids], axis=0).max())
            z = zufall.random()
            # zweitgrößte Ausdehnung in den Hauptachsen: Rohre sind schmal
            lage = punkte[ids] - punkte[ids].mean(axis=0)
            achsen = np.linalg.svd(lage, full_matrices=False)[2]
            quer = float(np.sort(np.ptp(lage @ achsen.T, axis=0))[1])
            for k in g:
                wert[k], groesse[k], breite[k] = z, mass, quer
            nummer[ids] = schale
        # bleibt in der .glb: daran erkennt check.py die Schalen wieder
        netz.attributes.new("_SCHALE", "FLOAT", "POINT").data.foreach_set("value", nummer)
        for name, daten in (("zufall", wert), ("groesse", groesse), ("breite", breite)):
            netz.attributes.new(name, "FLOAT", "FACE").data.foreach_set("value", daten)
        if obj.name == "Radiatoren":
            for alt, neu in (("HullDark", radiator), ("Metal", rohr)):
                netz.materials.append(neu)
                nr = len(netz.materials) - 1
                von = netz.materials.find(alt)
                for p in netz.polygons:
                    if p.material_index == von:
                        p.material_index = nr


def verdeckte(sammlung):
    """Je Objekt: welche Flächen von keiner Seite aus zu sehen sind."""
    punkte, flaechen = [], []
    for o in sammlung.objects:
        n = len(punkte)
        punkte += [v.co.copy() for v in o.data.vertices]
        flaechen += [[n + i for i in p.vertices] for p in o.data.polygons]
    baum = BVHTree.FromPolygons(punkte, flaechen)
    richtungen = []
    for i in range(STRAHLEN):
        z = 1 - 2 * (i + 0.5) / STRAHLEN
        r, a = math.sqrt(1 - z * z), i * 2.399963
        richtungen.append(Vector((r * math.cos(a), r * math.sin(a), z)))
    ergebnis = {}
    for o in sammlung.objects:
        netz = o.data
        zu = np.zeros(len(netz.polygons), dtype=bool)
        for p in netz.polygons:
            c, n = p.center, p.normal
            offen = False
            vor = [d for d in richtungen if d.dot(n) > 0.05]
            for q in [c] + [netz.vertices[i].co.lerp(c, 0.12) for i in p.vertices]:
                q = q + n * 0.004
                if any(baum.ray_cast(q, d)[0] is None for d in vor):
                    offen = True
                    break
            zu[p.index] = not offen
        ergebnis[o.name] = zu
    return ergebnis


def doppelte(obj):
    """Ordnet jeder Fläche die baugleiche Vertreterin zu (sonst sich selbst).
    Liefert {Fläche: (Vertreterin, [Ecke der Vertreterin je Ecke])}."""
    if obj.name not in SYMMETRIE:
        return {}
    schritt, beginn = SYMMETRIE[obj.name]
    netz = obj.data
    baum = KDTree(len(netz.polygons))
    for p in netz.polygons:
        baum.insert(p.center, p.index)
    baum.balance()

    def lage(p):
        c = p.center
        return (math.degrees(math.atan2(c.z, c.y)) - beginn) % 360.0

    ergebnis = {}
    for p in netz.polygons:
        if math.hypot(p.center.y, p.center.z) < 0.05 or lage(p) < schritt:
            continue
        for k in range(1, int(round(360 / schritt))):
            dreh = Matrix.Rotation(math.radians(-schritt * k), 3, "X")
            ziel = dreh @ p.center
            gefunden = None
            for _, i, _ in baum.find_range(ziel, 0.002):
                q = netz.polygons[i]
                if (lage(q) >= schritt or q.material_index != p.material_index
                        or len(q.vertices) != len(p.vertices)):
                    continue
                qe = [netz.vertices[v].co for v in q.vertices]
                zuordnung = []
                for v in p.vertices:
                    pv = dreh @ netz.vertices[v].co
                    ab = [(e - pv).length for e in qe]
                    j = int(np.argmin(ab))
                    if ab[j] > 0.003:
                        break
                    zuordnung.append(j)
                if len(zuordnung) == len(qe) and len(set(zuordnung)) == len(qe):
                    gefunden = (i, zuordnung)
                    break
            if gefunden:
                ergebnis[p.index] = gefunden
                break
    return ergebnis


def inseln(obj, zu, dopp):
    """Wächst Karten aus benachbarten Flächen ähnlicher Richtung. Große Ringe
    werden in Sektoren zerlegt, damit die Packung nicht Löcher mitschleppt."""
    netz = obj.data
    kanten = {}
    for p in netz.polygons:
        for k in p.edge_keys:
            kanten.setdefault(k, []).append(p.index)

    def fach(p):
        c = p.center
        if math.hypot(c.y, c.z) < 2.5:
            return 0
        return int(((math.degrees(math.atan2(c.z, c.y)) + 1.0) % 360) // 30)

    schluessel = [(bool(zu[p.index]), fach(p)) for p in netz.polygons]
    frei = [p.index not in dopp for p in netz.polygons]
    fertig = [not f for f in frei]
    karten = []
    # große Flächen zuerst als Keim: ihre Richtung bestimmt die Karte
    for start in sorted(range(len(netz.polygons)), key=lambda i: -netz.polygons[i].area):
        if fertig[start]:
            continue
        fertig[start] = True
        n = netz.polygons[start].normal.copy()
        karte, stapel = [start], [start]
        while stapel:
            a = stapel.pop()
            for k in netz.polygons[a].edge_keys:
                for b in kanten[k]:
                    if fertig[b] or schluessel[b] != schluessel[start] or netz.polygons[b].normal.dot(n) < 0.62:
                        continue
                    fertig[b] = True
                    karte.append(b)
                    stapel.append(b)
        karten.append((n, karte, bool(zu[start])))
    return karten


def projiziere(netz, ecken, n, karte):
    """Ebene Projektion in Metern, in die kleinste umschließende Box gedreht."""
    t = Vector((1, 0, 0)) if abs(n.x) < 0.9 else Vector((0, 1, 0))
    t = (t - n * t.dot(n)).normalized()
    b = n.cross(t)
    ids = [v for i in karte for v in netz.polygons[i].vertices]
    uv = np.array([(ecken[v].dot(t), ecken[v].dot(b)) for v in ids])
    beste = None
    for grad in range(0, 90, 6):
        c, s = math.cos(math.radians(grad)), math.sin(math.radians(grad))
        r = uv @ np.array([[c, s], [-s, c]])
        mass = np.ptp(r, axis=0)
        flaeche = (mass[0] + 0.05) * (mass[1] + 0.05)
        if beste is None or flaeche < beste[0] - 1e-9:
            beste = (flaeche, r, mass)
    _, r, mass = beste
    r = r - r.min(axis=0)
    if mass[1] > mass[0]:
        r = np.stack([r[:, 1], mass[0] - r[:, 0]], axis=1)
        mass = mass[::-1]
    return r, mass


def packe(masse, s, luecke, seite=4096):
    """Regalpackung, höchste zuerst. masse in Metern, s in Pixel je Meter.
    Liefert die Positionen oder None, wenn es nicht passt."""
    breit = np.ceil(masse[:, 0] * s).astype(int) + 1 + luecke
    hoch = np.ceil(masse[:, 1] * s).astype(int) + 1 + luecke
    if breit.max() > seite:
        return None
    pos = np.zeros((len(masse), 2))
    regale = []  # [y, Höhe, belegte Breite]
    oben = 0
    for i in np.lexsort((-breit, -hoch)):
        w, h = int(breit[i]), int(hoch[i])
        for r in regale[-40:]:
            if r[2] + w <= seite and h <= r[1]:
                break
        else:
            if oben + h > seite:
                return None
            r = [oben, h, 0]
            regale.append(r)
            oben += h
        pos[i] = (r[2] + luecke / 2, r[0] + luecke / 2)
        r[2] += w
    return pos


def entfalte(sammlung):
    """Schreibt die UVs aller Objekte. Liefert je Atlas Kennzahlen und je
    Objekt die Flächen, die nur mitbenutzen (beim Backen ausgeblendet)."""
    zu = verdeckte(sammlung)
    objekte = {o.name: o for o in sammlung.objects}
    kopien, werte = {}, {}
    for atlas, namen in ATLANTEN.items():
        karten, masse, flaeche_sicht, flaeche_uv = [], [], 0.0, 0.0
        for name in namen:
            obj = objekte[name]
            netz = obj.data
            netz.uv_layers.new(name="UVMap")
            dopp = doppelte(obj)
            kopien[name] = dopp
            merker = np.zeros(len(netz.polygons), dtype=np.float32)
            merker[list(dopp)] = 1.0
            netz.attributes.new("kopie", "FLOAT", "FACE").data.foreach_set("value", merker)
            ecken = [v.co for v in netz.vertices]
            for n, karte, versteckt in inseln(obj, zu[name], dopp):
                uv, mass = projiziere(netz, ecken, n, karte)
                faktor = 0.12 if versteckt else 1.0
                karten.append((name, karte, uv * faktor, faktor))
                masse.append(mass * faktor)
                if not versteckt:
                    flaeche_sicht += sum(netz.polygons[i].area for i in karte)
        masse = np.array(masse)
        unten, oben = 1.0, 200.0
        for _ in range(22):
            mitte = (unten + oben) / 2
            if packe(masse, mitte, LUECKE) is None:
                oben = mitte
            else:
                unten = mitte
        s = unten
        pos = packe(masse, s, LUECKE)
        for (name, karte, uv, faktor), p in zip(karten, pos):
            netz = objekte[name].data
            schicht = netz.uv_layers["UVMap"].data
            k = 0
            for i in karte:
                for l in netz.polygons[i].loop_indices:
                    schicht[l].uv = (p + uv[k] * s + 0.5) / 4096
                    k += 1
            flaeche_uv += sum(netz.polygons[i].area for i in karte) * (faktor * s) ** 2
        for name in namen:
            netz = objekte[name].data
            schicht = netz.uv_layers["UVMap"].data
            for i, (j, zuordnung) in kopien[name].items():
                quelle = list(netz.polygons[j].loop_indices)
                for l, q in zip(netz.polygons[i].loop_indices, zuordnung):
                    schicht[l].uv = schicht[quelle[q]].uv.copy()
        werte[atlas] = {
            "cm_je_pixel": 100.0 / s, "karten": len(karten), "sichtbar_m2": flaeche_sicht,
            "belegt": flaeche_uv / 4096 ** 2, "kopierte_flaechen": sum(len(kopien[n]) for n in namen),
        }
    return werte


def verschiebe(obj, um):
    """Verschiebt die UVs der Mitbenutzer aus dem Bild (und wieder zurück)."""
    schicht = obj.data.uv_layers["UVMap"].data
    merker = np.zeros(len(obj.data.polygons), dtype=np.float32)
    obj.data.attributes["kopie"].data.foreach_get("value", merker)
    for i in np.nonzero(merker > 0.5)[0]:
        for l in obj.data.polygons[int(i)].loop_indices:
            schicht[l].uv.x += um


def vereine(sammlung):
    """Trianguliert und fasst jede Atlasgruppe zu einem Objekt zusammen.
    UVs und Flächenattribute bleiben dabei erhalten."""
    ergebnis = {}
    for atlas, namen in ATLANTEN.items():
        objekte = [sammlung.objects[n] for n in namen]
        for o in objekte:
            bm = bmesh.new()
            bm.from_mesh(o.data)
            bmesh.ops.triangulate(bm, faces=bm.faces)
            bm.to_mesh(o.data)
            bm.free()
        bpy.ops.object.select_all(action="DESELECT")
        for o in objekte:
            o.select_set(True)
        bpy.context.view_layer.objects.active = objekte[0]
        bpy.ops.object.join()
        obj = bpy.context.view_layer.objects.active
        obj.name = obj.data.name = atlas
        ergebnis[atlas] = obj
    return ergebnis
