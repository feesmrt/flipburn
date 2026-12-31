"""Where the guns of the fleet stand: faired plinths that grow out of the hull, and
what a gun on them can see.

The guns themselves are not part of a ship's file: the game places `pdc.glb` on the
mounts, scaled. The numbers of the gun are those of `tools/pdc/model.py`, those of
a mount and its field of fire those of `mission::defence::mounts`.
"""
import math

import numpy as np
from mathutils import Matrix, Vector
from mathutils.bvhtree import BVHTree

import common as c
from geo import X, cylinder, frame_matrix, hull, lathe, pol, radial

FLANGE = 1.72      # radius of the gun's base at scale 1
PIVOT = 1.75       # trunnion above the mounting surface
MUZZLE = 4.3       # trunnion to muzzle
ELEVATION = (-10.0, 85.0)
MARGIN = 0.4       # room a line of fire keeps from the hull shapes, m
DIRECTIONS = 6000


def ship_tree(ship):
    """BVH of the fixed parts built so far and the shared parts in their places."""
    points, faces = [], []

    def add(t, m):
        n = len(points)
        points.extend(m @ p for p in t.points)
        faces.extend([[n + i for i in f] for f in t.faces])

    for t in ship.parts.values():
        add(t, Matrix())
    for key, m in ship.instances:
        add(ship.meshes[key], m)
    return BVHTree.FromPolygons(points, faces)


def forward_of(up):
    """Where the yaw of a gun is zero: the nose laid into the mounting surface."""
    u = Vector(up).normalized()
    return (X - u * u.x).normalized()


def plinth(ship, name, x, angle, scale, height, forward_limit=None, centre=(0.0, 0.0)):
    """A mount at station x on the hull at `angle` (degrees from +Y towards +Z) as
    seen from the line through `centre` = (y, z): the gun's base stands `height`
    above the hull, on a faired plinth with panel lines."""
    tree = ship_tree(ship)
    up = radial(angle)
    origin = Vector((x, centre[0], centre[1]))
    r = FLANGE * scale
    u, v = forward_of(up), up.cross(forward_of(up))

    def surface_at(p):
        """How far along `up` the hull is under the point p of the base plane."""
        hit = tree.ray_cast(p + up * 60.0, -up, 120.0)[0]
        return None if hit is None else (hit - p).dot(up)

    ring = [(math.cos(math.radians(22.5 + 45 * k)), math.sin(math.radians(22.5 + 45 * k))) for k in range(8)]
    # the highest point under the flange
    heights = [surface_at(origin + (u * a + v * b) * r * f) for f in (0.3, 0.7, 1.0) for a, b in ring]
    heights = [h for h in heights + [surface_at(origin)] if h is not None]
    if not heights:
        raise ValueError(f"no hull under the mount {name}")
    top = max(heights) + height
    position = origin + up * top
    foot, head = [], []
    for a, b in ring:
        p = origin + u * a * r * 1.6 + v * b * r * 1.25
        h = surface_at(p)
        h = min(top - 0.25 * r, h) if h is not None else max(heights) - 0.6 * r
        foot.append(p + up * (h - 0.2))
        head.append(position + u * a * r * 1.12 + v * b * r * 1.12 - up * 0.06)
    t = ship.shells("GunMounts")
    hull(t, foot + head, "HullDark")
    middle = sum(foot + head, Vector()) / 16
    for i in range(8):
        j = (i + 1) % 8
        quad = [foot[i], foot[j], head[j], head[i]]
        normal = (quad[1] - quad[0]).cross(quad[3] - quad[0])
        if normal.length < 1e-6:
            continue
        normal.normalize()
        if normal.dot(sum(quad, Vector()) / 4 - middle) < 0:
            normal = -normal
        across = lambda f, g: quad[0].lerp(quad[1], f).lerp(quad[3].lerp(quad[2], f), g)
        inner = [across(0.07, 0.3), across(0.93, 0.3), across(0.93, 0.9), across(0.07, 0.9)]
        hull(t, [q + normal * d for q in inner for d in (-0.05, 0.05 * scale + 0.02)], "Hull")
    frame = frame_matrix(position, up, v, up.cross(v))
    lathe(t, [(-0.12, 0.0), (-0.12, r * 1.08), (-0.03, r * 1.08), (0.0, r * 1.02), (0.0, 0.0)], 24, "Matte", frame)
    for k in range(12):
        w = math.radians(30 * k)
        q = position + (u * math.cos(w) + v * math.sin(w)) * r * 1.04
        cylinder(t, q - up * 0.04, q + up * 0.035, 0.07 * scale + 0.01, "Metal", 6)
    ship.mounts.append(dict(name=name, pos=position, up=up, scale=scale, forward_limit=forward_limit))
    return position


# ---------------------------------------------------------------- field of fire

def directions(count=DIRECTIONS):
    """Evenly spread directions (Fibonacci), as in `tools/pdc/mounts.py`."""
    i = np.arange(count) + 0.5
    z = 1 - 2 * i / count
    r = np.sqrt(1 - z * z)
    a = i * 2.399963229728653
    return np.stack([r * np.cos(a), r * np.sin(a), z], axis=1)


def allowed(mount, d):
    """Mask of the directions within elevation and forward limit."""
    up = np.array(mount["up"].normalized())
    height = d @ up
    low, high = (math.sin(math.radians(e)) for e in ELEVATION)
    result = (height >= low) & (height <= high)
    if mount["forward_limit"] is not None:
        result &= d[:, 0] >= math.cos(math.radians(mount["forward_limit"])) - 1e-12
    return result


def pivot_of(mount):
    return mount["pos"] + mount["up"].normalized() * PIVOT * mount["scale"]


def seen_mesh(tree, mount, d, reach=600.0):
    """Which directions a gun sees past the real mesh."""
    result = allowed(mount, d)
    pivot = pivot_of(mount)
    for k in np.nonzero(result)[0]:
        if tree.ray_cast(pivot, Vector(d[k].tolist()), reach)[0] is not None:
            result[k] = False
    return result


def shares(views, within=None):
    """(share seen by at least one, by at least two)."""
    count = np.sum(views, axis=0)
    if within is not None:
        count = count[within]
    return float(np.mean(count >= 1)), float(np.mean(count >= 2))
