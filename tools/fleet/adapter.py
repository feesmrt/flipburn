"""The station side ring for the Swift's small port, a part of its own
(`dock_adapter.glb`).

A port of Harbor 1 or Depot 2 is solid only between 2.38 and 2.62 m from its
axis, around a socket 1.15 m deep. The adapter plugs 1 m into the socket and
offers a seat of 3.5 m, 0.3 m in front of the station's ring face.
"""
import math

from geo import box, cylinder, lathe, ring
from mathutils import Vector

FRONT = 0.3   # the seat above the station's ring face, m
BACK = -1.0   # the plug's end inside the socket


def build(t, matrix):
    """The adapter in the frame `matrix`: local X out of the port, the origin on the
    station's ring face."""
    lathe(t, [(-1.0, 0.0), (-1.0, 2.33), (-0.05, 2.35), (0.0, 2.64), (0.12, 2.6), (0.24, 1.9), (0.3, 1.72),
              (0.3, 1.2), (-0.35, 1.1), (-0.35, 0.0)], 40, "HullDark", matrix)
    # the painted seat the ship's ring lands on
    lathe(t, [(0.18, 1.22), (0.18, 1.95), (0.3, 1.74), (0.3, 1.22)], 40, "Hull", matrix, closed=True)
    for r, k, material, x in ((1.9, 0.07, "Accent", 0.23), (1.62, 0.06, "Metal", 0.24), (1.3, 0.05, "Metal", 0.25), (2.45, 0.08, "Accent", 0.12),
                              (0.75, 0.05, "Metal", -0.34)):
        ring(t, x, r, k, material, 40, 6, matrix)
    # the glowing cross on the floor that the camera in the ship's hatch aims at, as in the ports
    box(t, (-0.31, 0, 0), (0.1, 1.36, 0.1), "Window", 0.0, matrix)
    box(t, (-0.31, 0, 0), (0.1, 0.1, 1.36), "Window", 0.0, matrix)
    for k in range(12):
        w = math.radians(30 * k + 15)
        a = matrix @ Vector((0.05, 2.12 * math.cos(w), 2.12 * math.sin(w)))
        b = matrix @ Vector((0.26, 2.02 * math.cos(w), 2.02 * math.sin(w)))
        cylinder(t, a, b, 0.11, "Metal", 8, 0.03)
