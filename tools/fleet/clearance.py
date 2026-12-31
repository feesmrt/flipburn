"""Do moving parts run through anything, are the thruster jets free, and can the
guns turn? Checks the source scene before it is baked.

Run: blender -b --factory-startup -P tools/fleet/clearance.py -- [ships ...]
"""
import math
import os
import sys

sys.dont_write_bytecode = True
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import bpy
from mathutils import Matrix, Vector
from mathutils.bvhtree import BVHTree

import fleet
import guns
import model    # tools/pdc/model.py
import thrusters

SHARES = (0.0, 0.05, 0.1, 0.15, 0.18, 0.25, 0.4, 0.6, 0.8, 1.0)
TURNS = (0, 15, 30, 45, 60, 75, 90, 120, 135, 150, 180, -45, -90, -135)
# parts that must not cut into each other where one can see it
APART = {
    "swift": (("GunMounts", "Canopy"), ("GunMounts", "Airlock"), ("GunMounts", "Thrusters"), ("GunMounts", "Names"),
              ("Names", "Airlock"), ("Thrusters", "Ridge"), ("Thrusters", "Keel"), ("Drive", "Thrusters")),
    "albatross": (("Container", "Seats"), ("Container", "Crane"), ("Container", "Trunk"), ("Container", "Airlock"),
                  ("Container", "Head"), ("Container", "Thrusters"), ("Container", "Tanks"), ("Container", "GunMounts"),
                  ("Trunk", "Seats"), ("GunMounts", "Thrusters"), ("GunMounts", "Names"), ("GunMounts", "Bridge")),
    "heron": (("Dish", "Boom"), ("Dish", "Ring"), ("Dish", "Telescope"), ("Dish", "Thrusters"), ("Ring", "Thrusters"),
              ("GunMounts", "Trunk"), ("GunMounts", "Airlock"), ("GunMounts", "Names"), ("GunMounts", "Thrusters"),
              ("Shield", "Spine"), ("Shield", "Thrusters")),
}


def tree(objects):
    points, faces = [], []
    for o in objects:
        n, m = len(points), o.matrix_world
        points += [m @ v.co for v in o.data.vertices]
        faces += [[n + i for i in p.vertices] for p in o.data.polygons]
    return BVHTree.FromPolygons(points, faces)


def kind(o):
    return o.name.rstrip("0123456789.")


def without_spindle(o):
    """The mesh of an array root without its spindle: that one slides through the
    floor of a recess into the hull by design, inside its bearing."""
    m = o.matrix_world
    points = [m @ v.co for v in o.data.vertices]
    inner = [v.co.z < 0.06 and math.hypot(v.co.x, v.co.y) < 0.43 for v in o.data.vertices]
    faces = [list(p.vertices) for p in o.data.polygons if not all(inner[i] for i in p.vertices)]
    return BVHTree.FromPolygons(points, faces)


def arrays(ship):
    fixed = [o for o in ship.all_objects() if o.name not in ship.moving_objects]
    by_kind = {}
    for o in fixed:
        by_kind.setdefault(kind(o), []).append(o)
    others = {k: tree(v) for k, v in by_kind.items()}
    moving = [o for o in ship.all_objects() if o.name in ship.moving_objects]
    found = {}
    ls = ship.array["lift_share"]
    shares = SHARES if not ls else tuple(sorted({0.0, ls / 4, ls / 2, ls * 0.75, ls, *(ls + (1 - ls) * s for s in SHARES)}))
    for share in shares:
        for turn in TURNS if share >= ls else (0,):
            ship.fold(share, math.radians(turn))
            bpy.context.view_layer.update()
            each = {}
            for o in moving:
                each.setdefault(o.name[:6], []).append(o)
            each = {k: tree(v) for k, v in each.items()} | {
                f"{o.name} box": without_spindle(o) for o in moving if o.parent is None}
            if ship.array["lift"]:  # the roots are taken without their spindles
                for k in [k for k in each if not k.endswith("box")]:
                    each[k] = tree([o for o in moving if o.name.startswith(k) and o.parent is not None])
            for name, t in each.items():
                for other, o in others.items():
                    if t.overlap(o):
                        found.setdefault((name, other), []).append((share, turn))
                for name2, t2 in each.items():
                    if name[:6] < name2[:6] and t.overlap(t2):
                        found.setdefault((name, name2), []).append((share, turn))
    ship.fold(0.0)
    print(f"ARRAYS {len(shares)} shares x {len(TURNS)} turns (turn 0 while lifting):", "clear" if not found else "")
    for (a, b), poses in found.items():
        print(f"ARRAYS   {a} / {b}: {len(poses)} poses, e.g. share {poses[0][0]} turn {poses[0][1]}")


def jets(ship):
    """The cone of every jet (game puff: 7 m long at scale 1, 12 degrees) is free."""
    all_ = tree(ship.all_objects())
    each = {o.name: tree([o]) for o in ship.all_objects()}
    blocked = []
    for n, d in enumerate(ship.thrusters):
        pos, r, s = d["pos"], d["direction"].normalized(), d["scale"]
        u = r.orthogonal().normalized()
        v = r.cross(u)
        hit = None
        for k in range(24):
            w = 2 * math.pi * k / 24
            across = u * math.cos(w) + v * math.sin(w)
            for start, degrees in ((0, 0), (0, 6), (1, 0), (1, 6), (1, 12)):
                a = pos + r * 0.03 + across * (start * thrusters.INNER * s)
                direction = r * math.cos(math.radians(degrees)) + across * math.sin(math.radians(degrees))
                h = all_.ray_cast(a, direction, 7.0 * s)
                if h[0] is not None:
                    by = next((k_ for k_, t in each.items() if t.ray_cast(a, direction, h[3] + 0.01)[0] is not None), "?")
                    hit = hit or (h[0], h[3], by)
        if hit:
            blocked.append((n, d["kind"], d["end"], d["angle"], [round(c, 1) for c in hit[0]], round(hit[1], 1), hit[2]))
    print(f"JETS {len(ship.thrusters) - len(blocked)} of {len(ship.thrusters)} cones free")
    for b in blocked[:12]:
        print("JETS   blocked", b)


def gun_meshes():
    """The four parts of the gun as (points, faces) in gun coordinates."""
    out = {}
    for name in ("turret", "cradle", "barrels"):
        t = getattr(model, name)()
        out[name] = (list(t.points), [list(f) for f in t.faces])
    return out


def posed_gun(parts, mount, yaw, elevation):
    up, forward = mount["up"].normalized(), guns.forward_of(mount["up"])
    place = Matrix((forward, up.cross(forward), up)).transposed().to_4x4()
    place.translation = mount["pos"]
    turn = place @ Matrix.Scale(mount["scale"], 4) @ Matrix.Rotation(yaw, 4, "Z")
    pitch = turn @ Matrix.Translation((0, 0, guns.PIVOT)) @ Matrix.Rotation(-elevation, 4, "Y") @ \
        Matrix.Translation((0, 0, -guns.PIVOT))
    points, faces = [], []
    for name, (p, f) in parts.items():
        m = turn if name == "turret" else pitch
        n = len(points)
        points += [m @ q for q in p]
        faces += [[n + i for i in face] for face in f]
    return BVHTree.FromPolygons(points, faces)


def gun_turning(ship):
    """At rest, slewing flat over all yaws, and in the directions it may fire."""
    parts = gun_meshes()
    ship.fold(0.0)
    bpy.context.view_layer.update()
    fixed = [o for o in ship.all_objects() if kind(o) != "GunMounts"]
    whole, mesh = tree(fixed), tree(ship.all_objects())
    for m in ship.mounts:
        rest = 0.0 if m["forward_limit"] is not None else math.pi
        at_rest = bool(posed_gun(parts, m, rest, 0.0).overlap(mesh))
        slew = [y for y in range(0, 360, 10)
                if posed_gun(parts, m, math.radians(y), math.radians(20)).overlap(whole)]
        up, forward = m["up"].normalized(), guns.forward_of(m["up"])
        may, inside = 0, 0
        for yaw in range(0, 360, 20):
            for el in (-10, 0, 20, 45, 70, 85):
                y, e = math.radians(yaw), math.radians(el)
                d = (forward * math.cos(y) + up.cross(forward) * math.sin(y)) * math.cos(e) + up * math.sin(e)
                if m["forward_limit"] is not None and d.x < math.cos(math.radians(m["forward_limit"])):
                    continue
                if mesh.ray_cast(guns.pivot_of(m), d, 600.0)[0] is not None:
                    continue
                may += 1
                inside += bool(posed_gun(parts, m, y, e).overlap(whole))
        print(f"GUN {m['name']}: rest {'CUTS the ship' if at_rest else 'free'}, slewing at 20 deg cuts at yaws {slew}, "
              f"{inside} of {may} firing poses cut the ship")


def apart(name, ship):
    by_kind = {}
    for o in ship.all_objects():
        by_kind.setdefault(kind(o), []).append(o)
    found = []
    for a, b in APART[name]:
        if a in by_kind and b in by_kind:
            n = len(tree(by_kind[a]).overlap(tree(by_kind[b])))
            if n:
                found.append(f"{a}/{b} {n}")
    print("APART", ", ".join(found) or "clear")


def main():
    for name in fleet.arguments() or fleet.SHIPS:
        fleet.clear()
        _, ship = fleet.build(name)
        bpy.context.view_layer.update()
        print("SHIP", name, "triangles", ship.triangles())
        arrays(ship)
        jets(ship)
        gun_turning(ship)
        apart(name, ship)
        sys.stdout.flush()


if __name__ == "__main__":
    main()
