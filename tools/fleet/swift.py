"""The "Swift", 30 m: small and agile, with a small hatch of its own almost flush
in the -Y flank.

The hatch point of the ship is the station's ring face; the ship's own ring lies
0.3 m behind it, on the seat of the adapter (`adapter.py`).
"""
import math

from mathutils import Matrix, Vector

import common as c
import guns
import swift_parts as k
from common import Faceted
from geo import X, Y, Z, box, curve, cylinder, frame_matrix, hull, lathe, panel, pipe, plate, ring

HATCH_X = -2.1
FLANK = 3.0
ADAPTER = 0.3
RING_Y = -(FLANK + 0.25)

SHAPE = Faceted([(-9.6, 2.9, 1.8, 1.1, 0.9, 0.0), (-7.2, FLANK, 2.45, 1.2, 1.2, 0.0), (4.5, FLANK, 2.45, 1.2, 1.2, 0.0),
                 (9.2, 1.7, 1.55, 0.8, 0.7, -0.2), (13.6, 0.85, 0.5, 0.36, 0.22, -0.4)])
DECK = lambda x: curve([(f[0], f[2]) for f in SHAPE.frames], x)
ARRAY_X, ARRAY_N = -4.4, 8
CLOSE = ((-4.0, -0.6, 3.0), 5.5, (0.6, -0.62, 0.55))
# the array boxes lie in recesses: underside SINK below the deck, lids RIM + 0.07 above it
SINK, RIM = 0.5, 0.75
LIFT, LIFT_SHARE = 1.4, 0.2
BOX_HALF = 1.92
RECESS = (ARRAY_X - 2.06, ARRAY_X + 2.06)
FLOOR = 0.35          # floor of the recess below the underside of the box
GUN_X, GUN_SCALE = 6.3, 0.52
TEXTURES = {"Rumpf": 4096, "Technik": 2048, "Segel": 2048}
ATLASES = {
    "Rumpf": ("Body", "Nose", "Canopy", "Ridge", "Keel", "Airlock", "Names", "GunMounts"),
    "Technik": ("Drive", "Gear", "Thrusters"),
}
SYMMETRY = {}


def port(s):
    """The small hatch: a shallow segmented collar of dark metal with screws and
    latches, a painted door and a straight bar as its handle."""
    t = s.shells("Airlock")
    m = frame_matrix(Vector((HATCH_X, RING_Y, 0.0)), -Y, X.copy(), Z.copy())  # local X out of the ship

    def at(depth, r, w):
        return m @ Vector((depth, r * math.cos(w), r * math.sin(w)))

    lathe(t, [(-0.7, 0.0), (-0.7, 1.58), (-0.16, 1.58), (-0.1, 1.5), (-0.1, 1.24), (-0.14, 1.2), (-0.14, 0.0)], 48,
          "HullDark", m)
    for k_ in range(12):
        w0, w1 = math.radians(30 * k_ + 1.6), math.radians(30 * k_ + 28.4)
        angles = [w0 + (w1 - w0) * i / 4 for i in range(5)]
        points = [at(d, r, w) for w in angles for d, r in ((-0.12, 1.24), (-0.12, 1.57), (-0.03, 1.54), (0.0, 1.48),
                                                           (0.0, 1.28))]
        faces = []
        for i in range(4):
            for j in range(5):
                a, b = i * 5 + j, i * 5 + (j + 1) % 5
                faces.append([a, a + 5, b + 5, b])
        faces.append([0, 1, 2, 3, 4])
        faces.append([24, 23, 22, 21, 20])
        t.shell(points, faces, "Steel")
        for off in (6.0, 24.0):
            w = math.radians(30 * k_ + off)
            cylinder(t, at(-0.03, 1.39, w), at(0.028, 1.39, w), 0.038, "Metal", 6, 0.01)
    for k_ in range(4):
        # latches that bridge the collar, two knuckles and a tongue
        w = math.radians(90 * k_ + 45)
        frame = frame_matrix(at(0.0, 1.43, w), -Y, Vector((-math.sin(w), 0, math.cos(w))),
                             Vector((math.cos(w), 0, math.sin(w))))
        box(t, (0.03, 0, 0.0), (0.07, 0.17, 0.34), "HullDark", 0.02, frame)
        box(t, (0.075, 0, -0.07), (0.04, 0.09, 0.2), "Metal", 0.012, frame)
        cylinder(t, frame @ Vector((0.05, -0.11, 0.13)), frame @ Vector((0.05, 0.11, 0.13)), 0.035, "Metal", 8)
    # the door, its seal and the handle
    lathe(t, [(-0.22, 0.0), (-0.22, 1.19), (-0.08, 1.14), (-0.08, 0.0)], 48, "Hull", m)
    ring(t, -0.078, 0.9, 0.018, "HullDark", 40, 4, m)
    for side in (-1, 1):
        cylinder(t, m @ Vector((-0.09, side * 0.5, 0)), m @ Vector((0.0, side * 0.5, 0)), 0.09, "HullDark", 10, 0.015)
    cylinder(t, m @ Vector((-0.02, -0.64, 0)), m @ Vector((-0.02, 0.64, 0)), 0.045, "Metal", 10, 0.012)
    for side in (-1, 1):
        cylinder(t, m @ Vector((-0.02, side * 0.44, 0)), m @ Vector((-0.02, side * 0.63, 0)), 0.062, "Accent", 10, 0.012)
    box(t, (-0.07, 0, -0.55), (0.04, 0.5, 0.16), "HullDark", 0.012, m)


def build():
    s = c.Ship("swift", hatch=(HATCH_X, RING_Y - ADAPTER, 0.0), stern=-15.0, nose=15.0, drive_x=-15.0, unbroken=True)
    s.wear_at = Vector((500.0, 0.0, 0.0))  # no wear around the hatch
    s.hatch_radius = 1.5
    rng = s.rng
    t = s.shells("Body")
    k.body(t, SHAPE, [-9.5, -7.2, -4.4, -1.6, 1.6, 4.5, 7.0, 9.2, 11.4, 13.7], rng,
           ("LLLLLDLDL", "LLLLLLLDD", "LLLLLDLDL", "LDLLLLLDL", "DDDDDDDDD", "DDDLDDDDD", "DDDDDDDDD", "LDLLLLLDL"),
           thick=0.42,
           recess=(*RECESS, 1.1, DECK(ARRAY_X) - SINK - FLOOR - 0.02), accents={(2, 0), (0, 0), (2, 5), (0, 5), (3, 1), (7, 1)})
    for i, x0, x1, count in ((1, 8.9, 10.9, 1), (3, -6.9, -4.4, 0), (7, -6.9, -4.4, 2), (5, -1.0, 4.0, 3),
                             (2, -3.4, 0.6, 3), (0, -3.4, 0.6, 3), (4, -5.5, 0.5, 2), (6, -5.5, 0.5, 2),
                             (3, 4.6, 7.0, 2), (7, 4.6, 7.0, 2), (7, -3.6, 0.0, 3), (1, 1.8, 2.2, 0), (2, 1.0, 4.4, 3),
                             (0, 1.0, 4.4, 3), (4, 1.6, 4.4, 1), (6, 1.6, 4.4, 1), (2, -6.9, -3.8, 2), (0, -6.9, -3.8, 2)):
        SHAPE.details(t, i, x0, x1, rng, count, rise=0.09, size=0.34)
    # one ochre belt along the upper shoulder
    for i in (2, 0):
        fa, fb = (0.1, 0.22) if i == 2 else (0.78, 0.9)
        panel(t, SHAPE.skin, i, (-6.6, 8.6), (-6.6, 8.6), "Accent", fa, fb, 0.1, 0.2, 0.03, 6, SHAPE.kinks)
        panel(t, SHAPE.skin, i, (-6.0, 7.8), (-6.0, 7.8), "Window", 0.5 - 0.012, 0.5 + 0.012, 0.085, 0.2, 0.005, 6,
              SHAPE.kinks)

    nose = s.shells("Nose")
    hull(nose, [(x, y * a, z + dz) for x, a, z, dz0 in ((13.3, 0.8, -0.4, 0.44), (14.55, 0.5, -0.42, 0.2))
                for y in (-1, 1) for dz in (-dz0, dz0)], "Matte")
    for y in (-0.24, 0.24):
        cylinder(nose, (14.4, y, -0.42), (14.68, y, -0.42), 0.13, "Metal", 10, 0.02)
        cylinder(nose, (14.6, y, -0.42), (14.71, y, -0.42), 0.08, "Glass", 10)
    cylinder(nose, (14.3, 0, -0.28), (15.0, 0, -0.28), 0.04, "Metal", 6)
    for y in (-1, 1):
        hull(nose, [(x, y * yy, z) for x, yy, z in ((10.4, 1.35, -0.18), (11.9, 0.92, -0.25), (10.4, 1.35, -0.42),
                                                   (11.9, 0.92, -0.45), (10.4, 1.1, -0.18), (11.9, 0.7, -0.25),
                                                   (10.4, 1.1, -0.42), (11.9, 0.7, -0.45))], "Glass")

    drive = s.shells("Drive")
    for side in (-1, 1):
        cy = side * 1.62
        c.engine(drive, s, -15.0, cy, 0.0, 1.35, 6.4, struts=6, fine=0.4)
        c.radiator_drum(drive, -10.9, -9.9, 0.72, 1.2, fins=4, cy=cy)
    # stern wall of the body, with a bezel for each drive
    hull(drive, [p + X * dx for p, dx in [(q, 0.0) for q in SHAPE.skin(-9.6, 0.05)] +
                 [(q, -0.4) for q in SHAPE.skin(-9.6, 0.4)]], "Matte")

    k.engine_section(drive, -9.9, -7.9, 2.65, 1.95, rng)
    gear = s.shells("Gear")
    k.flank_gear(gear, SHAPE, 4, -6.8, 1.2, 0.5, rng, 0.8)
    k.flank_gear(gear, SHAPE, 6, -6.8, 1.2, 0.5, rng, 0.8)
    k.flank_gear(gear, SHAPE, 3, -7.0, -4.2, 0.82, rng, 0.7)
    k.flank_gear(gear, SHAPE, 7, -7.0, -4.2, 0.18, rng, 0.7)

    canopy = s.shells("Canopy")
    k.canopy(canopy, [(1.4, 0.72, 0.6, 0.35, 0.3, 2.45), (3.2, 1.08, 1.02, 0.55, 0.55, 2.35),
                      (5.4, 1.02, 0.98, 0.5, 0.5, 2.1), (8.7, 0.34, 0.34, 0.18, 0.18, 1.45)])

    root = DECK(ARRAY_X) - SINK
    s.arrays_of((90, 270), ARRAY_X, root, n=ARRAY_N, h=1.1, a=0.2, b=1.6, mast=0.14, lift=LIFT,
                lift_share=LIFT_SHARE)
    for side, name, front in ((1, "Ridge", 1.7), (-1, "Keel", 0.6)):
        r = s.shells(name)
        k.recess(r, side, DECK, -9.3, *RECESS, front, root - FLOOR, RIM)
        # the bearing on the floor the spindle of the box slides and turns in
        c.turntable(r, 90 if side > 0 else 270, ARRAY_X, root - FLOOR + 0.2, 0.2, 0.8, radius=0.75)

    blocks = s.shells("Thrusters")
    for x, end in ((-7.4, -1), (9.6, 1)):
        for i in (0, 2, 4, 6):
            k.thruster(s, blocks, SHAPE, i, x, end, 0.46, lift=0.55)

    port(s)

    # the guns fire ahead: one on the upper port shoulder, one on the lower
    # starboard shoulder, so that each half of the view ahead has one
    for name, angle in (("port", 30.0), ("starboard", 210.0)):
        guns.plinth(s, name, GUN_X, angle, GUN_SCALE, height=0.34, forward_limit=90.0)

    names = s.shells("Names")
    for i in (3, 7):
        c.name_plate(names, SHAPE, i, 0.15, "SWIFT", 0.92, 0.13)
    m, width = SHAPE.facet(3, -7.0, -5.0)
    c.words(names, m @ Matrix.Translation((0, 0, 0.1)), "SW-12", 0.1, width / 2 - 0.22, 0.44, "HullDark", 0.03)
    return s
