"""The parts of the kit. Each function takes a few dimensions and returns a
`Part` with pieces and ports. Equal dimensions give the same meshes.

Metres, local coordinates of the part; see `kit` for the port convention.
"""
import math

from mathutils import Matrix, Vector

import details as d
import geo
from kit import Part, axis

X, Y, Z = geo.X, geo.Y, geo.Z
FACES = {"+y": 0, "+z": 90, "-y": 180, "-z": 270}


def _turn(deg):
    """Rotation about the X axis by `deg` degrees."""
    return Matrix.Rotation(math.radians(deg), 4, "X")


def node(radius=9.0, length=16.0):
    """Node: six hull ports."""
    p = Part()
    half, ap = length / 2, d.apothem(radius)

    def build(t, rnd):
        d.hull(t, rnd, -half + 0.8, half - 0.8, radius, windows=0.5, deck=4.6, stripe=False,
               keep={(1, 0), (1, 2), (1, 4), (1, 6)})
        for s in (-1, 1):
            d.flange(t, s * half, 4.0, -s)
            geo.lathe(t, [(s * (half - 1.7), 0), (s * (half - 1.7), radius * 0.82), (s * (half - 0.7), radius * 0.6),
                         (s * (half - 0.7), 0)], 8, "HullDark", phase=math.radians(22.5))
        for face in FACES.values():
            m = _turn(face)
            geo.cylinder(t, m @ Vector((0, ap - 1.0, 0)), m @ Vector((0, ap + 0.55, 0)), 4.3, "HullDark", 16, 0.2)
            geo.cylinder(t, m @ Vector((0, ap + 0.5, 0)), m @ Vector((0, ap + 1.0, 0)), 3.9, "Metal", 16, 0.15)
            for k in range(8):
                w = math.pi * k / 4
                q = Vector((3.55 * math.cos(w), 0, 3.55 * math.sin(w)))
                geo.cylinder(t, m @ (q + Y * (ap + 0.4)), m @ (q + Y * (ap + 1.15)), 0.22, "Accent", 6)

    p.piece(f"node_{radius}_{length}", build)
    p.port("root", (-half, 0, 0), "-x")
    p.port("+x", (half, 0, 0), "+x")
    for name, face in FACES.items():
        p.port(name, axis(name) * (ap + 1.0), name, up=(1, 0, 0))
    return p


def module(length=30.0, radius=6.0, windows=0.55, mounts=(), boards=(), floods=0.0):
    """Pressure module: connecting tube, habitat cylinder or docking tower, depending
    on dimensions and side mounts `mounts` = (x, side, size). `boards` = (x, side,
    text, letter height) are flat boards; `floods` > 0 puts two floodlights on each
    large mount, aimed at the point that far in front of it."""
    p = Part()
    ap = d.apothem(radius)

    def build(t, rnd):
        d.hull(t, rnd, 0.8, length - 0.8, radius, windows=windows)
        d.flange(t, 0.0, min(4.0, radius * 0.85), 1)
        d.flange(t, length, min(4.0, radius * 0.85), -1)
        d.pipes(t, 1.0, length - 1.0, (0, -1.0, ap + 0.3), 3, 0.2, 0.6)
        for x, face, size in mounts:
            m = _turn(FACES[face])
            r = 4.0 if size == "L" else 1.6
            geo.cylinder(t, m @ Vector((x, ap - 1.2, 0)), m @ Vector((x, ap + 0.7, 0)), r * 1.08, "HullDark", 16, 0.2)
            geo.cylinder(t, m @ Vector((x, ap + 0.6, 0)), m @ Vector((x, ap + 1.2, 0)), r * 0.95, "Metal", 16, 0.15)
            for s in (-1, 1):
                d.lamp(t, m @ Vector((x + s * (r + 1.3), ap + 0.3, 0)), "Lamp", 0.3, m @ Vector((0, 1, 0)))
        # boards above the railing. The ring axis (+X) is up in the game: numbers stand
        # upright, long lettering runs upwards like on the spine of a book
        for x, face, text, height in boards:
            n = axis(face)
            right, up = (X, n.cross(X)) if len(text) > 1 else (X.cross(n), X)
            d.board(t, Vector((x, 0, 0)) + n * (ap + 0.95), right, up, text, height)
            for s in (-1, 1):
                foot = Vector((x + s * (d.text_width(text, height) if len(text) > 1 else height) * 0.4, 0, 0))
                d.beam(t, foot + n * (ap - 0.3), foot + n * (ap + 1.0), 0.3, "HullDark")
        if floods:
            for x, face, size in mounts:
                if size != "L":
                    continue
                n = axis(face)
                for s in (-6.6, 6.4):
                    d.floodlight(t, Vector((x + s, 0, 0)) + n * ap, Vector((x, 0, 0)) + n * (ap + floods))

        for k in range(int(length // 14) + 1):
            x = 3.0 + k * 14.0
            if x > length - 3:
                break
            d.lamp(t, (x, 0, -ap - 0.2), "Lamp", 0.3, (0, 0, -1))
            d.lamp(t, (x + 1.5, ap * 0.72, ap * 0.72), "Lamp", 0.25, (0, 1, 1))

    key = (f"module_{length}_{radius}_{windows}_" + "_".join(f"{x}{f}{s}" for x, f, s in mounts)
           + "".join(f"_{x}{f}{text}{h}" for x, f, text, h in boards) + (f"_flood{floods}" if floods else ""))
    p.piece(key, build)
    p.port("root", (0, 0, 0), "-x")
    p.port("end", (length, 0, 0), "+x")
    for i, (x, face, size) in enumerate(mounts):
        p.port(f"{face}{i}", Vector((x, 0, 0)) + axis(face) * (ap + 1.2), face, size, up=(1, 0, 0))
    return p


def truss(length=60.0, width=8.0, mounts=(), bay=8.0):
    """Lattice truss with mounting plates on its sides."""
    p = Part()
    h = width / 2

    def build(t, rnd):
        d.lattice(t, 1.0, length - 1.0, h - 0.4, h - 0.4, bay, 0.36, 0.2)
        d.flange(t, 0.0, min(4.0, h), 1)
        d.flange(t, length, min(4.0, h), -1)
        for x in (1.2, length - 1.2):
            d.box(t, (x, 0, 0), (0.9, width, width), "HullDark", 0.3)
        d.pipes(t, 0.8, length - 0.8, (0, -1.4, -0.6), 4, 0.34, 0.92)
        d.pipes(t, 0.8, length - 0.8, (0, -0.8, 0.8), 2, 0.2, 1.6, materials=("HullDark", "Metal"))
        for k in range(int(length // 16)):
            x = 8.0 + 16.0 * k
            d.box(t, (x, 0, 0), (3.4, 3.2, 2.6), "Hull" if k % 2 else "Tank", 0.35)
            d.box(t, (x, 0, 1.45), (2.2, 2.0, 0.4), "Accent" if k % 3 == 0 else "Metal", 0.1)
            d.beam(t, (x, -h + 0.4, -h + 0.4), (x, h - 0.4, h - 0.4), 0.14)
            d.lamp(t, (x + 3, h - 0.4, h - 0.05), "Lamp", 0.3)
            d.lamp(t, (x + 3, -h + 0.4, -h + 0.05), "Lamp", 0.3, (0, 0, -1))
        # walkway on top
        d.box(t, (length / 2, 0, h - 0.25), (length - 2, 1.4, 0.18), "HullDark", 0.05)
        d.rail(t, 1.5, length - 1.5, h - 0.2, 90, offset=0.75, height=0.9)
        for x, face, size in mounts:
            m = _turn(FACES[face])
            r = 3.6 if size == "L" else 1.6
            d.box(t, (x, h - 0.35, 0), (r * 2.2, 0.7, width), "HullDark", 0.2, m)
            geo.cylinder(t, m @ Vector((x, h - 0.1, 0)), m @ Vector((x, h + 0.6, 0)), r, "Metal", 16, 0.15)
            for s in (-1, 1):
                for u in (-1, 1):
                    d.beam(t, m @ Vector((x + s * r, h - 0.4, u * (h - 0.4))),
                           m @ Vector((x + s * (r + 3), -h + 0.4, u * (h - 0.4))), 0.16)

    key = f"truss_{length}_{width}_{bay}_" + "_".join(f"{x}{f}{s}" for x, f, s in mounts)
    p.piece(key, build)
    p.port("root", (0, 0, 0), "-x")
    p.port("end", (length, 0, 0), "+x")
    for i, (x, face, size) in enumerate(mounts):
        p.port(f"{face}{i}", Vector((x, 0, 0)) + axis(face) * (h + 0.6), face, size, up=(1, 0, 0))
    return p


def dock_arm(length=32.0, number=None):
    """Docking arm with head. The ring lies at x = length; everything stays within
    4.8 m of the axis. `number`: port number on a sign below the head."""
    p = Part()
    shaft = length - 3.0

    def build_shaft(t, rnd):
        d.flange(t, 0.0, 3.9, 1, "Metal")
        geo.lathe(t, [(0.8, 0), (0.8, 3.3), (2.6, 2.5), (3.4, 1.7), (3.4, 0)], 16, "HullDark")
        geo.cylinder(t, (3.0, 0, 0), (shaft + 0.3, 0, 0), 1.6, "Hull", 16, 0.1)
        x = 5.0
        while x < shaft - 1:
            geo.ring(t, x, 1.62, 0.16, "Metal", 16, 6)
            x += 3.4
        for k, x in enumerate((8.0, 15.5, 23.0)):
            if x < shaft - 2:
                geo.ring(t, x + 1.0, 1.66, 0.1, "Window", 16, 4)
                geo.cylinder(t, (x - 0.6, 0, 0), (x + 0.6, 0, 0), 2.0, "Paint" if k == 1 else "HullDark", 16, 0.15)
        d.lattice(t, 1.4, shaft, 2.35, 2.35, 4.4, 0.22, 0.11)
        for k in range(4):
            w = math.radians(45 + 90 * k)
            q = Vector((0, math.cos(w), math.sin(w)))
            d.beam(t, q * 3.6 + X * 0.6, q * 3.25 + X * 1.6, 0.18)
        for y, z, material in ((1.9, 0.5, "Accent"), (1.9, -0.5, "Metal"), (-1.9, 0.0, "Tank")):
            d.beam(t, (0.9, y, z), (shaft, y, z), 0.22, material, 8)

    def build_head(t, rnd):
        # x = 0 is the ring face, the part lies behind it
        geo.lathe(t, [(-1.15, 0), (-1.15, 2.38), (0, 2.38), (0, 2.62), (-0.3, 2.75), (-0.45, 3.2), (-2.5, 3.2),
                     (-3.1, 2.4), (-3.3, 0)], 48, "Hull")
        geo.ring(t, -0.62, 3.2, 0.13, "Metal", 48, 8)
        geo.ring(t, -1.5, 3.22, 0.09, "Window", 48, 6)
        geo.ring(t, -2.2, 3.2, 0.16, "Metal", 48, 8)
        for k in range(12):
            w = math.radians(15 + 30 * k)
            q = Vector((0, math.cos(w), math.sin(w)))
            d.box(t, (-1.45, 0, 3.25), (1.5, 0.7, 0.45), "Paint" if k % 3 == 0 else "HullDark", 0.12,
                  _turn(30 * k))
            d.beam(t, q * 3.0 + X * -0.7, q * 3.0 + X * -0.1, 0.12, "Metal")
        # target cross at the bottom and three bearing outriggers
        d.box(t, (-1.1, 0, 0), (0.12, 2.2, 0.16), "Lamp")
        d.box(t, (-1.1, 0, 0), (0.12, 0.16, 2.2), "Lamp")
        geo.ring(t, -1.1, 1.5, 0.06, "Metal", 32, 6)
        for k, material in enumerate(("LampGreen", "LampRed", "Lamp")):
            w = math.radians(90 + 120 * k)
            q = Vector((0, math.cos(w), math.sin(w)))
            d.beam(t, q * 3.0 + X * -2.6, q * 4.5 + X * -2.6, 0.16)
            d.beam(t, q * 4.5 + X * -2.6, q * 4.5 + X * -0.9, 0.11)
            d.lamp(t, q * 4.5 + X * -0.9, material, 0.26, (1, 0, 0))
        d.flange(t, -3.0, 2.3, -1, "Metal")

    p.piece(f"dock_arm_{length}", build_shaft)
    p.piece("dock_head", build_head, Matrix.Translation((length, 0, 0)))

    def build_number(t, rnd):
        # south on the head (local -Z, the nose is +Z), close behind the ring face
        d.board(t, (-0.95, 0, -4.03), Y, Z, str(number), 1.25, 0.2)
        d.beam(t, (-1.4, 0, -2.9), (-0.9, 0, -3.5), 0.16)

    if number is not None:
        p.piece(f"dock_number_{number}", build_number, Matrix.Translation((length, 0, 0)))
    p.port("root", (0, 0, 0), "-x")
    p.dock = Matrix.Translation((length, 0, 0))
    return p


def _arc_box(t, r0, r1, x0, x1, a0, a1, material, steps=2, chamfer=0.0):
    """Ring segment about the X axis: radius r0..r1, angle a0..a1 (degrees)."""
    c = min(chamfer, (r1 - r0) * 0.3, (x1 - x0) * 0.3)
    section = ([(x0, r0), (x1, r0), (x1, r1), (x0, r1)] if c <= 0 else
               [(x0 + c, r0), (x1 - c, r0), (x1, r0 + c), (x1, r1 - c), (x1 - c, r1), (x0 + c, r1), (x0, r1 - c),
                (x0, r0 + c)])
    rings = []
    for k in range(steps + 1):
        w = a0 + (a1 - a0) * k / steps
        rings.append([geo.pol(x, r, w) for x, r in section])
    geo.loft(t, rings, material)


def wheel(radius=100.0, segments=24, spokes=6, hub=9.0, width=14.0, height=10.0):
    """Rotating habitat ring with spokes and hub bearing, axis = X."""
    p = Part()
    p.role = "wheel"
    da = 360.0 / segments
    hw, r0, r1 = width / 2, radius - height / 2, radius + height / 2

    def segment(variant):
        def build(t, rnd):
            a0, a1 = -da / 2 + 0.55, da / 2 - 0.55
            sec = [(-hw + 2, r0), (hw - 2, r0), (hw, r0 + 2.4), (hw, r1 - 2.4), (hw - 2, r1), (-hw + 2, r1),
                   (-hw, r1 - 2.4), (-hw, r0 + 2.4)]
            geo.loft(t, [[geo.pol(x, r, -da / 2 + da * k / 6) for x, r in sec] for k in range(7)],
                        "Hull" if variant == 0 else "Tank")
            # joint collar between the sections
            for x0, x1, a, b in ((-hw - 0.35, hw + 0.35, r1 - 2.2, r1 - 1.4), (-hw - 0.35, hw + 0.35, r0 + 1.4,
                                                                                 r0 + 2.2)):
                _arc_box(t, a, b, x0, x1, da / 2 - 0.55, da / 2 + 0.55, "HullDark", 1)
            _arc_box(t, r0 - 0.35, r1 + 0.35, -hw + 2.2, hw - 2.2, da / 2 - 0.4, da / 2 + 0.4, "Metal", 1, 0.2)
            for s in (-1, 1):  # side walls: panels, rows of windows, pipes
                xo = s * hw
                lo, hi = sorted((xo - s * 0.1, xo + s * 0.22))
                for k in range(3):
                    b0 = a0 + (a1 - a0) * k / 3 + 0.18
                    b1 = a0 + (a1 - a0) * (k + 1) / 3 - 0.18
                    material = "HullDark" if (k + variant + (s > 0)) % 3 == 0 else "Hull"
                    _arc_box(t, r0 + 2.7, radius - 0.9, lo, hi, b0, b1, "Metal", 2, 0.08)
                    _arc_box(t, radius + 1.2, r1 - 2.7, lo, hi, b0, b1, material, 2, 0.08)
                wl, wh = sorted((xo + s * 0.05, xo + s * 0.34))
                count = 11
                for k in range(count):
                    b0 = a0 + (a1 - a0) * (k + 0.22) / count
                    b1 = a0 + (a1 - a0) * (k + 0.78) / count
                    lit = "Window" if rnd.random() < 0.7 else "HullDark"
                    _arc_box(t, radius - 2.2, radius - 1.45, wl, wh, b0, b1, lit, 1)
                _arc_box(t, radius - 0.35, radius + 0.55, *sorted((xo, xo + s * 0.45)), a0, a1,
                         "Paint" if s > 0 or variant else "Metal", 6, 0.1)
                for r in (r0 + 1.2, r1 - 1.2):
                    path = [geo.pol(s * (hw - 1.0), r + (-0.3 if r < radius else 0.3), -da / 2 + da * k / 6)
                            for k in range(7)]
                    geo.pipe(t, path, 0.28, "Metal", 6, rounded=False)
            # floor (outside): ribs and protective plates
            for k in range(4):
                b0 = a0 + (a1 - a0) * k / 4 + 0.2
                b1 = a0 + (a1 - a0) * (k + 1) / 4 - 0.2
                _arc_box(t, r1 - 0.1, r1 + 0.45, -hw + 2.6, -0.4, b0, b1, "HullDark" if (k + variant) % 4 == 1 else "Tank", 2, 0.12)
                _arc_box(t, r1 - 0.1, r1 + 0.3, 0.4, hw - 2.6, b0, b1, "HullDark" if (k + variant) % 4 == 3 else "Hull",
                         2, 0.1)
            # ceiling (inside): skylights and structures
            for k in range(6):
                b0 = a0 + (a1 - a0) * (k + 0.2) / 6
                b1 = a0 + (a1 - a0) * (k + 0.8) / 6
                _arc_box(t, r0 - 0.3, r0 + 0.1, -2.6, 2.6, b0, b1, "Metal", 1, 0.08)
                _arc_box(t, r0 - 0.42, r0 - 0.2, -2.0, 2.0, b0 + 0.25, b1 - 0.25,
                         "Window" if rnd.random() < 0.6 else "HullDark", 1)
            for s in (-1, 1):
                _arc_box(t, r0 - 0.9, r0 + 0.1, s * 3.2 - 0.6, s * 3.2 + 0.6, a0, a1, "HullDark", 6, 0.2)
            for s in (-1, 1):
                d.lamp(t, geo.pol(s * (hw - 1.2), r1 - 1.0, 0), "Lamp", 0.4, geo.pol(s * 1.0, 1.0, 0))
        return build

    for i in range(segments):
        v = 1 if i % 4 == 2 else 0
        p.piece(f"wheel_seg_{radius}_{segments}_{v}", segment(v), _turn(i * da))

    def spoke(t, rnd):
        a, b = hub + 2.0, r0 + 0.3
        geo.cylinder(t, (0, a, 0), (0, b, 0), 2.3, "Hull", 12, 0.2)
        for k in range(int((b - a) // 9)):
            y = a + 5 + 9 * k
            geo.cylinder(t, (0, y - 0.7, 0), (0, y + 0.7, 0), 2.7, "HullDark", 12, 0.2)
            for s in (-1, 1):
                d.box(t, (s * 2.28, y + 3.6, 0), (0.25, 1.4, 0.55), "Window", 0.05)
        for s in (-1, 1):
            d.beam(t, (s * 2.9, a, 0), (s * 2.9, b, 0), 0.3, "Metal", 8)
            d.beam(t, (0, a, s * 3.0), (0, b, s * 3.0), 0.2, "Accent" if s > 0 else "Metal", 8)
            for k in range(int((b - a) // 6)):
                y = a + 2 + 6 * k
                d.beam(t, (0, y, 0), (s * 2.9, y, 0), 0.14)
                d.beam(t, (0, y, 0), (0, y, s * 3.0), 0.1)
            d.beam(t, (s * 4.6, a - 1.0, 0), (s * (hw - 2.4), r0 + 0.8, 0), 0.13, "Metal", 5)
        geo.cylinder(t, (0, b - 3.2, 0), (0, b + 0.5, 0), 3.6, "HullDark", 12, 0.4)

    for k in range(spokes):
        p.piece(f"wheel_spoke_{radius}", spoke, _turn(k * 360 / spokes + da / 2))

    def collar(t, rnd):
        geo.band(t, -5.0, 5.0, hub, hub + 3.0, "HullDark", 48, chamfer=0.3)
        for x in (-4.2, 4.2):
            geo.band(t, x - 0.6, x + 0.6, hub - 0.1, hub + 3.5, "Metal", 48, chamfer=0.2)
        for k in range(24):
            w = 15 * k
            d.box(t, (0, 0, hub + 3.2), (3.0, 1.0, 0.7), "Paint" if k % 4 == 0 else "Hull", 0.2, _turn(w))

    p.piece(f"wheel_hub_{hub}", collar)
    p.port("root", (0, 0, 0), "-x", "W", up=(0, 0, 1))
    p.radius, p.gravity_radius = radius, r1 - 0.6
    return p


def bearing(length=24.0, radius=7.0):
    """Stationary axle with bearing rim; "wheel" takes the ring."""
    p = Part()
    mid = length / 2

    def build(t, rnd):
        d.flange(t, 0.0, 4.0, 1)
        d.flange(t, length, 4.0, -1)
        d.hull(t, rnd, 0.8, length - 0.8, radius, windows=0.0, rails=False, stripe=False, keep={(1, i) for i in range(8)})
        for x in (mid - 6.9, mid + 6.9):
            geo.band(t, x - 0.8, x + 0.8, radius - 0.7, radius + 2.4, "Metal", 48, chamfer=0.25)
            for k in range(16):
                m = _turn(22.5 * k)
                d.box(t, (x, 0, radius + 1.6), (1.6, 1.1, 1.0), "HullDark", 0.2, m)
        geo.band(t, mid - 5.4, mid + 5.4, radius - 0.5, radius + 0.55, "Tank", 48, chamfer=0.15)
        geo.ring(t, mid, radius + 0.65, 0.18, "Window", 48, 6)

    p.piece(f"bearing_{length}_{radius}", build)
    p.port("root", (0, 0, 0), "-x")
    p.port("end", (length, 0, 0), "+x")
    p.port("wheel", (mid, 0, 0), "+x", "W", up=(0, 0, 1))
    return p


def solar_wing(span=90.0, chord=20.0):
    """Solar wing: rotary drive, mast, two cell blankets. Faces in local XY."""
    p = Part()
    p.role = "wing"
    start = 6.0
    cell_len = 7.5
    count = int((span - start) // cell_len)
    half = (chord - 1.8) / 2

    def root(t, rnd):
        d.flange(t, 0.0, 1.6, 1)
        geo.cylinder(t, (0.6, 0, 0), (3.0, 0, 0), 1.3, "HullDark", 12, 0.2)
        geo.cylinder(t, (2.6, 0, 0), (3.6, 0, 0), 1.7, "Paint", 16, 0.25)
        geo.cylinder(t, (3.4, 0, 0), (start + 0.4, 0, 0), 0.75, "Metal", 10, 0.1)
        for s in (-1, 1):
            d.beam(t, (3.2, 0, 0), (start, s * half * 0.8, 0), 0.18)

    def cell(t, rnd):
        # one field of 7.5 m length: mast, cross spar, two framed cell blankets
        geo.cylinder(t, (0, 0, 0), (cell_len, 0, 0), 0.5, "Metal", 8)
        d.box(t, (0.25, 0, 0), (0.5, chord, 0.36), "Metal", 0.08)
        for s in (-1, 1):
            y = s * (1.1 + (half - 0.2) / 2)
            d.box(t, (cell_len / 2 + 0.25, y, 0), (cell_len - 0.8, half - 0.4, 0.12), "HullDark", 0.0)
            for i in range(4):
                for j in range(3):
                    w, h = (cell_len - 1.2) / 4, (half - 0.8) / 3
                    d.box(t, (0.85 + w * (i + 0.5), s * (1.5 + h * (j + 0.5)), 0.09), (w - 0.14, h - 0.14, 0.08),
                          "Solar")
            d.beam(t, (0.4, s * (1.1 + half - 0.2), 0), (cell_len, s * (1.1 + half - 0.2), 0), 0.12, "Accent", 4)

    p.piece("wing_root_" + f"{chord}", root)
    for k in range(count):
        p.piece(f"wing_cell_{chord}", cell, Matrix.Translation((start + k * cell_len, 0, 0)))

    def tip(t, rnd):
        d.box(t, (0.4, 0, 0), (0.8, chord + 0.4, 0.6), "HullDark", 0.2)
        d.lamp(t, (0.4, chord / 2 - 0.3, 0.3), "LampRed", 0.4)
        d.lamp(t, (0.4, -chord / 2 + 0.3, 0.3), "LampGreen", 0.4)

    p.piece(f"wing_tip_{chord}", tip, Matrix.Translation((start + count * cell_len, 0, 0)))
    p.port("root", (0, 0, 0), "-x", "S")
    p.panels = [Vector((start + cell_len * (k + 0.5), s * chord / 4, 0.2)) for k in range(count) for s in (-1, 1)]
    return p


def radiator(span=50.0, chord=16.0, size="S"):
    """Radiator: header pipes and thin plates with heat pipes. Faces in local XY."""
    p = Part()
    p.role = "radiator"
    start, length = 5.0, 9.0
    count = int((span - start) // length)

    def root(t, rnd):
        d.flange(t, 0.0, 3.9 if size == "L" else 1.6, 1)
        geo.cylinder(t, (0.6, 0, 0), (start, 0, 0), 0.9, "HullDark", 12, 0.15)
        d.box(t, (start - 0.6, 0, 0), (1.6, chord * 0.7, 1.0), "Metal", 0.3)
        for s in (-1, 1):
            d.beam(t, (1.0, 0, 0), (start - 0.8, s * chord * 0.33, 0), 0.22, "Accent", 8)

    def panel(t, rnd):
        for s in (-1, 0, 1):
            geo.cylinder(t, (-0.2, s * (chord / 2 - 0.3), 0), (length, s * (chord / 2 - 0.3), 0), 0.3 if s else 0.45,
                         "Metal", 8)
        for s in (-1, 1):
            w = chord / 2 - 1.0
            d.box(t, (length / 2 + 0.1, s * (w / 2 + 0.5), 0), (length - 0.7, w, 0.16), "Radiator", 0.04)
            for k in range(9):
                x = 0.9 + k * (length - 1.6) / 8
                d.box(t, (x, s * (w / 2 + 0.5), 0), (0.16, w - 0.3, 0.3), "Metal", 0.04)
        d.box(t, (0.1, 0, 0), (0.45, chord, 0.5), "HullDark", 0.1)

    p.piece(f"rad_root_{chord}_{size}", root)
    for k in range(count):
        p.piece(f"rad_panel_{chord}", panel, Matrix.Translation((start + k * length, 0, 0)))

    def tip(t, rnd):
        d.box(t, (0.3, 0, 0), (0.6, chord, 0.7), "Metal", 0.2)
        d.box(t, (0.75, 0, 0), (0.3, chord * 0.9, 0.3), "Paint", 0.05)

    p.piece(f"rad_tip_{chord}", tip, Matrix.Translation((start + count * length, 0, 0)))
    p.port("root", (0, 0, 0), "-x", size)
    return p


def tank_cluster(radius=5.0, length=24.0, rows=2, cols=2, port_size="S"):
    """Tank cluster on a support cross. The tanks lie along the local Z axis."""
    p = Part()
    pitch = radius * 2 + 1.0

    def tank(t, rnd):
        h = length / 2 - radius * 0.7
        prof = [(-h - radius * 0.7, 0)]
        for k in range(1, 6):
            w = math.pi / 2 * k / 5
            prof.append((-h - radius * 0.7 * math.cos(w), radius * math.sin(w)))
        prof += [(h + radius * 0.7 * math.cos(math.pi / 2 * k / 5), radius * math.sin(math.pi / 2 * k / 5))
                 for k in range(5, 0, -1)]
        prof.append((h + radius * 0.7, 0))
        up = Matrix.Rotation(-math.pi / 2, 4, "Y")
        geo.lathe(t, prof, 24, "Tank", up)
        for x in (-h * 0.8, 0.0, h * 0.8):
            geo.band(t, x - 0.45, x + 0.45, radius - 0.1, radius + 0.22, "Metal" if x else "Paint", 24, up)
        for k in range(8):
            w = math.pi * k / 4 + math.pi / 8
            q = Vector((math.cos(w), math.sin(w), 0)) * (radius + 0.08)
            d.beam(t, q - Z * h, q + Z * h, 0.09, "Metal", 4)
        for s in (-1, 1):
            tip = s * (h + radius * 0.7)
            geo.cylinder(t, (0, 0, tip - s * 0.3), (0, 0, tip + s * 0.7), 0.9, "HullDark", 10, 0.15)
        d.beam(t, (0, radius + 0.3, -h), (0, radius + 0.3, h), 0.2, "Accent", 6)

    span_x = rows * pitch

    def frame_(t, rnd):
        d.flange(t, 0.0, 1.6 if port_size == "S" else 4.0, 1)
        half_y = (cols - 1) * pitch / 2
        d.lattice(t, 0.6, span_x + 0.8, 0.8, 0.8, 4.0, 0.26, 0.13)
        for r in range(rows):
            x = 1.2 + pitch * (r + 0.5)
            for z in (-length * 0.27, length * 0.27):
                d.beam(t, (x, -half_y - 0.5, z), (x, half_y + 0.5, z), 0.35, "Metal", 8)
                d.beam(t, (x, 0, -length * 0.3), (x, 0, length * 0.3), 0.3, "Metal", 8)
                for c in range(cols):
                    y = -half_y + c * pitch
                    geo.band(t, z - 0.35, z + 0.35, radius + 0.05, radius + 0.45, "HullDark", 24,
                             Matrix.Translation((x, y, 0)) @ Matrix.Rotation(-math.pi / 2, 4, "Y"))
        for y in (-half_y - 0.5, half_y + 0.5):
            d.lamp(t, (span_x + 0.8, y * 0.2, length * 0.3), "LampRed", 0.35, (1, 0, 0))

    key = f"tank_{radius}_{length}"
    for r in range(rows):
        for c in range(cols):
            x = 1.2 + pitch * (r + 0.5)
            y = -(cols - 1) * pitch / 2 + c * pitch
            p.piece(key, tank, Matrix.Translation((x, y, 0)))
    p.piece(f"tank_frame_{radius}_{length}_{rows}_{cols}_{port_size}", frame_)
    p.port("root", (0, 0, 0), "-x", port_size, up=(0, 0, 1))
    return p


def cargo_rack(rows=3, cols=4, layers=2):
    """Cargo rack with containers (3 x 3 x 6 m)."""
    p = Part()
    w, h, ln = 3.4, 3.4, 6.6
    half_y, half_z = cols * w / 2, layers * ln / 2

    def frame_(t, rnd):
        d.flange(t, 0.0, 4.0, 1)
        for k in range(rows + 1):
            x = 1.4 + k * h
            for z in (-half_z, 0, half_z):
                d.beam(t, (x, -half_y - 0.3, z), (x, half_y + 0.3, z), 0.2)
            for y in (-half_y, 0, half_y):
                d.beam(t, (x, y, -half_z), (x, y, half_z), 0.2)
        for y in (-half_y, 0, half_y):
            for z in (-half_z, half_z):
                d.beam(t, (0.8, y, z), (1.4 + rows * h, y, z), 0.24)
        d.beam(t, (0.8, 0, 0), (1.4 + rows * h, 0, 0), 0.5, "HullDark", 8)
        for y in (-half_y, half_y):
            for z in (-half_z, half_z):
                d.lamp(t, (1.4 + rows * h, y, z), "Lamp", 0.4, (1, 0, 0))

    def container(material):
        def build(t, rnd):
            d.box(t, (0, 0, 0), (h - 0.55, w - 0.55, ln - 0.7), material, 0.25)
            for z in (-ln * 0.3, -ln * 0.1, ln * 0.1, ln * 0.3):
                d.box(t, (0, 0, z), (h - 0.4, w - 0.4, 0.25), material, 0.08)
            for s in (-1, 1):
                d.box(t, (0, 0, s * (ln / 2 - 0.35)), (h - 0.5, w - 0.5, 0.3), "Metal", 0.1)
        return build

    p.piece(f"cargo_frame_{rows}_{cols}_{layers}", frame_)
    kinds = ("Hull", "Paint", "HullDark", "Tank", "Accent")
    for r in range(rows):
        for c in range(cols):
            for layer in range(layers):
                if (r * 7 + c * 3 + layer * 5) % 9 == 4:
                    continue
                material = kinds[(r * 3 + c * 5 + layer * 2) % len(kinds)]
                m = Matrix.Translation((1.4 + (r + 0.5) * h, -half_y + (c + 0.5) * w, -half_z + (layer + 0.5) * ln))
                p.piece(f"container_{material}", container(material), m)
    p.port("root", (0, 0, 0), "-x", up=(0, 0, 1))
    return p


def command(radius=8.0):
    """Control room: neck, cantilevered cabin with window band, roof equipment."""
    p = Part()

    def build(t, rnd):
        d.flange(t, 0.0, 4.0, 1)
        o = lambda x, r: geo.polygon(x, r, 8, 22.5)
        geo.loft(t, [o(0.7, radius * 0.6), o(3.6, radius * 0.6)], "HullDark")
        geo.loft(t, [o(3.0, radius * 0.7), o(5.6, radius * 1.12), o(6.4, radius * 1.12)], "Hull")
        geo.loft(t, [o(6.3, radius * 1.04), o(8.6, radius * 1.04)], "HullDark")
        # window band with posts
        for i in range(8):
            for k in range(6):
                skin = d.octagon(radius * 1.06)
                geo.panel(t, skin, i, (6.8, 8.1), (6.8, 8.1), "Window" if rnd.random() < 0.85 else "Metal",
                           0.06 + k * 0.15, 0.06 + k * 0.15 + 0.11, 0.12, 0.3, 0.04, 1)
        geo.loft(t, [o(8.5, radius * 1.16), o(9.3, radius * 1.16), o(11.2, radius * 0.72)], "Hull")
        geo.loft(t, [o(11.0, radius * 0.5), o(12.6, radius * 0.45)], "Paint")
        for x, r in ((6.0, radius * 1.14), (9.0, radius * 1.18)):
            ring_ = o(x, r)
            for i in range(8):
                d.beam(t, ring_[i], ring_[(i + 1) % 8], 0.16, "Metal")
        for k in range(5):
            y = -2.4 + k * 1.2
            d.box(t, (12.9, y, 1.2), (0.7, 0.8, 2.4), "Metal", 0.15)
        d.beam(t, (12.4, 0, -1.8), (18.0, 0, -1.8), 0.14)
        d.lamp(t, (18.0, 0, -1.8), "LampRed", 0.35, (1, 0, 0))
        for i in range(8):
            w = math.pi / 4 * i
            d.lamp(t, (8.9, radius * 1.13 * math.cos(w), radius * 1.13 * math.sin(w)), "Lamp", 0.28,
                   (0, math.cos(w), math.sin(w)))

    p.piece(f"command_{radius}", build)
    p.port("root", (0, 0, 0), "-x")
    return p


def antenna(height=14.0, dishes=2, size="S"):
    """Antenna mast with flat dishes and rods."""
    p = Part()

    def build(t, rnd):
        d.flange(t, 0.0, 3.9 if size == "L" else 1.6, 1)
        d.lattice(t, 0.6, height, 0.55, 0.55, 2.4, 0.16, 0.08)
        for k in range(dishes):
            x = height * (0.45 + 0.45 * k / max(dishes - 1, 1))
            s = -1 if k % 2 else 1
            d.beam(t, (x, 0, 0), (x, s * 2.4, 0), 0.22)
            m = Matrix.Translation((x, s * 2.6, 0)) @ Matrix.Rotation(math.radians(s * 90), 4, "Z")
            geo.lathe(t, [(0, 0), (0.05, 0.8), (0.5, 2.0 + k % 2 * 0.6), (0.65, 2.0 + k % 2 * 0.6), (0.35, 0.8),
                         (0.3, 0)], 20, "Hull", m)
            d.beam(t, m @ Vector((0.3, 0, 0)), m @ Vector((1.7, 0, 0)), 0.09)
            geo.cylinder(t, m @ Vector((1.55, 0, 0)), m @ Vector((1.9, 0, 0)), 0.25, "Accent", 8)
        for y, z, ln in ((0.4, 0.4, 6.0), (-0.4, 0.3, 4.0), (0.1, -0.45, 8.0)):
            d.beam(t, (height, y, z), (height + ln, y * 1.6, z * 1.6), 0.07, "Metal", 4)
        d.box(t, (height, 0, 0), (0.5, 1.6, 1.6), "HullDark", 0.15)
        d.lamp(t, (height + 0.3, 0, 0), "LampRed", 0.4, (1, 0, 0))

    p.piece(f"antenna_{height}_{dishes}_{size}", build)
    p.port("root", (0, 0, 0), "-x", size)
    return p


def shipyard_frame(length=130.0, width=56.0, height=46.0, neck=20.0):
    """Open shipyard frame: neck, portals, longerons, walkways, floodlights.
    "cradle" carries the workpiece, "crane" the boom."""
    p = Part()
    bays = int(round(length / 26.0))
    step = length / bays
    hy, hz = width / 2, height / 2

    def neck_(t, rnd):
        d.flange(t, 0.0, 4.0, 1)
        d.lattice(t, 0.8, neck, 3.0, 3.0, 5.0, 0.42, 0.22)
        for sy in (-1, 1):
            for sz in (-1, 1):
                d.beam(t, (1.5, sy * 3, sz * 3), (neck, sy * hy, sz * hz), 0.6, "Metal", 8)
        d.pipes(t, 0.8, neck, (0, -1.0, 0), 3, 0.35, 1.0)

    def gate(t, rnd):
        for sz in (-1, 1):
            d.box(t, (0, 0, sz * hz), (2.0, width + 2, 1.7), "Hull", 0.4)
            d.box(t, (1.05, 0, sz * hz), (0.2, width * 0.8, 0.5), "Paint", 0.05)
        for sy in (-1, 1):
            d.box(t, (0, sy * hy, 0), (2.0, 1.7, height), "Hull", 0.4)
            for sz in (-1, 1):
                d.box(t, (0, sy * hy, sz * hz), (2.8, 3.2, 3.2), "HullDark", 0.7)
                d.beam(t, (0, sy * hy, sz * (hz - 9)), (0, sy * (hy - 9), sz * hz), 0.4)
                d.lamp(t, (0, sy * (hy - 1.6), sz * (hz - 1.6)), "Lamp", 0.7, (0, -sy, -sz))
        for k in range(-4, 5):
            d.box(t, (-1.02, k * width / 10, hz), (0.14, 1.6, 0.9), "Window" if rnd.random() < 0.5 else "HullDark")

    def rail_bay(t, rnd):
        for sy in (-1, 1):
            for sz in (-1, 1):
                d.beam(t, (0, sy * hy, sz * hz), (step, sy * hy, sz * hz), 0.55, "Metal", 8)
                d.beam(t, (0, sy * hy, sz * (hz - 3)), (step, sy * hy, sz * (hz - 3)), 0.22, "Accent", 6)
                for k in range(5):
                    a = step * k / 5
                    d.beam(t, (a, sy * hy, sz * hz), (a + step / 10, sy * hy, sz * (hz - 3)), 0.14)
                    d.beam(t, (a + step / 10, sy * hy, sz * (hz - 3)), (a + step / 5, sy * hy, sz * hz), 0.14)
            # diagonals only on the sides: top and bottom of the frame stay open
            d.beam(t, (0, sy * hy, -hz), (step, sy * hy, hz), 0.2)
            d.box(t, (step / 2, sy * (hy - 1.6), -hz + 4), (step - 1, 2.2, 0.25), "HullDark", 0.05)
            for k in range(int(step // 3)):
                x = 1.5 + 3 * k
                d.beam(t, (x, sy * (hy - 2.7), -hz + 4), (x, sy * (hy - 2.7), -hz + 5.2), 0.07, "Accent", 4)
            d.beam(t, (0.5, sy * (hy - 2.7), -hz + 5.2), (step - 0.5, sy * (hy - 2.7), -hz + 5.2), 0.08, "Accent", 4)
        d.pipes(t, 0.0, step, (0, hy - 0.2, -hz + 1.6), 2, 0.4, -1.1)

    p.piece(f"yard_neck_{neck}_{width}_{height}", neck_)
    for k in range(bays + 1):
        p.piece(f"yard_gate_{width}_{height}", gate, Matrix.Translation((neck + k * step, 0, 0)))
    for k in range(bays):
        p.piece(f"yard_bay_{step}_{width}_{height}", rail_bay, Matrix.Translation((neck + k * step, 0, 0)))

    def floor_(t, rnd):
        d.lattice(t, neck, neck + length, 2.0, 1.4, 6.5, 0.4, 0.2)

    p.piece(f"yard_keel_{length}_{neck}", floor_, Matrix.Translation((0, 0, -hz)))
    p.port("root", (0, 0, 0), "-x")
    p.port("cradle", (neck + 14.0, 0, -hz + 1.4 + 0.4), "+z", "S", up=(1, 0, 0))
    p.port("crane", (neck + step, 0, hz + 0.85), "+z", "S", up=(1, 0, 0))
    return p


def hull_frame(length=80.0, radius=10.0):
    """Workpiece: half finished ship hull on supports. The root sits at the bottom,
    the part grows towards +X (upwards), the hull lies along the local Z axis."""
    p = Part()
    axis_h = radius + 7.0

    def build(t, rnd):
        d.flange(t, 0.0, 1.6, 1)
        n = 12
        step = length / n
        previous = None
        for i in range(n + 1):
            z = i * step
            r = radius * (1.0 - 0.55 * max(i / n - 0.62, 0) / 0.38)
            pts = [Vector((axis_h + r * math.cos(2 * math.pi * k / 8 + math.pi / 8),
                           r * 1.15 * math.sin(2 * math.pi * k / 8 + math.pi / 8), z)) for k in range(8)]
            for k in range(8):
                d.beam(t, pts[k], pts[(k + 1) % 8], 0.34, "Metal")
                if previous:  # stringers from frame to frame
                    d.beam(t, previous[k], pts[k], 0.25, "HullDark")
            previous = pts
            if i % 3 == 0:  # spider to the keel tube
                for k in range(0, 8, 2):
                    d.beam(t, (axis_h, 0, z), pts[k], 0.22, "HullDark")
            if i < 10:  # already plated at the rear
                for k in (1, 2, 3, 4, 5, 6) if i < 4 else ((2, 3, 4, 5) if i < 7 else (3, 4)):
                    a, b = pts[k], pts[(k + 1) % 8]
                    mid = (a + b) / 2
                    nrm = (mid - Vector((axis_h, 0, z))).normalized()
                    side = (b - a) * 0.45
                    geo.hull(t, [mid + nrm * h + side * u + Z * v for h in (0.2, 0.6) for u in (-1, 1)
                                   for v in (0.4, step - 0.4)],
                               "Accent" if (i == 2 and k == 3) else ("Hull" if (i + k) % 3 else "HullDark"))
        for z in (0.0, length * 0.33, length * 0.66):
            d.box(t, (1.6, 0, z), (1.0, 2.4, 2.4), "HullDark", 0.25)
            for s in (-1, 1):
                d.beam(t, (1.6, 0, z), (axis_h - radius * 0.92, s * radius * 0.44, z), 0.5, "Accent", 8)
        d.beam(t, (1.6, 0, 0), (1.6, 0, length * 0.66), 0.7, "Metal", 8)
        d.beam(t, (axis_h, 0, 0), (axis_h, 0, length * 0.76), 1.2, "HullDark", 10)
        for k in range(4):
            z = length * (0.08 + 0.17 * k)
            geo.cylinder(t, (axis_h, 0, z), (axis_h, 0, z + length * 0.12), radius * (0.34 - 0.03 * k), "Tank", 16, 0.6)

    p.piece(f"hull_frame_{length}_{radius}", build)
    p.port("root", (0, 0, 0), "-x", "S", up=(0, 0, 1))
    return p


def crane(boom=30.0, fore=26.0):
    """Jointed boom with gripper."""
    p = Part()

    def build(t, rnd):
        d.flange(t, 0.0, 1.6, 1)
        geo.cylinder(t, (0.6, 0, 0), (3.2, 0, 0), 1.6, "Paint", 12, 0.3)
        elbow = Vector((3.2 + boom * 0.8, boom * 0.6, 0))
        wrist = elbow + Vector((-0.35, 0.94, 0)) * fore
        for a, b, r in ((Vector((3.0, 0, 0)), elbow, 0.85), (elbow, wrist, 0.65)):
            d.beam(t, a, b, r, "Hull", 10)
            side = Vector((0, 0, r + 0.35))
            d.beam(t, a.lerp(b, 0.08) + side, a.lerp(b, 0.92) + side, 0.16, "Accent", 6)
        for q in (Vector((3.2, 0, 0)), elbow, wrist):
            geo.cylinder(t, q - Z * 1.4, q + Z * 1.4, 1.15, "HullDark", 12, 0.3)
        for s in (-1, 1):
            tip = wrist + Vector((s * 1.8, 2.8, 0))
            d.beam(t, wrist, tip, 0.35, "Metal", 6)
            d.beam(t, tip, tip + Vector((-s * 1.0, 1.6, 0)), 0.25, "Metal", 6)
        d.lamp(t, wrist + Z * 1.6, "Lamp", 0.6)

    p.piece(f"crane_{boom}_{fore}", build)
    p.port("root", (0, 0, 0), "-x", "S", up=(0, 0, 1))
    return p


def sign(text="HAFEN 1", height=4.0):
    """Name sign. Local: lettering in the YZ plane, viewed along -X."""
    p = Part()
    wide = d.text_width(text, height)

    def build(t, rnd):
        d.flange(t, 0.0, 1.6, 1)
        d.beam(t, (0.5, 0, 0), (1.8, 0, 0), 0.6, "Metal", 8)
        d.box(t, (2.1, 0, 0), (0.6, wide + 3.0, height + 2.2), "Hull", 0.2)
        d.box(t, (2.15, 0, -(height / 2 + 0.6)), (0.66, wide + 2.4, 0.5), "Paint")
        # letters: x_text -> +Y, y_text -> +Z, height -> +X
        m = geo.frame_matrix(Vector((2.4, -wide / 2, -height / 2 + 0.2)), Y, Z, X)
        d.lettering(t, text, m, height)
        # back side: ribs, so that it does not look like a blank sheet
        for k in range(9):
            y = (k - 4) * (wide + 1.0) / 9
            d.box(t, (1.7, y, 0), (0.25, 0.45, height + 1.6), "HullDark" if k % 4 else "Metal", 0.08)

    p.piece(f"sign_{text}_{height}", build)
    p.port("root", (0, 0, 0), "-x", "S", up=(0, 0, 1))
    return p
