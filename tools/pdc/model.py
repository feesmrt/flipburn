"""Geometry of the point defence gun (own design): a six barrel rotary gun in an armoured yoke.

Metres, Blender axes: barrels point to +X at rest, up +Z, the origin lies on the
mounting surface (only a
plug reaches below it). Built from the closed shells of `tools/ship/geo.py`, one object
per moving part, all in gun coordinates (`export.py` moves the origins to the pivots):

- ``Base``    bolted flange on the hull, does not move
- ``Turret``  turns about Z (pivot `TURRET`): platform, yoke cheeks, ammunition drum and feed
- ``Cradle``  raises about Y (pivot `TRUNNION`): armoured housing, sensor eye
- ``Barrels`` spins about X (pivot `SPIN`): rotor, six barrels, clamps, muzzle ring
"""
import math
import os
import sys

import bpy
from mathutils import Matrix, Vector

sys.dont_write_bytecode = True
sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "ship"))

import geo
from geo import X, Shells, band, box, cylinder, hull, lathe, pipe

TURRET_Z = 0.38
P = 1.75  # height of the trunnion axis
TURRET = Vector((0, 0, TURRET_Z))
TRUNNION = Vector((0, 0, P))
SPIN = Vector((1.5, 0, P))
MUZZLE = Vector((4.3, 0, P))
ELEVATION = (-10.0, 85.0)
COLLECTION = "PDC"
PARTS = ("Base", "Turret", "Cradle", "Barrels")


def prism(t, outline, y0, y1, c, material):
    """Convex outline [(x, z)] pulled from y0 to y1 with chamfered side edges."""
    cx = sum(p[0] for p in outline) / len(outline)
    cz = sum(p[1] for p in outline) / len(outline)
    points = []
    for y, inset in ((y0, c), (y0 + c, 0), (y1 - c, 0), (y1, c)):
        for x, z in outline:
            d = math.hypot(cx - x, cz - z)
            points.append((x + (cx - x) / d * inset, y, z + (cz - z) / d * inset))
    hull(t, points, material)


def disc(t, z0, z1, r, material, sides=24, c=0.03, x=0.0, y=0.0):
    """Upright chamfered cylinder."""
    cylinder(t, (x, y, z0), (x, y, z1), r, material, sides, c)


def bolt_y(t, x, y, z, side, r=0.045):
    """Hex bolt head on a face that looks towards side * Y."""
    cylinder(t, (x, y - side * 0.03, z), (x, y + side * 0.035, z), r, "Metal", 6, 0.01)


def bolt_z(t, x, y, z, r=0.04):
    """Hex bolt head on a face that looks up."""
    disc(t, z - 0.03, z + 0.035, r, "Metal", 6, 0.01, x, y)


def base():
    """Flange with bolt circle, collar and bearing ring."""
    t = Shells("Base")
    # plug below the mounting surface: hidden on flat ground, fills the gap on curved armour
    disc(t, -0.65, 0.04, 1.3, "HullDark", 16, 0.06)
    disc(t, 0.0, 0.13, 1.72, "Metal", 32, 0.04)
    disc(t, 0.09, 0.29, 1.42, "HullDark", 16, 0.05)
    disc(t, 0.26, 0.41, 1.16, "Metal", 48, 0.025)
    for k in range(20):
        a = 2 * math.pi * (k + 0.5) / 20
        disc(t, 0.10, 0.165, 0.095, "HullDark", 12, 0.012, 1.57 * math.cos(a), 1.57 * math.sin(a))
        disc(t, 0.14, 0.215, 0.06, "Metal", 6, 0.012, 1.57 * math.cos(a), 1.57 * math.sin(a))
    # stiffening ribs between flange and collar, and two amber index blocks
    for k in range(8):
        m = Matrix.Rotation(2 * math.pi * k / 8, 4, "Z")
        hull(t, [(x, y, z) for y in (-0.055, 0.055) for x, z in ((1.32, 0.11), (1.485, 0.115), (1.32, 0.27))], "Metal", m)
    for k in (1, 5):
        m = Matrix.Rotation(2 * math.pi * (k + 0.5) / 8, 4, "Z")
        box(t, (1.41, 0, 0.21), (0.16, 0.42, 0.14), "Accent", 0.03, m)
    return t


def ammunition(t):
    """Drum on the starboard side of the yoke with its bracket and the linked feed."""
    cy, cz, r = -1.55, 1.04, 0.54
    cylinder(t, (-0.93, cy, cz), (0.33, cy, cz), r, "HullDark", 24, 0.08)
    frame = Matrix.Translation((0, cy, cz))
    for x in (-0.72, -0.30, 0.12):
        band(t, x - 0.05, x + 0.05, r - 0.08, r + 0.037, "Metal", 24, frame, 0.015)
    band(t, -0.6, -0.42, r - 0.08, r + 0.012, "Accent", 24, frame, 0.01)
    band(t, -0.19, 0.01, r - 0.08, r + 0.014, "Hull", 24, frame, 0.01)
    # end caps: hub and bolts in front, a dark lid behind
    cylinder(t, (0.29, cy, cz), (0.42, cy, cz), 0.3, "Metal", 16, 0.03)
    cylinder(t, (0.40, cy, cz), (0.47, cy, cz), 0.12, "Accent", 8, 0.015)
    cylinder(t, (-1.03, cy, cz), (-0.89, cy, cz), 0.36, "Metal", 16, 0.04)
    for k in range(8):
        a = 2 * math.pi * k / 8
        y, z = cy + 0.4 * math.cos(a), cz + 0.4 * math.sin(a)
        cylinder(t, (0.31, y, z), (0.365, y, z), 0.035, "Metal", 6, 0.008)
    # bracket: shelf from the platform and two straps
    box(t, (-0.3, -1.22, 0.62), (1.05, 0.62, 0.11), "Metal", 0.03)
    box(t, (-0.3, -1.53, 0.55), (0.8, 0.3, 0.14), "HullDark", 0.04)
    # feed: separate links along a curve from the drum into the hollow trunnion
    a, b, c = Vector((-0.02, -1.66, 1.50)), Vector((0, -1.86, 2.42)), Vector((0, -1.17, 1.82))
    n = 13
    path = [a * (1 - s) ** 2 + b * 2 * s * (1 - s) + c * s * s for s in (i / n for i in range(n + 1))]
    pipe(t, path, 0.07, "HullDark", 8, False)
    for i in range(n):
        p, q = path[i], path[i + 1]
        d = (q - p).normalized()
        m = geo.frame_matrix((p + q) / 2, X.copy(), d, X.cross(d))
        box(t, (0, 0, 0), (0.36, (q - p).length * 0.8, 0.17), "Accent" if i % 4 == 1 else "Metal", 0.035, m)
    box(t, (-0.02, -1.63, 1.55), (0.5, 0.36, 0.2), "Hull", 0.05)


def turret():
    """Turning platform with gear ring, yoke cheeks and the electronics box."""
    t = Shells("Turret")
    disc(t, 0.385, 0.53, 1.19, "HullDark", 48, 0.02)
    for k in range(56):
        m = Matrix.Rotation(2 * math.pi * k / 56, 4, "Z")
        box(t, (1.215, 0, 0.465), (0.09, 0.065, 0.085), "Metal", 0.012, m)
    disc(t, 0.51, 0.70, 1.36, "Hull", 12, 0.06)
    disc(t, 0.545, 0.605, 1.375, "Accent", 12, 0.01)
    for k in range(12):
        a = 2 * math.pi * (k + 0.5) / 12
        bolt_z(t, 1.19 * math.cos(a), 1.19 * math.sin(a), 0.70, 0.038)
    for s in (-1, 1):
        lo, hi = sorted((s * 0.75, s * 1.04))
        prism(t, [(-0.98, 0.64), (1.0, 0.64), (0.52, 1.72), (0.27, 2.1), (-0.3, 2.13), (-0.8, 1.6)], lo, hi, 0.08, "Hull")
        # raised dark armour plate, a lighter strake and the foot
        lo, hi = sorted((s * 0.99, s * 1.12))
        prism(t, [(-0.74, 0.8), (0.68, 0.8), (0.34, 1.38), (-0.55, 1.34)], lo, hi, 0.045, "HullDark")
        lo, hi = sorted((s * 1.08, s * 1.15))
        prism(t, [(-0.45, 0.93), (0.36, 0.93), (0.24, 1.12), (-0.45, 1.12)], lo, hi, 0.025, "Hull")
        lo, hi = sorted((s * 0.72, s * 1.17))
        prism(t, [(-1.06, 0.66), (1.1, 0.66), (0.97, 0.83), (-0.95, 0.83)], lo, hi, 0.04, "Metal")
        for x, z, y in ((-0.63, 0.88, 1.12), (0.55, 0.88, 1.12), (-0.47, 1.26, 1.12), (0.28, 1.28, 1.12),
                        (-0.86, 0.745, 1.17), (0.86, 0.745, 1.17), (-0.5, 1.87, 1.04), (0.3, 1.9, 1.04)):
            bolt_y(t, x, s * y, z, s)
        cylinder(t, (0, s * 0.98, P), (0, s * 1.17, P), 0.3, "Metal", 24, 0.04)
        band(t, -0.035, 0.035, 0.2, 0.325, "HullDark", 24,
             Matrix.Translation((0, s * 1.12, P)) @ Matrix.Rotation(math.pi / 2, 4, "Z"), 0.01)
        for k in range(6):
            a = 2 * math.pi * k / 6
            bolt_y(t, 0.235 * math.cos(a), s * 1.17, P + 0.235 * math.sin(a), s, 0.03)
    cylinder(t, (0, 1.14, P), (0, 1.22, P), 0.15, "Accent", 8, 0.02)
    # electronics box with cooling louvres, cable runs to the drum and the far cheek
    prism(t, [(-1.33, 0.66), (-0.78, 0.66), (-0.86, 1.08), (-1.24, 1.03)], -0.68, 0.68, 0.07, "HullDark")
    for i in range(7):
        box(t, (-1.10, -0.48 + i * 0.16, 1.055), (0.31, 0.055, 0.075), "Metal", 0.012)
    box(t, (-1.305, 0, 0.84), (0.07, 0.9, 0.2), "Hull", 0.025)
    box(t, (-1.335, 0.3, 0.84), (0.04, 0.14, 0.07), "Glow", 0.012)
    for y, z, out, end in ((-0.55, 0.78, 0.0, 0.0), (-0.38, 0.73, 0.1, 0.11)):
        pipe(t, [(-1.2, y, z), (-1.38 - out, y - 0.25, z), (-1.16 - out, -1.05 - end, z), (-0.85 - end, -1.3, z)],
             0.035, "HullDark", 8)
    pipe(t, [(-1.2, 0.55, 0.78), (-1.3, 0.86, 0.75), (-0.82, 1.08, 0.9), (-0.6, 1.08, 1.45)], 0.035, "HullDark", 8)
    ammunition(t)
    return t


def cradle():
    """Armoured housing between the cheeks with the trunnion shaft and the sensor eye."""
    t = Shells("Cradle")
    cylinder(t, (0, -1.0, P), (0, 1.3, P), 0.15, "Metal", 16, 0.02)
    prism(t, [(-0.78, P - 0.30), (-0.50, P - 0.44), (0.70, P - 0.44), (1.20, P - 0.30), (1.20, P + 0.26),
              (0.55, P + 0.46), (-0.55, P + 0.46), (-0.78, P + 0.25)], -0.56, 0.56, 0.10, "Hull")
    for s in (-1, 1):
        # side armour with cooling slots
        lo, hi = sorted((s * 0.50, s * 0.645))
        prism(t, [(-0.55, P - 0.31), (0.86, P - 0.31), (0.97, P + 0.05), (0.60, P + 0.31), (-0.55, P + 0.31)],
              lo, hi, 0.05, "HullDark")
        for i in range(6):
            box(t, (0.14 + i * 0.12, s * 0.652, P + 0.01), (0.052, 0.045, 0.34 - 0.03 * max(i - 3, 0)), "Metal", 0.012)
        cylinder(t, (-0.22, s * 0.60, P), (-0.22, s * 0.69, P), 0.19, "Metal", 16, 0.03)
        for x, z in ((-0.46, 0.22), (-0.46, -0.22), (0.83, -0.23)):
            bolt_y(t, x, s * 0.645, P + z, s, 0.035)
        # recoil dampers below the gun
        cylinder(t, (0.2, s * 0.3, P - 0.47), (1.32, s * 0.3, P - 0.47), 0.085, "Metal", 12, 0.02)
        cylinder(t, (0.1, s * 0.3, P - 0.47), (0.75, s * 0.3, P - 0.47), 0.11, "HullDark", 12, 0.025)
    # mantlet: octagonal collar around the rotor
    prism(t, [(1.10, P - 0.54), (1.38, P - 0.50), (1.50, P - 0.24), (1.50, P + 0.24), (1.38, P + 0.45), (1.10, P + 0.47)],
          -0.47, 0.47, 0.13, "HullDark")
    band(t, 1.47, 1.55, 0.35, 0.44, "Metal", 32, Matrix.Translation((0, 0, P)), 0.015)
    for y, z in ((-0.31, 0.33), (0.31, 0.33), (-0.31, -0.33), (0.31, -0.33)):
        cylinder(t, (1.46, y, P + z), (1.535, y, P + z), 0.04, "Metal", 6, 0.01)
    # hatch with louvres on top, amber strip and rear cap
    prism(t, [(-0.44, P + 0.42), (0.46, P + 0.42), (0.31, P + 0.555), (-0.36, P + 0.555)], -0.31, 0.31, 0.045, "HullDark")
    for i in range(5):
        box(t, (-0.28 + i * 0.12, 0, P + 0.565), (0.045, 0.46, 0.045), "Metal", 0.01)
    box(t, (-0.63, 0, P + 0.42), (0.14, 0.86, 0.10), "Accent", 0.025)
    prism(t, [(-0.88, P - 0.22), (-0.72, P - 0.28), (-0.72, P + 0.22), (-0.88, P + 0.17)], -0.4, 0.4, 0.05, "Metal")
    for y in (-0.22, 0.22):
        cylinder(t, (-0.93, y, P), (-0.85, y, P), 0.12, "HullDark", 12, 0.02)
    sensor(t)
    return t


def sensor(t):
    """Sensor head on the port end of the trunnion: looks where the gun looks."""
    y0, y1 = 1.21, 1.66
    ym = (y0 + y1) / 2
    prism(t, [(-0.42, P - 0.22), (0.30, P - 0.29), (0.54, P - 0.17), (0.54, P + 0.17), (0.30, P + 0.29), (-0.42, P + 0.20)],
          y0, y1, 0.07, "Hull")
    cylinder(t, (0.50, ym, P), (0.69, ym, P), 0.165, "HullDark", 20, 0.025)
    band(t, 0.66, 0.715, 0.105, 0.14, "Glow", 20, Matrix.Translation((0, ym, P)), 0.01)
    cylinder(t, (0.64, ym, P), (0.70, ym, P), 0.095, "Window", 20, 0.03)
    box(t, (0.5, ym, P + 0.235), (0.34, 0.36, 0.07), "HullDark", 0.025)
    box(t, (-0.16, y1, P), (0.36, 0.08, 0.24), "HullDark", 0.025)
    box(t, (-0.45, ym, P), (0.09, 0.3, 0.3), "Metal", 0.025)
    cylinder(t, (-0.2, y1 - 0.08, P + 0.2), (-0.2, y1 - 0.08, P + 0.52), 0.022, "Metal", 8, 0.005)


def barrels():
    """Rotor, six barrels, clamps and muzzle ring; exactly six-fold about the spin axis."""
    t = Shells("Barrels")
    end = MUZZLE.x

    def along_axis(a, b, r, material, sides=24, c=0.02):
        cylinder(t, (a, 0, P), (b, 0, P), r, material, sides, c)

    along_axis(0.95, 1.66, 0.33, "HullDark", 24, 0.05)
    along_axis(1.6, end - 0.12, 0.085, "Metal", 12)
    for a, b, r, material in ((1.68, 1.82, 0.375, "Metal"), (2.56, 2.68, 0.36, "Metal"), (3.36, 3.46, 0.35, "Metal"),
                              (end - 0.34, end - 0.11, 0.385, "HullDark")):
        along_axis(a, b, r, material, 24, 0.025)
    frame = Matrix.Translation((0, 0, P))
    band(t, end - 0.27, end - 0.18, 0.3, 0.41, "Accent", 24, frame, 0.015)
    for k in range(6):
        a = 2 * math.pi * k / 6
        m = Matrix.Translation((0, 0.25 * math.cos(a), P + 0.25 * math.sin(a)))
        lathe(t, [(1.3, 0.102), (2.12, 0.102), (2.18, 0.076), (end - 0.07, 0.076), (end - 0.045, 0.094), (end, 0.094),
                  (end, 0.048), (end - 0.3, 0.048), (end - 0.3, 0)], 12, "Metal", m)
    return t


def build():
    """Build the four parts as objects into a new collection and return it."""
    collection = bpy.data.collections.new(COLLECTION)
    bpy.context.scene.collection.children.link(collection)
    materials = [geo.material(n) for n in geo.MATERIALS]
    for part in (base(), turret(), cradle(), barrels()):
        part.to_object(collection, materials)
    return collection


def move(obj, offset):
    """Shift the vertices of `obj`; its origin stays."""
    obj.data.transform(Matrix.Translation(offset))


def assemble(objects):
    """Parent the parts into the node tree of the file and move the origins to the pivots.

    `objects` maps a part name to its object, built in gun coordinates. Returns the
    empty at the muzzle."""
    pivots = {"Base": Vector(), "Turret": TURRET, "Cradle": TRUNNION, "Barrels": SPIN}
    parents = {"Turret": "Base", "Cradle": "Turret", "Barrels": "Cradle"}
    for name, obj in objects.items():
        obj.name = obj.data.name = name
        move(obj, -pivots[name])
    for name, parent in parents.items():
        objects[name].parent = objects[parent]
        objects[name].location = pivots[name] - pivots[parent]
    muzzle = bpy.data.objects.new("Muzzle", None)
    bpy.context.scene.collection.objects.link(muzzle)
    muzzle.parent = objects["Cradle"]
    muzzle.location = MUZZLE - TRUNNION
    return muzzle
