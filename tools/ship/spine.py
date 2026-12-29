"""Spine truss, tank ring and radiator blades (x = -34 to 17).

Metres; nose +X, up +Z, starboard -Y. Six spars at 60 degrees carry six tanks;
three radiator blades stand 120 degrees apart.
"""
import math

from mathutils import Matrix, Vector

from geo import (X, Shells, band, lathe, along, hull, box, curve, arc_shell, panel, pol, radial, frame_matrix, ring,
                 pipe, loft, polygon, cylinder)

SPARS = [30 + 60 * i for i in range(6)]
SPAR_R = 3.4
STATIONS = [-32.0 + 3.2 * i for i in range(15)]


def truss():
    """The truss object: spars, frames, thrust struts, pipes, machinery bays and shells."""
    t = Shells("Truss")
    for w in SPARS:
        cylinder(t, pol(-34.2, SPAR_R, w), pol(13.0, SPAR_R, w), 0.46, "Metal", 12)
        for x in STATIONS:
            cylinder(t, pol(x - 0.45, SPAR_R, w), pol(x + 0.45, SPAR_R, w), 0.62, "HullDark", 10, 0.12)
    for n, x in enumerate(STATIONS):
        for i, w in enumerate(SPARS):
            cylinder(t, pol(x, SPAR_R, w), pol(x, SPAR_R, w + 60), 0.22, "Metal", 6)
            if n + 1 < len(STATIONS):
                a, b = (w, w + 60) if (n + i) % 2 else (w + 60, w)
                cylinder(t, pol(x, SPAR_R, a), pol(STATIONS[n + 1], SPAR_R, b), 0.14, "Metal", 6)
    lathe(t, [(-34.2, 0.0), (-34.2, 1.15), (12.0, 1.15), (12.0, 0.0)], 24, "HullDark")
    for x in STATIONS[:-2]:
        ring(t, x + 1.6, 1.18, 0.11, "Metal", 24, 6)
    # six heavy thrust struts in the corners, with sleeves
    for i in range(6):
        w = i * 60
        a, b = pol(-9.6, 5.0, w), pol(12.4, 3.5, w)
        cylinder(t, a, b, 0.34, "Hull" if i % 2 else "Metal", 12, 0.08)
        for f in (0.04, 0.33, 0.62, 0.95):
            p, q = a.lerp(b, f - 0.025), a.lerp(b, f + 0.025)
            cylinder(t, p, q, 0.5, "HullDark", 12, 0.1)
            cylinder(t, a.lerp(b, f), pol(-9.6 + 22.0 * f, SPAR_R, w + 30), 0.14, "Metal", 6)
            cylinder(t, a.lerp(b, f), pol(-9.6 + 22.0 * f, SPAR_R, w - 30), 0.14, "Metal", 6)
    for w, r, d, material in ((0, 2.2, 0.36, "Metal"), (55, 2.45, 0.2, "Accent"), (130, 2.05, 0.38, "Metal"),
                           (180, 2.45, 0.17, "HullDark"), (245, 2.15, 0.34, "Metal"), (300, 2.45, 0.2, "Metal"),
                           (95, 1.75, 0.22, "Metal"), (335, 1.7, 0.2, "Accent")):
        pipe(t, [pol(-34.0, 1.0, w), pol(-32.0, r, w), pol(10.5, r, w), pol(12.2, 1.0, w)], d, material, 8)
        for k in range(12):
            x = -28.8 + k * 3.2 + (w % 7) * 0.2
            cylinder(t, pol(x - 0.14, r, w), pol(x + 0.14, r, w), d + 0.09, "HullDark", 8, 0.04)

    machinery(t, -2.8, 3.2)
    machinery(t, 8.8, 12.2)

    # shells on the three free sides, the radiator sides stay plinths
    def skin(r):
        """Hexagonal cross section function of radius r."""
        return lambda x: polygon(x, r, 6, 0)

    for i in (0, 2, 4):
        for x0, x1, material in ((-8.4, -2.9, "Hull"), (3.3, 8.7, "HullDark"), (-32.0, -27.6, "HullDark")):
            panel(t, skin(4.55), i, (x0, x1 - 0.9), (x0 + 0.9, x1), material, 0.06, 0.94, 0.0, 0.8, 0.2, 1)
            panel(t, skin(4.55), i, (x0 + 1.4, x1 - 2.0), (x0 + 2.0, x1 - 1.4),
                   "Accent" if (i == 4 and x0 == -8.4) else "Metal", 0.2, 0.8, 0.2, 0.1, 0.08, 1)
            for k in range(7):
                x = x0 + 1.5 + k * (x1 - x0 - 3.0) / 6
                panel(t, skin(4.55), i, (x, x + 0.14), (x, x + 0.14), "HullDark", 0.28, 0.72, 0.29, -0.14, 0.03, 1)
    # frame rings at the ends of the shells
    for x in (-8.9, -2.6, 3.0, 9.0):
        corners = polygon(x, 4.25, 6, 0)
        for i in range(6):
            cylinder(t, corners[i], corners[(i + 1) % 6], 0.3, "Metal", 10)
            cylinder(t, corners[i] - X * 0.35, corners[i] + X * 0.35, 0.45, "HullDark", 10, 0.1)
    return t


def machinery(t, x0, x1):
    """Densely packed open bay: capacitor banks, pressure vessels, pumps."""
    length = x1 - x0
    for k, w in enumerate(range(0, 360, 60)):
        e, q = radial(w), radial(w + 90)
        if k % 2 == 0:
            # capacitor bank: a row of ribbed cylinders
            count = max(int((length - 1.1) / 1.05) + 1, 2)
            step = (length - 1.1) / (count - 1)
            for j in range(count):
                x = x0 + 0.55 + j * step
                a, b = Vector((x, 0, 0)) + e * 1.0, Vector((x, 0, 0)) + e * 3.25
                cylinder(t, a, b, 0.42, "HullDark", 14, 0.08)
                for f in (0.45, 0.62, 0.79):
                    ring(t, 0, 0.43, 0.05, "Metal", 14, 5, along(a.lerp(b, f), e))
                cylinder(t, b - e * 0.1, b + e * 0.2, 0.18, "Accent" if j == 1 else "Metal", 10, 0.04)
            pipe(t, [Vector((x0 + 0.55, 0, 0)) + e * 3.5, Vector((x1 - 0.55, 0, 0)) + e * 3.5], 0.11, "Metal", 8)
            for x in (x0 + 0.55, x1 - 0.55):
                cylinder(t, Vector((x, 0, 0)) + e * 3.3, Vector((x, 0, 0)) + e * 3.55, 0.09, "Metal", 6)
        else:
            m = Matrix.Translation(e * 2.75)
            shrink = min(1.0, length / 4.4)
            for x, r in ((x0 + length * 0.26, 1.05 * shrink), (x0 + length * 0.74, 0.85 * shrink)):
                mm = m @ Matrix.Translation((x, 0, 0))
                lathe(t, [(r * math.cos(math.pi - math.pi * i / 8), r * math.sin(math.pi * i / 8))
                         for i in range(9)], 18, "Tank", mm)
                ring(t, 0, r + 0.01, 0.08, "HullDark", 18, 6, mm)
                cylinder(t, pol(x, 0.9, w), pol(x, 2.2, w), 0.35, "Metal", 10)
            pipe(t, [pol(x0 + length * 0.28, 3.7, w), pol(x0 + length * 0.5, 4.05, w), pol(x0 + length * 0.72, 3.5, w)], 0.13,
                 "Accent", 8)
            for s in (-1, 1):
                pipe(t, [pol(x0 - 0.4, 3.0, w + s * 17), pol(x0 + length * 0.4, 3.55, w + s * 17),
                         pol(x1 + 0.4, 3.0, w + s * 17)], 0.14, "Metal", 8)


TANK_X = (-30.5, -10.0)
TANK_PROFILE = [(-30.5, 1.7), (-30.15, 2.45), (-29.45, 2.9), (-28.5, 3.1), (-12.0, 3.1), (-11.05, 2.9),
            (-10.35, 2.45), (-10.0, 1.7)]
TANK_OFFSET = 7.0


def tanks():
    """The six tanks with their half shells, fittings, pipes and saddles."""
    t = Shells("Tanks")
    for number, w in enumerate(SPARS):
        c = radial(w) * TANK_OFFSET
        centre = (c.y, c.z)
        m = Matrix.Translation((0, c.y, c.z))
        lathe(t, [(TANK_X[0], 0.0)] + TANK_PROFILE + [(TANK_X[1], 0.0)], 32, "Tank", m, math.radians(w))
        for x in (-28.4, -20.5, -12.1):
            band(t, x - 0.09, x + 0.09, 3.05, 3.17, "Metal", 32, m)
        # two half shells outside, the tank shows between them
        angles = [w + d for d in (-58, -40, -20, 0, 20, 40, 58)]
        for x0, x1 in ((-27.9, -22.4), (-18.6, -13.1)):
            colour = "Accent" if (number % 3 == 0 and x0 < -20) else ("HullDark" if number % 2 else "Hull")
            arc_shell(t, [x0, x0 + 0.18, x1 - 0.18, x1], lambda x, a=x0, b=x1: 3.32 if x in (a, b) else 3.48,
                   lambda x: 3.04, angles, colour, centre)
            # stiffening ribs between the frames of the shell
            for k in (0.34, 0.5, 0.66):
                x = x0 + (x1 - x0) * k
                arc_shell(t, [x - 0.13, x + 0.13], lambda x: 3.62, lambda x: 3.4, [w + d for d in (-27, -9, 9, 27)],
                       "Metal", centre)
            for x in (x0 + 0.45, x1 - 0.45):
                arc_shell(t, [x - 0.16, x + 0.16], lambda x: 3.56, lambda x: 3.0, [w + d for d in range(-62, 63, 31)],
                       "Metal", centre)
        # fittings on the end domes, pipes to the spine
        for x, s in ((TANK_X[0], -1), (TANK_X[1], 1)):
            p = Vector((x, c.y, c.z))
            cylinder(t, p - X * s * 0.2, p + X * s * 0.35, 1.15, "Metal", 24, 0.1)
            cylinder(t, p, p + X * s * 0.7, 0.55, "HullDark", 20, 0.1)
            ring(t, x + s * 0.36, 0.85, 0.09, "Accent", 32, 8, m)
            for i in range(10):
                q = p + X * s * 0.3 + radial(i * 36) * 0.9
                cylinder(t, q, q + X * s * 0.2, 0.09, "HullDark", 6)
            end = x + s * 0.55
            pipe(t, [pol(end, TANK_OFFSET, w), pol(end + s * 1.2, TANK_OFFSET - 0.4, w),
                     pol(end + s * 1.2, 4.6, w), pol(end + s * 0.4, 3.3, w)], 0.34, "Metal", 10)
            for f in (5.0, 5.9):
                cylinder(t, pol(end + s * 1.2, f - 0.18, w), pol(end + s * 1.2, f + 0.18, w), 0.46, "HullDark", 12,
                         0.08)
        # flank pipes with clamps
        for d, material in ((-82, "Metal"), (82, "Accent")):
            n = radial(w + d)
            p = c + n * 3.3
            pipe(t, [Vector((-28.3, 0, 0)) + c + n * 2.9, Vector((-28.3, 0, 0)) + p, Vector((-12.2, 0, 0)) + p,
                     Vector((-12.2, 0, 0)) + c + n * 2.9], 0.17, material, 8)
            for x in (-28.3, -12.2):
                cylinder(t, Vector((x, 0, 0)) + c + n * 2.95, Vector((x, 0, 0)) + c + n * 3.24, 0.32, "HullDark", 8)
            for x in (-27.2, -23.6, -20.0, -16.4, -13.2):
                box(t, (0, 0, 0), (0.3, 0.55, 0.45), "HullDark", 0.08,
                       frame_matrix(Vector((x, 0, 0)) + c + n * 3.2, X, radial(w + d + 90), n))
        # saddle to the spar
        for x in (-25.2, -15.6):
            cylinder(t, pol(x, 3.0, w), pol(x, 4.15, w), 0.6, "Metal", 16, 0.1)
            box(t, (0, 0, 0), (1.5, 2.2, 0.4), "HullDark", 0.12,
                   frame_matrix(pol(x, 3.92, w), X, radial(w + 90), radial(w)))
            for dx in (-1.6, 1.6):
                cylinder(t, pol(x + dx, SPAR_R, w), pol(x, 3.95, w), 0.17, "Metal", 8)
    for x, r in ((-31.75, 4.6), (-8.75, 4.6)):
        ring(t, x, r, 0.3, "Metal", 60, 8)
    return t


def blade(t, w):
    """Long, thin, aft-swept radiator blade in a plane through the axis."""
    e = radial(w)
    m = frame_matrix(Vector(), X, e, X.cross(e))
    # (radial, leading edge, trailing edge, half thickness)
    sections = [(5.4, 14.6, -1.2, 0.36), (8.0, 12.6, -2.4, 0.3), (17.0, 2.4, -8.6, 0.2), (26.0, -9.0, -15.5, 0.11)]

    def p(u, v, z=0.0):
        """Point in the blade plane: u along X, v radial, z out of plane."""
        return m @ Vector((u, v, z))

    def at_chord(v, f):
        """X position at radius v and chord fraction f (0 trailing edge, 1 leading edge)."""
        leading = curve([(s[0], s[1]) for s in sections], v)
        trailing = curve([(s[0], s[2]) for s in sections], v)
        return trailing + (leading - trailing) * f

    def thickness(v):
        """Half thickness at radius v."""
        return curve([(s[0], s[3]) for s in sections], v)

    rings = [[p(h, v, 0), p(h + 0.8, v, d), p(u - 0.8, v, d), p(u, v, 0), p(u - 0.8, v, -d), p(h + 0.8, v, -d)]
             for v, u, h, d in sections]
    loft(t, rings, "HullDark")
    pipe(t, [p(u - 0.05, v) for v, u, h, d in sections], 0.22, "Hull", 10, rounded=False)
    pipe(t, [p(h + 0.05, v) for v, u, h, d in sections], 0.14, "Metal", 8, rounded=False)
    v, u, h, d = sections[-1]
    hull(t, [(a, v + b, z) for a, b in ((h - 0.1, -0.2), (u + 0.1, -0.2), (h - 0.5, 0.55), (u - 0.5, 0.55))
               for z in (-0.2, 0.2)], "Accent", m)
    # a few lengthwise channels, glowing towards the root
    for f in (0.22, 0.48, 0.74):
        vs = [6.0, 8.0, 11.0, 14.0, 17.0, 21.0, 24.6]
        for face in (-1, 1):
            pipe(t, [p(at_chord(v, f), v, face * (thickness(v) + 0.02)) for v in vs], 0.14, "Metal", 8, rounded=False)
            glow = [(6.2, 0.42), (8.0, 0.36), (11.0, 0.22), (14.0, 0.02)]
            rings = [[p(at_chord(v, f) - b, v, face * (thickness(v) - 0.05)), p(at_chord(v, f) - b, v, face * (thickness(v) + 0.09)),
                      p(at_chord(v, f) + b, v, face * (thickness(v) + 0.09)), p(at_chord(v, f) + b, v, face * (thickness(v) - 0.05))]
                     for v, b in glow]
            loft(t, rings, "Glow")
            for v in (10.0, 14.6, 19.4):
                box(t, (at_chord(v, f), v, face * (thickness(v) + 0.06)), (0.55, 0.42, 0.22), "HullDark", 0.07, m)
    # root: thick header pipe on four brackets, the plinth below
    cylinder(t, p(-2.2, 5.6), p(15.0, 5.6), 0.62, "Metal", 24, 0.18)
    for u in (-0.8, 2.6, 6.0, 9.4, 12.8):
        cylinder(t, p(u - 0.3, 5.6), p(u + 0.3, 5.6), 0.8, "HullDark", 24, 0.1)
    hull(t, [(x, r, z) for x, r, b in ((-2.6, 3.3, 0.9), (-1.8, 4.9, 0.6), (12.6, 4.9, 0.6), (13.6, 3.3, 0.9))
               for z in (-b, b)], "HullDark", m)
    for u in (-0.2, 4.3, 8.8):
        for face in (-1, 1):
            box(t, (u + 1.3, 4.25, face * 0.8), (2.9, 0.9, 0.3), "Metal", 0.1, m)
            pipe(t, [p(u + 0.2, 4.0, face * 1.05), p(u + 0.8, 4.7, face * 1.1), p(u + 1.9, 5.5, face * 0.55)], 0.16,
                 "Accent" if u == 4.3 else "Metal", 8)


def radiators():
    """The three radiator blades."""
    t = Shells("Radiators")
    for w in (90, 210, 330):
        blade(t, w)
    return t


def build(rng):
    """All shell collectors of this module; `rng` is unused here."""
    return [truss(), tanks(), radiators()]
