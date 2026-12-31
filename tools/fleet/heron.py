"""The "Heron", about 120 m: research ship.

From the stern: one large drive, a shadow shield, four slim tanks between the
two huge arrays (up and down), two laboratory drums with the docking trunk on the
-Y side, and a long thin boom with a petal dish that looks up, an instrument ring
and a telescope at the tip.
"""
import math

from mathutils import Matrix, Vector

import common as c
import guns
from common import Faceted
from geo import (X, Y, Z, box, cylinder, frame_matrix, hull, lathe, loft, panel, pipe, plate, pol, polygon, radial,
                 ring)

CLOSE = ((40.0, 1.0, 8.0), 28.0, (0.5, -0.66, 0.58))

HATCH_X, HATCH_Y = 3.0, -11.0
DISH_X, DISH_Y, DISH_Z, DISH_R, FOCUS = 28.5, 2.8, 6.2, 13.0, 9.4


TEXTURES = {"Rumpf": 4096, "Technik": 4096, "Segel": 2048}
ATLASES = {
    "Rumpf": ("Labs", "Trunk", "Airlock", "Names", "GunMounts", "Dish", "Telescope"),
    "Technik": ("Spine", "Drive", "Shield", "Thrusters", "Boom", "Ring"),
}
SYMMETRY = {"Thrusters": (90.0, 0.0)}
ARRAY_X = -26.5


def drum(r, x0, x1):
    """A laboratory module: faceted drum with tapered ends."""
    return Faceted([(x0, r * 0.62, r * 0.62, r * 0.26, r * 0.26, 0.0), (x0 + 1.6, r, r, r * 0.58, r * 0.58, 0.0),
                    (x1 - 1.6, r, r, r * 0.58, r * 0.58, 0.0), (x1, r * 0.62, r * 0.62, r * 0.26, r * 0.26, 0.0)])


AFT = drum(3.9, -16.0, -2.5)
FORE = drum(3.7, -1.0, 13.5)


def labs(s, rng):
    t = s.shells("Labs")
    for lab, seams, stripes in ((AFT, [-15.6, -12.4, -9.2, -6.0, -2.9], {(i, 1) for i in (0, 1, 2, 3, 4, 7)} - {(1, 1)}),
                                (FORE, [-0.6, 2.6, 6.2, 9.8, 13.1], {(1, 2), (3, 2), (5, 2), (7, 2)})):
        lab.build(t, seams, rng, ("LLLD", "LLLL", "DLLL", "LLDL", "LDLL", "LLLD", "LLDL", "LLLL"), thick=0.6,
                  split_every=5, steps=True, stripes={(3, 0), (7, 0)} if lab is FORE else {(1, 3), (3, 3)})
    for i, x in ((3, -10.8), (7, -10.8), (2, -7.6), (0, -7.6), (2, 8.0), (3, 8.0), (4, 8.0), (7, 4.4), (0, 4.4)):
        (AFT if x < -1.5 else FORE).windows(t, i, x, rng, size=0.8, lit=0.75)
    for lab, i, x0, x1, n in ((AFT, 1, -14.0, -4.0, 6), (AFT, 5, -14.0, -4.0, 5), (FORE, 1, 0.5, 5.5, 3),
                              (FORE, 5, 0.5, 12.0, 6), (FORE, 0, 9.0, 12.0, 1), (AFT, 2, -14.5, -11.5, 2),
                              (FORE, 6, 0.5, 12.0, 4)):
        lab.details(t, i, x0, x1, rng, n, rise=0.22, size=0.7)
    for i in (1, 3, 7):
        panel(t, FORE.skin, i, (0.0, 12.0), (0.0, 12.0), "Window", 0.01, 0.028, 0.08, 0.4, 0.01, 1, FORE.kinks)
    # neck between the drums, with a collar and feed lines
    cylinder(t, (-2.8, 0, 0), (-0.7, 0, 0), 1.9, "HullDark", 16, 0.1)
    for x in (-2.3, -1.2):
        ring(t, x, 2.05, 0.22, "Metal", 40, 8)
    for k in range(8):
        w = k * 45 + 10
        pipe(t, [pol(-3.6, 2.9, w), pol(-2.6, 2.45, w), pol(-0.9, 2.45, w), pol(0.1, 2.9, w)], 0.13,
             "Accent" if k % 4 == 0 else "Metal", 6)
    # a cupola on the fore drum
    lathe(t, [(0.0, 0.0), (0.0, 1.5), (0.5, 1.5), (0.6, 1.3), (1.0, 1.2), (1.6, 0.55), (1.6, 0.0)], 8, "Hull",
          frame_matrix(Vector((3.0, 0, 3.5)), Z, Y, -X))
    for k in range(8):
        e = radial(0)
        a = math.radians(45 * k + 22.5)
        n = Vector((math.cos(a), math.sin(a), 0))
        m = frame_matrix(Vector((3.0, 0, 4.82)) + n * 0.93, Z.cross(n), Z.copy(), n)
        box(t, (0, 0, 0), (0.55, 0.42, 0.1), "Window", 0.02,
            frame_matrix(Vector((3.0, 0, 4.8)) + n * 0.92, Z.cross(n), (Z * 0.8 - n * 0.6).normalized(),
                         (n * 0.8 + Z * 0.6).normalized()))


def trunk(s):
    t = s.shells("Trunk")
    x, y1 = HATCH_X, HATCH_Y + 3.0
    m = frame_matrix(Vector((x, -2.6, 0)), -Y, X.copy(), Z.copy())
    length = -2.6 - y1
    lathe(t, [(0.0, 0.0), (0.0, 2.5), (length, 2.5), (length, 0.0)], 8, "Hull", m, math.pi / 8)
    for d in (1.3, 2.6, length - 0.1):
        lathe(t, [(d - 0.22, 2.45), (d - 0.22, 2.85), (d + 0.22, 2.85), (d + 0.22, 2.45)], 32, "Metal", m, closed=True)
    for k in range(8):
        w = math.radians(45 * k)
        pipe(t, [m @ Vector((0.4, 2.62 * math.cos(w), 2.62 * math.sin(w))),
                 m @ Vector((length, 2.62 * math.cos(w), 2.62 * math.sin(w)))], 0.12, "Accent" if k % 4 == 0 else "Metal", 6)


def midship(s, rng):
    """Tanks, spine and the seats of the arrays."""
    t = s.shells("Spine")
    lathe(t, [(-35.0, 0.0), (-35.0, 1.5), (-15.5, 1.5), (-15.5, 0.0)], 16, "HullDark")
    for k in range(9):
        ring(t, -35.5 + k * 2.4, 1.55, 0.14, "Metal", 24, 6)
    for angle in (45, 135, 225, 315):
        p = pol(0, 4.0, angle)
        c.tank(t, -35.0, -18.0, p.y, p.z, 2.1, bands=4, colour="Tank" if angle in (45, 225) else "Hull")
        for x in (-31.0, -22.0):
            cylinder(t, pol(x, 1.0, angle), pol(x, 2.2, angle), 0.55, "Metal", 10, 0.08)
        for w in (angle - 14, angle + 14):
            cylinder(t, pol(-36.6, 6.6, w), pol(-35.2, 5.0, w), 0.18, "Metal", 8)
    for angle in (0, 180):
        pipe(t, [pol(-36.8, 2.0, angle), pol(-34.0, 3.5, angle), pol(-19.0, 3.5, angle), pol(-15.8, 2.4, angle)], 0.3,
             "Metal", 10)
        for dz in (-0.7, 0.7):
            pipe(t, [Vector((-36.8, 2.2 * math.cos(math.radians(angle)), dz)),
                     Vector((-33.0, 2.6 * math.cos(math.radians(angle)), dz)),
                     Vector((-19.0, 2.6 * math.cos(math.radians(angle)), dz)),
                     Vector((-15.8, 2.2 * math.cos(math.radians(angle)), dz))], 0.14, "Accent" if dz > 0 else "HullDark", 6)
    for up in (-1, 1):
        for x in (-31.5, -21.5):
            for y in (-1.0, 1.0):
                cylinder(t, (x, y * 0.8, up * 1.2), (x, y, up * 5.3), 0.28, "Metal", 8)
            cylinder(t, (x - 2.0, 0, up * 1.3), (x, 0, up * 5.1), 0.18, "Metal", 6)
        box(t, (-26.5, 0, up * 5.22), (12.4, 2.3, 0.5), "Hull", 0.15)
        for k in range(6):
            box(t, (-31.2 + k * 1.9, 0, up * 4.85), (0.9, 1.6, 0.35), "HullDark", 0.1)


def boom(s, rng):
    """The thin lattice boom with its instruments."""
    t = s.shells("Boom")
    angles = (90, 210, 330)
    r = 1.25
    x0, x1, n = 13.0, 51.0, 19
    for w in angles:
        cylinder(t, pol(x0, r, w), pol(x1, r, w), 0.19, "Hull", 8)
    cylinder(t, (x0, 0, 0), (x1, 0, 0), 0.24, "HullDark", 8)
    for k in range(n + 1):
        x = x0 + (x1 - x0) * k / n
        for i, w in enumerate(angles):
            cylinder(t, pol(x, r, w), pol(x, r, w + 120), 0.09, "Metal", 5)
            box(t, (0, 0, 0), (0.45, 0.45, 0.45), "HullDark", 0.08, Matrix.Translation(pol(x, r, w)))
            if k < n:
                a, b = (w, w + 120) if (k + i) % 2 else (w + 120, w)
                cylinder(t, pol(x, r, a), pol(x + (x1 - x0) / n, r, b), 0.065, "Metal", 4)
    pipe(t, [pol(x0, 1.45, 150), pol(x1, 1.45, 150)], 0.1, "Accent", 6)
    pipe(t, [pol(x0, 1.45, 30), pol(x1, 1.45, 30)], 0.13, "HullDark", 6)
    # instrument boxes along the boom, lying on two of the faces
    for k, x in enumerate((16.5, 19.5, 37.5, 47.5)):
        for w in (270, 30 if k % 2 else 150):
            e = radial(w)
            m = frame_matrix(Vector((x, 0, 0)) + e * 1.45, X, e.cross(X), e)
            box(t, (0, 0, 0), (2.0, 1.4, 0.9), "Hull" if k % 2 else "HullDark", 0.2, m)
            c.fitting(t, m @ Matrix.Translation((0, 0, 0.45)), rng, 0.65, 0.6)
    # two thin sensor booms across, with their probes
    for x, angle, reach in ((20.0, 180, 8.0), (20.0, 270, 7.0)):
        tip = pol(x, reach, angle)
        cylinder(t, pol(x, 1.0, angle), tip, 0.11, "Metal", 6)
        cylinder(t, pol(x - 2.0, 1.1, angle), pol(x, reach * 0.6, angle), 0.06, "Metal", 4)
        cylinder(t, tip - X * 0.9, tip + X * 0.9, 0.36, "HullDark", 12, 0.08)
        ring(t, 0, 0.4, 0.06, "Accent", 16, 6, Matrix.Translation(tip))


def instrument_ring(s, rng):
    t = s.shells("Ring")
    x, major = 43.5, 7.2
    ring(t, x, major, 0.34, "Hull", 72, 10)
    ring(t, x - 0.9, major, 0.12, "Metal", 72, 6)
    for k in range(3):
        w = 90 + 120 * k + 60
        cylinder(t, pol(x, 1.2, w), pol(x, major, w), 0.2, "Metal", 8)
        cylinder(t, pol(x - 3.5, 1.2, w), pol(x - 0.9, major, w), 0.1, "Metal", 6)
    for k in range(24):
        w = k * 15
        cylinder(t, pol(x, major, w), pol(x - 0.9, major, w), 0.07, "Metal", 4)
    for k in range(8):
        w = k * 45 + 22.5
        m = frame_matrix(pol(x, major, w), X, radial(w + 90), radial(w))
        box(t, (0, 0, 0.1), (1.6, 1.3, 1.0), "HullDark" if k % 2 else "Accent", 0.25, m)
        if k % 2:
            cylinder(t, m @ Vector((0.6, 0, 0.1)), m @ Vector((1.7, 0, 0.1)), 0.42, "Metal", 14, 0.08)
            cylinder(t, m @ Vector((1.6, 0, 0.1)), m @ Vector((1.85, 0, 0.1)), 0.3, "Window", 14, 0.04)
        else:
            for dy in (-0.35, 0.35):
                cylinder(t, m @ Vector((0, dy, 0.5)), m @ Vector((0.3, dy * 1.8, 2.1)), 0.04, "Metal", 4)
    for w in (90, 270):
        cylinder(t, pol(x, 1.0, w), pol(x, 1.7, w), 0.8, "HullDark", 12, 0.1)


def petal(t, centre, a0, a1, r0, r1, material, thick, offset=0.0, steps=5, across=4):
    """One curved segment of the dish between the angles a0 and a1 (radians) and radii r0 and r1."""
    def z(r):
        return r * r / (4 * FOCUS) + offset

    pts, faces = [], []
    n, m = steps + 1, across + 1
    for side in (0, 1):
        for i in range(n):
            r = r0 + (r1 - r0) * i / steps
            for j in range(m):
                a = a0 + (a1 - a0) * j / across
                pts.append(centre + Vector((r * math.cos(a), r * math.sin(a), z(r) - side * thick)))
    at = lambda side, i, j: side * n * m + i * m + j
    for i in range(steps):
        for j in range(across):
            faces.append([at(0, i, j), at(0, i + 1, j), at(0, i + 1, j + 1), at(0, i, j + 1)])
            faces.append([at(1, i, j), at(1, i, j + 1), at(1, i + 1, j + 1), at(1, i + 1, j)])
    for i in range(steps):
        faces.append([at(0, i, 0), at(1, i, 0), at(1, i + 1, 0), at(0, i + 1, 0)])
        faces.append([at(0, i, across), at(0, i + 1, across), at(1, i + 1, across), at(1, i, across)])
    for j in range(across):
        faces.append([at(0, 0, j), at(0, 0, j + 1), at(1, 0, j + 1), at(1, 0, j)])
        faces.append([at(0, steps, j), at(1, steps, j), at(1, steps, j + 1), at(0, steps, j + 1)])
    t.shell(pts, faces, material)


def dish(s, rng):
    t = s.shells("Dish")
    o = Vector((DISH_X, DISH_Y, DISH_Z))

    def p(r, a, dz=0.0):
        return o + Vector((r * math.cos(a), r * math.sin(a), r * r / (4 * FOCUS) + dz))

    count = 12
    for k in range(count):
        a = 2 * math.pi * k / count
        half = math.pi / count
        petal(t, o, a - half + 0.012, a + half - 0.012, 2.3, 8.2, "Hull", 0.16)
        petal(t, o, a - half + 0.008, a + half - 0.008, 8.38, DISH_R, "Accent" if k % 6 == 0 else "Hull", 0.14,
              0.14 if k % 2 else 0.0, 4)
        # ribs on the back, rim struts and latches between the petals
        g = a + half
        pipe(t, [p(r, g, -0.5) for r in (1.6, 3.8, 6.0, 8.2, 10.6, DISH_R)], 0.14, "Metal", 6, rounded=False)
        for r in (3.8, 6.0, 8.3, 10.6, DISH_R - 0.1):
            cylinder(t, p(r, g, -0.55), p(r, g, 0.08), 0.085, "Metal", 6)
        box(t, p(8.29, a, 0.1), (0.4, 0.4, 0.16), "HullDark", 0.05)
        for r, dz in ((3.8, -0.42), (8.3, -0.45), (DISH_R - 0.15, -0.25)):
            cylinder(t, p(r, g, dz - 0.1), p(r, g + 2 * half, dz - 0.1), 0.1 if r < DISH_R - 1 else 0.19,
                     "Metal" if r < DISH_R - 1 else "HullDark", 8)
    lathe(t, [(-1.3, 0.0), (-1.3, 1.7), (-0.6, 2.45), (0.45, 2.45), (0.6, 2.2), (0.6, 0.0)], 12, "HullDark",
          frame_matrix(o, Z, X, Y))
    lathe(t, [(0.55, 0.0), (0.55, 1.2), (1.3, 0.7), (1.3, 0.0)], 24, "Metal", frame_matrix(o, Z, X, Y))
    focus = o + Z * (FOCUS - 0.6)
    for k in range(3):
        a = 2 * math.pi * k / 3 + math.pi / 6
        cylinder(t, p(11.0, a), focus + Vector((math.cos(a), math.sin(a), 0)) * 0.8, 0.13, "Metal", 8)
    lathe(t, [(-0.5, 0.0), (-0.5, 0.55), (0.0, 1.15), (0.3, 1.15), (0.9, 0.5), (0.9, 0.0)], 16, "Hull",
          frame_matrix(focus, Z, X, Y))
    ring(t, 0.15, 1.18, 0.08, "Accent", 32, 6, frame_matrix(focus, Z, X, Y))
    cylinder(t, focus - Z * 1.2, focus - Z * 0.4, 0.3, "HullDark", 12, 0.05)
    # mount: turntable on the boom and a fork
    for dx in (-3.0, 3.0):
        for w in (90, 210, 330):
            cylinder(t, pol(DISH_X + dx, 1.2, w), Vector((DISH_X + dx * 0.3, 0.3, 3.2)), 0.22, "Metal", 8)
    cylinder(t, (DISH_X, 0.3, 2.8), (DISH_X, 0.4, 3.7), 1.7, "HullDark", 24, 0.15)
    ring(t, 0, 1.75, 0.14, "Accent", 32, 6, frame_matrix(Vector((DISH_X, 0.35, 3.3)), Z, X, Y))
    for y in (-1, 1):
        hull(t, [(DISH_X + x, DISH_Y + y * yy, z) for x, yy, z in ((-1.2, 1.9, 3.5), (1.2, 1.9, 3.5), (-0.6, 2.9, 5.9),
                                                                 (0.6, 2.9, 5.9), (-1.2, 1.4, 3.5), (1.2, 1.4, 3.5),
                                                                 (-0.6, 2.4, 5.9), (0.6, 2.4, 5.9))], "Hull")
        cylinder(t, (DISH_X, DISH_Y + y * 2.2, 5.7), (DISH_X, DISH_Y + y * 3.15, 5.7), 0.55, "Metal", 16, 0.1)
    box(t, (DISH_X, 0.9, 3.55), (2.6, 2.6, 0.5), "Metal", 0.12)


def telescope(s, rng):
    """A telescope tube with sun hood and open lid at the tip of the boom."""
    t = s.shells("Telescope")
    lathe(t, [(50.6, 0.0), (50.6, 1.7), (51.4, 2.25), (57.6, 2.25), (57.6, 2.0), (52.6, 2.0), (52.6, 0.0)], 32, "Hull")
    for x, material in ((51.8, "Metal"), (53.6, "Accent"), (55.6, "Metal"), (57.45, "HullDark")):
        geo_band(t, x, 2.2, 2.42, material)
    cylinder(t, (52.6, 0, 0), (52.9, 0, 0), 1.9, "HullDark", 32, 0.05)
    cylinder(t, (52.8, 0, 0), (53.05, 0, 0), 0.9, "Window", 24, 0.08)
    for k in range(4):
        w = 45 + 90 * k
        cylinder(t, pol(55.0, 0.2, w), pol(55.0, 2.05, w), 0.05, "Metal", 4)
    cylinder(t, (54.8, 0, 0), (55.3, 0, 0), 0.45, "HullDark", 12, 0.06)
    # the lid, swung up
    hinge = Vector((57.7, 0, 2.35))
    cylinder(t, hinge - Y * 0.9, hinge + Y * 0.9, 0.16, "Metal", 8)
    d = Vector((0.55, 0, 0.84)).normalized()
    cylinder(t, hinge + d * 2.3 - d.cross(Y) * 0.14, hinge + d * 2.3 + d.cross(Y) * 0.14, 2.3, "Hull", 32, 0.06)
    for y in (-1, 1):
        cylinder(t, (56.8, y * 0.8, 2.25), hinge + d * 1.2 + Y * y * 0.8, 0.09, "Metal", 6)
    for w in (200, 340):
        e = radial(w)
        m = frame_matrix(Vector((53.8, 0, 0)) + e * 2.55, X, e.cross(X), e)
        box(t, (0, 0, 0), (2.4, 1.1, 0.7), "HullDark", 0.2, m)
        cylinder(t, m @ Vector((1.2, 0, 0)), m @ Vector((1.8, 0, 0)), 0.3, "Metal", 12, 0.05)


def geo_band(t, x, inner, outer, material):
    import geo
    geo.band(t, x - 0.18, x + 0.18, inner, outer, material, 32)


ARRAY_ROOT = 5.47 + 0.38   # the seat beams end 5.47 from the axis
# the two guns: name, station before recentring, angle from +Y towards +Z
GUN_HEIGHT = 2.5
MOUNTS = (("upper", -18.0, 60.0), ("lower", -18.0, 240.0))


def build():
    s = c.Ship("heron", hatch=(HATCH_X, HATCH_Y, 0.0), stern=-62.0, nose=60.0, drive_x=-62.0)
    rng = s.rng
    drive = s.shells("Drive")
    c.engine(drive, s, -62.0, 0.0, 0.0, 5.8, 24.0, struts=8, fine=0.75)
    c.radiator_drum(drive, -49.6, -45.0, 3.2, 6.0, fins=7)
    sh = s.shells("Shield")
    c.shield(sh, -38.6, 8.0, sides=12, thick=2.0, phase=15.0)
    midship(s, rng)
    labs(s, rng)
    trunk(s)
    boom(s, rng)
    instrument_ring(s, rng)
    dish(s, rng)
    telescope(s, rng)
    c.hatch(s)

    thrusters = s.shells("Thrusters")
    for x, r, end, r_in, sweep in ((-35.0, 9.4, -1, 6.6, 1.0), (8.0, 8.4, 1, 2.6, 1.8)):
        for angle in (45, 135, 225, 315):
            c.thruster(s, thrusters, x, r, angle, end, 0.9)
            c.outrigger(thrusters, x, r_in, r - 0.7, angle, width=0.85, sweep=sweep)

    seats = s.shells("Spine")
    for angle in (90, 270):
        c.turntable(seats, angle, ARRAY_X, ARRAY_ROOT, 0.38, 1.45, radius=1.1)
    s.arrays_of((90, 270), ARRAY_X, ARRAY_ROOT, n=24, h=2.4, a=0.36, b=5.0, mast=0.34)

    for name, x, angle in MOUNTS:
        guns.plinth(s, name, x, angle, 1.0, height=GUN_HEIGHT)

    names = s.shells("Names")
    c.name_plate(names, FORE, 7, 3.6, "HERON", 1.8, 0.42)
    c.name_plate(names, AFT, 3, -13.6, "HERON", 1.8, 0.4)
    m, width = AFT.facet(2, -14.0, -9.0)
    c.words(names, m @ Matrix.Translation((0, 0, 0.3)), "HR-06", 0.3, width / 2 - 0.55, 1.1, "Accent", 0.05)
    # the origin near the middle of mass
    s.recentre(12.0)
    return s
