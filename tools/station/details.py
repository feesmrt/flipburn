"""Small parts and recurring assemblies: hulls, railings, windows, lamps,
lattices, lettering.

Everything is in the local coordinates of the respective mesh, in metres; most
assemblies run along the local X axis. Built from the closed shells of `geo`.
"""
import math

from mathutils import Matrix, Vector

import geo

X, Y, Z = geo.X, geo.Y, geo.Z


def beam(t, a, b, r, material="Metal", sides=6):
    """Plain cylinder strut from a to b."""
    geo.cylinder(t, a, b, r, material, sides)


def box(t, center, size, material, chamfer=0.0, matrix=None):
    """Chamfered cuboid, see `geo.box`."""
    geo.box(t, center, size, material, chamfer, matrix)


def lamp(t, pos, material="Lamp", r=0.28, normal=(0, 0, 1)):
    """Socket with a glowing cap."""
    n = Vector(normal).normalized()
    p = Vector(pos)
    geo.cylinder(t, p - n * 0.1, p + n * r, r * 1.35, "HullDark", 6)
    geo.cylinder(t, p + n * r * 0.9, p + n * (r * 1.8), r * 0.8, material, 6, r2=r * 0.45)


def octagon(radius, phase=22.5):
    """Cross section about the X axis; with phase=22.5 flat faces lie on +-Y and +-Z."""
    def skin(x):
        """The octagon at station x."""
        return geo.polygon(x, radius, 8, phase)
    return skin


def apothem(radius):
    """Distance from the axis to the flat faces of an octagon of this circumradius."""
    return radius * math.cos(math.pi / 8)


def hull(t, rnd, x0, x1, radius, windows=0.0, deck=5.0, keep=(), rails=True, stripe=True):
    """Faceted pressure hull: dark core, stepped plates, seams with pipes, rows of
    windows, railings. `keep`: (deck, facet) without extras."""
    skin = octagon(radius)
    geo.loft(t, [octagon(radius - 0.45)(x) for x in (x0 + 0.4, x1 - 0.4)], "HullDark")
    n = max(int(round((x1 - x0 - 1.6) / deck)), 1)
    step = (x1 - x0 - 1.6) / n
    lit = []
    for s in range(n):
        a, b = x0 + 0.8 + s * step, x0 + 0.8 + (s + 1) * step
        window_deck = windows > 0 and s % 2 == 0
        for i in range(8):
            roll = rnd.random()
            material = "Hull" if roll < 0.68 else ("HullDark" if roll < 0.88 else "Tank")
            raise_ = rnd.choice((0.0, 0.0, 0.08, 0.14))
            geo.panel(t, skin, i, (a + 0.13, b - 0.13), (a + 0.13, b - 0.13), material, 0.03, 0.97, raise_, 0.6, 0.1, 1)
            if (x_key := (s, i)) and x_key not in keep:
                if window_deck and i in (0, 2, 4, 6, 1, 5) and b - a > 2.5:
                    lit.append((a, b, i, raise_))
                elif rnd.random() < 0.4 and b - a > 2.5:
                    fa = rnd.uniform(0.12, 0.35)
                    geo.panel(t, skin, i, (a + 0.6, b - 0.8), (a + 0.6, b - 0.8),
                               rnd.choice(("Metal", "Hull", "HullDark")), fa, fa + rnd.uniform(0.3, 0.5),
                               raise_ + 0.12, -raise_ + 0.04, 0.05, 1)
    # rows of windows: a small recess per window, so that the size can be read
    for a, b, i, raise_ in lit:
        mid = (a + b) / 2
        geo.panel(t, skin, i, (mid - 0.75, mid + 0.75), (mid - 0.75, mid + 0.75), "Metal", 0.08, 0.92,
                   raise_ + 0.09, 0.1, 0.05, 1)
        width = (skin(0)[(i + 1) % 8] - skin(0)[i]).length * 0.76
        count = max(int(width / 1.15), 1)
        for k in range(count):
            fa = 0.12 + 0.76 * (k + 0.2) / count
            fb = 0.12 + 0.76 * (k + 0.8) / count
            material = "Window" if rnd.random() < windows else "HullDark"
            geo.panel(t, skin, i, (mid - 0.4, mid + 0.4), (mid - 0.4, mid + 0.4), material, fa, fb,
                       raise_ + 0.14, -raise_ - 0.02, 0.02, 1)
    # frames in the seams and at the ends
    for s in range(n + 1):
        x = x0 + 0.8 + s * step
        ring_ = octagon(radius - 0.2)(x)
        for i in range(8):
            beam(t, ring_[i], ring_[(i + 1) % 8], 0.14, "Metal")
    for i in (1, 3, 6):
        p = octagon(radius + 0.02)
        a, b = p(x0 + 0.5)[i], p(x1 - 0.5)[i]
        beam(t, a, b, 0.16, "Accent" if i == 3 else "Metal")
    if rails:
        for face in (90, 270, 0):
            rail(t, x0 + 1.5, x1 - 1.5, apothem(radius) + 0.15, face, offset=radius * 0.24)
    if stripe:
        for i in range(8):
            geo.panel(t, skin, i, (x0 + 1.1, x0 + 2.3), (x0 + 1.1, x0 + 2.3), "Paint", 0.04, 0.96, 0.24, 0.0, 0.06, 1)
    for x, material in ((x0 + 0.35, "Metal"), (x1 - 0.35, "Metal")):
        collar(t, x, radius * 0.99, material)


def collar(t, x, radius, material="Metal", thick=0.7):
    """Octagonal hoop of the given thickness around the X axis at x."""
    geo.lathe(t, [(x - thick / 2, radius - 0.6), (x - thick / 2, radius), (x + thick / 2, radius),
                 (x + thick / 2, radius - 0.6)], 8, material, phase=math.radians(22.5), closed=True)


def flange(t, x, radius=3.9, toward=1, material="Metal"):
    """Coupling flange at a port; the end face lies at x."""
    s = toward
    geo.lathe(t, [(x, 0.0), (x, radius * 0.93), (x + s * 0.15, radius), (x + s * 0.75, radius),
                 (x + s * 0.9, radius * 0.86), (x + s * 0.9, 0.0)], 16, material)
    for k in range(12):
        w = 2 * math.pi * k / 12
        p = Vector((0, math.cos(w), math.sin(w))) * radius * 0.82
        beam(t, p + X * (x + s * 0.6), p + X * (x + s * 1.25), 0.2, "HullDark")


def rail(t, x0, x1, radius, angle, offset=0.0, height=0.55):
    """Handrail with posts along X; angle in degrees, offset sideways."""
    n = geo.radial(angle)
    side = geo.radial(angle + 90) * offset
    a = Vector((x0, 0, 0)) + n * radius + side
    b = Vector((x1, 0, 0)) + n * radius + side
    count = max(int((x1 - x0) / 2.6), 1)
    for k in range(count + 1):
        p = a.lerp(b, k / count)
        beam(t, p - n * 0.25, p + n * height, 0.055, "Accent", 4)
    beam(t, a + n * height, b + n * height, 0.06, "Accent", 4)


def lattice(t, x0, x1, half_y, half_z, bay, chord=0.32, brace=0.16, material="Metal"):
    """Box lattice girder along X."""
    corners = [(-half_y, -half_z), (half_y, -half_z), (half_y, half_z), (-half_y, half_z)]
    n = max(int(round((x1 - x0) / bay)), 1)
    step = (x1 - x0) / n
    for y, z in corners:
        beam(t, (x0, y, z), (x1, y, z), chord, material, 8)
    for k in range(n + 1):
        x = x0 + k * step
        for i, (y, z) in enumerate(corners):
            box(t, (x, y, z), (chord * 3, chord * 2.6, chord * 2.6), "HullDark", chord * 0.5)
            v, w = corners[(i + 1) % 4]
            beam(t, (x, y, z), (x, v, w), brace, material)
            if k < n:
                a, b = ((y, z), (v, w)) if (k + i) % 2 else ((v, w), (y, z))
                beam(t, (x, *a), (x + step, *b), brace * 0.75, material)


def pipes(t, x0, x1, at, count=3, r=0.22, gap=0.55, along=(0, 1, 0), materials=("Metal", "Accent", "Tank")):
    """Bundle of pipes with sleeves and clamps."""
    d = Vector(along)
    for k in range(count):
        o = Vector(at) + d * k * gap
        a, b = o + X * x0, o + X * x1
        beam(t, a, b, r, materials[k % len(materials)], 8)
        x = x0 + 2.0 + k
        while x < x1 - 1:
            beam(t, o + X * x, o + X * (x + 0.45), r * 1.5, "HullDark", 8)
            x += 7.0


# Stencil font on a 5 x 7 grid: polygons that only touch at edges
def _r(u0, v0, u1, v1):
    """Rectangle as a polygon."""
    return ((u0, v0), (u1, v0), (u1, v1), (u0, v1))


_LEFT, _RIGHT = _r(0, 0, 1.1, 7), _r(3.9, 0, 5, 7)
_TOP, _BOTTOM = _r(1.1, 5.9, 5, 7), _r(1.1, 0, 5, 1.1)
GLYPHS = {
    "H": (_LEFT, _RIGHT, _r(1.1, 3, 3.9, 4.1)),
    "E": (_LEFT, _TOP, _r(1.1, 3, 4.2, 4.1), _BOTTOM),
    "F": (_LEFT, _TOP, _r(1.1, 3, 4.2, 4.1)),
    "A": (_r(0, 0, 1.1, 5.4), _r(3.9, 0, 5, 5.4), ((0, 5.4), (5, 5.4), (3.9, 7), (1.1, 7)), _r(1.1, 2.3, 3.9, 3.4)),
    "N": (_LEFT, _RIGHT, ((1.1, 5.1), (3.9, 0), (3.9, 1.9), (1.1, 7))),
    "1": (_r(2, 0, 3.1, 7), ((0.5, 4.8), (2, 5.6), (2, 7), (0.5, 6.0)), _r(0.7, 0, 2, 1.1), _r(3.1, 0, 4.4, 1.1)),
    "2": (_r(0, 5.9, 5, 7), _r(0, 4.6, 1.1, 5.9), _r(3.9, 3.6, 5, 5.9), ((0, 1.1), (1.5, 1.1), (5, 3.6), (3.5, 3.6)),
          _r(0, 0, 5, 1.1)),
    "3": (_r(0, 5.9, 5, 7), _r(3.9, 4.0, 5, 5.9), _r(1, 3, 5, 4.0), _r(3.9, 1.1, 5, 3), _r(0, 0, 5, 1.1)),
    "4": (_r(3.3, 0, 4.4, 7), _r(0, 1.8, 3.3, 2.9), _r(4.4, 1.8, 5, 2.9), ((0, 2.9), (1.4, 2.9), (3.3, 5.4), (3.3, 7))),
    "D": (_LEFT, _r(1.1, 5.9, 3.8, 7), _r(1.1, 0, 3.8, 1.1), _r(3.9, 1.2, 5, 5.8),
          ((3.8, 5.9), (3.9, 5.8), (5, 5.8), (3.8, 7)), ((3.8, 0), (5, 1.2), (3.9, 1.2), (3.8, 1.1))),
    "P": (_LEFT, _TOP, _r(3.9, 4.1, 5, 5.9), _r(1.1, 3, 5, 4.1)),
    "O": (_LEFT, _RIGHT, _r(1.1, 5.9, 3.9, 7), _r(1.1, 0, 3.9, 1.1)),
    "T": (_r(0, 5.9, 5, 7), _r(1.95, 0, 3.05, 5.9)),
    "W": (_LEFT, _RIGHT, _r(1.1, 0, 3.9, 1.1), _r(1.95, 1.1, 3.05, 4.6)),
    "R": (_LEFT, _TOP, _r(3.9, 4.1, 5, 5.9), _r(1.1, 3, 5, 4.1), ((2.2, 3), (3.6, 3), (5, 0), (3.6, 0))),
    "C": (_LEFT, _TOP, _BOTTOM),
    "S": (_r(0, 5.9, 5, 7), _r(0, 4.1, 1.1, 5.9), _r(0, 3, 5, 4.1), _r(3.9, 1.1, 5, 3), _r(0, 0, 5, 1.1)),
    "V": (((0, 7), (1.1, 7), (2.5, 1.8), (2.5, 0), (1.9, 0)), ((5, 7), (3.1, 0), (2.5, 0), (2.5, 1.8), (3.9, 7))),
    " ": (),
}


def lettering(t, text, matrix, height, material="HullDark"):
    """Text in the XY plane of the matrix, bottom left at the origin, height along +Y."""
    s = height / 7
    u = 0.0
    for c in text:
        for outline in GLYPHS[c]:
            geo.loft(t, [[(u + a * s, b * s, z) for a, b in outline] for z in (-0.02, 0.14)], material, matrix)
        u += 6.2 * s


def text_width(text, height):
    """Width of the text as written by `lettering`."""
    return (6.2 * len(text) - 1.2) * height / 7


def board(t, centre, right, up, text, height, margin=0.6):
    """Board with lettering and marking stripes; `centre` lies on its back side."""
    r, v = Vector(right).normalized(), Vector(up).normalized()
    n = r.cross(v)
    width = text_width(text, height)
    m = geo.frame_matrix(Vector(centre), r, v, n)
    box(t, (0, 0, 0.1), (width + 2 * margin, height + 2 * margin, 0.2), "Hull", 0.05, m)
    for s in (-1, 1):
        box(t, (0, s * (height / 2 + margin * 0.6), 0.22), (width + 1.4 * margin, margin * 0.3, 0.08), "Paint", 0.02, m)
    lettering(t, text, m @ Matrix.Translation((-width / 2, -height / 2, 0.2)), height)


def floodlight(t, foot, aim, size=1.1):
    """Floodlight on a short mast, luminous face towards `aim`."""
    foot = Vector(foot)
    outward = Vector((0, foot.y, foot.z)).normalized()
    head = foot + outward * 1.0
    m = geo.along(head, Vector(aim) - head)
    beam(t, foot - outward * 0.3, head, 0.16)
    box(t, (-0.15, 0, 0), (0.6, size + 0.3, size + 0.3), "HullDark", 0.15, m)
    box(t, (0.19, 0, 0), (0.1, size, size), "Lamp", 0.0, m)
