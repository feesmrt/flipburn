"""Reads the exported `.glb` files back and checks them against the data files.

Run: blender -b --factory-startup -P tools/fleet/verify.py
(any Python with numpy and mathutils would do; Blender brings both)
"""
import json
import math
import os
import struct
import sys

sys.dont_write_bytecode = True
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

sys.path.insert(1, os.path.join(HERE, "..", "ship"))
import numpy as np

import fold
import lift
import slices

ASSETS = os.path.normpath(os.path.join(HERE, "..", "..", "crates", "game", "assets"))
SHIPS = ("swift", "albatross", "heron")
TRIANGLES = {"swift": 90_000, "albatross": 260_000, "heron": 200_000}
MEGABYTES = {"swift": 25, "albatross": 60, "heron": 60}
TYPES = {5121: np.uint8, 5123: np.uint16, 5125: np.uint32, 5126: np.float32}
SIZES = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4}
EXTENSIONS = {"KHR_materials_emissive_strength", "KHR_materials_specular", "KHR_materials_ior"}

failures = []


def check(ok, what):
    print("CHECK", "ok  " if ok else "FAIL", what)
    if not ok:
        failures.append(what)


class Glb:
    def __init__(self, path):
        with open(path, "rb") as f:
            raw = f.read()
        magic, version, total = struct.unpack("<4sII", raw[:12])
        assert magic == b"glTF" and version == 2 and total == len(raw)
        n = struct.unpack("<I", raw[12:16])[0]
        self.json = json.loads(raw[20:20 + n])
        self.blob = raw[20 + n + 8:]
        self.megabytes = len(raw) / 1e6

    def accessor(self, i):
        a = self.json["accessors"][i]
        view = self.json["bufferViews"][a["bufferView"]]
        assert "byteStride" not in view and not a.get("byteOffset")
        data = np.frombuffer(self.blob, TYPES[a["componentType"]], a["count"] * SIZES[a["type"]],
                             view.get("byteOffset", 0))
        return data.reshape(a["count"], -1)

    def image_size(self, texture):
        image = self.json["images"][self.json["textures"][texture]["source"]]
        view = self.json["bufferViews"][image["bufferView"]]
        data = self.blob[view.get("byteOffset", 0):][:view["byteLength"]]
        if data[:8] == b"\x89PNG\r\n\x1a\n":
            return struct.unpack(">II", data[16:24])
        i = 2
        while i < len(data):
            marker, length = data[i + 1], struct.unpack(">H", data[i + 2:i + 4])[0]
            if marker in (0xC0, 0xC2):
                h, w = struct.unpack(">HH", data[i + 5:i + 9])
                return w, h
            i += 2 + length
        raise ValueError("unknown image")

    def world(self):
        """{node index: 4x4 matrix}."""
        out = {}

        def visit(i, parent):
            node = self.json["nodes"][i]
            x, y, z, w = node.get("rotation", (0, 0, 0, 1))
            m = np.eye(4)
            m[:3, :3] = np.array([[1 - 2 * (y * y + z * z), 2 * (x * y - z * w), 2 * (x * z + y * w)],
                                  [2 * (x * y + z * w), 1 - 2 * (x * x + z * z), 2 * (y * z - x * w)],
                                  [2 * (x * z - y * w), 2 * (y * z + x * w), 1 - 2 * (x * x + y * y)]])
            m[:3, :3] *= np.array(node.get("scale", (1, 1, 1)))
            m[:3, 3] = node.get("translation", (0, 0, 0))
            out[i] = parent @ m
            for c in node.get("children", ()):
                visit(c, out[i])

        for i in self.json["scenes"][self.json.get("scene", 0)]["nodes"]:
            visit(i, np.eye(4))
        return out

    def meshes_in_body_frame(self):
        """[(node name, material name, points n x 3, triangles m x 3, uv)] in the
        body frame of `sim`: (x, -z_gltf, y_gltf)."""
        out = []
        for i, m in self.world().items():
            node = self.json["nodes"][i]
            if "mesh" not in node:
                continue
            for p in self.json["meshes"][node["mesh"]]["primitives"]:
                pos = self.accessor(p["attributes"]["POSITION"]).astype(float)
                pos = pos @ m[:3, :3].T + m[:3, 3]
                body = np.stack([pos[:, 0], -pos[:, 2], pos[:, 1]], axis=1)
                triangles = self.accessor(p["indices"]).reshape(-1, 3).astype(int)
                uv = self.accessor(p["attributes"]["TEXCOORD_0"]).astype(float)
                out.append((node["name"], p["material"], body, triangles, uv))
        return out


def density(glb):
    """{material: (cm of surface per texel of the colour map, map size)}; shared
    meshes count once."""
    total = {}
    for mesh in glb.json["meshes"]:
        for p in mesh["primitives"]:
            pos = glb.accessor(p["attributes"]["POSITION"]).astype(float)
            uv = glb.accessor(p["attributes"]["TEXCOORD_0"]).astype(float)
            t = glb.accessor(p["indices"]).reshape(-1, 3).astype(int)
            area = np.linalg.norm(np.cross(pos[t[:, 1]] - pos[t[:, 0]], pos[t[:, 2]] - pos[t[:, 0]]), axis=1) / 2
            a, b = uv[t[:, 1]] - uv[t[:, 0]], uv[t[:, 2]] - uv[t[:, 0]]
            texels = np.abs(a[:, 0] * b[:, 1] - a[:, 1] * b[:, 0]) / 2
            keep = texels > 1e-12
            s = total.setdefault(p["material"], [0.0, 0.0])
            s[0] += area[keep].sum()
            s[1] += texels[keep].sum()
    out = {}
    for i, (area, texels) in total.items():
        material = glb.json["materials"][i]
        w, h = glb.image_size(material["pbrMetallicRoughness"]["baseColorTexture"]["index"])
        out[material["name"]] = (100 * math.sqrt(area / (texels * w * h)), w)
    return out


def file_rules(name, glb):
    j = glb.json
    check(not j.get("cameras") and not j.get("animations") and set(j.get("extensionsUsed", [])) <= EXTENSIONS,
          f"{name}: no cameras, lamps or animations, extensions {j.get('extensionsUsed', [])}")
    attributes = [set(p["attributes"]) for m in j["meshes"] for p in m["primitives"]]
    check(all({"POSITION", "NORMAL", "TANGENT", "TEXCOORD_0"} <= a for a in attributes),
          f"{name}: every primitive has positions, normals, tangents and UVs")
    full = all(m.get("normalTexture") and m.get("occlusionTexture") and m.get("emissiveTexture")
               and m["pbrMetallicRoughness"].get("baseColorTexture")
               and m["pbrMetallicRoughness"].get("metallicRoughnessTexture") for m in j["materials"])
    check(full and all("bufferView" in i for i in j["images"]),
          f"{name}: materials {[m['name'] for m in j['materials']]} with all five maps, images embedded")
    check(all("name" in n and "matrix" not in n for n in j["nodes"]), f"{name}: all nodes named, TRS only")


def samples_on(points, triangles, step=0.5):
    """Points on the triangles, at most `step` apart."""
    out = [points]
    for a, b, c in points[triangles]:
        n = int(math.ceil(max(np.linalg.norm(b - a), np.linalg.norm(c - a), np.linalg.norm(c - b)) / step))
        if n > 1:
            k = np.array([(i, j) for i in range(n + 1) for j in range(n + 1 - i)], dtype=float) / n
            out.append(a + k[:, :1] * (b - a) + k[:, 1:] * (c - a))
    return np.concatenate(out)


def outside(points, pieces):
    """The points that lie in no slice."""
    left = points
    for p in pieces:
        normals, offsets = slices.faces(p)
        left = left[~np.all(left @ normals.T <= offsets + 1e-4, axis=1)]
    return left


def rest_pose(glb, d):
    a = d["arrays"]
    fold.N, fold.H, fold.D = a["panel_pairs"], a["panel_height"], a["gap"]
    fold.AZIMUTHS, fold.X0, fold.R = tuple(a["azimuth_degrees"]), a["station_x"], a["root_radius"]
    fold.DY, fold.DZ = a["door_hinge"][1], a["door_hinge"][2]
    fold.HALF_INNER, fold.HALF_OUTER = a["panel_half_x"]
    lift.LIFT, lift.LIFT_SHARE = a["lift"], a["lift_share"]
    nodes = {n["name"]: n for n in glb.json["nodes"]}
    wanted = lift.pose(0.0, 0.0)
    missing = sorted(set(wanted) - set(nodes))
    check(not missing, f"{d['ship']}: {len(wanted)} array nodes by name, missing {missing[:4]}")
    worst = 0.0
    for name, (t, q, s) in wanted.items():
        if name in nodes:
            n = nodes[name]
            worst = max(worst, np.abs(np.array(n.get("translation", (0, 0, 0))) - t).max(),
                        min(np.abs(np.array(n.get("rotation", (0, 0, 0, 1))) - q).max(),
                            np.abs(np.array(n.get("rotation", (0, 0, 0, 1))) + q).max()),
                        np.abs(np.array(n.get("scale", (1, 1, 1))) - s).max())
    check(worst < 1e-4, f"{d['ship']}: the file stores the arrays folded (largest difference {worst:.1e})")
    hierarchy = all(glb.json["nodes"][c]["name"].startswith(n["name"])
                    for n in glb.json["nodes"] for c in n.get("children", ()))
    roots = [n for n in glb.json["nodes"] if n["name"].startswith("Array") and n.get("children")]
    check(hierarchy and len(roots) == len(a["azimuth_degrees"]),
          f"{d['ship']}: {len(roots)} array roots Array1.. with their parts as children")


def ship(name):
    with open(os.path.join(HERE, f"{name}.json")) as f:
        d = json.load(f)
    glb = Glb(os.path.join(ASSETS, f"{name}.glb"))
    file_rules(name, glb)
    parts = glb.meshes_in_body_frame()
    points = np.concatenate([p for _, _, p, _, _ in parts])
    n = 0
    triangles = []
    for _, _, p, t, _ in parts:
        triangles.append(t + n)
        n += len(p)
    triangles = np.concatenate(triangles)
    check(len(triangles) <= TRIANGLES[name], f"{name}: {len(triangles)} triangles (limit {TRIANGLES[name]})")
    check(glb.megabytes <= MEGABYTES[name] * 1.1, f"{name}: {glb.megabytes:.1f} MB (aim {MEGABYTES[name]})")
    low, high = points.min(axis=0), points.max(axis=0)
    check(np.abs(low - d["folded"]["min"]).max() < 0.01 and np.abs(high - d["folded"]["max"]).max() < 0.01,
          f"{name}: metres and axes, folded box {np.round(low, 2).tolist()} .. {np.round(high, 2).tolist()}")
    rest_pose(glb, d)

    left = outside(samples_on(points, triangles), d["hull"]["slices"])
    check(not len(left), f"{name}: {len(d['hull']['slices'])} hull slices enclose the mesh ({len(left)} points out)")
    check(np.linalg.norm(points, axis=1).max() < d["hull"]["reach"], f"{name}: reach {d['hull']['reach']} m")

    bad = []
    for i, z in enumerate(d["nozzles"]):
        mouth = np.array(z["mouth"])
        q = points - mouth
        r = np.hypot(q[:, 1], q[:, 2])
        rim = (np.abs(q[:, 0]) < 0.02) & (np.abs(r - z["exit_radius"]) < 0.02)
        if rim.sum() < 12 or np.any((q[:, 0] < -0.02) & (r < z["exit_radius"])):
            bad.append(i)
    check(not bad, f"{name}: {len(d['nozzles'])} main nozzle mouths at the stated places, nothing behind them")

    bad = []
    for i, t in enumerate(d["thrusters"]):
        q = points - np.array(t["position"])
        u = np.array(t["direction"])
        along = q @ u
        r = np.linalg.norm(q - along[:, None] * u, axis=1)
        s = t["scale"]
        rim = (np.abs(along) < 0.03) & (r > 0.45 * s) & (r < 0.65 * s)
        if rim.sum() < 8:
            bad.append(i)
    check(not bad and len(d["thrusters"]) == 32, f"{name}: 32 thruster mouths at the stated places (missing {bad})")

    h = d["hatch"]
    q = points - np.array(h["point"])
    depth = q @ np.array(h["axis"]) + h["ring_face_behind_point"]
    r = np.hypot(q[:, 0], q[:, 2])
    rim = (np.abs(depth) < 0.05) & (r > h["ring_radius"] - 0.05) & (r < h["ring_radius"] + 0.01)
    around = np.unique((np.degrees(np.arctan2(q[rim, 2], q[rim, 0])) % 360) // 45)
    check(len(around) == 8, f"{name}: hatch ring of radius {h['ring_radius']} m around {h['point']}, "
                            f"{h['ring_face_behind_point']} m behind the point")
    mounts = d["guns"]["mounts"]
    check(all(not m["pivot_inside_hull"] and m["rest_barrel_clear"] for m in mounts),
          f"{name}: {len(mounts)} gun pivots outside the hull slices, barrels at rest clear")
    for material, (cm, size) in density(glb).items():
        print(f"DENSITY {name} {material}: {cm:.2f} cm per texel, {size} px")


def main():
    for name in SHIPS:
        ship(name)
    glb = Glb(os.path.join(ASSETS, "dock_adapter.glb"))
    file_rules("dock_adapter", glb)
    p = np.concatenate([x for _, _, x, _, _ in glb.meshes_in_body_frame()])
    r = np.hypot(p[:, 1], p[:, 2])
    check(abs(p[:, 0].max() - 0.3) < 0.02 and abs(p[:, 0].min() + 1.0) < 0.02 and r.max() < 2.7,
          f"dock_adapter: x {p[:, 0].min():.2f} .. {p[:, 0].max():.2f} (port axis), radius {r.max():.2f} m, "
          f"{glb.megabytes:.1f} MB")
    for material, (cm, size) in density(glb).items():
        print(f"DENSITY dock_adapter {material}: {cm:.2f} cm per texel, {size} px")
    kestrel = Glb(os.path.join(ASSETS, "kestrel.glb"))
    for material, (cm, size) in density(kestrel).items():
        print(f"DENSITY kestrel {material}: {cm:.2f} cm per texel, {size} px")
    print("CHECK", "all passed" if not failures else f"{len(failures)} FAILED")


main()
