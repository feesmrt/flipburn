"""Writes `tools/fleet/{swift,albatross,heron}.json`: what the Rust side needs to
know about a ship, measured on the built model.

Positions and directions are in the body frame of `sim` (nose +X, up +Z, starboard
-Y; metres), which is Blender's frame here; in the `.glb` files the same point is
(x, z, -y). Array poses are glTF node values, as in `tools/ship/arrays.json`.

Run: blender -b --factory-startup -P tools/fleet/data.py -- [ships ...]
"""
import json
import math
import os
import sys

sys.dont_write_bytecode = True
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

import bpy
import numpy as np
from mathutils import Vector
from mathutils.bvhtree import BVHTree

import fleet
import fold
import guns
import lift
import slices
import search

SLICE_COUNT = {"swift": 20, "albatross": 36, "heron": 40}
# outer edge of the hatch ring and face of the ship's own ring
RING_OFFSET = {"swift": 0.3}
LINE_RADIUS = 0.4   # `mounts::MARGIN`, the ball swept along a line of fire
REST_RADIUS = 0.3


def mesh_of(objects):
    """(points, faces) in ship coordinates."""
    bpy.context.view_layer.update()
    points, faces = [], []
    for o in objects:
        n, m = len(points), o.matrix_world
        points += [m @ v.co for v in o.data.vertices]
        faces += [[n + i for i in p.vertices] for p in o.data.polygons]
    return points, faces


def triangles_of(points, faces):
    return [[tuple(points[f[0]]), tuple(points[f[k]]), tuple(points[f[k + 1]])] for f in faces for k in range(1, len(f) - 1)]


def box_of(points):
    p = np.array(points)
    far = int(np.argmax((p * p).sum(axis=1)))
    return {"min": p.min(axis=0), "max": p.max(axis=0), "size": np.ptp(p, axis=0),
            "farthest_point": p[far], "farthest_distance": float(np.linalg.norm(p[far]))}


def engines(ship, points, faces):
    tree = BVHTree.FromPolygons(points, faces)
    p = np.array(points)
    out = []
    for mouth, radius in ship.nozzles:
        r = np.hypot(p[:, 1] - mouth.y, p[:, 2] - mouth.z)
        near = (np.abs(p[:, 0] - mouth.x) < 0.02) & (r < radius * 1.05)
        exit_radius = float(r[near].max())
        x0 = float(p[near, 0].min())
        # the narrowest the bell gets, looking outwards from the engine's axis
        throat, at = exit_radius, x0
        for i in range(1, 400):
            x = x0 + i * radius * 0.02
            hits = [tree.ray_cast(Vector((x, mouth.y, mouth.z)), Vector((0, math.cos(w), math.sin(w))), radius)[3]
                    for w in (0.1 + 2 * math.pi * k / 16 for k in range(16))]
            if any(h is None for h in hits):
                break
            if min(hits) < throat - 1e-3 and min(hits) > radius * 0.29:
                throat, at = min(hits), x
        out.append({"mouth": Vector((x0, mouth.y, mouth.z)), "exit_radius": exit_radius, "throat_radius": throat,
                    "throat_x": at})
    return out


def thrusters(ship):
    """In the order of `mission::thrusters`: bow before stern, blocks at 45, 135,
    225, 315 degrees, per block: tangential +, tangential -, radial, axial."""
    order = ("tplus", "tminus", "radial", "axial")
    listed = sorted(ship.thrusters, key=lambda d: (-d["end"], d["angle"] % 360, order.index(d["kind"])))
    assert len(listed) == 32
    return [{"block": f"{'bow' if d['end'] > 0 else 'stern'}_{d['angle'] % 360:03}", "kind": d["kind"],
             "position": d["pos"], "direction": d["direction"].normalized(), "scale": d["scale"]} for d in listed]


def hatch(ship):
    offset = RING_OFFSET.get(ship.name, 0.0)
    axis = Vector((0, -1, 0))
    air = [o for o in ship.all_objects() if o.name.startswith("Airlock")]
    points, _ = mesh_of(air)
    p = np.array(points) - np.array(ship.hatch)
    depth = p @ np.array(axis) + offset   # 0 on the ship's own ring face
    radial = np.hypot(p[:, 0], p[:, 2])
    face = np.abs(depth) < 0.05
    return {"point": ship.hatch, "axis": axis, "ring_radius": float(radial[face].max()),
            "ring_face_behind_point": offset, "proud_of_ring_face": float(depth[radial < 2.5].max())}


def arrays(ship, box):
    a = ship.array
    ship.use_fold()

    def sample(share, turn):
        nodes = lift.pose(share, math.radians(turn))
        n = len(a["azimuths"])
        picked = [f"Array{i}" for i in range(1, n + 1)] + [f"Array{n}{p}" for p in
                  ("DoorA", "DoorB", "Mast", "Bar", "Panel01", "Panel02", f"Panel{a['n']:02}")]
        return {"share": share, "turn_degrees": turn, "nodes": {
            k: {"translation": nodes[k][0], "rotation": nodes[k][1], "scale": nodes[k][2]} for k in picked}}

    half = [a["a"], a["b"]]
    area_ = a["n"] * 2 * (a["b"] - a["a"]) * a["h"] * math.cos(fold.FOLD_OUT)
    return {"azimuth_degrees": list(a["azimuths"]), "station_x": a["station"], "root_radius": a["root"],
            "panel_pairs": a["n"], "panel_height": a["h"], "gap": a["gap"], "fold_out_degrees": 16.0,
            "door_share": fold.DOOR_SHARE, "door_open_degrees": 110.0, "first_hinge": fold.Y0,
            "door_hinge": [0.0, fold.DY, fold.DZ], "panel_half_x": half, "area": area_, "stem": 0.0,
            "lift": a["lift"], "lift_share": a["lift_share"],
            "samples": [sample(s, t) for s, t in ((0.0, 0.0), (0.1, 0.0), (0.15, 0.0), (0.5, 45.0), (1.0, 0.0),
                                                  (1.0, 90.0)) + (((a["lift_share"], 0.0),)
                                                                  if a["lift_share"] else ())]}


def mounts(ship, pieces, tree):
    reach = 0.0
    points = np.array(ship.world_points())
    for m in ship.mounts:
        reach = max(reach, float(np.linalg.norm(points - np.array(guns.pivot_of(m)), axis=1).max()))
    line = math.ceil((reach + 1.0) / 5.0) * 5.0
    d = guns.directions()
    views, meshed, listed = [], [], []
    for m in ship.mounts:
        pivot = np.array(guns.pivot_of(m))
        can = guns.allowed(m, d)
        ends = pivot + d[can] * line
        view = can.copy()
        view[np.nonzero(can)[0][slices.blocked(pieces, pivot, ends, LINE_RADIUS)]] = False
        views.append(view)
        meshed.append(guns.seen_mesh(tree, m, d))
        forward = guns.forward_of(m["up"])
        rest_yaw = 0.0 if m["forward_limit"] is not None else 180.0
        barrel = forward * math.cos(math.radians(rest_yaw))
        rest_end = pivot + np.array(barrel) * guns.MUZZLE * m["scale"]
        listed.append({
            "name": m["name"], "position": m["pos"], "up": m["up"].normalized(), "forward": forward,
            "scale": m["scale"], "forward_limit_degrees": m["forward_limit"], "rest_yaw_degrees": rest_yaw,
            "elevation_degrees": list(guns.ELEVATION), "pivot": pivot,
            "pivot_inside_hull": bool(slices.contains(pieces, pivot)),
            "rest_barrel_clear": not bool(slices.blocked(pieces, pivot, rest_end[None, :], REST_RADIUS)[0]),
            "share_seen": float(view.mean())})
    result = {"pivot_height_at_scale_1": guns.PIVOT, "muzzle_at_scale_1": guns.MUZZLE, "line_of_fire": line,
              "mounts": listed}

    def both(v, within=None):
        one, two = guns.shares(v, within)
        return {"at_least_one": one, "at_least_two": two}

    limit = ship.mounts[0]["forward_limit"]
    result["coverage"] = {"past_hull_slices": both(views), "past_mesh": both(meshed)}
    if limit is not None:
        ahead = d[:, 0] >= math.cos(math.radians(limit))
        result["coverage"]["ahead_past_hull_slices"] = both(views, ahead)
        free = [dict(m, forward_limit=None) for m in ship.mounts]
        result["coverage"]["past_mesh_without_forward_limit"] = both([guns.seen_mesh(tree, m, d) for m in free])
    return result


def ship_data(name):
    fleet.clear()
    module, ship = fleet.build(name)
    ship.fold(1.0)
    open_box = box_of(ship.world_points())
    for turn in range(0, 360, 15):
        ship.fold(1.0, math.radians(turn))
        other = box_of(ship.world_points())
        if other["farthest_distance"] > open_box["farthest_distance"]:
            open_box.update(farthest_distance=other["farthest_distance"], farthest_point=other["farthest_point"])
        open_box["min"] = np.minimum(open_box["min"], other["min"])
        open_box["max"] = np.maximum(open_box["max"], other["max"])
    open_box["size"] = open_box["max"] - open_box["min"]
    ship.fold(0.0)
    points, faces = mesh_of(ship.all_objects())
    folded = box_of(points)
    pieces = slices.hull_of(triangles_of(points, faces), SLICE_COUNT[name])
    tree = search.tree_of(ship)
    data = {
        "ship": name,
        "frame": "body frame of sim: nose +X, up +Z, starboard -Y, metres; glTF = (x, z, -y)",
        "model": f"{name}.glb",
        "length": float(folded["size"][0]), "nose_x": float(folded["max"][0]), "tail_x": float(folded["min"][0]),
        "half_width": float(max(folded["max"][1], folded["max"][2], -folded["min"][1], -folded["min"][2])),
        "folded": folded, "open": open_box,
        "triangles_without_guns": ship.triangles(),
        "hatch": hatch(ship),
        "nozzles": engines(ship, points, faces),
        "thrusters": thrusters(ship),
        "guns": mounts(ship, pieces, tree),
        "arrays": arrays(ship, open_box),
        "hull": {"reach": math.ceil(folded["farthest_distance"] + 1.0), "slices": pieces},
        "lights": [],
    }
    return data


def main():
    for name in fleet.arguments() or fleet.SHIPS:
        data = rounded_keep(ship_data(name))
        with open(os.path.join(HERE, f"{name}.json"), "w") as f:
            f.write(pretty(data) + "\n")
        g = data["guns"]
        print("DATA", name, "length", data["length"], "folded", data["folded"]["size"], "open", data["open"]["size"])
        print("DATA", name, "coverage", json.dumps(g["coverage"]), "line", g["line_of_fire"])
        for m in g["mounts"]:
            print("DATA", name, m["name"], m["share_seen"], "pivot inside", m["pivot_inside_hull"], "rest clear",
                  m["rest_barrel_clear"])
        print("DATA", name, "nozzles", [(n["exit_radius"], n["throat_radius"]) for n in data["nozzles"]], "hatch",
              data["hatch"], "slices", len(data["hull"]["slices"]))
        sys.stdout.flush()


def rounded_keep(v):
    """Numbers rounded to 5 decimals; booleans, text and None as they are."""
    if isinstance(v, (bool, str)) or v is None or isinstance(v, int):
        return v
    if isinstance(v, dict):
        return {k: rounded_keep(x) for k, x in v.items()}
    if hasattr(v, "__len__"):
        return [rounded_keep(x) for x in v]
    return round(float(v), 5) + 0.0


def pretty(v, indent=0):
    """JSON with short lists and records on one line."""
    short = json.dumps(v)
    if len(short) + indent <= 118 or not isinstance(v, (dict, list)):
        return short
    pad = " " * (indent + 1)
    if isinstance(v, dict):
        inner = ",\n".join(f"{pad}{json.dumps(k)}: {pretty(x, indent + 1)}" for k, x in v.items())
        return "{\n" + inner + "\n" + " " * indent + "}"
    return "[\n" + ",\n".join(pad + pretty(x, indent + 1) for x in v) + "\n" + " " * indent + "]"


main()
