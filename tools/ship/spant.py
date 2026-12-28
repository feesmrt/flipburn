"""Rückgrat, Tankring und Radiatorklingen (x = -34 bis 17)."""
import math

from mathutils import Matrix, Vector

from geo import (X, Teil, band, dreh, entlang, huelle, kasten, kennlinie, mantel, paneel, pol, radial, rahmen, ring,
                 rohr, schicht, vieleck, zylinder)

HOLME = [30 + 60 * i for i in range(6)]
HOLM_R = 3.4
STATIONEN = [-32.0 + 3.2 * i for i in range(15)]


def geruest():
    t = Teil("Geruest")
    for w in HOLME:
        zylinder(t, pol(-34.2, HOLM_R, w), pol(13.0, HOLM_R, w), 0.46, "Metal", 12)
        for x in STATIONEN:
            zylinder(t, pol(x - 0.45, HOLM_R, w), pol(x + 0.45, HOLM_R, w), 0.62, "HullDark", 10, 0.12)
    for n, x in enumerate(STATIONEN):
        for i, w in enumerate(HOLME):
            zylinder(t, pol(x, HOLM_R, w), pol(x, HOLM_R, w + 60), 0.22, "Metal", 6)
            if n + 1 < len(STATIONEN):
                a, b = (w, w + 60) if (n + i) % 2 else (w + 60, w)
                zylinder(t, pol(x, HOLM_R, a), pol(STATIONEN[n + 1], HOLM_R, b), 0.14, "Metal", 6)
    dreh(t, [(-34.2, 0.0), (-34.2, 1.15), (12.0, 1.15), (12.0, 0.0)], 24, "HullDark")
    for x in STATIONEN[:-2]:
        ring(t, x + 1.6, 1.18, 0.11, "Metal", 24, 6)
    # sechs schwere Schubstreben in den Kanten, mit Muffen
    for i in range(6):
        w = i * 60
        a, b = pol(-9.6, 5.0, w), pol(12.4, 3.5, w)
        zylinder(t, a, b, 0.34, "Hull" if i % 2 else "Metal", 12, 0.08)
        for f in (0.04, 0.33, 0.62, 0.95):
            p, q = a.lerp(b, f - 0.025), a.lerp(b, f + 0.025)
            zylinder(t, p, q, 0.5, "HullDark", 12, 0.1)
            zylinder(t, a.lerp(b, f), pol(-9.6 + 22.0 * f, HOLM_R, w + 30), 0.14, "Metal", 6)
            zylinder(t, a.lerp(b, f), pol(-9.6 + 22.0 * f, HOLM_R, w - 30), 0.14, "Metal", 6)
    for w, r, d, stoff in ((0, 2.2, 0.36, "Metal"), (55, 2.45, 0.2, "Accent"), (130, 2.05, 0.38, "Metal"),
                           (180, 2.45, 0.17, "HullDark"), (245, 2.15, 0.34, "Metal"), (300, 2.45, 0.2, "Metal"),
                           (95, 1.75, 0.22, "Metal"), (335, 1.7, 0.2, "Accent")):
        rohr(t, [pol(-34.0, 1.0, w), pol(-32.0, r, w), pol(10.5, r, w), pol(12.2, 1.0, w)], d, stoff, 8)
        for k in range(12):
            x = -28.8 + k * 3.2 + (w % 7) * 0.2
            zylinder(t, pol(x - 0.14, r, w), pol(x + 0.14, r, w), d + 0.09, "HullDark", 8, 0.04)

    technik(t, -2.8, 3.2)
    technik(t, 8.8, 12.2)

    # Schalen auf den drei freien Seiten, die Radiatorseiten bleiben Sockel
    def haut(r):
        return lambda x: vieleck(x, r, 6, 0)

    for i in (0, 2, 4):
        for x0, x1, stoff in ((-8.4, -2.9, "Hull"), (3.3, 8.7, "HullDark"), (-32.0, -27.6, "HullDark")):
            paneel(t, haut(4.55), i, (x0, x1 - 0.9), (x0 + 0.9, x1), stoff, 0.06, 0.94, 0.0, 0.8, 0.2, 1)
            paneel(t, haut(4.55), i, (x0 + 1.4, x1 - 2.0), (x0 + 2.0, x1 - 1.4),
                   "Accent" if (i == 4 and x0 == -8.4) else "Metal", 0.2, 0.8, 0.2, 0.1, 0.08, 1)
            for k in range(7):
                x = x0 + 1.5 + k * (x1 - x0 - 3.0) / 6
                paneel(t, haut(4.55), i, (x, x + 0.14), (x, x + 0.14), "HullDark", 0.28, 0.72, 0.29, -0.14, 0.03, 1)
    # Spantringe an den Schalenenden
    for x in (-8.9, -2.6, 3.0, 9.0):
        ecken = vieleck(x, 4.25, 6, 0)
        for i in range(6):
            zylinder(t, ecken[i], ecken[(i + 1) % 6], 0.3, "Metal", 10)
            zylinder(t, ecken[i] - X * 0.35, ecken[i] + X * 0.35, 0.45, "HullDark", 10, 0.1)
    return t


def technik(t, x0, x1):
    """Dicht belegter offener Abschnitt: Kondensatorbänke, Druckbehälter, Pumpen."""
    l = x1 - x0
    for k, w in enumerate(range(0, 360, 60)):
        e, q = radial(w), radial(w + 90)
        if k % 2 == 0:
            # Kondensatorbank: Reihe gerippter Zylinder
            anzahl = max(int((l - 1.1) / 1.05) + 1, 2)
            schritt = (l - 1.1) / (anzahl - 1)
            for j in range(anzahl):
                x = x0 + 0.55 + j * schritt
                a, b = Vector((x, 0, 0)) + e * 1.0, Vector((x, 0, 0)) + e * 3.25
                zylinder(t, a, b, 0.42, "HullDark", 14, 0.08)
                for f in (0.45, 0.62, 0.79):
                    ring(t, 0, 0.43, 0.05, "Metal", 14, 5, entlang(a.lerp(b, f), e))
                zylinder(t, b - e * 0.1, b + e * 0.2, 0.18, "Accent" if j == 1 else "Metal", 10, 0.04)
            rohr(t, [Vector((x0 + 0.55, 0, 0)) + e * 3.5, Vector((x1 - 0.55, 0, 0)) + e * 3.5], 0.11, "Metal", 8)
            for x in (x0 + 0.55, x1 - 0.55):
                zylinder(t, Vector((x, 0, 0)) + e * 3.3, Vector((x, 0, 0)) + e * 3.55, 0.09, "Metal", 6)
        else:
            m = Matrix.Translation(e * 2.75)
            klein = min(1.0, l / 4.4)
            for x, r in ((x0 + l * 0.26, 1.05 * klein), (x0 + l * 0.74, 0.85 * klein)):
                mm = m @ Matrix.Translation((x, 0, 0))
                dreh(t, [(r * math.cos(math.pi - math.pi * i / 8), r * math.sin(math.pi * i / 8))
                         for i in range(9)], 18, "Tank", mm)
                ring(t, 0, r + 0.01, 0.08, "HullDark", 18, 6, mm)
                zylinder(t, pol(x, 0.9, w), pol(x, 2.2, w), 0.35, "Metal", 10)
            rohr(t, [pol(x0 + l * 0.28, 3.7, w), pol(x0 + l * 0.5, 4.05, w), pol(x0 + l * 0.72, 3.5, w)], 0.13,
                 "Accent", 8)
            for s in (-1, 1):
                rohr(t, [pol(x0 - 0.4, 3.0, w + s * 17), pol(x0 + l * 0.4, 3.55, w + s * 17),
                         pol(x1 + 0.4, 3.0, w + s * 17)], 0.14, "Metal", 8)


TANK_X = (-30.5, -10.0)
TANKFORM = [(-30.5, 1.7), (-30.15, 2.45), (-29.45, 2.9), (-28.5, 3.1), (-12.0, 3.1), (-11.05, 2.9),
            (-10.35, 2.45), (-10.0, 1.7)]
TANK_MITTE = 7.0


def tanks():
    t = Teil("Tanks")
    for nr, w in enumerate(HOLME):
        c = radial(w) * TANK_MITTE
        mitte = (c.y, c.z)
        m = Matrix.Translation((0, c.y, c.z))
        dreh(t, [(TANK_X[0], 0.0)] + TANKFORM + [(TANK_X[1], 0.0)], 32, "Tank", m, math.radians(w))
        for x in (-28.4, -20.5, -12.1):
            band(t, x - 0.09, x + 0.09, 3.05, 3.17, "Metal", 32, m)
        # zwei Halbschalen außen, dazwischen liegt der Tank frei
        winkel = [w + d for d in (-58, -40, -20, 0, 20, 40, 58)]
        for x0, x1 in ((-27.9, -22.4), (-18.6, -13.1)):
            farbe = "Accent" if (nr % 3 == 0 and x0 < -20) else ("HullDark" if nr % 2 else "Hull")
            mantel(t, [x0, x0 + 0.18, x1 - 0.18, x1], lambda x, a=x0, b=x1: 3.32 if x in (a, b) else 3.48,
                   lambda x: 3.04, winkel, farbe, mitte)
            # Versteifungsrippen zwischen den Spanten der Schale
            for k in (0.34, 0.5, 0.66):
                x = x0 + (x1 - x0) * k
                mantel(t, [x - 0.13, x + 0.13], lambda x: 3.62, lambda x: 3.4, [w + d for d in (-27, -9, 9, 27)],
                       "Metal", mitte)
            for x in (x0 + 0.45, x1 - 0.45):
                mantel(t, [x - 0.16, x + 0.16], lambda x: 3.56, lambda x: 3.0, [w + d for d in range(-62, 63, 31)],
                       "Metal", mitte)
        # Armaturen an den Stirnseiten, Leitungen zum Rückgrat
        for x, s in ((TANK_X[0], -1), (TANK_X[1], 1)):
            p = Vector((x, c.y, c.z))
            zylinder(t, p - X * s * 0.2, p + X * s * 0.35, 1.15, "Metal", 24, 0.1)
            zylinder(t, p, p + X * s * 0.7, 0.55, "HullDark", 20, 0.1)
            ring(t, x + s * 0.36, 0.85, 0.09, "Accent", 32, 8, m)
            for i in range(10):
                q = p + X * s * 0.3 + radial(i * 36) * 0.9
                zylinder(t, q, q + X * s * 0.2, 0.09, "HullDark", 6)
            ende = x + s * 0.55
            rohr(t, [pol(ende, TANK_MITTE, w), pol(ende + s * 1.2, TANK_MITTE - 0.4, w),
                     pol(ende + s * 1.2, 4.6, w), pol(ende + s * 0.4, 3.3, w)], 0.34, "Metal", 10)
            for f in (5.0, 5.9):
                zylinder(t, pol(ende + s * 1.2, f - 0.18, w), pol(ende + s * 1.2, f + 0.18, w), 0.46, "HullDark", 12,
                         0.08)
        # Flankenleitungen mit Schellen
        for d, stoff in ((-82, "Metal"), (82, "Accent")):
            n = radial(w + d)
            p = c + n * 3.3
            rohr(t, [Vector((-28.3, 0, 0)) + c + n * 2.9, Vector((-28.3, 0, 0)) + p, Vector((-12.2, 0, 0)) + p,
                     Vector((-12.2, 0, 0)) + c + n * 2.9], 0.17, stoff, 8)
            for x in (-28.3, -12.2):
                zylinder(t, Vector((x, 0, 0)) + c + n * 2.95, Vector((x, 0, 0)) + c + n * 3.24, 0.32, "HullDark", 8)
            for x in (-27.2, -23.6, -20.0, -16.4, -13.2):
                kasten(t, (0, 0, 0), (0.3, 0.55, 0.45), "HullDark", 0.08,
                       rahmen(Vector((x, 0, 0)) + c + n * 3.2, X, radial(w + d + 90), n))
        # Sattel zum Holm
        for x in (-25.2, -15.6):
            zylinder(t, pol(x, 3.0, w), pol(x, 4.15, w), 0.6, "Metal", 16, 0.1)
            kasten(t, (0, 0, 0), (1.5, 2.2, 0.4), "HullDark", 0.12,
                   rahmen(pol(x, 3.92, w), X, radial(w + 90), radial(w)))
            for dx in (-1.6, 1.6):
                zylinder(t, pol(x + dx, HOLM_R, w), pol(x, 3.95, w), 0.17, "Metal", 8)
    for x, r in ((-31.75, 4.6), (-8.75, 4.6)):
        ring(t, x, r, 0.3, "Metal", 60, 8)
    return t


def klinge(t, w):
    """Lange, dünne, nach hinten gepfeilte Radiatorklinge in der Ebene durch die Achse."""
    e = radial(w)
    m = rahmen(Vector(), X, e, X.cross(e))
    # (radial, Vorderkante, Hinterkante, halbe Dicke)
    schnitte = [(5.4, 14.6, -1.2, 0.36), (8.0, 12.6, -2.4, 0.3), (17.0, 2.4, -8.6, 0.2), (26.0, -9.0, -15.5, 0.11)]

    def p(u, v, z=0.0):
        return m @ Vector((u, v, z))

    def bei(v, f):
        vorn = kennlinie([(s[0], s[1]) for s in schnitte], v)
        hinten = kennlinie([(s[0], s[2]) for s in schnitte], v)
        return hinten + (vorn - hinten) * f

    def dicke(v):
        return kennlinie([(s[0], s[3]) for s in schnitte], v)

    ringe = [[p(h, v, 0), p(h + 0.8, v, d), p(u - 0.8, v, d), p(u, v, 0), p(u - 0.8, v, -d), p(h + 0.8, v, -d)]
             for v, u, h, d in schnitte]
    schicht(t, ringe, "HullDark")
    rohr(t, [p(u - 0.05, v) for v, u, h, d in schnitte], 0.22, "Hull", 10, runden=False)
    rohr(t, [p(h + 0.05, v) for v, u, h, d in schnitte], 0.14, "Metal", 8, runden=False)
    v, u, h, d = schnitte[-1]
    huelle(t, [(a, v + b, z) for a, b in ((h - 0.1, -0.2), (u + 0.1, -0.2), (h - 0.5, 0.55), (u - 0.5, 0.55))
               for z in (-0.2, 0.2)], "Accent", m)
    # wenige längs laufende Kanäle, zur Wurzel hin glühend
    for f in (0.22, 0.48, 0.74):
        vs = [6.0, 8.0, 11.0, 14.0, 17.0, 21.0, 24.6]
        for seite in (-1, 1):
            rohr(t, [p(bei(v, f), v, seite * (dicke(v) + 0.02)) for v in vs], 0.14, "Metal", 8, runden=False)
            glut = [(6.2, 0.42), (8.0, 0.36), (11.0, 0.22), (14.0, 0.02)]
            ringe = [[p(bei(v, f) - b, v, seite * (dicke(v) - 0.05)), p(bei(v, f) - b, v, seite * (dicke(v) + 0.09)),
                      p(bei(v, f) + b, v, seite * (dicke(v) + 0.09)), p(bei(v, f) + b, v, seite * (dicke(v) - 0.05))]
                     for v, b in glut]
            schicht(t, ringe, "Glow")
            for v in (10.0, 14.6, 19.4):
                kasten(t, (bei(v, f), v, seite * (dicke(v) + 0.06)), (0.55, 0.42, 0.22), "HullDark", 0.07, m)
    # Wurzel: dickes Sammelrohr auf vier Böcken, darunter der Sockel
    zylinder(t, p(-2.2, 5.6), p(15.0, 5.6), 0.62, "Metal", 24, 0.18)
    for u in (-0.8, 2.6, 6.0, 9.4, 12.8):
        zylinder(t, p(u - 0.3, 5.6), p(u + 0.3, 5.6), 0.8, "HullDark", 24, 0.1)
    huelle(t, [(x, r, z) for x, r, b in ((-2.6, 3.3, 0.9), (-1.8, 4.9, 0.6), (12.6, 4.9, 0.6), (13.6, 3.3, 0.9))
               for z in (-b, b)], "HullDark", m)
    for u in (-0.2, 4.3, 8.8):
        for seite in (-1, 1):
            kasten(t, (u + 1.3, 4.25, seite * 0.8), (2.9, 0.9, 0.3), "Metal", 0.1, m)
            rohr(t, [p(u + 0.2, 4.0, seite * 1.05), p(u + 0.8, 4.7, seite * 1.1), p(u + 1.9, 5.5, seite * 0.55)], 0.16,
                 "Accent" if u == 4.3 else "Metal", 8)


def radiatoren():
    t = Teil("Radiatoren")
    for w in (90, 210, 330):
        klinge(t, w)
    return t


def baue(zufall):
    return [geruest(), tanks(), radiatoren()]
