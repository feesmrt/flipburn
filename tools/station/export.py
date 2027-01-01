"""Builds a station and writes its game-ready .glb.

Run: blender -b --factory-startup -P tools/station/export.py --
        [--station hub|depot|ceres|vesta] [--out FILE.glb] [--docks FILE.json] [--draft]
  --station  which station of `stations.py`: hub (Harbor 1, default, writes
             hafen1.glb), depot (Depot 2, depot2.glb), ceres (Ceres Port, ceres.glb)
             or vesta (Vesta Post, vesta.glb)
  --draft  without textures and ambient occlusion (quick preview)

Layout of the glTF (+Y up, metres, gltf = (blender.x, blender.z, -blender.y)):
  <station>          root, origin at the centroid (see `centroid`)
  <station>.ring     on the rotation axis, turns about the local X axis; only
                     for a station with a ring (hub)
  <station>.dock_<n> local +X = approach axis away from the station, local +Y (in
                     Blender +Z) = direction of the ship's nose
"""
import argparse
import json
import math
import os
import sys
import time

import bpy
import numpy as np
from mathutils import Matrix, Vector
from mathutils.bvhtree import BVHTree

sys.dont_write_bytecode = True
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

import build
import geo
import glb
import surfaces
from stations import STATIONS

ASSETS = os.path.normpath(os.path.join(HERE, "..", "..", "crates", "game", "assets"))
# station -> file of the game
TARGETS = {"hub": os.path.join(ASSETS, "hafen1.glb"), "depot": os.path.join(ASSETS, "depot2.glb"),
           "ceres": os.path.join(ASSETS, "ceres.glb"), "vesta": os.path.join(ASSETS, "vesta.glb")}
C = np.array(((1, 0, 0), (0, 0, 1), (0, -1, 0)), float)  # Blender -> glTF
SECTORS = 6  # the ring repeats every 60 degrees
AO_REACH = 5.0  # geometry occludes up to this distance
AO_STRENGTH = 0.5  # fully occluded: base colour times 1 - AO_STRENGTH
AO_RAYS = 24


class Soup:
    """Triangles of an assembly: position and normal per corner, material per triangle."""

    def __init__(self, pieces):
        """pieces: (mesh, 4x4 in the frame of the assembly)."""
        pos, nor, mat = [], [], []
        for mesh, matrix in pieces:
            mesh.calc_loop_triangles()
            n = len(mesh.loop_triangles)
            loops = np.empty(n * 3, np.int32)
            mesh.loop_triangles.foreach_get("loops", loops)
            poly = np.empty(n, np.int32)
            mesh.loop_triangles.foreach_get("polygon_index", poly)
            materials = np.empty(len(mesh.polygons), np.int32)
            mesh.polygons.foreach_get("material_index", materials)
            co = np.empty(len(mesh.vertices) * 3, np.float32)
            mesh.vertices.foreach_get("co", co)
            vert = np.empty(len(mesh.loops), np.int32)
            mesh.loops.foreach_get("vertex_index", vert)
            normals = np.empty(len(mesh.loops) * 3, np.float32)
            mesh.corner_normals.foreach_get("vector", normals)
            m = np.array(matrix)
            pos.append(co.reshape(-1, 3)[vert[loops]] @ m[:3, :3].T + m[:3, 3])
            nor.append(normals.reshape(-1, 3)[loops] @ m[:3, :3].T)
            mat.append(materials[poly])
        self.pos = np.concatenate(pos).reshape(-1, 3, 3).astype(float)
        self.nor = np.concatenate(nor).reshape(-1, 3, 3).astype(float)
        self.mat = np.concatenate(mat)
        cross = np.cross(self.pos[:, 1] - self.pos[:, 0], self.pos[:, 2] - self.pos[:, 0])
        length = np.linalg.norm(cross, axis=1)
        keep = length > 1e-8
        self.pos, self.nor, self.mat = self.pos[keep], self.nor[keep], self.mat[keep]
        self.face = cross[keep] / length[keep][:, None]
        self.area = length[keep] / 2

    def world(self, matrix):
        """Corner positions (triangles x 3 x 3) placed by `matrix`."""
        m = np.array(matrix)
        return self.pos @ m[:3, :3].T + m[:3, 3]


class Unit:
    """One mesh of the glb with one or more placements (in station coordinates)."""

    def __init__(self, name, soup, places, ring=False):
        self.name, self.soup, self.places, self.ring = name, soup, places, ring


def ring_units(st):
    """The ring: one sector, placed six times, and the collar."""
    out = []
    ring_part, ring_matrix, ring_objects = st.parts[st.ring]
    segments = [o for o in ring_objects if "wheel_seg" in o.data.name]
    spokes = [o for o in ring_objects if "wheel_spoke" in o.data.name]
    hub = [o for o in ring_objects if o not in segments and o not in spokes]
    per = len(segments) // SECTORS
    sector = [(o.data, o.matrix_basis.copy()) for o in segments[:per] + spokes[:len(spokes) // SECTORS]]
    out.append(Unit("ring_sector", Soup(sector), [
        ring_matrix @ Matrix.Rotation(2 * math.pi * k / SECTORS, 4, "X") for k in range(SECTORS)], True))
    out.append(Unit("ring_collar", Soup([(o.data, o.matrix_basis.copy()) for o in hub]), [ring_matrix], True))
    return out


def units(st):
    """Split the station: ring sectors, parts that occur several times, the rest as one mesh."""
    out = ring_units(st) if st.ring else []

    groups, rest = {}, []
    for name, (part, matrix, objects) in st.parts.items():
        if name == st.ring:
            continue
        # the port numbers differ; otherwise the arms would not be equal
        single = [o for o in objects if o.data.name.startswith("dock_number")]
        rest += [(o.data, o.matrix_world.copy()) for o in single]
        objects = [o for o in objects if o not in single]
        local = [(o.data, matrix.inverted() @ o.matrix_world) for o in objects]
        key = tuple((mesh.name, tuple(round(v, 4) for row in m for v in row)) for mesh, m in local)
        groups.setdefault(key, []).append((name, matrix, objects, local))
    for members in groups.values():
        if len(members) > 1:
            name = members[0][3][0][0].name
            out.append(Unit(name, Soup(members[0][3]), [m for _, m, _, _ in members]))
        else:
            rest += [(o.data, o.matrix_world.copy()) for o in members[0][2]]
    out.append(Unit("body", Soup(rest), [Matrix()]))
    return out


def centroid(parts):
    """Centroid for uniform area density: the station consists of thin walled
    shells and struts, so the surface of every triangle counts equally (inner
    faces too). Payloads are not considered."""
    total, moment = 0.0, np.zeros(3)
    for u in parts:
        for place in u.places:
            p = u.soup.world(place)
            total += u.soup.area.sum()
            moment += (p.mean(axis=1) * u.soup.area[:, None]).sum(axis=0)
    return moment / total


def hemisphere():
    """Cosine weighted directions about +Z (Fibonacci), fixed."""
    k = np.arange(AO_RAYS) + 0.5
    r = np.sqrt(k / AO_RAYS)
    w = k * math.pi * (3 - math.sqrt(5))
    return np.column_stack([r * np.cos(w), r * np.sin(w), np.sqrt(1 - r * r)])


def occlusion(parts):
    """Per assembly and corner a factor 1 - AO_STRENGTH .. 1 (at its first placement)."""
    points, base = [], 0
    for u in parts:
        for place in u.places:
            points.append(u.soup.world(place).reshape(-1, 3))
            base += len(points[-1])
    points = np.concatenate(points)
    tree = BVHTree.FromPolygons(points.tolist(), np.arange(base).reshape(-1, 3).tolist())
    dirs = hemisphere()
    ray = tree.ray_cast
    out = []
    for u in parts:
        m = np.array(u.places[0])
        pos = u.soup.world(u.places[0])
        nor = u.soup.nor @ m[:3, :3].T
        centre = pos.mean(axis=1, keepdims=True)
        # a little into the triangle and off the surface, else the corner sits inside its neighbour
        inward = centre - pos
        dist = np.linalg.norm(inward, axis=2, keepdims=True)
        sample = pos + inward * np.minimum(0.35 / np.maximum(dist, 1e-6), 0.3) + nor * 0.04
        key = np.round(np.concatenate([sample, nor], axis=2).reshape(-1, 6) * 20).astype(np.int64)
        _, first, inverse = np.unique(key, axis=0, return_index=True, return_inverse=True)
        s, n = sample.reshape(-1, 3)[first], nor.reshape(-1, 3)[first]
        helper = np.where(np.abs(n[:, 2:3]) < 0.9, (0.0, 0.0, 1.0), (1.0, 0.0, 0.0))
        t = np.cross(helper, n)
        t /= np.linalg.norm(t, axis=1)[:, None]
        b = np.cross(n, t)
        world = (dirs[None, :, 0:1] * t[:, None] + dirs[None, :, 1:2] * b[:, None] + dirs[None, :, 2:3] * n[:, None])
        value = np.empty(len(s))
        for i, (origin, rays) in enumerate(zip(s.tolist(), world.tolist())):
            hidden, inside = 0.0, 0
            for d in rays:
                hit, normal, _, length = ray(origin, d, AO_REACH)
                if hit is not None:
                    hidden += 1 - length / AO_REACH
                    inside += normal[0] * d[0] + normal[1] * d[1] + normal[2] * d[2] > 0
            # inside another shell: this corner is never visible, or would mislead
            value[i] = -1.0 if inside > AO_RAYS * 0.6 else hidden / AO_RAYS
        corner = value[inverse.ravel()].reshape(-1, 3)
        good = corner >= 0
        mean = np.where(good.any(axis=1), (corner * good).sum(axis=1) / np.maximum(good.sum(axis=1), 1), 0.3)
        corner = np.where(good, corner, mean[:, None])
        out.append(1.0 - AO_STRENGTH * np.clip(corner * 1.4, 0, 1))
    return out


def projection(soup, tile):
    """Box projection in metres: UV (glTF), tangent with handedness per corner."""
    n = soup.face
    main = np.argmax(np.abs(n) * (1.0, 1.001, 1.002), axis=1)
    sign = np.where(n[np.arange(len(n)), main] >= 0, 1.0, -1.0)
    u, v = np.zeros_like(n), np.zeros_like(n)
    for axis, ui, vi, flip in ((0, 1, 2, 1), (1, 0, 2, -1), (2, 0, 1, None)):
        sel = main == axis
        if flip is None:  # deck and floor
            u[sel, 0] = 1
            v[sel, 1] = sign[sel]
        else:
            u[sel, ui] = sign[sel] * flip
            v[sel, vi] = 1
    uv = np.stack([np.einsum("tcx,tx->tc", soup.pos, u), -np.einsum("tcx,tx->tc", soup.pos, v)], axis=2) / tile
    t = u[:, None] - soup.nor * np.einsum("tcx,tx->tc", soup.nor, u)[:, :, None]
    t /= np.maximum(np.linalg.norm(t, axis=2, keepdims=True), 1e-9)
    w = np.where(np.einsum("tcx,tx->tc", np.cross(soup.nor, t), v) >= 0, 1.0, -1.0)
    return uv, t, w


def mesh(out, unit, materials, ao):
    """One glb mesh with one primitive per material, identical corners merged."""
    soup = unit.soup
    primitives = []
    for index in np.unique(soup.mat):
        name = geo.MATERIALS[index]
        sel = soup.mat == index
        number, tile = materials[name]
        columns = [soup.pos[sel] @ C.T, soup.nor[sel] @ C.T]
        if tile:
            uv, tangent, w = projection(soup, tile)
            # subtract whole tiles to keep the numbers small
            uv = uv[sel] - np.floor(uv[sel].min(axis=1, keepdims=True))
            columns += [uv, np.concatenate([tangent[sel] @ C.T, w[sel][:, :, None]], axis=2)]
        if ao is not None and name not in surfaces.GLOWING:
            grey = np.round(ao[sel] * 255)[:, :, None]
            columns.append(np.concatenate([grey, grey, grey, np.full_like(grey, 255)], axis=2))
        data = np.concatenate(columns, axis=2).reshape(-1, sum(c.shape[2] for c in columns)).astype(np.float32)
        unique, inverse = np.unique(np.round(data, 4), axis=0, return_inverse=True)
        at, offset = {}, 0
        for label, c in zip(("position", "normal") + (("uv", "tangent") if tile else ()) + ("color",), columns):
            at[label] = unique[:, offset:offset + c.shape[2]]
            offset += c.shape[2]
        at["normal"] = at["normal"] / np.linalg.norm(at["normal"], axis=1)[:, None]
        if tile:
            at["tangent"] = np.array(at["tangent"])
            at["tangent"][:, :3] /= np.linalg.norm(at["tangent"][:, :3], axis=1)[:, None]
        primitives.append(out.primitive(number, index=inverse.ravel(), **at))
    return out.mesh(unit.name, primitives)


def quaternion(matrix):
    """Rotation of a Blender matrix as a glTF quaternion (x, y, z, w)."""
    r = C @ np.array(matrix)[:3, :3] @ C.T
    q = Matrix(r.tolist()).to_quaternion()
    return (q.x, q.y, q.z, q.w)


def vec(v):
    """Vector as a list rounded to 0.1 mm."""
    return [round(float(x), 4) for x in v]


def export(path, docks_path=None, draft=False, station="hub"):
    """Build the station, write the .glb to `path` and optionally the port data to `docks_path`."""
    t0 = time.time()
    st = build.build([station])[station]
    parts = units(st)
    centre = centroid(parts)
    ao = None if draft else occlusion(parts)
    print(f"ambient occlusion after {time.time() - t0:.0f} s", flush=True)

    out = glb.Glb()
    used = sorted({geo.MATERIALS[i] for u in parts for i in np.unique(u.soup.mat)})
    materials = surfaces.materials(out, used, draft, STATIONS[station][1])

    shift = Matrix.Translation(-Vector(centre))
    ring_centre = np.array(st.parts[st.ring][1].translation) - centre if st.ring else None
    root = out.node(station)
    ring = out.node(f"{station}.ring", root, translation=C @ ring_centre) if st.ring else None
    triangles, radius = 0, 0.0
    for k, unit in enumerate(parts):
        number = mesh(out, unit, materials, None if ao is None else ao[k])
        for i, place in enumerate(unit.places):
            world = shift @ place
            p = unit.soup.world(world).reshape(-1, 3)
            triangles += len(unit.soup.mat)
            if unit.ring:  # the ring turns: farthest point over all angles
                r = np.linalg.norm(p[:, 1:] - ring_centre[1:], axis=1) + np.linalg.norm(ring_centre[1:])
                radius = max(radius, float(np.hypot(p[:, 0], r).max()))
                offset = np.array(world.translation) - ring_centre
                out.node(f"{station}.{unit.name}.{i}", ring, number, C @ offset, quaternion(world))
            else:
                radius = max(radius, float(np.linalg.norm(p, axis=1).max()))
                out.node(f"{station}.{unit.name}.{i}", root, number, C @ np.array(world.translation), quaternion(world))
    docks = []
    for name, matrix, _ in st.docks:
        world = shift @ matrix
        pos = np.array(world.translation)
        axis, nose = np.array(world.to_3x3().col[0]), np.array(world.to_3x3().col[2])
        out.node(f"{station}.{name}", root, translation=C @ pos, rotation=quaternion(world))
        docks.append({"name": f"{station}.{name}",
                      "blender": {"position": vec(pos), "axis": vec(axis), "nose": vec(nose)},
                      "gltf": {"position": vec(C @ pos), "axis": vec(C @ axis), "nose": vec(C @ nose),
                               "rotation_xyzw": vec(quaternion(world))}})
    os.makedirs(os.path.dirname(os.path.abspath(path)), exist_ok=True)
    out.write(path)

    objects = sum(len(u.places) for u in parts)
    info = {
        "centroid_rule": "area weighted centroid of all triangles (uniform area density)",
        "centroid_in_build_coordinates": vec(centre),
        "node_axes": f"{station}.dock_n: local +X = approach axis, local +Y in glTF (+Z in Blender) = ship nose",
        "docks": docks,
        "ring": {"name": f"{station}.ring", "blender": vec(ring_centre), "gltf": vec(C @ ring_centre),
                 "axis": "+X"} if st.ring else None,
        "bounding_radius": round(radius, 2),
        "triangles": triangles,
        "mesh_nodes": objects,
        "meshes": len(parts),
        "primitives_drawn": sum(len(out.doc["meshes"][n["mesh"]]["primitives"])
                                for n in out.doc["nodes"] if "mesh" in n),
        "bytes": os.path.getsize(path),
    }
    if docks_path:
        os.makedirs(os.path.dirname(os.path.abspath(docks_path)), exist_ok=True)
        with open(docks_path, "w") as f:
            json.dump(info, f, indent=1, ensure_ascii=False)
    print("GLB", json.dumps({k: v for k, v in info.items() if k != "docks"}, ensure_ascii=False))
    print(f"GLB {os.path.abspath(path)} {info['bytes'] / 1e6:.1f} MB after {time.time() - t0:.0f} s")
    return info


def main():
    """Command line entry point."""
    ap = argparse.ArgumentParser()
    ap.add_argument("--station", choices=sorted(TARGETS), default="hub")
    ap.add_argument("--out")
    ap.add_argument("--docks")
    ap.add_argument("--draft", action="store_true")
    args = ap.parse_args(sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else [])
    export(args.out or TARGETS[args.station], args.docks, args.draft, args.station)


if __name__ == "__main__":
    main()
