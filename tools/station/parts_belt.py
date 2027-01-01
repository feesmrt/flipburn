"""Parts of the belt stations: the tank farm and painted quay of Ceres Port, the
elbows, patched modules and unfinished frame of Vesta Post.

Same conventions as `parts`: metres, local coordinates, the port "root" towards -X.
"""
import math

from mathutils import Matrix, Vector

import details as d
import geo
from kit import Part, axis
from parts import FACES, _turn, module

X, Y, Z = geo.X, geo.Y, geo.Z
UPRIGHT = Matrix.Rotation(-math.pi / 2, 4, "Y")  # lathe axis along +Z


def _arc(radius, lift, a0, a1, steps):
    """Profile points of a sphere between the latitudes a0 and a1 (degrees), `lift` off its skin."""
    r = radius + lift
    return [(r * math.sin(math.radians(a)), r * math.cos(math.radians(a)))
            for a in (a0 + (a1 - a0) * k / steps for k in range(steps + 1))]


def tank_farm(radius=15.0, cols=3, rows=2, neck=9.0):
    """Wall of spherical water tanks on a rack: `cols` along local Y, `rows` along Z,
    all with their centres `neck` + `radius` out. Side ports "+y" and "-y" for wings."""
    p = Part()
    pitch = radius * 2 + 2.0
    centre = neck + radius
    half_y, half_z = cols * pitch / 2, rows * pitch / 2
    ys = [(c - (cols - 1) / 2) * pitch for c in range(cols)]
    zs = [(r - (rows - 1) / 2) * pitch for r in range(rows)]

    def sphere(t, rnd):
        profile = [(x, max(r, 0.0)) for x, r in _arc(radius, 0.0, -90, 90, 14)]
        profile[0], profile[-1] = (-radius, 0.0), (radius, 0.0)
        geo.lathe(t, profile, 28, "Hull", UPRIGHT)
        # painted equator belt and polar caps, each a shell of its own just over the skin
        for a0, a1 in ((-19, 19), (52, 72), (-72, -52)):
            geo.lathe(t, _arc(radius, 0.18, a0, a1, 4) + _arc(radius, -0.4, a0, a1, 4)[::-1], 28, "Paint", UPRIGHT,
                      closed=True)
        for a in (-19, 19):
            geo.lathe(t, _arc(radius, 0.35, a - 1.5, a + 1.5, 1) + _arc(radius, -0.2, a - 1.5, a + 1.5, 1)[::-1], 28,
                      "Metal", UPRIGHT, closed=True)
        for s in (-1, 1):
            geo.cylinder(t, (0, 0, s * (radius - 0.4)), (0, 0, s * (radius + 0.5)), 2.4, "HullDark", 12, 0.3)
        d.lamp(t, (0, 0, radius + 0.5), "LampRed", 0.4)

    def rack(t, rnd):
        d.flange(t, 0.0, 4.0, 1)
        d.lattice(t, 0.8, neck - 0.6, 3.0, 3.0, 4.0, 0.42, 0.22)
        back = neck - 1.0
        # the frame behind the spheres
        for z in [-half_z, 0.0, half_z]:
            d.beam(t, (back, -half_y, z), (back, half_y, z), 0.55, "Metal", 8)
        for k in range(cols + 1):
            y = -half_y + k * pitch
            d.beam(t, (back, y, -half_z), (back, y, half_z), 0.55, "Metal", 8)
            d.beam(t, (back, y, 0.0), (centre, y, 0.0), 0.5, "Metal", 8)
            d.box(t, (back, y, 0.0), (1.6, 2.0, 2.0), "HullDark", 0.4)
        for y in ys:
            for z in zs:
                d.beam(t, (back, y, z), (neck + 0.6, y, z), 1.4, "HullDark", 10)
        for y in (-half_y, half_y):
            for z in (-half_z, half_z):
                d.beam(t, (0.8, 0, 0), (back, y, z), 0.34, "Accent", 6)
                d.lamp(t, (back, y, z), "Lamp", 0.5, (1, 0, 0))
        d.pipes(t, 0.8, back, (0, -1.0, 0), 3, 0.4, 1.0)
        # a girder between the two rows, out to the wing mounts
        for s in (-1, 1):
            d.beam(t, (centre, -half_y - 0.2, 0), (centre, -half_y + 0.2, 0), 0.4)
            d.box(t, (centre, s * (half_y + 0.4), 0), (3.6, 1.2, 3.6), "HullDark", 0.3)
        d.beam(t, (centre, -half_y, 0), (centre, half_y, 0), 0.6, "Metal", 8)

    for y in ys:
        for z in zs:
            p.piece(f"farm_sphere_{radius}", sphere, Matrix.Translation((centre, y, z)))
    p.piece(f"farm_rack_{radius}_{cols}_{rows}_{neck}", rack)
    p.port("root", (0, 0, 0), "-x", up=(0, 0, 1))
    for name, s in (("+y", 1), ("-y", -1)):
        p.port(name, (centre, s * (half_y + 1.0), 0), name, "S", up=(0, 0, 1))
    return p


def quay(length, radius, mounts, boards=(), floods=0.0):
    """Wide pier: a pressure module with two painted strakes on each long side."""
    p = module(length, radius, 0.75, mounts, boards, floods)
    ap = d.apothem(radius)

    def strakes(t, rnd):
        for face in (225, 315, 45, 135):
            m = _turn(face)
            for x0 in range(3, int(length) - 6, 12):
                d.box(t, (x0 + 5.6, ap + 0.25, 0), (10.8, 0.4, radius * 0.4), "Paint", 0.12, m)
        # broad painted belts at both ends
        for x in (4.6, length - 4.6):
            geo.band(t, x - 2.0, x + 2.0, radius - 0.4, radius + 0.45, "Paint", 8,
                     Matrix.Rotation(math.radians(22.5), 4, "X"))

    p.piece(f"quay_strakes_{length}_{radius}", strakes)
    return p


def elbow(angle=30.0, radius=4.5):
    """Bent connector: "end" points `angle` degrees from +X towards +Y."""
    p = Part()
    a = math.radians(angle)
    bend = Vector((6.0, 0, 0))
    out = Vector((math.cos(a), math.sin(a), 0))
    end = bend + out * 6.0

    def build(t, rnd):
        d.flange(t, 0.0, min(3.9, radius * 0.85), 1)
        geo.cylinder(t, (0.7, 0, 0), bend, radius * 0.82, "HullDark", 12, 0.3)
        geo.lathe(t, [(-radius, 0), (-radius * 0.7, radius * 0.72), (0, radius), (radius * 0.7, radius * 0.72),
                      (radius, 0)], 12, "Tank", Matrix.Translation(bend))
        geo.cylinder(t, bend, end - out * 0.7, radius * 0.82, "HullDark", 12, 0.3)
        m = geo.along(end, out)
        geo.lathe(t, [(0.0, 0), (0.0, radius * 0.8), (-0.75, radius * 0.86), (-0.9, radius * 0.7), (-0.9, 0)], 16,
                  "Metal", m)
        for k, x in enumerate((2.6, 4.4)):
            geo.ring(t, x, radius * 0.86, 0.22, "Paint" if k else "Metal", 16, 6)

    p.piece(f"elbow_{angle}_{radius}", build)
    p.port("root", (0, 0, 0), "-x")
    p.port("end", end, out, up=(0, 0, 1))
    return p


def shack(length, radius, seed, mounts=(), boards=(), windows=0.4):
    """Pressure module of a trading post: patched with plates of different colours."""
    p = module(length, radius, windows, mounts, boards)
    ap = d.apothem(radius)
    taken = [x for x, _, _ in mounts] + [x for x, _, _, _ in boards]
    reach = 13.0 if boards else 6.0
    sides = [face for _, face, _ in mounts] + [face for _, face, _, _ in boards]

    def patches(t, rnd):
        # a wide band of faded yellow, then patches wherever there is room
        x = 3.0 + (seed * 7) % 5
        geo.band(t, x, x + 5.5, radius - 0.4, radius + 0.35, "Paint", 8, Matrix.Rotation(math.radians(22.5), 4, "X"))
        for _ in range(int(length // 4)):
            x = rnd.uniform(4.0, length - 4.0)
            face = rnd.choice(("+y", "+z", "-y", "-z"))
            w, h = rnd.uniform(2.0, 4.5), rnd.uniform(1.4, radius * 0.6)
            if any(abs(x - q) < reach and face in sides for q in taken):
                continue
            material = rnd.choice(("Paint", "Paint", "Accent", "HullDark", "Tank"))
            m = _turn(FACES[face] + rnd.uniform(-7, 7))
            d.box(t, (x, ap + 0.3 + rnd.random() * 0.12, 0), (w, 0.25, h), material, 0.08, m)
        # a vent pipe that someone added later
        m = _turn(45 + 90 * (seed % 4))
        d.beam(t, m @ Vector((2.0, radius - 0.2, 0)), m @ Vector((length * 0.55, radius + 0.7, 0)), 0.35, "Accent", 8)

    p.piece(f"shack_patches_{length}_{radius}_{seed}_" + "_".join(f"{x}{f}" for x, f, _ in mounts), patches)
    return p


def skeleton(length=34.0, half=8.0):
    """A frame that was never finished: ribs and longerons, plated only near the root."""
    p = Part()

    def build(t, rnd):
        d.flange(t, 0.0, 4.0, 1)
        corners = [(-half, -half), (half, -half), (half, half), (-half, half)]
        for y, z in corners:
            d.beam(t, (0.9, 0, 0), (4.0, y, z), 0.4, "Metal", 8)
        # the four longerons end at different places
        for (y, z), end in zip(corners, (length, length * 0.82, length * 0.6, length * 0.93)):
            d.beam(t, (4.0, y, z), (end, y, z), 0.34, "Metal", 8)
        n = int((length - 4.0) // 7.0)
        for k in range(n + 1):
            x = 4.0 + 7.0 * k
            for i, (y, z) in enumerate(corners):
                if k >= n - 1 and i in (1, 2):
                    continue
                v, w = corners[(i + 1) % 4]
                d.beam(t, (x, y, z), (x, v, w), 0.24, "Accent" if k % 2 else "Metal")
            d.beam(t, (x, -half, -half), (x + (7.0 if k < n - 1 else 0.0), half, -half), 0.14)
        # a few plates
        for k, (face, x, w) in enumerate((("+y", 7.5, 6.4), ("+y", 14.5, 6.4), ("-z", 7.5, 6.4), ("-z", 21.5, 6.4),
                                          ("+z", 7.5, 4.0), ("-y", 14.5, 5.0))):
            m = _turn(FACES[face])
            d.box(t, (x, half + 0.15, (-1) ** k * 2.4), (w, 0.3, half), "Paint" if k % 3 == 1 else "HullDark", 0.08, m)
        # a work lamp and two crates left inside
        d.lamp(t, (4.0, 0, half), "Lamp", 0.7)
        d.beam(t, (4.0, -half, half), (4.0, half, half), 0.24)
        for x, y, material, turn in ((13.0, -3.0, "Paint", 14), (19.0, 2.5, "Tank", -23)):
            d.box(t, (x, y, -half + 2.0), (6.0, 3.2, 3.2), material, 0.25,
                  Matrix.Translation((x, y, 0)) @ Matrix.Rotation(math.radians(turn), 4, "Z")
                  @ Matrix.Translation((-x, -y, 0)))
            d.beam(t, (x, -half, -half), (x, y, -half + 0.6), 0.14)

    p.piece(f"skeleton_{length}_{half}", build)
    p.port("root", (0, 0, 0), "-x", up=(0, 0, 1))
    return p
