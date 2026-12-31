"""The "Albatross", about 180 m: freighter.

From the stern: four drives behind one shadow shield, four tanks, a long spine
that carries rows of containers in clamps on its four sides (two abreast, some
places empty), four arrays stowed in the free corners, the docking trunk on the
-Y side amidships, a crane on rails on top and a heavy crew module at the bow.
"""
import math

from mathutils import Matrix, Vector

import common as c
import guns
from common import Faceted
from geo import (X, Y, Z, box, cylinder, frame_matrix, hull, lathe, loft, panel, pipe, plate, pol, polygon, radial,
                 ring)

CLOSE = ((14.0, -7.0, 4.0), 24.0, (0.55, -0.75, 0.5))

HATCH_X, HATCH_Y = -5.8, -14.0
ROWS = [-40.6 + 11.6 * k for k in range(8)]
FRAMES = [-46.4 + 11.6 * k for k in range(9)]
BOX_L, BOX_W, BOX_T = 10.6, 4.6, 4.6
OUT = 5.1          # inner face of the containers from the axis
ARRAY_ROOT = 10.5  # underside of the array boxes from the axis: they turn past the containers
TEXTURES = {"Rumpf": 4096, "Technik": 4096, "Fracht": 2048, "Segel": 2048}
ATLASES = {
    "Rumpf": ("Head", "Bridge", "Nose", "Trunk", "Airlock", "Crane", "Names", "GunMounts"),
    "Technik": ("Spine", "Drive", "Shield", "Tanks", "Thrusters", "Seats"),
}
SYMMETRY = {"Drive": (90.0, 0.0), "Thrusters": (90.0, 0.0), "Shield": (90.0, 0.0)}

HEAD = Faceted([(50.0, 4.6, 4.6, 2.0, 2.0, 0.0), (56.0, 8.4, 8.8, 4.0, 4.2, 0.0), (74.0, 8.4, 8.8, 4.0, 4.2, 0.0),
                (83.0, 6.4, 6.0, 3.0, 2.8, -0.6), (89.0, 3.6, 2.8, 1.6, 1.2, -1.2)])
BRIDGE = Faceted([(58.0, 3.4, 1.2, 1.4, 0.6, 9.2), (61.0, 4.2, 2.2, 1.8, 1.0, 9.8), (70.0, 4.2, 2.2, 1.8, 1.0, 9.8),
                  (75.5, 2.6, 0.9, 1.0, 0.4, 8.6)])


def container(colour, trim):
    """One freight container: length along X, the outer face towards +Z."""
    def make(t):
        l, w, h = BOX_L / 2, BOX_W / 2, BOX_T / 2
        box(t, (0, 0, 0), (BOX_L - 0.2, BOX_W - 0.24, BOX_T - 0.24), colour, 0.16)
        for k in range(9):
            x = -l + 1.1 + k * (BOX_L - 2.2) / 8
            box(t, (x, 0, 0), (0.34, BOX_W - 0.08, BOX_T - 0.08), colour)
        for sx in (-1, 1):
            box(t, (sx * (l - 0.2), 0, 0), (0.42, BOX_W, BOX_T), trim, 0.08)
            for sy in (-1, 1):
                for sz in (-1, 1):
                    box(t, (sx * (l - 0.22), sy * (w - 0.2), sz * (h - 0.2)), (0.48, 0.44, 0.44), "Metal")
            # doors with locking rods on the ends
            for y in (-w * 0.5, w * 0.5):
                box(t, (sx * (l + 0.03), y, 0), (0.08, w * 0.86, BOX_T - 0.8), colour)
                cylinder(t, (sx * (l + 0.12), y, -h + 0.5), (sx * (l + 0.12), y, h - 0.5), 0.055, "Metal", 4)
        for sy in (-1, 1):
            for sz in (-1, 1):
                box(t, (0, sy * (w - 0.1), sz * (h - 0.1)), (BOX_L - 0.6, 0.2, 0.2), "Metal")
        box(t, (-l * 0.45, 0, h - 0.01), (1.9, 1.5, 0.08), "Accent" if colour != "Accent" else "HullDark", 0.02)
        box(t, (l * 0.4, 0.5, h - 0.02), (1.2, 0.8, 0.14), "Metal", 0.03)
    return make


def face_matrix(x, angle, across, radius):
    """Frame of a place on the spine: Z outwards at `angle`, `across` sideways."""
    e, q = radial(angle), radial(angle + 90)
    return frame_matrix(Vector((x, 0, 0)) + e * radius + q * across, X.copy(), e.cross(X), e)


def spine(s, rng):
    t = s.shells("Spine")
    half = 3.0
    corners = [(half, half), (-half, half), (-half, -half), (half, -half)]
    lathe(t, [(-68.0, 0.0), (-68.0, 1.7), (52.0, 1.7), (52.0, 0.0)], 16, "HullDark")
    for y, z in corners:
        cylinder(t, (-68, y, z), (52, y, z), 0.45, "Metal", 10)
    stations = [-67.0 + 5.8 * k for k in range(21)]
    for n, x in enumerate(stations):
        for i in range(4):
            a, b = corners[i], corners[(i + 1) % 4]
            cylinder(t, (x, *a), (x, *b), 0.2, "Metal", 6)
            if n + 1 < len(stations):
                p, q = (a, b) if (n + i) % 2 else (b, a)
                cylinder(t, (x, *p), (stations[n + 1], *q), 0.13, "Metal", 5)
            box(t, (x, *a), (1.1, 1.15, 1.15), "HullDark", 0.2)
    for w, r, d, material in ((35, 2.45, 0.34, "Metal"), (60, 2.5, 0.2, "Accent"), (140, 2.4, 0.36, "Metal"),
                              (215, 2.45, 0.18, "HullDark"), (305, 2.45, 0.3, "Metal")):
        pipe(t, [pol(-68.0, 1.2, w), pol(-66.0, r, w), pol(50.0, r, w), pol(52.0, 1.2, w)], d, material, 8)
        for k in range(20):
            x = -63.0 + k * 5.8
            cylinder(t, pol(x - 0.16, r, w), pol(x + 0.16, r, w), d + 0.08, "HullDark", 8, 0.03)
    # clamp frames between the container rows
    for n, x in enumerate(FRAMES):
        for angle in (0, 90, 180, 270):
            e, q = radial(angle), radial(angle + 90)

            def p(dx, r, a):
                return Vector((x + dx, 0, 0)) + e * r + q * a

            box(t, (0, 0, 0), (0.75, 9.9, 0.55), "Hull" if n % 3 else "Accent", 0.1,
                frame_matrix(p(0, OUT - 0.55, 0), X, q, e))
            for a in (-4.75, 0.0, 4.75):
                # clamp posts with jaws over the container ends
                box(t, (0, 0, 0), (0.45, 0.4, 1.9), "Metal", 0.08, frame_matrix(p(0, OUT + 0.55, a), X, q, e))
                box(t, (0, 0, 0), (1.3, 0.55, 0.3), "HullDark", 0.08, frame_matrix(p(0, OUT + 1.45, a), X, q, e))
            for a in (-2.6, 2.6):
                cylinder(t, p(0, half, a * 0.9), p(0, OUT - 0.6, a), 0.22, "Metal", 8)
                cylinder(t, p(0, half, a * 0.2), p(0, OUT - 0.6, a), 0.14, "Metal", 6)
            cylinder(t, p(0.1, OUT - 0.8, -3.6), p(0.1, OUT - 0.8, -1.6), 0.24, "HullDark", 8, 0.05)


def cargo(s, rng):
    kinds = {"boxPale": ("Hull", "HullDark"), "boxOchre": ("Accent", "HullDark"), "boxDark": ("HullDark", "Metal"),
             "boxGrey": ("Tank", "HullDark")}
    for key, (colour, trim) in kinds.items():
        s.mesh(key, container(colour, trim))
    empty = {(3, 180, -1), (3, 180, 1), (1, 90, 1), (6, 90, -1), (6, 90, 1), (5, 270, -1), (0, 0, 1), (7, 180, -1),
             (2, 180, 1), (4, 0, -1), (4, 0, 1), (1, 270, 1)}
    for row, x in enumerate(ROWS):
        for angle in (0, 90, 180, 270):
            colour = rng.choice(["boxPale", "boxPale", "boxOchre", "boxDark", "boxGrey"])
            for side in (-1, 1):
                if (row, angle, side) in empty:
                    continue
                if rng.random() < 0.35:
                    colour = rng.choice(["boxPale", "boxOchre", "boxDark", "boxGrey", "boxPale"])
                s.instance(colour, face_matrix(x, angle, side * 2.42, OUT + BOX_T / 2))


def stern(s, rng):
    t = s.shells("Drive")
    for cy in (-6.3, 6.3):
        for cz in (-6.3, 6.3):
            c.engine(t, s, -90.0, cy, cz, 5.1, 20.5, struts=6, fine=0.5)
            c.radiator_drum(t, -78.0, -74.0, 2.9, 5.0, fins=6, cy=cy, cz=cz)
    shield = s.shells("Shield")
    c.shield(shield, -69.8, 13.6, sides=8, thick=3.2)
    frame = s.shells("Tanks")
    for angle in (45, 135, 225, 315):
        p = pol(0, 7.0, angle)
        c.tank(frame, -65.0, -49.5, p.y, p.z, 4.3, bands=4)
        for x in (-61.0, -53.5):
            cylinder(frame, pol(x, 2.0, angle), pol(x, 3.2, angle), 0.9, "Metal", 12, 0.1)
            geo_w = frame_matrix(pol(x, 11.25, angle), X, radial(angle + 90), radial(angle))
            box(frame, (0, 0, 0), (1.6, 2.6, 0.5), "HullDark", 0.12, geo_w)
    for angle in (0, 90, 180, 270):
        e = radial(angle)
        for x0, x1, material in ((-66.0, -58.5, "Hull"), (-56.8, -49.0, "HullDark")):
            m = frame_matrix(pol(0, 8.6, angle), X, radial(angle + 90), e)
            hull(frame, [(x, y, z) for x, y, z in ((x0, -2.0, -0.5), (x0, 2.0, -0.5), (x1, -2.0, -0.5), (x1, 2.0, -0.5),
                                                    (x0 + 0.8, -1.5, 0.5), (x0 + 0.8, 1.5, 0.5),
                                                    (x1 - 0.8, -1.5, 0.5), (x1 - 0.8, 1.5, 0.5))], material, m)
            for k in range(3):
                c.fitting(frame, m @ Matrix.Translation((x0 + 1.9 + k * 1.9, 0, 0.5)), rng, 0.8)
        cylinder(frame, pol(-67.0, 8.4, angle), pol(-48.0, 8.4, angle), 0.35, "Metal", 8)
        for x in (-66.8, -48.4):
            cylinder(frame, pol(x, 3.0, angle), pol(x, 8.4, angle), 0.4, "Metal", 8)
    for x in (-67.2, -47.8):
        for k in range(12):
            cylinder(frame, pol(x, 9.6, k * 30), pol(x, 9.6, k * 30 + 30), 0.34, "Metal", 8)


def head(s, rng):
    t = s.shells("Head")
    HEAD.build(t, [50.5, 56.0, 60.6, 65.2, 69.8, 74.4, 78.8, 83.2, 87.0], rng,
               ("LLDLLDLL", "DLLDLLDL", "LLLDDLLD", "LDLLLLDL", "DDLDDLDD", "DDDLDDDL", "DLDDLDDD", "LLDLLDLL"),
               thick=1.0, stripes={(3, 6), (7, 6), (2, 1), (0, 1)})
    for i, x in ((3, 77.0), (7, 77.0), (2, 77.0), (0, 77.0), (2, 63.0), (0, 63.0), (4, 72.0), (6, 72.0)):
        HEAD.windows(t, i, x, rng)
    for i, x0, x1, n in ((1, 50.8, 55.8, 2), (2, 66.0, 74.0, 6), (0, 66.0, 74.0, 6), (4, 57.0, 70.0, 5),
                         (6, 57.0, 70.0, 5), (5, 57.0, 74.0, 8), (4, 75.0, 82.0, 3), (6, 75.0, 82.0, 3)):
        HEAD.details(t, i, x0, x1, rng, n, rise=0.3, size=1.0)
    for i in (1, 3, 5, 7):
        panel(t, HEAD.skin, i, (57.0, 73.0), (57.0, 73.0), "Window", 0.01, 0.02, 0.12, 0.6, 0.01, 1, HEAD.kinks)
    deck = s.shells("Bridge")
    BRIDGE.build(deck, [58.3, 62.0, 66.0, 70.0, 75.0], rng,
                 ("LLDL", "LLLL", "LDLL", "DDDD", "DDDD", "DDDD", "DDDD", "DLLD"), thick=0.6)
    for i, x in ((3, 68.0), (2, 68.0), (7, 68.0), (0, 68.0), (1, 72.5), (2, 72.5), (0, 72.5)):
        BRIDGE.windows(deck, i, x, rng, size=0.8, lit=0.7)
    for x, y in ((63.0, -1.5), (63.0, 1.5), (60.5, 0.0)):
        cylinder(deck, (x, y, 11.5), (x, y, 14.0 if y < 0 else 13.0), 0.09, "Metal", 6)
        box(deck, (x, y, 11.9), (0.5, 0.5, 0.5), "HullDark", 0.1)
    # bow: bumper frame and sensor windows
    nose = s.shells("Nose")
    for dy in (-1, 1):
        box(nose, (89.2, dy * 1.9, -1.2), (1.2, 1.6, 2.6), "Metal", 0.3)
        box(nose, (89.85, dy * 1.9, -1.2), (0.16, 1.0, 0.5), "Window", 0.04)
    box(nose, (89.0, 0, -1.2), (1.0, 2.6, 0.7), "Accent", 0.15)


def trunk(s, rng):
    """The docking trunk from the spine to the hatch."""
    t = s.shells("Trunk")
    x, y1 = HATCH_X, HATCH_Y + 3.0
    m = frame_matrix(Vector((x, -2.6, 0)), -Y, X.copy(), Z.copy())
    length = -2.6 - y1
    lathe(t, [(0.0, 0.0), (0.0, 2.7), (length, 2.7), (length, 0.0)], 8, "HullDark", m, math.pi / 8)

    def skin(d):
        return [Vector((d, p.y, p.z)) for p in polygon(0, 3.0, 8, 22.5)]

    for d0, d1 in ((0.6, 3.2), (3.6, length - 0.3)):
        for i in range(8):
            a, b = skin(d0), skin(d1)
            j = (i + 1) % 8
            pts = [a[i].lerp(a[j], 0.06), a[i].lerp(a[j], 0.94), b[i].lerp(b[j], 0.06), b[i].lerp(b[j], 0.94)]
            hull(t, [p for q in pts for p in (q, Vector((q.x, q.y * 0.85, q.z * 0.85)))],
                 "Hull" if i % 2 else "Metal", m)
    for d in (0.35, 3.4, length - 0.05):
        geo_ring = [(d - 0.25, 3.05), (d - 0.25, 3.35), (d + 0.25, 3.35), (d + 0.25, 3.05)]
        lathe(t, geo_ring, 24, "Metal", m, closed=True)
    for k in range(6):
        w = math.radians(60 * k + 15)
        pipe(t, [m @ Vector((0.2, 3.3 * math.cos(w), 3.3 * math.sin(w))),
                 m @ Vector((length, 3.3 * math.cos(w), 3.3 * math.sin(w)))], 0.18, "Accent" if k % 3 == 0 else "Metal", 8)
    for sx in (-1, 1):
        for sz in (-1, 1):
            cylinder(t, (x + sx * 4.8, -3.0, sz * 2.8), (x + sx * 1.8, y1 + 0.6, sz * 2.3), 0.28, "Metal", 8)


def crane(s, rng):
    """Two rails on top and a carriage with a folded arm."""
    t = s.shells("Crane")
    z = OUT + BOX_T + 1.0
    for y in (-2.6, 2.6):
        box(t, (0.2, y, z), (96.0, 0.5, 0.45), "Metal", 0.08)
        box(t, (0.2, y, z + 0.27), (96.0, 0.22, 0.12), "HullDark", 0.02)
        for k in range(120):
            box(t, (-47.0 + k * 0.8, y, z - 0.3), (0.18, 0.4, 0.2), "HullDark", 0.03) if k % 2 == 0 else None
        for x in FRAMES:
            cylinder(t, (x, y, OUT - 0.4), (x, y * 1.02, z), 0.24, "Metal", 8)
            box(t, (x, y, z - 0.45), (0.9, 0.8, 0.5), "HullDark", 0.12)
    for x in FRAMES:
        cylinder(t, (x, -2.6, z - 0.15), (x, 2.6, z - 0.15), 0.18, "Metal", 6)
    x = 23.2
    box(t, (x, 0, z + 0.85), (5.0, 6.6, 0.9), "Accent", 0.25)
    for sx in (-1.9, 1.9):
        for y in (-2.6, 2.6):
            box(t, (x + sx, y, z + 0.38), (1.0, 0.9, 0.55), "HullDark", 0.15)
    cylinder(t, (x, 0, z + 1.2), (x, 0, z + 2.3), 1.5, "Metal", 20, 0.15)
    box(t, (x + 1.6, -2.1, z + 1.9), (2.2, 1.8, 1.4), "Hull", 0.3)
    box(t, (x + 2.75, -2.1, z + 2.1), (0.12, 1.2, 0.5), "Window", 0.03)
    # arm: shoulder, two booms folded back, wrist and grab
    joints = [Vector((x, 0.4, z + 2.8)), Vector((x - 13.0, 0.4, z + 5.6)), Vector((x + 0.5, -0.4, z + 4.2)),
              Vector((x + 3.0, -0.4, z + 2.7))]
    for k, (a, b) in enumerate(zip(joints, joints[1:])):
        d = (b - a).normalized()
        for off in (-0.45, 0.45):
            cylinder(t, a + Y * off, b + Y * off, 0.3, "Hull" if k == 0 else "Metal", 10, 0.06)
        for i in range(1, int((b - a).length / 1.6)):
            p = a + d * (i * 1.6)
            box(t, p, (0.3, 1.0, 0.3), "HullDark", 0.05)
        cylinder(t, a.lerp(b, 0.05) - Z * 0.55, a.lerp(b, 0.42) - Z * 0.25, 0.17, "Metal", 8)
        cylinder(t, a.lerp(b, 0.05) - Z * 0.55, a.lerp(b, 0.25) - Z * 0.4, 0.26, "HullDark", 8, 0.04)
    for p in joints:
        cylinder(t, p - Y * 0.95, p + Y * 0.95, 0.6, "HullDark", 16, 0.12)
        cylinder(t, p - Y * 1.05, p + Y * 1.05, 0.25, "Accent", 10, 0.04)
    g = joints[-1]
    box(t, g + Vector((0.8, 0, -0.2)), (1.4, 2.8, 0.6), "Metal", 0.15)
    for y in (-1.3, 1.3):
        for sx in (0.3, 1.3):
            pipe(t, [g + Vector((sx, y, -0.3)), g + Vector((sx, y * 1.25, -1.0)), g + Vector((sx, y * 0.9, -1.5))],
                 0.14, "HullDark", 6, rounded=False)


# the six guns: name, station, angle from +Y towards +Z, scale, forward limit
GUN_HEIGHT = 0.9
MOUNTS = (("dorsal", 78.6, 90.0, 1.0, None), ("ventral", 64.0, 270.0, 1.0, None),
          ("starboard", 79.0, 180.0, 1.0, None), ("port", 79.0, 0.0, 1.0, None),
          ("dorsal aft", -57.0, 90.0, 1.0, None), ("ventral aft", -57.0, 270.0, 1.0, None))


def build():
    s = c.Ship("albatross", hatch=(HATCH_X, HATCH_Y, 0.0), stern=-90.0, nose=90.0, drive_x=-90.0)
    rng = s.rng
    spine(s, rng)
    cargo(s, rng)
    stern(s, rng)
    head(s, rng)
    trunk(s, rng)
    crane(s, rng)
    c.hatch(s)

    thrusters = s.shells("Thrusters")
    for x, r, end, r_in, sweep in ((-54.5, 14.6, -1, 10.5, 2.2), (69.0, 14.6, 1, 9.6, 2.8)):
        for angle in (45, 135, 225, 315):
            c.thruster(s, thrusters, x, r, angle, end, 1.15)
            c.outrigger(thrusters, x, r_in, r - 0.9, angle, width=1.4, sweep=sweep)

    s.arrays_of((45, 135, 225, 315), HATCH_X, ARRAY_ROOT, n=20, h=2.4, a=0.36, b=4.5, mast=0.34)
    seats = s.shells("Seats")
    for angle in (45, 135, 225, 315):
        # two posts in the gaps between the container rows carry a beam in the free
        # corner, the turntable stands on its middle
        for dx in (-5.8, 5.8):
            x = HATCH_X + dx
            cylinder(seats, pol(x, 4.0, angle), pol(x, ARRAY_ROOT - 0.6, angle), 0.42, "Metal", 10)
        box(seats, (0, 0, 0), (12.6, 1.3, 0.4), "Hull", 0.12,
            frame_matrix(pol(HATCH_X, ARRAY_ROOT - 0.56, angle), X, radial(angle + 90), radial(angle)))
        c.turntable(seats, angle, HATCH_X, ARRAY_ROOT, 0.38, 1.45, radius=1.1)

    for name, x, angle, scale, limit in MOUNTS:
        guns.plinth(s, name, x, angle, scale, height=GUN_HEIGHT + (1.3 if name == "dorsal" else 0.0), forward_limit=limit)

    names = s.shells("Names")
    c.name_plate(names, HEAD, 3, 54.0, "ALBATROSS", 2.5, 0.55)
    c.name_plate(names, HEAD, 7, 54.0, "ALBATROSS", 2.5, 0.55)
    m, width = HEAD.facet(2, 56.5, 62.0)
    m2, width = HEAD.facet(4, 56.5, 62.0)
    c.words(names, m2 @ Matrix.Translation((0, 0, 0.3)), "AL-21", 0.3, width / 2 - 0.9, 1.8, "Accent", 0.06)
    return s
