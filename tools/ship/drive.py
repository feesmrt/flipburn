"""Fusion drive with magnetic nozzle and shadow shield (x = -50 to -32).

Metres; nose +X, up +Z, starboard -Y. The nozzle exit ring has exactly radius 7.5
at x = -50.
"""
from mathutils import Matrix, Vector

from geo import (X, Shells, lathe, hull, box, curve, panel, pol, radial, frame_matrix, ring, pipe, loft, polygon,
                 cylinder)

WALL = [(-49.93, 6.52), (-48.0, 5.3), (-45.5, 3.9), (-43.0, 2.7), (-41.5, 2.3)]


def nozzle():
    """The drive object: nozzle wall, coil rings, struts and the faceted reactor housing."""
    t = Shells("Nozzle")
    # smooth inner nozzle wall
    outer = [(x, r + 0.3) for x, r in WALL]
    lathe(t, outer + [(-41.5, 0.0), (-42.0, 0.0), (-42.0, 2.0)] + [(x, r) for x, r in reversed(WALL[:-1])], 64,
         "Nozzle", closed=True)
    # exit ring: outside exactly radius 7.5 at x = -50
    lathe(t, [(-50.0, 6.7), (-50.0, 7.5), (-49.45, 7.5), (-48.9, 6.95), (-48.9, 6.1), (-49.6, 6.45)], 64, "HullDark",
         closed=True)
    lathe(t, [(-49.42, 7.22), (-49.3, 7.38), (-49.05, 7.13), (-49.17, 7.0)], 64, "Glow", closed=True)
    # flux guide vanes at the exit
    for i in range(48):
        w = i * 7.5
        hull(t, [(x, y, z) for x, b, z in ((-49.42, 0.17, 7.05), (-49.42, 0.17, 7.42), (-48.84, 0.14, 6.75),
                                              (-48.84, 0.14, 7.02)) for y in (-b, b)],
               "Metal", frame_matrix(pol(0, 0, w), X, radial(w + 90), radial(w)))
    # ribs and feed lines on the nozzle wall
    for x in (-48.6, -45.9, -43.6):
        ring(t, x, curve(WALL, x) + 0.32, 0.12, "Metal", 64, 6)
    for i in range(16):
        w = i * 22.5
        pipe(t, [pol(x, curve(WALL, x) + 0.36, w) for x in (-49.3, -48.0, -45.5, -43.0, -41.6)], 0.09,
             "Accent" if i % 4 == 0 else "Metal", 8, rounded=False)
    # coil rings with glowing gaps
    for x, r, b in ((-47.0, 6.55, 1.0), (-44.7, 5.25, 0.9), (-42.6, 4.15, 0.8)):
        inner = curve(WALL, x) + 0.15
        for dx in (-b / 2 - 0.06, b / 2 - 0.16):
            lathe(t, [(x + dx, r - 0.7), (x + dx, r - 0.16), (x + dx + 0.07, r - 0.04), (x + dx + 0.15, r - 0.04),
                     (x + dx + 0.22, r - 0.16), (x + dx + 0.22, r - 0.7)], 64, "HullDark", closed=True)
        for dx in (-0.27, 0.27):
            for k, rr in enumerate((r - 0.17, r - 0.42)):
                ring(t, x + dx + k * 0.02, rr, 0.13, "Metal", 64, 8)
        for i in range(16):
            w = i * 22.5 + 11.25
            box(t, (0, 0, 0), (b + 0.2, 0.34, 0.5), "HullDark", 0.08,
                   frame_matrix(pol(x, r - 0.3, w), X, radial(w + 90), radial(w)))
        lathe(t, [(x - 0.09, r - 0.6), (x - 0.09, r - 0.1), (x + 0.09, r - 0.1), (x + 0.09, r - 0.6)], 64, "Glow",
             closed=True)
        for i in range(8):
            w = i * 45
            box(t, (0, 0, 0), (b * 0.8, 0.5, max(r - 0.45 - inner, 0.4)), "Metal", 0.08,
                   frame_matrix(pol(x, (r - 0.45 + inner) / 2, w), X, radial(w + 90), radial(w)))
    # eight strong longitudinal struts as blades
    for i in range(8):
        w = 22.5 + i * 45
        m = frame_matrix(Vector(), X, radial(w), X.cross(radial(w)))
        shape = [(-49.75, 6.95), (-49.2, 7.45), (-44.0, 5.75), (-39.0, 4.5), (-38.2, 3.3), (-41.0, 3.55),
                (-44.5, 4.65), (-48.7, 6.65)]
        for k, material, d in ((0, "Hull", 0.3),):
            hull_outline(t, m, shape[:3] + [shape[6], shape[7]], material, d)
            hull_outline(t, m, [shape[2], shape[3], shape[4], shape[5], shape[6]], material, d * 0.96)
    # reactor housing, faceted
    lathe(t, [(-41.85, 0.0), (-41.85, 2.7), (-40.8, 3.5), (-37.2, 3.5), (-36.0, 2.8), (-34.4, 2.8), (-34.4, 0.0)], 8,
         "HullDark", phase=0.3927)

    def skin(x):
        """Octagonal cross section of the reactor housing at x."""
        return polygon(x, curve([(-42.0, 2.9), (-40.8, 3.75), (-37.2, 3.75), (-36.0, 3.0)], x), 8, 22.5)

    for i in range(8):
        panel(t, skin, i, (-41.3, -36.6), (-40.4, -36.0), "Hull" if i % 2 else "Metal", 0.08, 0.92, 0.1, 0.45,
               kinks=(-40.8, -37.2))
    for i in range(8):
        w = i * 45
        pipe(t, [pol(-36.4, 3.0, w), pol(-37.0, 4.3, w), pol(-40.4, 4.35, w), pol(-41.6, 3.0, w)], 0.16,
             "Accent" if i % 4 == 0 else "Metal", 8)
    for x, r in ((-40.6, 3.62), (-39.0, 3.78), (-37.4, 3.62)):
        ring(t, x, r, 0.16, "HullDark", 64, 10)
    return t


def hull_outline(t, m, shape, material, thickness):
    """Flat blade from a convex outline in a plane through the axis."""
    hull(t, [(x, r, z) for x, r in shape for z in (-thickness, thickness)], material, m)


def shield():
    """The shadow shield object with its bracing to the spine."""
    t = Shells("Shield")
    n = 12
    lathe(t, [(-34.6, 0.0), (-34.6, 9.4), (-34.0, 10.7), (-33.6, 10.7), (-33.1, 8.0), (-32.4, 3.6), (-32.4, 0.0)], n,
         "HullDark")

    def skin(x):
        """Cross section of the shield front at x."""
        return polygon(x, curve([(-33.6, 10.7), (-33.1, 8.0), (-32.4, 3.6)], x), n)

    for i in range(n):
        # segment plates on the front
        panel(t, skin, i, (-33.5, -33.14), (-33.5, -33.14), "Metal" if i % 3 == 0 else "Hull", 0.06, 0.94, 0.14,
               0.25, 0.08, 3)
        panel(t, skin, i, (-33.02, -32.62), (-33.02, -32.62), "HullDark" if i % 3 else "Metal", 0.08, 0.92, 0.13,
               0.25, 0.08, 3)
        w = i * 30 + 15
        m = frame_matrix(pol(0, 0, w), X, radial(w + 90), radial(w))
        hull(t, [(x, y, z) for x, b, z in ((-34.3, 2.4, 10.0), (-33.7, 2.4, 10.0), (-34.15, 1.7, 11.15),
                                                (-33.85, 1.7, 11.15)) for y in (-b, b)],
               "Accent" if i % 4 == 1 else "Metal", m)
    shield_back(t)
    # bracing to the spine, between the tanks
    for i in range(6):
        cylinder(t, pol(-33.2, 8.6, i * 60), pol(-28.0, 2.9, i * 60), 0.24, "Metal", 8)
    return t


def shield_back(t):
    """Aft side: tile segments, coolant channels and the drive mounts."""
    def trapezoid(m, r0, r1, d0, d1, material, chamfer=0.1, base=-34.47):
        """Trapezoidal tile of one 30 degree segment between radii r0 and r1; d0 is the side gap, d1 its aft face."""
        points = []
        for x, shrink_by in ((base, 0.0), (d1 + chamfer, 0.0), (d1, chamfer)):
            for r, s in ((r0 + shrink_by, 1), (r1 - shrink_by, 1)):
                b = r * 0.2679 - d0 - shrink_by
                points += [(x, -b, r), (x, b, r)]
        hull(t, points, material, m)

    for i in range(12):
        w = i * 30 + 15
        m = frame_matrix(pol(0, 0, w), X, radial(w + 90), radial(w))
        trapezoid(m, 3.9, 5.7, 0.16, -34.86, "Metal" if i % 3 == 1 else "HullDark")
        trapezoid(m, 6.2, 8.9, 0.18, -34.92, "HullDark" if i % 3 else "Metal")
        trapezoid(m, 6.7, 8.3, 0.55, -35.02, "Metal" if i % 3 else "HullDark", 0.06, -34.75)
        for k in range(4):
            box(t, (-34.9, 0, 4.25 + k * 0.38), (0.2, 1.1 + k * 0.18, 0.13), "Metal", 0.04, m)
        # radial coolant channels on the segment borders
        g = i * 30
        cylinder(t, pol(-34.72, 3.3, g), pol(-34.72, 9.25, g), 0.17, "Metal", 10)
        for r in (5.95, 9.05):
            cylinder(t, pol(-34.98, r, g), pol(-34.38, r, g), 0.3, "Accent" if (i % 4 == 0 and r < 7) else "HullDark",
                     12, 0.08)
    for r, d in ((5.95, 0.19), (9.1, 0.15), (3.5, 0.22)):
        for i in range(12):
            cylinder(t, pol(-34.72, r, i * 30), pol(-34.72, r, i * 30 + 30), d, "Metal", 10)
            cylinder(t, pol(-34.92, r, i * 30 + 4), pol(-34.92, r, i * 30 + 26), d * 0.5,
                     "HullDark", 8)
    # drive mounts: eight heavy struts with foot plates
    for i in range(8):
        w = i * 45
        foot, head = pol(-34.9, 7.55, w), pol(-39.6, 3.4, w)
        cylinder(t, head, foot, 0.27, "Metal", 14, 0.06)
        cylinder(t, head.lerp(foot, 0.55), head.lerp(foot, 0.96), 0.4, "Hull", 14, 0.08)
        box(t, (0, 0, 0), (0.55, 1.2, 1.2), "HullDark", 0.2,
               frame_matrix(pol(-34.85, 7.55, w), X, radial(w + 90), radial(w)))
        cylinder(t, head - radial(w + 90) * 0.5, head + radial(w + 90) * 0.5, 0.36, "HullDark", 12, 0.08)


def build(rng):
    """All shell collectors of this module; `rng` is unused here."""
    return [nozzle(), shield()]
