"""Wedge-shaped bow with a recessed sensor carrier (x = 43 to exactly 50).

Metres; nose +X, up +Z, starboard -Y.
"""
from geo import X, Shells, lathe, hull, box, plate, pol, frame_matrix, loft, cylinder
from mathutils import Vector


def nose():
    """The bow object: jaws, sensor spike, sensor windows and plates."""
    t = Shells("Nose")
    # Upper and lower jaw frame the sensor slot
    hull(t, [(x, y, z) for x, b, z0, z1 in ((43.5, 2.6, 0.55, 1.5), (48.9, 0.7, 0.05, 0.35))
               for y in (-b, b) for z in (z0, z1)], "HullDark")
    hull(t, [(x, y, z) for x, b, z0, z1 in ((43.5, 2.6, -2.0, -0.95), (48.2, 0.8, -0.9, -0.6))
               for y in (-b, b) for z in (z0, z1)], "HullDark")
    # Sensor carrier: flat, faceted spike with its tip exactly at x = +50
    hull(t, [(43.0, y, z) for y in (-1.4, 1.4) for z in (-1.1, 0.7)] +
           [(48.0, y, z) for y in (-0.75, 0.75) for z in (-0.6, 0.15)] + [(50.0, 0.0, -0.22)], "Metal")
    for y in (-1, 1):
        hull(t, [(x, y * a, z) for x, a, z in ((44.6, 1.28, -0.45), (44.6, 1.28, 0.1), (47.6, 0.86, -0.4),
                                                  (47.6, 0.86, 0.0)) for y_ in (0,)] +
               [(x, y * (a - 0.3), z) for x, a, z in ((44.6, 1.28, -0.45), (44.6, 1.28, 0.1), (47.6, 0.86, -0.4),
                                                       (47.6, 0.86, 0.0))], "HullDark")
        # only one narrow sensor window per side, a calm tip
        box(t, (45.6, y * (1.4 - 2.6 * 0.13 + 0.02), -0.2), (1.3, 0.14, 0.2), "Window", 0.05)
    # stepped plates on the jaws and flat sensor windows
    for z0, z1, front, back, sign in ((1.5, 0.35, 48.3, 44.4, 1), (-2.0, -0.9, 47.6, 44.4, -1)):
        def z(x, z0=z0, z1=z1, end=48.9 if sign > 0 else 48.2):
            return z0 + (z1 - z0) * (x - 43.5) / (end - 43.5)
        for k, (a, bb, material) in enumerate(((back, back + 1.5, "Hull"), (back + 1.75, front, "HullDark"))):
            hull(t, [(x, y * (2.6 - (x - 43.5) * 0.36), z(x) + sign * h) for x in (a, bb) for y, h in
                       ((-0.82, -0.1), (0.82, -0.1), (-0.66, 0.2), (0.66, 0.2))], material)
            for j in range(3 if k == 0 else 0):
                x = a + 0.3 + j * 0.3
                box(t, (x, 0, z(x) + sign * 0.2), (0.14, 1.0 - k * 0.35, 0.1), "Metal", 0.03)
    for y in (-1, 1):
        for x in (44.0, 45.3):
            a = 2.6 - (x - 43.5) * 0.36
            cylinder(t, (x, y * (a - 0.3), -1.45), (x, y * (a + 0.12), -1.45), 0.26, "Metal", 16, 0.05)
            cylinder(t, (x, y * a, -1.45), (x, y * (a + 0.18), -1.45), 0.14, "HullDark", 12, 0.02)
    return t


def build(rng):
    """All shell collectors of this module; `rng` is unused here."""
    return [nose()]
