"""Gestreckter, facettierter Rumpf (x = 12 bis 46): dunkler Kern, darauf
abgestufte Panzerplatten. Die tiefen Querfugen liegen auf den Decks und
zeigen die Leitungen darunter."""
import math

from mathutils import Matrix, Vector

import duesen
from geo import (X, Y, Z, Teil, band, dreh, entlang, huelle, kasten, kennlinie, paneel, platte, pol, radial, rahmen,
                 ring, rohr, schicht, schrift, textbreite, zylinder)

# x, halbe Breite, halbe Höhe, Eckfase (quer, hoch), Versatz z
SPANTEN = [(12.0, 4.0, 3.6, 2.0, 1.8, 0.0), (17.0, 6.8, 5.4, 2.9, 2.5, 0.2), (31.0, 6.8, 5.4, 2.9, 2.5, 0.2),
           (38.0, 5.2, 3.9, 2.3, 1.8, 0.0), (46.0, 2.4, 1.5, 1.1, 0.7, -0.3)]
KNICKE = [s[0] for s in SPANTEN]
FUGEN = [17.0, 21.6, 26.2, 30.8, 35.4, 40.0]  # Deckfugen
ENDEN = (43.0, 48.4, 44.5, 42.0, 45.0, 47.6, 45.0, 43.0)
# Je Facette und Deckabschnitt: H hell, D anthrazit
FARBEN = ("HDDHHHD", "HHDHHDH", "HHHHDDH", "DDHDHDD", "DDDHDDH", "DHDDHDD", "DDHDDHD", "HDHHDHH")


def haut(x, ab=0.0):
    a, b, ky, kz, cz = (kennlinie([(s[0], s[i]) for s in SPANTEN], x) for i in range(1, 6))
    a, b = a - ab, b - ab
    ky, kz = max(ky - ab * 0.5, 0.1), max(kz - ab * 0.5, 0.1)
    return [Vector((x, y, cz + z)) for y, z in
            [(a, b - kz), (a - ky, b), (-a + ky, b), (-a, b - kz), (-a, -b + kz), (-a + ky, -b), (a - ky, -b),
             (a, -b + kz)]]


def feld(i, x0, x1):
    """Rahmen auf Facette i über einem ebenen Abschnitt: (m, Breite).
    u läuft längs X, v quer."""
    p = haut((x0 + x1) / 2)
    a, b = p[i], p[(i + 1) % 8]
    mitte = (a + b) / 2
    v = (b - a).normalized()
    n = Vector((0, v.z, -v.y))
    if n.dot(mitte - Vector((mitte.x, 0, 0.2))) < 0:
        n = -n
    v = n.cross(X)
    breite = (b - a).length
    return rahmen(Vector((x0, mitte.y, mitte.z)) - v * breite / 2, X.copy(), v, n), breite


def platten(t, i, zufall):
    """Panzerplatten einer Facette, Deck für Deck."""
    grenzen = [13.0] + FUGEN + [ENDEN[i]]
    # benachbarte Facetten haben leicht verschiedene Fugenbreiten, damit
    # sich ihre Stirnflächen unter der Oberfläche nicht decken
    g = 0.19 if i % 2 else 0.23
    for s, (x0, x1) in enumerate(zip(grenzen, grenzen[1:])):
        stoff = "HullDark" if FARBEN[i][s] == "D" else "Hull"
        hoch = (0.0, 0.3)[(i // 2 + s) % 2]
        a, b = x0 + g, x1 - g
        bug = s == len(grenzen) - 2
        schraeg = (0.9 if i % 2 else -0.9) if bug else 0.0
        teilung = [(0.035, 0.965)]
        if (i + s) % 3 == 0 and not bug:
            teilung = [(0.035, 0.57), (0.62, 0.965)]
        for nr, (fa, fb) in enumerate(teilung):
            paneel(t, haut, i, (a, b - max(schraeg, 0)), (a, b + min(schraeg, 0)), stoff, fa, fb, hoch - 0.04 * nr,
                   1.02, 0.17, 1, KNICKE)
        if (i + 2 * s) % 3 != 1 and b - a > 2.4:
            # aufgesetzte Stufe mit eigener Kante
            andere = stoff if (i + s) % 4 else ("Metal" if stoff == "Hull" else "Hull")
            fa, fb = (0.13, 0.48) if len(teilung) == 2 or s % 2 else (0.15, 0.85)
            paneel(t, haut, i, (a + 0.45, b - 0.9), (a + 0.45, b - 0.45), andere, fa, fb, hoch + 0.17, 0.02 - hoch + 0.1,
                   0.09, 1, KNICKE)
            # Kanten der Stufe: schmale Leiste und Verriegelungen
            paneel(t, haut, i, (a + 0.75, b - 1.4), (a + 0.75, b - 1.4), "Metal", fb - 0.09, fb - 0.055, hoch + 0.25,
                   -hoch - 0.08, 0.03, 1, KNICKE)
            for x in (a + 1.0, (a + b) / 2, b - 1.3) if b - a > 3.6 else ((a + b) / 2,):
                paneel(t, haut, i, (x, x + 0.3), (x, x + 0.3), "HullDark" if andere != "HullDark" else "Metal",
                       fa + 0.04, fa + 0.1, hoch + 0.24, -hoch - 0.09, 0.04, 1)


def leitungen(t):
    """Technik am Grund der Fugen."""
    for x in FUGEN + [13.3]:
        aussen, innen = haut(x, 0.66), haut(x - 0.14, 0.82)
        for i in range(8):
            zylinder(t, aussen[i], aussen[(i + 1) % 8], 0.2, "Metal", 10)
            zylinder(t, innen[i] + X * 0.3, innen[(i + 1) % 8] + X * 0.3, 0.12, "Accent" if i % 4 == 1 else "Metal", 8)
            d = (aussen[(i + 1) % 8] - aussen[i])
            for f in (0.28, 0.72):
                p = aussen[i] + d * f
                zylinder(t, p - d.normalized() * 0.22, p + d.normalized() * 0.22, 0.29, "HullDark", 10, 0.05)
            dreh(t, [(-0.28, 0.0), (-0.22, 0.3), (0.22, 0.3), (0.28, 0.0)], 8, "HullDark", Matrix.Translation(aussen[i]))
    for i, stoff in ((0, "Metal"), (2, "Metal"), (4, "Accent"), (5, "Metal"), (7, "Metal")):
        for ab, r, seiten in ((0.55, 0.2, 10), (0.72, 0.12, 8)):
            weg = [haut(x, ab)[i] for x in (13.0, 17.0, 31.0, 38.0, 44.0)]
            rohr(t, weg, r, stoff, seiten, runden=False)


def fensterband(t, i, x, zufall):
    """Ein Deck: dunkle Blende quer zur Achse mit einzelnen schmalen Fenstern."""
    paneel(t, haut, i, (x - 0.5, x + 0.5), (x - 0.5, x + 0.5), "Metal", 0.093, 0.907, 0.575, -0.005, 0.1, 1, KNICKE)
    p = haut(x)
    anzahl = max(int((p[(i + 1) % 8] - p[i]).length / 0.85), 2)
    for k in range(anzahl):
        fa = 0.14 + 0.72 * k / anzahl + 0.012
        fb = 0.14 + 0.72 * (k + 1) / anzahl - 0.012
        stoff = "Window" if zufall.random() < 0.62 else "HullDark"
        paneel(t, haut, i, (x - 0.14, x + 0.14), (x - 0.14, x + 0.14), stoff, fa, fb, 0.625, -0.42, 0.03, 1)


def antennenfeld(t, i, x0):
    """Flache Gruppenantenne: Trägerplatte mit Kacheln."""
    m, breite = feld(i, 18.0, 30.0)
    u0 = x0 - 18.0
    platte(t, m, u0, breite * 0.2, u0 + 4.6, breite * 0.8, 0.6, "HullDark", 0.1, tief=0.05, ecke=0.5)
    zeilen = 6
    h = (breite * 0.6 - 0.7) / zeilen
    for a in range(7):
        for b in range(zeilen):
            u, v = u0 + 0.35 + a * 0.57, breite * 0.2 + 0.35 + b * h
            platte(t, m, u, v, u + 0.45, v + h - 0.12, 0.68, "Metal", 0.03, tief=-0.5)


def schalen(zufall):
    t = Teil("Rumpf")
    schicht(t, [haut(x, 0.9) for x in KNICKE], "HullDark")
    for i in range(8):
        platten(t, i, zufall)
    leitungen(t)
    for x, facetten in ((19.3, (3, 7)), (23.9, (3, 7, 0)), (33.1, (1, 2, 3, 7)), (37.7, (1, 2, 3, 7, 0))):
        for i in facetten:
            fensterband(t, i, x, zufall)
    # wenige dünne Leuchtlinien an den Längsfugen
    for i in (3, 1):
        paneel(t, haut, i, (14.0, 30.4), (14.0, 30.4), "Window", 0.012, 0.022, 0.12, 0.6, 0.01, 4, KNICKE)
    # Ockerne Keilstreifen
    paneel(t, haut, 3, (38.5, 39.7), (36.5, 37.7), "Accent", 0.08, 0.92, 0.07, 0.25, 0.05, 1, KNICKE)
    paneel(t, haut, 1, (41.4, 42.6), (43.2, 44.4), "Accent", 0.06, 0.94, 0.07, 0.25, 0.05, 1, KNICKE)

    # Kennung
    m, breite = feld(2, 17.6, 30.0)
    platte(t, m, 0.0, breite * 0.14, textbreite("KESTREL", 1.5) + 1.2, breite * 0.86, 0.66, "Hull", 0.1, tief=0.05,
           ecke=0.35)
    schrift(t, m @ Matrix.Translation((0, 0, 0.66)), "KESTREL", 0.6, breite / 2 - 0.75, 1.5, "HullDark", 0.05)
    m, breite = feld(4, 18.0, 28.0)
    platte(t, m, 0.4, breite * 0.22, textbreite("KS-07", 1.0) + 1.0, breite * 0.78, 0.62, "Accent", 0.08, tief=0.05)
    schrift(t, m @ Matrix.Translation((0, 0, 0.62)), "KS-07", 0.7, breite / 2 - 0.5, 1.0, "HullDark", 0.05)

    antennenfeld(t, 5, 18.2)
    antennenfeld(t, 0, 25.9)

    # Heckschott mit Einfassung und Holmaufnahmen
    schicht(t, [haut(x, ab) for x, ab in ((11.4, 0.9), (12.2, 0.2), (13.2, 0.6))], "Metal")
    for k in range(6):
        w = math.radians(30 + 60 * k)
        p = Vector((0, 3.4 * math.cos(w), 3.4 * math.sin(w) * 0.9))
        zylinder(t, p + X * 10.7, p + X * 11.7, 0.8, "HullDark", 16, 0.15)
        ring(t, 0, 0.66, 0.11, "Metal", 24, 8, Matrix.Translation(p + X * 10.7))
    return t


def gondel():
    """Lange Seitengondel nur auf der +Y-Seite."""
    t = Teil("Gondel")

    def q(x, ab=0.0):
        a = kennlinie([(14.0, 0.5), (18.0, 1.7), (30.0, 1.7), (37.0, 0.35)], x) - ab
        b = kennlinie([(14.0, 1.0), (18.0, 2.5), (30.0, 2.3), (37.0, 0.5)], x) - ab
        a, b = max(a, 0.1), max(b, 0.2)
        cy = kennlinie([(14.0, 6.2), (18.0, 8.0), (30.0, 8.0), (37.0, 5.4)], x)
        return [Vector((x, cy + y, -0.4 + z)) for y, z in
                [(a, b * 0.5), (a * 0.45, b), (-a, b * 0.7), (-a, -b * 0.7), (a * 0.45, -b), (a, -b * 0.5)]]

    knicke = (14.0, 18.0, 30.0, 37.0)
    schicht(t, [q(x, 0.45) for x in knicke], "HullDark")
    for i in (0, 1, 3, 4, 5):
        g = 0.13 + 0.016 * i
        for s, (x0, x1) in enumerate(((14.5, 19.0), (19.0, 23.5), (23.5, 28.0), (28.0, 36.2))):
            stoff = "Hull" if (i + s) % 3 else "HullDark"
            hoch = 0.14 if (i + s) % 2 else 0.0
            fa = 0.05 if i % 2 else 0.075
            paneel(t, q, i, (x0 + g, x1 - g), (x0 + g, x1 - g), stoff, fa, 1 - fa, hoch, 0.55, 0.1, 1, knicke)
            if i in (0, 1, 5) and x1 - x0 < 6:
                paneel(t, q, i, (x0 + 0.8, x1 - 0.8), (x0 + 0.8, x1 - 0.8), "Metal" if s == 1 else stoff, 0.22, 0.78,
                       hoch + 0.1, 0.1 - hoch, 0.05, 1, knicke)
    for x in (19.0, 23.5, 28.0):
        p = q(x, 0.3)
        for i in range(6):
            zylinder(t, p[i], p[(i + 1) % 6], 0.13, "Metal", 8)
    for z in (-1.7, 0.9):
        kasten(t, (23.0, 6.0, z), (9.0, 2.0, 0.6), "Metal", 0.15)
        for x in (19.5, 21.8, 24.2, 26.5):
            zylinder(t, (x, 5.2, z), (x, 7.2, z), 0.42, "HullDark", 12, 0.08)
    return t


def stufe(t, x0, x1, y0, y1, z0, z1, stoff, f=0.45):
    """Gefaster Deckaufbau mit kurzen Stirnschrägen."""
    punkte = []
    for x, z, d in ((x0, z0, 0), (x0, z1 - f, 0), (x0 + f, z1, f * 0.6), (x1 - f, z1, f * 0.6), (x1, z1 - f, 0),
                    (x1, z0, 0)):
        punkte += [(x, y0 + d, z), (x, y1 - d, z)]
    huelle(t, punkte, stoff)


def aufbau(zufall):
    """Gestufter Aufbau (Brücke innen, ohne Außenscheiben), nach +Y versetzt."""
    t = Teil("Aufbau")
    stufe(t, 20.0, 33.0, -1.6, 3.9, 4.4, 6.5, "HullDark")
    for x0, x1, stoff in ((20.3, 23.6, "Hull"), (25.0, 28.6, "HullDark"), (29.0, 32.6, "Hull")):
        stufe(t, x0, x1, -1.3, 3.6, 6.2, 6.85, stoff, 0.2)
    stufe(t, 22.0, 29.5, -0.2, 2.8, 6.38, 7.9, "Hull", 0.4)
    stufe(t, 23.0, 26.0, 0.3, 2.3, 7.7, 8.5, "HullDark", 0.25)
    # Deckfenster: quer zur Achse, rundum
    for x, y0, y1, z0, z1 in ((25.4, -1.6, 3.9, 4.4, 6.5), (28.9, -0.2, 2.8, 6.5, 7.9)):
        for y, n in ((y0, -1), (y1, 1)):
            for k in range(3):
                z = z0 + 0.485 + k * (z1 - z0 - 0.9) / 2
                kasten(t, (x, y + n * 0.045, z), (0.3, 0.14, 0.22), "Window" if zufall.random() < 0.7 else "Metal", 0.03)
        for k in range(int((y1 - y0 - 1.2) / 0.75) if z1 > 7 else 0):
            kasten(t, (x, y0 + 0.9 + k * 0.75, z1 + 0.01), (0.28, 0.5, 0.12),
                   "Window" if zufall.random() < 0.6 else "Metal", 0.03)
    # flache Sensorfelder obenauf
    for x, y in ((27.2, 1.3), (24.5, 1.3)):
        oben = 8.5 if x < 26 else 7.9
        kasten(t, (x, y, oben), (1.9, 1.7, 0.24), "Metal", 0.08)
        for a in range(4):
            for b in range(4):
                kasten(t, (x - 0.66 + a * 0.44, y - 0.6 + b * 0.4, oben + 0.14), (0.34, 0.3, 0.08), "HullDark", 0.02)
    # Kühlgitter an der Heckstufe
    for k in range(9):
        kasten(t, (20.6 + k * 0.32, 1.15, 6.9), (0.14, 3.4, 0.2), "Metal", 0.04)
    return t


def schleuse():
    """Andockmodul, nur auf der -Y-Seite, achteckig und bündig eingefasst."""
    t = Teil("Schleuse")
    x, z, wand = 27.0, 0.2, -6.8

    def m(d=0.0):
        return rahmen(Vector((x, wand - d, z)), -Y, X.copy(), Z.copy())

    def p(d, r, w):
        return Vector((x + r * math.cos(w), wand - d, z + r * math.sin(w)))

    phase = math.pi / 8
    dreh(t, [(-0.9, 0.0), (-0.9, 3.8), (0.75, 3.8), (1.15, 3.25), (1.15, 0.0)], 8, "HullDark", m(), phase)
    dreh(t, [(1.05, 0.0), (1.05, 2.7), (2.0, 2.4), (2.6, 2.4), (2.6, 1.7), (2.3, 1.5), (2.3, 0.0)], 48, "Hull", m())
    for d, r, k, stoff, seiten in ((1.18, 3.02, 0.09, "Window", 48), (1.55, 2.62, 0.13, "Metal", 48),
                                   (1.9, 2.5, 0.11, "Metal", 48), (2.25, 2.42, 0.1, "HullDark", 48),
                                   (2.62, 2.04, 0.06, "Window", 48), (2.62, 1.76, 0.09, "Metal", 48),
                                   (2.36, 1.15, 0.08, "Metal", 40)):
        ring(t, d, r, k, stoff, seiten, 8, m())
    # Verriegelungen und Führungsblätter
    for i in range(24):
        w = 2 * math.pi * i / 24
        zylinder(t, p(2.5, 2.22, w), p(2.82, 2.22, w), 0.11, "Metal", 8, 0.03)
        zylinder(t, p(0.65, 3.4, w), p(1.3, 3.4, w), 0.09, "Metal", 6)
    for k in range(3):
        w = math.radians(90 + 120 * k)
        mm = rahmen(p(2.55, 1.95, w), Vector((-math.sin(w), 0, math.cos(w))), Vector((math.cos(w), 0, math.sin(w))), -Y)
        huelle(t, [(-0.6, 0, 0), (0.6, 0, 0), (-0.6, 0.24, 0), (0.6, 0.24, 0), (-0.22, -0.3, 0.8), (0.22, -0.3, 0.8),
                   (-0.22, -0.1, 0.8), (0.22, -0.1, 0.8)], "Accent", mm)
    dreh(t, [(2.2, 0.0), (2.2, 1.0), (2.42, 0.85), (2.42, 0.0)], 8, "HullDark", m(), phase)
    for i in range(8):
        w = math.pi * i / 4
        zylinder(t, p(2.38, 0.2, w), p(2.46, 0.95, w), 0.06, "Metal", 6)
    zylinder(t, p(2.3, 0, 0), p(2.55, 0, 0), 0.28, "Accent", 12, 0.05)
    return t


def glocke(t, m, richtung, halb):
    """Düsenglocke, die aus der Gehäusefläche ragt."""
    d, l = richtung, duesen.LAENGE
    mm = m @ entlang(d * halb, d)
    r = duesen.INNEN
    dreh(t, [(-0.06, 0.0), (-0.06, 0.35), (0.2, 0.35), (0.28, 0.25), (l - 0.13, r + 0.02), (l - 0.13, r + 0.09), (l, r + 0.09),
             (l, r), (0.26, 0.14), (0.26, 0.0)], 12, "Nozzle", mm)


def duesenblock(t, sx, winkel):
    """Gepanzertes Gehäuse mit vier Glocken (Orte aus duesen.py)."""
    m = duesen.block(sx, winkel)
    a, b, c = duesen.HALB
    f = 0.35
    huelle(t, [p for u in (-1, 1) for v in (-1, 1) for w in (-1, 1) for p in
               ((u * a, v * (b - f), w * (c - f)), (u * (a - f), v * b, w * (c - f)),
                (u * (a - f), v * (b - f), w * c))], "HullDark", m)
    # Panzerdeckel und Seitenschilde, dazwischen sitzen die Glocken
    for u0, u1 in ((-1.32, -0.62), (0.62, 1.32)):
        huelle(t, [(u, v, w) for u, v, w0 in ((u0, b - 0.1, 0.62), (u1, b - 0.1, 0.62), (u0 + 0.12, b + 0.2, 0.46),
                                              (u1 - 0.12, b + 0.2, 0.46)) for w in (-w0, w0)], "Hull", m)
        for s in (-1, 1):
            kasten(t, ((u0 + u1) / 2, -0.04, s * (c + 0.06)), (u1 - u0 - 0.06, 1.14, 0.24), "Hull", 0.08, m)
    # sparsame Warnfarbe
    kasten(t, (-0.98, b + 0.2, 0), (0.26, 0.1, 0.86), "Accent", 0.0, m)
    for richtung, _ in duesen.lokal():
        glocke(t, m, richtung, sum(abs(k) * h for k, h in zip(richtung, duesen.HALB)))


def steuerduesen():
    """Vier abstehende Blöcke am Bug auf Pylonen, vier hinter dem Schild."""
    t = Teil("Steuerduesen")
    r = duesen.R_BLOCK
    for sx in (1, -1):
        for winkel in duesen.WINKEL:
            duesenblock(t, sx, winkel)

            def p(x, abstand, quer=0.0):
                return pol(x, abstand, winkel) + radial(winkel + 90) * quer

            if sx > 0:
                # gepfeilter Pylon aus der Eckfacette des Rumpfs
                huelle(t, [p(x, ab, s * q) for x, ab, q in ((33.6, 4.6, 0.62), (38.4, 4.3, 0.5), (34.9, r - 0.7, 0.4),
                                                            (37.0, r - 0.7, 0.4)) for s in (-1, 1)], "Metal")
                for s in (-1, 1):
                    zylinder(t, p(33.4, 4.9, s * 1.7), p(35.3, r - 0.55, s * 0.6), 0.17, "Metal", 8)
                    zylinder(t, p(33.4, 4.6, s * 1.7), p(33.4, 5.3, s * 1.7), 0.36, "HullDark", 8)
                    rohr(t, [p(36.4, 4.5, s * 0.6), p(36.2, 7.0, s * 0.72), p(36.0, r - 0.6, s * 0.55)], 0.11,
                         "Accent" if s > 0 else "HullDark", 6, runden=False)
            else:
                # kurzer Ausleger vom Rand des Schilds und zwei Streben zur Rückseite
                huelle(t, [p(x, ab, s * q) for x, ab, q in ((-33.7, 9.2, 0.75), (-33.7, 10.6, 0.55),
                                                            (-35.0, 8.7, 0.6), (-35.0, 9.5, 0.6)) for s in (-1, 1)],
                       "Metal")
                for s in (-1, 1):
                    zylinder(t, p(-34.7, 6.4, s * 1.5), p(-36.6, r - 0.6, s * 0.6), 0.2, "Metal", 8)
                    zylinder(t, p(-34.4, 6.4, s * 1.5), p(-35.1, 6.4, s * 1.5), 0.4, "HullDark", 8)
                    rohr(t, [p(-34.7, 7.3, s * 0.4), p(-36.0, 7.9, s * 0.45), p(-36.3, r - 0.6, s * 0.4)], 0.11,
                         "Accent" if s > 0 else "HullDark", 6, runden=False)
    return t


def baue(zufall):
    return [schalen(zufall), gondel(), aufbau(zufall), schleuse(), steuerduesen()]
