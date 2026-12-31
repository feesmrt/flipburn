"""Places the four guns on the hull of the Kestrel and computes what they see.

Everything is measured with ray casts on the real mesh of kestrel.glb. Metres,
body frame of the game (the same as Blender: nose +X, up +Z, starboard -Y).

A mount is given by a station x and an azimuth about the ship axis (0 = port +Y,
90 = up +Z). The surface under the flange is fitted with a plane: its normal is
the up axis of the gun, and the flange sits on the highest point under it. A
direction is seen by a gun if its elevation above that plane lies within the
limits of the model and a ray from the trunnion pivot hits no part of the ship.

Run: blender -b --factory-startup -P tools/pdc/mounts.py -- [--search] [--check]
  --search   also tries every valid spot and prints the best sets of four
  --check    compares with mounts.json instead of writing it
"""
import itertools
import json
import math
import os
import sys

import bpy
import numpy as np
from mathutils import Vector
from mathutils.bvhtree import BVHTree

sys.dont_write_bytecode = True
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.path.insert(0, os.path.join(HERE, "..", "ship"))

import fold
import model
import thrusters

SHIP = os.path.join(HERE, "..", "..", "crates", "game", "assets", "kestrel.glb")
TARGET = os.path.join(HERE, "mounts.json")

HATCH = Vector((27.0, -9.4, 0.2))  # sim::docking::HATCH, the tunnel leads towards -Y
FLANGE = 1.72  # radius of the base of the gun
BODY = 1.95  # radius that turret and drum sweep
PIVOT = model.P  # height of the trunnion above the mounting surface
DIRECTIONS = 6000
ROUGHNESS = 0.75  # most the surface under the flange may vary, m

# the chosen four: name, station x, azimuth in degrees
CHOSEN = [("port", 21.0, 0.0), ("starboard", 19.0, 180.0), ("dorsal", -24.0, 90.0), ("ventral", 21.0, 270.0)]
# other sets that were tried, for comparison
ALTERNATIVES = {
    name: [(f"gun{i}", float(x), float(a)) for i, (x, a) in enumerate(places)]
    for name, places in {
        "all four on the forward hull": [(21, 0), (19, 180), (20, 90), (20, 270)],
        "aft pair on the lower tanks, port and starboard forward": [(22, 0), (19, 180), (-25, 330), (-25, 150)],
        "aft top, forward port and belly, starboard lower": [(-24, 90), (21, 270), (22, 0), (19, 210)],
        "aft pair on the lower tanks, forward top and belly": [(-25, 210), (-25, 330), (20, 90), (20, 270)],
        "aft pair on the upper tanks, belly and starboard": [(-25, 30), (-25, 150), (20, 270), (19, 180)],
    }.items()
}


def load_ship():
    """BVH tree of the whole ship."""
    for o in list(bpy.data.objects):
        bpy.data.objects.remove(o)
    bpy.ops.import_scene.gltf(filepath=SHIP)
    bpy.context.view_layer.update()
    points, faces = [], []
    for o in sorted(bpy.data.objects, key=lambda o: o.name):
        if o.type != "MESH":
            continue
        n = len(points)
        points += [o.matrix_world @ v.co for v in o.data.vertices]
        faces += [[n + i for i in p.vertices] for p in o.data.polygons]
    return BVHTree.FromPolygons(points, faces)


def outward(azimuth):
    """Unit vector away from the ship axis."""
    a = math.radians(azimuth)
    return Vector((0, math.cos(a), math.sin(a)))


def footprint(tree, centre, up):
    """Hits of parallel rays under the flange, or None if one misses the ship."""
    u = Vector((1, 0, 0)) - up * up.x
    u.normalize()
    v = up.cross(u)
    hits = []
    for r, n in ((0.0, 1), (0.55, 8), (1.1, 12), (FLANGE - 0.05, 20)):
        for k in range(n):
            a = 2 * math.pi * k / n
            start = centre + (u * math.cos(a) + v * math.sin(a)) * r + up * 6
            hit = tree.ray_cast(start, -up, 12)[0]
            if hit is None:
                return None
            hits.append(hit)
    return hits


def measure(tree, x, azimuth):
    """The mount at (x, azimuth): position, up axis, hit under the centre and how uneven it is.

    Returns (mount, None) or (None, reason)."""
    out = outward(azimuth)
    start = Vector((x, 0, 0)) + out * 40
    hit, normal, _, _ = tree.ray_cast(start, -out, 40)
    if hit is None:
        return None, "no hull there"
    up = out
    for _ in range(3):  # fit a plane, then look again along its normal
        hits = footprint(tree, hit, up)
        if hits is None:
            return None, "flange sticks out over an edge"
        p = np.array(hits)
        axis = np.linalg.svd(p - p.mean(axis=0), full_matrices=False)[2][2]
        fitted = Vector(axis.tolist()).normalized()
        if fitted.dot(out) < 0:
            fitted = -fitted
        if fitted.dot(out) < 0.7:
            return None, "surface too steep"
        up = fitted
    hits = footprint(tree, hit, up)
    if hits is None:
        return None, "flange sticks out over an edge"
    heights = [(q - hit).dot(up) for q in hits]
    spread = max(heights) - min(heights)
    if spread > ROUGHNESS:
        return None, f"too uneven ({spread:.2f} m)"
    position = hit + up * max(heights)
    centre_hit, centre_normal, _, _ = tree.ray_cast(position + up * 3, -up, 6)
    mount = {"x": x, "azimuth": azimuth, "position": position, "up": up, "hit": centre_hit,
             "normal": centre_normal, "spread": spread}
    reason = forbidden(tree, mount)
    return (None, reason) if reason else (mount, None)


def forbidden(tree, mount):
    """Why the gun must not stand here, or None."""
    p, up = mount["position"], mount["up"]
    across = Vector((p.x - HATCH.x, 0, p.z - HATCH.z)).length
    if p.y < 0 and across < 5.0 + BODY:
        return "in the way of the hatch and the docking tunnel"
    for d in thrusters.table():
        if (d["pos"] - p).length < 4.0 + BODY:
            return "at a thruster block"
    if fold.X0 - 6 < p.x < fold.X0 + 6 and math.hypot(p.y, p.z) > 4.0:
        for a in fold.AZIMUTHS:
            if p.yz.normalized().dot(outward(a).yz) > math.cos(math.radians(45)):
                return "where a solar array turns"
    # nothing may stand where turret and drum turn
    u = Vector((1, 0, 0)) - up * up.x
    u.normalize()
    v = up.cross(u)
    for height in (0.25, 0.8, 1.4, 2.1, 2.7):
        for k in range(32):
            a = 2 * math.pi * k / 32
            d = u * math.cos(a) + v * math.sin(a)
            if tree.ray_cast(p + up * height, d, BODY)[0] is not None:
                return "something stands within the turning circle"
    return None


def sphere():
    """Evenly spread directions (Fibonacci), each standing for the same solid angle."""
    i = np.arange(DIRECTIONS) + 0.5
    z = 1 - 2 * i / DIRECTIONS
    r = np.sqrt(1 - z * z)
    a = i * 2.399963229728653
    return np.stack([r * np.cos(a), r * np.sin(a), z], axis=1)


def seen(tree, mount, directions):
    """Boolean array: which directions the gun at `mount` can fire at."""
    up = mount["up"]
    pivot = mount["position"] + up * PIVOT
    height = directions @ np.array(up)
    low, high = (math.sin(math.radians(e)) for e in model.ELEVATION)
    result = (height >= low) & (height <= high)
    for k in np.nonzero(result)[0]:
        if tree.ray_cast(pivot, Vector(directions[k].tolist()), 400)[0] is not None:
            result[k] = False
    return result


def barrel_blocked(tree, mount, directions):
    """Share of the elevation range in which the barrels would stick into the ship."""
    up = mount["up"]
    pivot = mount["position"] + up * PIVOT
    height = directions @ np.array(up)
    low, high = (math.sin(math.radians(e)) for e in model.ELEVATION)
    inside = np.nonzero((height >= low) & (height <= high))[0]
    reach = (model.MUZZLE - model.TRUNNION).length
    hits = sum(tree.ray_cast(pivot, Vector(directions[k].tolist()), reach)[0] is not None for k in inside)
    return hits / len(inside)


def shares(views):
    """(share seen by at least one, by at least two) of a list of boolean arrays."""
    count = np.sum(views, axis=0)
    return float(np.mean(count >= 1)), float(np.mean(count >= 2))


def search(tree, directions):
    """Try all valid spots on a grid and print the best sets of four."""
    spots, reasons = [], {}
    for x in range(-34, 45):
        for azimuth in range(0, 360, 15):
            mount, reason = measure(tree, float(x), float(azimuth))
            if mount:
                if all((mount["position"] - s["position"]).length > 1.4 for s in spots):
                    spots.append(mount)
            else:
                key = reason.split(" (")[0]
                reasons[key] = reasons.get(key, 0) + 1
    print("SPOTS", len(spots), "rejected:", reasons, flush=True)
    views = np.array([seen(tree, s, directions) for s in spots])
    order = np.argsort(-views.sum(axis=1))
    for i in order[:8]:
        s = spots[i]
        print(f"  single x={s['x']:.0f} az={s['azimuth']:.0f}: {views[i].mean():.3f}")
    # greedy starts plus exchange steps, scored by one-gun then two-gun cover
    weights = views.astype(np.float32)

    def score(ids):
        one, two = shares(weights[list(ids)])
        return one + 0.5 * two

    def apart(ids):
        return all((spots[a]["position"] - spots[b]["position"]).length > 8 for a, b in itertools.combinations(ids, 2))

    best = []
    rng = np.random.default_rng(1)
    for start in range(40):
        ids = [int(order[start % len(order)])]
        while len(ids) < 4:
            options = [i for i in rng.permutation(len(spots)) if apart(ids + [int(i)])]
            ids.append(int(max(options, key=lambda i: score(ids + [int(i)]))))
        improved = True
        while improved:
            improved = False
            for k in range(4):
                for i in range(len(spots)):
                    trial = ids[:k] + [i] + ids[k + 1:]
                    if apart(trial) and score(trial) > score(ids) + 1e-4:
                        ids, improved = trial, True
        best.append((score(ids), tuple(sorted(ids))))
    for value, ids in sorted(set(best), reverse=True)[:8]:
        one, two = shares(views[list(ids)])
        print(f"  set {one:.3f} {two:.3f}:", ", ".join(f"({spots[i]['x']:.0f}, {spots[i]['azimuth']:.0f})" for i in ids))


def rounded(v):
    """Vector as a list with four decimals and without negative zeros."""
    return [round(float(a), 4) + 0.0 for a in v]


def evaluate(tree, places, directions):
    """Measure a set of four (name, x, azimuth); returns the mounts and their views."""
    mounts, views = [], []
    for name, x, azimuth in places:
        mount, reason = measure(tree, x, azimuth)
        if mount is None:
            raise SystemExit(f"mount {name} at x={x} azimuth={azimuth}: {reason}")
        mount["name"] = name
        mounts.append(mount)
        views.append(seen(tree, mount, directions))
    return mounts, views


def main():
    """Command line entry point; see the module docstring."""
    args = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    tree = load_ship()
    directions = sphere()
    if "--search" in args:
        search(tree, directions)
    if not CHOSEN:
        return
    mounts, views = evaluate(tree, CHOSEN, directions)
    one, two = shares(views)
    data = {
        "frame": "body frame of the ship in m: nose +X, up +Z, starboard -Y",
        "elevation_degrees": list(model.ELEVATION),
        "pivot_height": PIVOT,
        "coverage": {"at_least_one": round(one, 4), "at_least_two": round(two, 4), "directions": DIRECTIONS},
        "mounts": [{
            "name": m["name"], "station_x": m["x"], "azimuth_degrees": m["azimuth"],
            "position": rounded(m["position"]), "up": rounded(m["up"]),
            "pivot": rounded(m["position"] + m["up"] * PIVOT),
            "surface_hit": rounded(m["hit"]), "surface_normal": rounded(m["normal"]),
            "unevenness": round(m["spread"], 3), "alone": round(float(v.mean()), 4),
            "barrels_in_ship": round(barrel_blocked(tree, m, directions), 4),
        } for m, v in zip(mounts, views)],
        "alternatives": {},
    }
    for name, places in ALTERNATIVES.items():
        other = evaluate(tree, places, directions)[1]
        a, b = shares(other)
        data["alternatives"][name] = {"places": [[x, az] for _, x, az in places], "at_least_one": round(a, 4),
                                      "at_least_two": round(b, 4)}
    print(json.dumps(data, indent=1))
    if "--check" in args:
        with open(TARGET) as f:
            old = json.load(f)
        same = old == data
        print("RESULT:", "PASSED" if same else "mounts.json differs from the computation")
        sys.exit(0 if same else 1)
    with open(TARGET, "w") as f:
        json.dump(data, f, indent=1)
        f.write("\n")


if __name__ == "__main__":
    main()
