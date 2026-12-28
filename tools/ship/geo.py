"""Kleine Geometriebausteine. Jeder Aufruf erzeugt eine geschlossene Schale
mit nach außen zeigenden Flächen; die Schalen dürfen sich durchdringen."""
import math

import bmesh
import bpy
from mathutils import Matrix, Vector

MATERIALIEN = ["Hull", "HullDark", "Accent", "Metal", "Tank", "Nozzle", "Window", "Glow"]
MARKE = "flipburn_schiff"

X = Vector((1, 0, 0))
Y = Vector((0, 1, 0))
Z = Vector((0, 0, 1))


def radial(winkel):
    """Richtung quer zur Schiffsachse; 0 Grad = +Y, 90 Grad = +Z."""
    w = math.radians(winkel)
    return Vector((0, math.cos(w), math.sin(w)))


def pol(x, r, winkel):
    return Vector((x, 0, 0)) + radial(winkel) * r


def rahmen(ursprung, u, v, n):
    """4x4-Matrix aus drei Achsen und einem Ursprung."""
    m = Matrix((u, v, n)).transposed().to_4x4()
    m.translation = ursprung
    return m


def entlang(ursprung, richtung):
    """Rahmen, dessen lokale X-Achse in die Richtung zeigt."""
    d = Vector(richtung).normalized()
    hilf = Z if abs(d.z) < 0.9 else Y
    v = hilf.cross(d).normalized()
    return rahmen(Vector(ursprung), d, v, d.cross(v))


class Teil:
    """Sammelt Schalen für ein Objekt."""

    def __init__(self, name):
        self.name = name
        self.punkte = []
        self.flaechen = []
        self.stoffe = []

    def schale(self, punkte, flaechen, stoff, matrix=None):
        punkte = [Vector(p) for p in punkte]
        if matrix is not None:
            punkte = [matrix @ p for p in punkte]
        mitte = sum(punkte, Vector()) / len(punkte)
        volumen = 0.0
        for f in flaechen:
            a = punkte[f[0]] - mitte
            for i in range(1, len(f) - 1):
                volumen += a.dot((punkte[f[i]] - mitte).cross(punkte[f[i + 1]] - mitte))
        if volumen < 0:
            flaechen = [f[::-1] for f in flaechen]
        n = len(self.punkte)
        self.punkte.extend(punkte)
        self.flaechen.extend([[n + i for i in f] for f in flaechen])
        nr = MATERIALIEN.index(stoff)
        self.stoffe.extend([nr] * len(flaechen))

    def objekt(self, sammlung, materialien):
        netz = bpy.data.meshes.new(self.name)
        netz.from_pydata([tuple(p) for p in self.punkte], [], self.flaechen)
        for m in materialien:
            netz.materials.append(m)
        netz.polygons.foreach_set("material_index", self.stoffe)
        netz.polygons.foreach_set("use_smooth", [True] * len(self.flaechen))
        netz.set_sharp_from_angle(angle=math.radians(29))
        netz.update()
        netz[MARKE] = True
        obj = bpy.data.objects.new(self.name, netz)
        obj[MARKE] = True
        sammlung.objects.link(obj)
        return obj


def huelle(t, punkte, stoff, matrix=None):
    """Konvexe Hülle der Punkte."""
    bm = bmesh.new()
    for p in punkte:
        bm.verts.new(p)
    bmesh.ops.convex_hull(bm, input=bm.verts)
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    bmesh.ops.dissolve_limit(bm, angle_limit=0.002, verts=bm.verts, edges=bm.edges)
    lose = [v for v in bm.verts if not v.link_faces]
    bmesh.ops.delete(bm, geom=lose, context="VERTS")
    bm.verts.index_update()
    v = [p.co.copy() for p in bm.verts]
    f = [[q.index for q in fl.verts] for fl in bm.faces]
    bm.free()
    t.schale(v, f, stoff, matrix)


def kasten(t, mitte, masse, stoff, fase=0.0, matrix=None):
    """Quader mit gefasten Kanten; matrix dreht und verschiebt lokal."""
    c = Vector(mitte)
    h = [m / 2 for m in masse]
    f = min(fase, min(h) * 0.8)
    punkte = []
    for sx in (-1, 1):
        for sy in (-1, 1):
            for sz in (-1, 1):
                s = (sx, sy, sz)
                if f <= 0:
                    punkte.append(c + Vector([s[i] * h[i] for i in range(3)]))
                    continue
                for achse in range(3):
                    punkte.append(c + Vector([s[i] * (h[i] - (0 if i == achse else f)) for i in range(3)]))
    huelle(t, punkte, stoff, matrix)


def schicht(t, ringe, stoff, matrix=None):
    """Verbindet gleich große Punktringe und schließt die Enden."""
    n = len(ringe[0])
    punkte = [p for r in ringe for p in r]
    flaechen = []
    for a in range(len(ringe) - 1):
        for i in range(n):
            j = (i + 1) % n
            flaechen.append([a * n + i, a * n + j, (a + 1) * n + j, (a + 1) * n + i])
    flaechen.append([i for i in range(n)][::-1])
    flaechen.append([(len(ringe) - 1) * n + i for i in range(n)])
    t.schale(punkte, flaechen, stoff, matrix)


def dreh(t, profil, seiten, stoff, matrix=None, phase=0.0, geschlossen=False):
    """Rotationskörper um die lokale X-Achse. profil: Liste (x, r).
    Punkte mit r = 0 werden zu einem Pol; geschlossen=True verbindet Ende und Anfang."""
    punkte, ringe = [], []
    for x, r in profil:
        if r <= 1e-9:
            ringe.append([len(punkte)])
            punkte.append(Vector((x, 0, 0)))
        else:
            ringe.append(list(range(len(punkte), len(punkte) + seiten)))
            for i in range(seiten):
                w = phase + 2 * math.pi * i / seiten
                punkte.append(Vector((x, r * math.cos(w), r * math.sin(w))))
    flaechen = []
    paare = list(zip(ringe, ringe[1:]))
    if geschlossen:
        paare.append((ringe[-1], ringe[0]))
    for a, b in paare:
        for i in range(seiten):
            j = (i + 1) % seiten
            if len(a) > 1 and len(b) > 1:
                flaechen.append([a[i], a[j], b[j], b[i]])
            elif len(a) > 1:
                flaechen.append([a[i], a[j], b[0]])
            elif len(b) > 1:
                flaechen.append([a[0], b[j], b[i]])
    if not geschlossen:
        if len(ringe[0]) > 1:
            flaechen.append(ringe[0][::-1])
        if len(ringe[-1]) > 1:
            flaechen.append(list(ringe[-1]))
    t.schale(punkte, flaechen, stoff, matrix)


def zylinder(t, a, b, r, stoff, seiten=12, fase=0.0, r2=None):
    a, b = Vector(a), Vector(b)
    laenge = (b - a).length
    r2 = r if r2 is None else r2
    f = min(fase, r * 0.4, r2 * 0.4, laenge * 0.3)
    if f > 0:
        profil = [(0, r - f), (f, r), (laenge - f, r2), (laenge, r2 - f)]
    else:
        profil = [(0, r), (laenge, r2)]
    dreh(t, profil, seiten, stoff, entlang(a, b - a))


def ring(t, x, gross, klein, stoff, seiten=48, quer=8, matrix=None):
    """Torus um die lokale X-Achse."""
    profil = [(x + klein * math.cos(2 * math.pi * i / quer), gross + klein * math.sin(2 * math.pi * i / quer))
              for i in range(quer)]
    dreh(t, profil, seiten, stoff, matrix, geschlossen=True)


def band(t, x0, x1, innen, aussen, stoff, seiten=48, matrix=None, fase=0.02):
    """Flacher Reifen mit rechteckigem Querschnitt."""
    profil = [(x0, innen), (x0, aussen - fase), (x0 + fase, aussen), (x1 - fase, aussen), (x1, aussen - fase),
              (x1, innen)]
    if fase <= 0:
        profil = [(x0, innen), (x0, aussen), (x1, aussen), (x1, innen)]
    dreh(t, profil, seiten, stoff, matrix, geschlossen=True)


def rohr(t, weg, r, stoff, seiten=6, runden=True):
    """Rohr entlang eines Polygonzugs; die Ecken werden gerundet."""
    weg = [Vector(p) for p in weg]
    if runden and len(weg) > 2:
        rund = [weg[0]]
        for i in range(1, len(weg) - 1):
            vor, p, nach = weg[i - 1], weg[i], weg[i + 1]
            d = min(r * 3, (p - vor).length * 0.45, (nach - p).length * 0.45)
            a = p + (vor - p).normalized() * d
            b = p + (nach - p).normalized() * d
            rund += [a, a * 0.25 + p * 0.5 + b * 0.25, b]
        rund.append(weg[-1])
        weg = rund
    richtungen = [(b - a).normalized() for a, b in zip(weg, weg[1:])]
    ringe = []
    u = None
    for i, p in enumerate(weg):
        if i == 0:
            d = richtungen[0]
        elif i == len(weg) - 1:
            d = richtungen[-1]
        else:
            d = (richtungen[i - 1] + richtungen[i]).normalized()
        if u is None:
            u = (Z if abs(d.z) < 0.9 else Y).cross(d).normalized()
        else:
            u = (u - d * u.dot(d)).normalized()
        v = d.cross(u)
        ringe.append([p + (u * math.cos(2 * math.pi * k / seiten) + v * math.sin(2 * math.pi * k / seiten)) * r
                      for k in range(seiten)])
    schicht(t, ringe, stoff)


def platte(t, m, u0, v0, u1, v1, hoehe, stoff, fase=0.05, tief=None, ecke=0.0):
    """Aufgesetzte Platte in der Ebene des Rahmens m (u, v; Höhe entlang n).
    Die Unterseite liegt `tief` unter der Fläche, damit nichts flimmert."""
    # Jede Höhe taucht anders tief ein, damit verschachtelte Platten nicht flimmern.
    tief = 0.03 + hoehe * 0.35 if tief is None else tief
    f = min(fase, (u1 - u0) * 0.3, (v1 - v0) * 0.3)

    def umriss(einzug, z):
        a, b, c, d = u0 + einzug, v0 + einzug, u1 - einzug, v1 - einzug
        if ecke <= 0:
            return [(a, b, z), (c, b, z), (c, d, z), (a, d, z)]
        e = min(ecke, (c - a) * 0.3, (d - b) * 0.3)
        return [(a + e, b, z), (c - e, b, z), (c, b + e, z), (c, d - e, z), (c - e, d, z), (a + e, d, z),
                (a, d - e, z), (a, b + e, z)]

    schicht(t, [umriss(0, -tief), umriss(0, hoehe - f), umriss(f, hoehe)], stoff, m)


def niete(t, m, u, v, hoehe, stoff="Metal", r=0.07):
    """Sechskantschraube auf einer Fläche."""
    dreh(t, [(hoehe - 0.05, r), (hoehe + 0.045, r * 0.8)], 6, stoff,
         m @ Matrix.Translation((u, v, 0)) @ Matrix.Rotation(-math.pi / 2, 4, "Y"))


def paneel(t, haut, i, xa, xb, stoff, fa=0.04, fb=0.96, hoch=0.0, tief=0.6, fase=0.14, schritte=8, knicke=()):
    """Panzerschale auf der Facette i einer Hüllfläche. haut(x) liefert den
    Querschnitt als Punktliste. xa und xb sind (Anfang, Ende) der beiden
    Längskanten; verschiedene Werte geben schräge Schnittkanten."""
    anteile = {k / schritte for k in range(schritte + 1)}
    for x0, x1 in (xa, xb):
        anteile |= {(k - x0) / (x1 - x0) for k in knicke if x0 < k < x1}
    letzte, ringe = -1.0, []
    for s in sorted(anteile):
        if s - letzte < 0.004:
            continue
        letzte = s
        x_a, x_b = xa[0] + s * (xa[1] - xa[0]), xb[0] + s * (xb[1] - xb[0])
        pa, pb = haut(x_a), haut(x_b)
        j = (i + 1) % len(pa)
        p, q = pa[i].lerp(pa[j], fa), pb[i].lerp(pb[j], fb)
        m = haut((x_a + x_b) / 2)
        kante = m[j] - m[i]
        n = Vector((0, kante.z, -kante.y)).normalized()
        if n.dot((m[i] + m[j]) / 2 - sum(m, Vector()) / len(m)) < 0:
            n = -n
        d = (q - p).normalized() * min(fase, (q - p).length * 0.3)
        ringe.append([p - n * tief, p + n * (hoch - fase * 0.7), p + d + n * hoch, q - d + n * hoch,
                      q + n * (hoch - fase * 0.7), q - n * tief])
    schicht(t, ringe, stoff)


def vieleck(x, r, seiten, phase=0.0, mitte=(0.0, 0.0)):
    """Regelmäßiger Querschnitt um die Achse (mitte = y, z)."""
    return [Vector((x, mitte[0] + r * math.cos(math.radians(phase) + 2 * math.pi * k / seiten),
                    mitte[1] + r * math.sin(math.radians(phase) + 2 * math.pi * k / seiten))) for k in range(seiten)]


def kennlinie(punkte, x):
    """Stückweise lineare Kurve [(x, wert), ...]."""
    if x <= punkte[0][0]:
        return punkte[0][1]
    for (a, va), (b, vb) in zip(punkte, punkte[1:]):
        if x <= b:
            return va + (vb - va) * (x - a) / (b - a)
    return punkte[-1][1]


def mantel(t, xs, ra, ri, winkel, stoff, mitte=(0.0, 0.0)):
    """Gewölbte Halbschale: Kreisbogen über die Winkel (Grad) um mitte = (y, z),
    Außen- und Innenradius als Funktion von x."""
    n = len(winkel)
    punkte = []
    for x in xs:
        for r in (ra(x), ri(x)):
            for w in winkel:
                w = math.radians(w)
                punkte.append(Vector((x, mitte[0] + r * math.cos(w), mitte[1] + r * math.sin(w))))
    flaechen = []
    idx = lambda s, innen, k: (s * 2 + innen) * n + k
    for s in range(len(xs) - 1):
        for k in range(n - 1):
            for innen in (0, 1):
                flaechen.append([idx(s, innen, k), idx(s, innen, k + 1), idx(s + 1, innen, k + 1),
                                 idx(s + 1, innen, k)][::-1 if innen else 1])
        flaechen.append([idx(s, 0, 0), idx(s + 1, 0, 0), idx(s + 1, 1, 0), idx(s, 1, 0)])
        flaechen.append([idx(s, 0, n - 1), idx(s, 1, n - 1), idx(s + 1, 1, n - 1), idx(s + 1, 0, n - 1)])
    for k in range(n - 1):
        flaechen.append([idx(0, 0, k), idx(0, 1, k), idx(0, 1, k + 1), idx(0, 0, k + 1)])
        s = len(xs) - 1
        flaechen.append([idx(s, 0, k), idx(s, 0, k + 1), idx(s, 1, k + 1), idx(s, 1, k)])
    t.schale(punkte, flaechen, stoff)


# 5x7-Schablonenschrift: Striche als Rechtecke, die sich nicht überlappen.
_STRICHE = {
    "K": ["0,0,1,7", "senk"],
    "E": ["0,0,1,7", "1.25,6,4,7", "1.25,3,3.4,4", "1.25,0,4,1"],
    "S": ["0,6,4,7", "0,4.1,1,5.8", "0,3,4,3.9", "3,1.2,4,2.8", "0,0,4,1"],
    "T": ["0,6,5,7", "2,0,3,5.75"],
    "R": ["0,0,1,7", "1.25,6,3.6,7", "3,4.1,4,5.75", "1.25,3,4,3.9"],
    "L": ["0,0,1,7", "1.25,0,4,1"],
    "0": ["0,0,1,7", "3,0,4,7", "1.2,6,2.8,7", "1.2,0,2.8,1"],
    "1": ["1.5,0,2.5,7", "0.5,5,1.3,6"],
    "2": ["0,6,4,7", "3,4,4,5.8", "0,3,4,3.8", "0,1.2,1,2.8", "0,0,4,1"],
    "3": ["0,6,4,7", "3,4,4,5.8", "0.8,3,4,3.8", "3,1.2,4,2.8", "0,0,4,1"],
    "4": ["0,3.2,1,7", "3,0,4,7", "1.2,3.2,2.8,4.2"],
    "7": ["0,6,4,7", "3,0,4,5.8"],
    "-": ["0.5,3,3.5,4"],
    "5": ["0,6,4,7", "0,4.1,1,5.8", "0,3,4,3.9", "3,1.2,4,2.8", "0,0,4,1"],
    "6": ["0,0,1,7", "1.2,6,4,7", "1.2,3,4,3.9", "3,1.2,4,2.8", "1.2,0,4,1"],
}
_SCHRAEG = {
    "K": [[(1.25, 3.0), (2.6, 3.0), (5, 7), (3.65, 7)], [(1.9, 2.75), (3.25, 2.75), (5, 0), (3.65, 0)]],
    "R": [[(1.6, 2.75), (2.8, 2.75), (4.3, 0), (3.1, 0)]],
}


def schrift(t, m, text, u, v, hoehe, stoff, dicke=0.06):
    """Schreibt in der Ebene von m: u nach rechts, v nach oben."""
    s = hoehe / 7.0
    for zeichen in text:
        breite = 5 if zeichen in "KT" else 4
        for strich in _STRICHE.get(zeichen, []):
            if strich == "senk":
                continue
            a, b, c, d = (float(w) for w in strich.split(","))
            schicht(t, [[(u + a * s, v + b * s, z), (u + c * s, v + b * s, z), (u + c * s, v + d * s, z),
                         (u + a * s, v + d * s, z)] for z in (-0.017, dicke)], stoff, m)
        for form in _SCHRAEG.get(zeichen, []):
            schicht(t, [[(u + a * s, v + b * s, z) for a, b in form] for z in (-0.023, dicke - 0.008)], stoff, m)
        u += (breite + 1.3) * s


def textbreite(text, hoehe):
    return sum((5 if z in "KT" else 4) + 1.3 for z in text) * hoehe / 7.0 - 1.3 * hoehe / 7.0


def material(name):
    werte = {
        # Grundfarbe, Metallanteil, Rauheit
        "Hull": ((0.55, 0.53, 0.49), 0.1, 0.55),
        "HullDark": ((0.035, 0.038, 0.045), 0.3, 0.5),
        "Accent": ((0.52, 0.25, 0.025), 0.1, 0.5),
        "Metal": ((0.22, 0.22, 0.23), 0.9, 0.38),
        "Tank": ((0.38, 0.39, 0.38), 0.55, 0.42),
        "Nozzle": ((0.16, 0.115, 0.085), 0.85, 0.36),
        "Window": ((0.85, 0.72, 0.45), 0.0, 0.2),
        "Glow": ((0.5, 0.08, 0.015), 0.0, 0.5),
    }
    farbe, metall, rauh = werte[name]
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    m[MARKE] = True
    p = m.node_tree.nodes["Principled BSDF"]
    p.inputs["Base Color"].default_value = (*farbe, 1)
    p.inputs["Metallic"].default_value = metall
    p.inputs["Roughness"].default_value = rauh
    if name == "Window":
        p.inputs["Emission Color"].default_value = (1.0, 0.78, 0.45, 1)
        p.inputs["Emission Strength"].default_value = 1.4
    if name == "Glow":
        p.inputs["Emission Color"].default_value = (1.0, 0.17, 0.025, 1)
        p.inputs["Emission Strength"].default_value = 2.2
    m.diffuse_color = (*farbe, 1)
    m.metallic = metall
    m.roughness = rauh
    return m
