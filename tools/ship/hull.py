"""Stretched, faceted forward hull (x = 12 to 46): a dark core carrying stepped
armour plates. The deep cross seams lie on the deck borders and show the conduits
below. Also the side nacelle, the superstructure, the airlock and the thruster
blocks.

Metres; nose +X, up +Z, starboard -Y.
"""
import math

from mathutils import Matrix, Vector

import thrusters
from geo import (X, Y, Z, Shells, band, lathe, along, hull, box, curve, panel, plate, pol, radial, frame_matrix,
                 ring, pipe, loft, lettering, text_width, cylinder)

# x, half width, half height, corner chamfer (across, up), z offset
FRAMES = [(12.0, 4.0, 3.6, 2.0, 1.8, 0.0), (17.0, 6.8, 5.4, 2.9, 2.5, 0.2), (31.0, 6.8, 5.4, 2.9, 2.5, 0.2),
           (38.0, 5.2, 3.9, 2.3, 1.8, 0.0), (46.0, 2.4, 1.5, 1.1, 0.7, -0.3)]
KINKS = [s[0] for s in FRAMES]
SEAMS = [17.0, 21.6, 26.2, 30.8, 35.4, 40.0]  # deck seams
ENDS = (43.0, 48.4, 44.5, 42.0, 45.0, 47.6, 45.0, 43.0)
# per facet and deck section: L light, D anthracite
COLOURS = ("LDDLLLD", "LLDLLDL", "LLLLDDL", "DDLDLDD", "DDDLDDL", "DLDDLDD", "DDLDDLD", "LDLLDLL")


def skin(x, ab=0.0):
    """Octagonal cross section of the hull at station x, pulled in by `inset` metres."""
    a, b, ky, kz, cz = (curve([(s[0], s[i]) for s in FRAMES], x) for i in range(1, 6))
    a, b = a - ab, b - ab
    ky, kz = max(ky - ab * 0.5, 0.1), max(kz - ab * 0.5, 0.1)
    return [Vector((x, y, cz + z)) for y, z in
            [(a, b - kz), (a - ky, b), (-a + ky, b), (-a, b - kz), (-a, -b + kz), (-a + ky, -b), (a - ky, -b),
             (a, -b + kz)]]


def facet(i, x0, x1):
    """Frame on facet i over a flat section: (matrix, width). u runs along X, v across."""
    p = skin((x0 + x1) / 2)
    a, b = p[i], p[(i + 1) % 8]
    centre = (a + b) / 2
    v = (b - a).normalized()
    n = Vector((0, v.z, -v.y))
    if n.dot(centre - Vector((centre.x, 0, 0.2))) < 0:
        n = -n
    v = n.cross(X)
    width = (b - a).length
    return frame_matrix(Vector((x0, centre.y, centre.z)) - v * width / 2, X.copy(), v, n), width


def armour_plates(t, i, rng):
    """Armour plates of one facet, deck by deck."""
    bounds_ = [13.0] + SEAMS + [ENDS[i]]
    # neighbouring facets have slightly different seam widths, so that
    # their end faces below the surface do not coincide
    g = 0.19 if i % 2 else 0.23
    for s, (x0, x1) in enumerate(zip(bounds_, bounds_[1:])):
        material = "HullDark" if COLOURS[i][s] == "D" else "Hull"
        rise = (0.0, 0.3)[(i // 2 + s) % 2]
        a, b = x0 + g, x1 - g
        at_bow = s == len(bounds_) - 2
        slant = (0.9 if i % 2 else -0.9) if at_bow else 0.0
        split = [(0.035, 0.965)]
        if (i + s) % 3 == 0 and not at_bow:
            split = [(0.035, 0.57), (0.62, 0.965)]
        for number, (fa, fb) in enumerate(split):
            panel(t, skin, i, (a, b - max(slant, 0)), (a, b + min(slant, 0)), material, fa, fb, rise - 0.04 * number,
                   1.02, 0.17, 1, KINKS)
        if (i + 2 * s) % 3 != 1 and b - a > 2.4:
            # raised step with its own edge
            other = material if (i + s) % 4 else ("Metal" if material == "Hull" else "Hull")
            fa, fb = (0.13, 0.48) if len(split) == 2 or s % 2 else (0.15, 0.85)
            panel(t, skin, i, (a + 0.45, b - 0.9), (a + 0.45, b - 0.45), other, fa, fb, rise + 0.17, 0.02 - rise + 0.1,
                   0.09, 1, KINKS)
            # edges of the step: narrow strip and latches
            panel(t, skin, i, (a + 0.75, b - 1.4), (a + 0.75, b - 1.4), "Metal", fb - 0.09, fb - 0.055, rise + 0.25,
                   -rise - 0.08, 0.03, 1, KINKS)
            for x in (a + 1.0, (a + b) / 2, b - 1.3) if b - a > 3.6 else ((a + b) / 2,):
                panel(t, skin, i, (x, x + 0.3), (x, x + 0.3), "HullDark" if other != "HullDark" else "Metal",
                       fa + 0.04, fa + 0.1, rise + 0.24, -rise - 0.09, 0.04, 1)


def conduits(t):
    """Pipework at the bottom of the seams."""
    for x in SEAMS + [13.3]:
        outer, inner = skin(x, 0.66), skin(x - 0.14, 0.82)
        for i in range(8):
            cylinder(t, outer[i], outer[(i + 1) % 8], 0.2, "Metal", 10)
            cylinder(t, inner[i] + X * 0.3, inner[(i + 1) % 8] + X * 0.3, 0.12, "Accent" if i % 4 == 1 else "Metal", 8)
            d = (outer[(i + 1) % 8] - outer[i])
            for f in (0.28, 0.72):
                p = outer[i] + d * f
                cylinder(t, p - d.normalized() * 0.22, p + d.normalized() * 0.22, 0.29, "HullDark", 10, 0.05)
            lathe(t, [(-0.28, 0.0), (-0.22, 0.3), (0.22, 0.3), (0.28, 0.0)], 8, "HullDark", Matrix.Translation(outer[i]))
    for i, material in ((0, "Metal"), (2, "Metal"), (4, "Accent"), (5, "Metal"), (7, "Metal")):
        for ab, r, sides in ((0.55, 0.2, 10), (0.72, 0.12, 8)):
            path = [skin(x, ab)[i] for x in (13.0, 17.0, 31.0, 38.0, 44.0)]
            pipe(t, path, r, material, sides, rounded=False)


def window_band(t, i, x, rng):
    """One deck: a dark panel across the axis with single narrow windows."""
    panel(t, skin, i, (x - 0.5, x + 0.5), (x - 0.5, x + 0.5), "Metal", 0.093, 0.907, 0.575, -0.005, 0.1, 1, KINKS)
    p = skin(x)
    count = max(int((p[(i + 1) % 8] - p[i]).length / 0.85), 2)
    for k in range(count):
        fa = 0.14 + 0.72 * k / count + 0.012
        fb = 0.14 + 0.72 * (k + 1) / count - 0.012
        material = "Window" if rng.random() < 0.62 else "HullDark"
        panel(t, skin, i, (x - 0.14, x + 0.14), (x - 0.14, x + 0.14), material, fa, fb, 0.625, -0.42, 0.03, 1)


def antenna_array(t, i, x0):
    """Flat array antenna: carrier plate with tiles."""
    m, width = facet(i, 18.0, 30.0)
    u0 = x0 - 18.0
    plate(t, m, u0, width * 0.2, u0 + 4.6, width * 0.8, 0.6, "HullDark", 0.1, depth=0.05, corner=0.5)
    rows = 6
    h = (width * 0.6 - 0.7) / rows
    for a in range(7):
        for b in range(rows):
            u, v = u0 + 0.35 + a * 0.57, width * 0.2 + 0.35 + b * h
            plate(t, m, u, v, u + 0.45, v + h - 0.12, 0.68, "Metal", 0.03, depth=-0.5)


def shells(rng):
    """The hull object: core, armour plates, conduits, windows, stripes, registry and aft bulkhead."""
    t = Shells("Hull")
    loft(t, [skin(x, 0.9) for x in KINKS], "HullDark")
    for i in range(8):
        armour_plates(t, i, rng)
    conduits(t)
    for x, facets in ((19.3, (3, 7)), (23.9, (3, 7, 0)), (33.1, (1, 2, 3, 7)), (37.7, (1, 2, 3, 7, 0))):
        for i in facets:
            window_band(t, i, x, rng)
    # a few thin light strips along the longitudinal seams
    for i in (3, 1):
        panel(t, skin, i, (14.0, 30.4), (14.0, 30.4), "Window", 0.012, 0.022, 0.12, 0.6, 0.01, 4, KINKS)
    # ochre wedge stripes
    panel(t, skin, 3, (38.5, 39.7), (36.5, 37.7), "Accent", 0.08, 0.92, 0.07, 0.25, 0.05, 1, KINKS)
    panel(t, skin, 1, (41.4, 42.6), (43.2, 44.4), "Accent", 0.06, 0.94, 0.07, 0.25, 0.05, 1, KINKS)

    # registry lettering
    m, width = facet(2, 17.6, 30.0)
    plate(t, m, 0.0, width * 0.14, text_width("KESTREL", 1.5) + 1.2, width * 0.86, 0.66, "Hull", 0.1, depth=0.05,
           corner=0.35)
    lettering(t, m @ Matrix.Translation((0, 0, 0.66)), "KESTREL", 0.6, width / 2 - 0.75, 1.5, "HullDark", 0.05)
    m, width = facet(4, 18.0, 28.0)
    plate(t, m, 0.4, width * 0.22, text_width("KS-07", 1.0) + 1.0, width * 0.78, 0.62, "Accent", 0.08, depth=0.05)
    lettering(t, m @ Matrix.Translation((0, 0, 0.62)), "KS-07", 0.7, width / 2 - 0.5, 1.0, "HullDark", 0.05)

    antenna_array(t, 5, 18.2)
    antenna_array(t, 0, 25.9)

    # aft bulkhead with its frame and spar sockets
    loft(t, [skin(x, ab) for x, ab in ((11.4, 0.9), (12.2, 0.2), (13.2, 0.6))], "Metal")
    for k in range(6):
        w = math.radians(30 + 60 * k)
        p = Vector((0, 3.4 * math.cos(w), 3.4 * math.sin(w) * 0.9))
        cylinder(t, p + X * 10.7, p + X * 11.7, 0.8, "HullDark", 16, 0.15)
        ring(t, 0, 0.66, 0.11, "Metal", 24, 8, Matrix.Translation(p + X * 10.7))
    return t


def nacelle():
    """Long side nacelle, only on the +Y side."""
    t = Shells("Nacelle")

    def q(x, ab=0.0):
        """Hexagonal cross section of the nacelle at x, pulled in by `inset`."""
        a = curve([(14.0, 0.5), (18.0, 1.7), (30.0, 1.7), (37.0, 0.35)], x) - ab
        b = curve([(14.0, 1.0), (18.0, 2.5), (30.0, 2.3), (37.0, 0.5)], x) - ab
        a, b = max(a, 0.1), max(b, 0.2)
        cy = curve([(14.0, 6.2), (18.0, 8.0), (30.0, 8.0), (37.0, 5.4)], x)
        return [Vector((x, cy + y, -0.4 + z)) for y, z in
                [(a, b * 0.5), (a * 0.45, b), (-a, b * 0.7), (-a, -b * 0.7), (a * 0.45, -b), (a, -b * 0.5)]]

    kinks = (14.0, 18.0, 30.0, 37.0)
    loft(t, [q(x, 0.45) for x in kinks], "HullDark")
    for i in (0, 1, 3, 4, 5):
        g = 0.13 + 0.016 * i
        for s, (x0, x1) in enumerate(((14.5, 19.0), (19.0, 23.5), (23.5, 28.0), (28.0, 36.2))):
            material = "Hull" if (i + s) % 3 else "HullDark"
            rise = 0.14 if (i + s) % 2 else 0.0
            fa = 0.05 if i % 2 else 0.075
            panel(t, q, i, (x0 + g, x1 - g), (x0 + g, x1 - g), material, fa, 1 - fa, rise, 0.55, 0.1, 1, kinks)
            if i in (0, 1, 5) and x1 - x0 < 6:
                panel(t, q, i, (x0 + 0.8, x1 - 0.8), (x0 + 0.8, x1 - 0.8), "Metal" if s == 1 else material, 0.22, 0.78,
                       rise + 0.1, 0.1 - rise, 0.05, 1, kinks)
    for x in (19.0, 23.5, 28.0):
        p = q(x, 0.3)
        for i in range(6):
            cylinder(t, p[i], p[(i + 1) % 6], 0.13, "Metal", 8)
    for z in (-1.7, 0.9):
        box(t, (23.0, 6.0, z), (9.0, 2.0, 0.6), "Metal", 0.15)
        for x in (19.5, 21.8, 24.2, 26.5):
            cylinder(t, (x, 5.2, z), (x, 7.2, z), 0.42, "HullDark", 12, 0.08)
    return t


def deck_block(t, x0, x1, y0, y1, z0, z1, material, f=0.45):
    """Chamfered deck block with short slopes at the ends."""
    points = []
    for x, z, d in ((x0, z0, 0), (x0, z1 - f, 0), (x0 + f, z1, f * 0.6), (x1 - f, z1, f * 0.6), (x1, z1 - f, 0),
                    (x1, z0, 0)):
        points += [(x, y0 + d, z), (x, y1 - d, z)]
    hull(t, points, material)


def superstructure(rng):
    """Stepped superstructure (the bridge is inside, no outside panes), offset towards +Y."""
    t = Shells("Superstructure")
    deck_block(t, 20.0, 33.0, -1.6, 3.9, 4.4, 6.5, "HullDark")
    for x0, x1, material in ((20.3, 23.6, "Hull"), (25.0, 28.6, "HullDark"), (29.0, 32.6, "Hull")):
        deck_block(t, x0, x1, -1.3, 3.6, 6.2, 6.85, material, 0.2)
    deck_block(t, 22.0, 29.5, -0.2, 2.8, 6.38, 7.9, "Hull", 0.4)
    deck_block(t, 23.0, 26.0, 0.3, 2.3, 7.7, 8.5, "HullDark", 0.25)
    # deck windows: across the axis, all around
    for x, y0, y1, z0, z1 in ((25.4, -1.6, 3.9, 4.4, 6.5), (28.9, -0.2, 2.8, 6.5, 7.9)):
        for y, n in ((y0, -1), (y1, 1)):
            for k in range(3):
                z = z0 + 0.485 + k * (z1 - z0 - 0.9) / 2
                box(t, (x, y + n * 0.045, z), (0.3, 0.14, 0.22), "Window" if rng.random() < 0.7 else "Metal", 0.03)
        for k in range(int((y1 - y0 - 1.2) / 0.75) if z1 > 7 else 0):
            box(t, (x, y0 + 0.9 + k * 0.75, z1 + 0.01), (0.28, 0.5, 0.12),
                   "Window" if rng.random() < 0.6 else "Metal", 0.03)
    # flat sensor fields on top
    for x, y in ((27.2, 1.3), (24.5, 1.3)):
        upper = 8.5 if x < 26 else 7.9
        box(t, (x, y, upper), (1.9, 1.7, 0.24), "Metal", 0.08)
        for a in range(4):
            for b in range(4):
                box(t, (x - 0.66 + a * 0.44, y - 0.6 + b * 0.4, upper + 0.14), (0.34, 0.3, 0.08), "HullDark", 0.02)
    # cooling grille on the aft step
    for k in range(9):
        box(t, (20.6 + k * 0.32, 1.15, 6.9), (0.14, 3.4, 0.2), "Metal", 0.04)
    return t


def airlock():
    """Docking module, only on the -Y side, octagonal and set flush into the hull."""
    t = Shells("Airlock")
    x, z, wand = 27.0, 0.2, -6.8

    def m(d=0.0):
        """Frame on the airlock axis, `d` metres out from the hull wall."""
        return frame_matrix(Vector((x, wand - d, z)), -Y, X.copy(), Z.copy())

    def p(d, r, w):
        """Point `d` metres out from the wall at radius r and angle w (radians) around the airlock axis."""
        return Vector((x + r * math.cos(w), wand - d, z + r * math.sin(w)))

    phase = math.pi / 8
    lathe(t, [(-0.9, 0.0), (-0.9, 3.8), (0.75, 3.8), (1.15, 3.25), (1.15, 0.0)], 8, "HullDark", m(), phase)
    lathe(t, [(1.05, 0.0), (1.05, 2.7), (2.0, 2.4), (2.6, 2.4), (2.6, 1.7), (2.3, 1.5), (2.3, 0.0)], 48, "Hull", m())
    for d, r, k, material, sides in ((1.18, 3.02, 0.09, "Window", 48), (1.55, 2.62, 0.13, "Metal", 48),
                                   (1.9, 2.5, 0.11, "Metal", 48), (2.25, 2.42, 0.1, "HullDark", 48),
                                   (2.62, 2.04, 0.06, "Window", 48), (2.62, 1.76, 0.09, "Metal", 48),
                                   (2.36, 1.15, 0.08, "Metal", 40)):
        ring(t, d, r, k, material, sides, 8, m())
    # latches and guide petals
    for i in range(24):
        w = 2 * math.pi * i / 24
        cylinder(t, p(2.5, 2.22, w), p(2.82, 2.22, w), 0.11, "Metal", 8, 0.03)
        cylinder(t, p(0.65, 3.4, w), p(1.3, 3.4, w), 0.09, "Metal", 6)
    for k in range(3):
        w = math.radians(90 + 120 * k)
        mm = frame_matrix(p(2.55, 1.95, w), Vector((-math.sin(w), 0, math.cos(w))), Vector((math.cos(w), 0, math.sin(w))), -Y)
        hull(t, [(-0.6, 0, 0), (0.6, 0, 0), (-0.6, 0.24, 0), (0.6, 0.24, 0), (-0.22, -0.3, 0.8), (0.22, -0.3, 0.8),
                   (-0.22, -0.1, 0.8), (0.22, -0.1, 0.8)], "Accent", mm)
    lathe(t, [(2.2, 0.0), (2.2, 1.0), (2.42, 0.85), (2.42, 0.0)], 8, "HullDark", m(), phase)
    for i in range(8):
        w = math.pi * i / 4
        cylinder(t, p(2.38, 0.2, w), p(2.46, 0.95, w), 0.06, "Metal", 6)
    cylinder(t, p(2.3, 0, 0), p(2.55, 0, 0), 0.28, "Accent", 12, 0.05)
    return t


def bell(t, m, direction, half):
    """Thruster bell sticking out of the housing face."""
    d, l = direction, thrusters.LENGTH
    mm = m @ along(d * half, d)
    r = thrusters.INNER
    lathe(t, [(-0.06, 0.0), (-0.06, 0.35), (0.2, 0.35), (0.28, 0.25), (l - 0.13, r + 0.02), (l - 0.13, r + 0.09), (l, r + 0.09),
             (l, r), (0.26, 0.14), (0.26, 0.0)], 12, "Nozzle", mm)


def thruster_block(t, sx, angles):
    """Armoured housing with four bells (positions from thrusters.py)."""
    m = thrusters.block(sx, angles)
    a, b, c = thrusters.HALF
    f = 0.35
    hull(t, [p for u in (-1, 1) for v in (-1, 1) for w in (-1, 1) for p in
               ((u * a, v * (b - f), w * (c - f)), (u * (a - f), v * b, w * (c - f)),
                (u * (a - f), v * (b - f), w * c))], "HullDark", m)
    # armoured caps and side shields, the bells sit between them
    for u0, u1 in ((-1.32, -0.62), (0.62, 1.32)):
        hull(t, [(u, v, w) for u, v, w0 in ((u0, b - 0.1, 0.62), (u1, b - 0.1, 0.62), (u0 + 0.12, b + 0.2, 0.46),
                                              (u1 - 0.12, b + 0.2, 0.46)) for w in (-w0, w0)], "Hull", m)
        for s in (-1, 1):
            box(t, ((u0 + u1) / 2, -0.04, s * (c + 0.06)), (u1 - u0 - 0.06, 1.14, 0.24), "Hull", 0.08, m)
    # a little warning colour
    box(t, (-0.98, b + 0.2, 0), (0.26, 0.1, 0.86), "Accent", 0.0, m)
    for direction, _ in thrusters.local_nozzles():
        bell(t, m, direction, sum(abs(k) * h for k, h in zip(direction, thrusters.HALF)))


def thruster_blocks():
    """Four blocks standing off the bow on pylons, four behind the shield."""
    t = Shells("Thrusters")
    r = thrusters.R_BLOCK
    for sx in (1, -1):
        for angles in thrusters.ANGLES:
            thruster_block(t, sx, angles)

            def p(x, offset, across=0.0):
                """Point at station x, `offset` from the axis at the block's angle, shifted `across` tangentially."""
                return pol(x, offset, angles) + radial(angles + 90) * across

            if sx > 0:
                # swept pylon out of the corner facet of the hull
                hull(t, [p(x, ab, s * q) for x, ab, q in ((33.6, 4.6, 0.62), (38.4, 4.3, 0.5), (34.9, r - 0.7, 0.4),
                                                            (37.0, r - 0.7, 0.4)) for s in (-1, 1)], "Metal")
                for s in (-1, 1):
                    cylinder(t, p(33.4, 4.9, s * 1.7), p(35.3, r - 0.55, s * 0.6), 0.17, "Metal", 8)
                    cylinder(t, p(33.4, 4.6, s * 1.7), p(33.4, 5.3, s * 1.7), 0.36, "HullDark", 8)
                    pipe(t, [p(36.4, 4.5, s * 0.6), p(36.2, 7.0, s * 0.72), p(36.0, r - 0.6, s * 0.55)], 0.11,
                         "Accent" if s > 0 else "HullDark", 6, rounded=False)
            else:
                # short outrigger from the rim of the shield and two braces to its back
                hull(t, [p(x, ab, s * q) for x, ab, q in ((-33.7, 9.2, 0.75), (-33.7, 10.6, 0.55),
                                                            (-35.0, 8.7, 0.6), (-35.0, 9.5, 0.6)) for s in (-1, 1)],
                       "Metal")
                for s in (-1, 1):
                    cylinder(t, p(-34.7, 6.4, s * 1.5), p(-36.6, r - 0.6, s * 0.6), 0.2, "Metal", 8)
                    cylinder(t, p(-34.4, 6.4, s * 1.5), p(-35.1, 6.4, s * 1.5), 0.4, "HullDark", 8)
                    pipe(t, [p(-34.7, 7.3, s * 0.4), p(-36.0, 7.9, s * 0.45), p(-36.3, r - 0.6, s * 0.4)], 0.11,
                         "Accent" if s > 0 else "HullDark", 6, rounded=False)
    return t


def build(rng):
    """All shell collectors of this module; `rng` drives plate splits and lit windows."""
    return [shells(rng), nacelle(), superstructure(rng), airlock(), thruster_blocks()]
