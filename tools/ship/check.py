"""Checks the ship against the fixed requirements. Exits with code 1 on a violation.

Dimensions, thruster bells and jets, triangle and material budget, closed shells,
nothing floating, no coplanar overlaps; for the exported file also UVs and textures.
The solar arrays are checked folded as in the file, and then posed (`fold`) at
several shares and turns: nothing runs through anything, the blanket fits the box,
nothing reaches too far.
Metres; nose +X, up +Z, starboard -Y.

Run: blender -b --factory-startup -P tools/ship/check.py -- [--empty]
  --empty      measures an empty collection (must fail)
  --glb FILE   checks the exported file, imported into an empty Blender
"""
import hashlib
import json
import math
import os
import struct
import sys

import bpy
import numpy as np
from mathutils import Vector
from mathutils.bvhtree import BVHTree

sys.dont_write_bytecode = True
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import fold
import thrusters

SHARES = (0.0, 0.05, 0.1, 0.15, 0.18, 0.25, 0.4, 0.6, 0.8, 1.0)
TURNS = (0.0, 30.0, 45.0, 60.0, 90.0, 135.0, 180.0)
REACH = 52.0   # sim::hull::REACH
TANKS = 10.8   # nothing folded or fixed between stern and bow blocks stands further out, m


def weld(points, corners, shell_ids):
    """Merge vertices of the same shell at the same place. Needed for a re-imported
    .glb: there they are split at UV seams and sharp edges. Nothing is merged across
    shells (attribute _SCHALE)."""
    keys = np.column_stack([np.round(points * 2000).astype(np.int64), shell_ids])
    _, first_index, fresh = np.unique(keys, axis=0, return_index=True, return_inverse=True)
    return points[first_index], [[int(fresh[i]) for i in f] for f in corners]


def gather(collection, welding=False):
    """All polygons after applying the modifiers, in world coordinates."""
    depsgraph = bpy.context.evaluated_depsgraph_get()
    points, corners, material_names, names, shell_ids = [], [], set(), [], []
    shift = 0
    for obj in sorted(collection.all_objects, key=lambda o: o.name):
        if obj.type != "MESH":
            continue
        ev = obj.evaluated_get(depsgraph)
        mesh = ev.to_mesh()
        m = obj.matrix_world
        points.extend(tuple(m @ v.co) for v in mesh.vertices)
        if welding:
            shell_ids.extend(int(round(d.value)) for d in mesh.attributes["_SCHALE"].data)
        for p in mesh.polygons:
            material_names.add(mesh.materials[p.material_index].name if mesh.materials else "-")
            v = [shift + i for i in p.vertices]
            corners.append(v)
            names.append(obj.name)
        shift += len(mesh.vertices)
        ev.to_mesh_clear()
    points = np.array(points, dtype=float).reshape(-1, 3)
    if welding:
        points, corners = weld(points, corners, np.array(shell_ids))
    return points, corners, material_names, names


class UnionFind:
    """Disjoint sets over the indices 0..n-1."""
    def __init__(self, n):
        self.p = list(range(n))

    def find(self, a):
        """Representative of the set of `a`, with path halving."""
        while self.p[a] != a:
            self.p[a] = self.p[self.p[a]]
            a = self.p[a]
        return a

    def union(self, a, b):
        """Merge the sets of `a` and `b`."""
        self.p[self.find(a)] = self.find(b)


def components(points, faces):
    """Split into connected components. Returns lists of face indices."""
    u = UnionFind(len(points))
    for f in faces:
        for i in f[1:]:
            u.union(f[0], i)
    groups = {}
    for k, f in enumerate(faces):
        groups.setdefault(u.find(f[0]), []).append(k)
    return list(groups.values())


def open_and_inverted(points, faces, groups):
    """(numbers of open or inconsistently wound components, of closed ones with inward normals)."""
    open_parts, inverted = [], []
    for number, g in enumerate(groups):
        edges = {}
        volume = 0.0
        zero = points[faces[g[0]][0]]
        for k in g:
            f = faces[k]
            for i, a in enumerate(f):
                b = f[(i + 1) % len(f)]
                edges[(a, b)] = edges.get((a, b), 0) + 1
            a = points[f[0]] - zero
            for i in range(1, len(f) - 1):
                volume += np.dot(a, np.cross(points[f[i]] - zero, points[f[i + 1]] - zero)) / 6
        # Closed and consistently wound: every edge exactly once in each direction.
        if any(n != 1 or edges.get((b, a), 0) != 1 for (a, b), n in edges.items()):
            open_parts.append(number)
        elif volume <= 0:
            inverted.append(number)
    return open_parts, inverted


def clusters(points, faces, groups, tolerance=0.02):
    """Groups of components that touch each other (one group = nothing floats), largest first."""
    trees, lower, upper, point_lists = [], [], [], []
    for g in groups:
        ids = sorted({i for k in g for i in faces[k]})
        fresh = {a: b for b, a in enumerate(ids)}
        p = points[ids]
        trees.append(BVHTree.FromPolygons([Vector(v) for v in p], [[fresh[i] for i in faces[k]] for k in g]))
        lower.append(p.min(axis=0) - tolerance)
        upper.append(p.max(axis=0) + tolerance)
        point_lists.append(p)
    lower, upper = np.array(lower), np.array(upper)
    u = UnionFind(len(groups))
    order = np.argsort(lower[:, 0])
    for n, i in enumerate(order):
        for j in order[n + 1:]:
            if lower[j, 0] > upper[i, 0]:
                break
            if np.any(lower[i] > upper[j]) or np.any(lower[j] > upper[i]) or u.find(i) == u.find(j):
                continue
            close = bool(trees[i].overlap(trees[j]))
            if not close:
                for a, b in ((i, j), (j, i)):
                    for v in point_lists[a]:
                        if np.all(v >= lower[b]) and np.all(v <= upper[b]):
                            if trees[b].find_nearest(Vector(v), tolerance)[0] is not None:
                                close = True
                                break
                    if close:
                        break
            if close:
                u.union(i, j)
    piles = {}
    for i in range(len(groups)):
        piles.setdefault(u.find(i), []).append(i)
    return sorted(piles.values(), key=len, reverse=True)


def coplanar_overlaps(points, faces, groups):
    """Pairs of equally oriented triangles of different components in (almost) the
    same plane that overlap: they would z-fight."""
    part_of = {k: n for n, g in enumerate(groups) for k in g}
    triangles, owner = [], []
    for k, f in enumerate(faces):
        for i in range(1, len(f) - 1):
            triangles.append((f[0], f[i], f[i + 1]))
            owner.append(part_of[k])
    t = points[np.array(triangles)]
    n = np.cross(t[:, 1] - t[:, 0], t[:, 2] - t[:, 0])
    length = np.linalg.norm(n, axis=1)
    ok = length > 1e-9
    n[ok] /= length[ok, None]
    d = np.einsum("ij,ij->i", n, t[:, 0])
    buckets = {}
    for i in np.nonzero(ok)[0]:
        keys = tuple(np.round(n[i] * 200).astype(int))
        buckets.setdefault(keys, []).append(i)
    finds = []
    for entries in buckets.values():
        if len(entries) < 2:
            continue
        entries.sort(key=lambda i: d[i])
        for a, i in enumerate(entries):
            for j in entries[a + 1:]:
                if d[j] - d[i] > 0.004:
                    break
                if owner[i] == owner[j] or np.dot(n[i], n[j]) < 0.9999:
                    continue
                if overlaps(t[i], t[j], n[i]):
                    finds.append((t[i].mean(axis=0), t[j].mean(axis=0)))
    return finds


def overlaps(a, b, normal):
    """Separating axis test of two triangles projected along the dominant axis of `normal`."""
    axis = int(np.argmax(np.abs(normal)))
    keep = [k for k in range(3) if k != axis]
    a, b = a[:, keep], b[:, keep]
    for tri in (a, b):
        for i in range(3):
            edge = tri[(i + 1) % 3] - tri[i]
            q = np.array([-edge[1], edge[0]])
            l = np.linalg.norm(q)
            if l < 1e-9:
                continue
            q /= l
            pa, pb = a @ q, b @ q
            if pa.max() <= pb.min() + 0.005 or pb.max() <= pa.min() + 0.005:
                return False
    return True


def fingerprint(collection):
    """Short hash of the geometry, to see whether two builds are identical."""
    points, faces, _, _ = gather(collection)
    h = hashlib.sha256()
    h.update(np.round(points, 5).tobytes())
    h.update(str(faces).encode())
    return h.hexdigest()[:16]


PLUME_LENGTH, PLUME_ANGLE = 7.0, math.radians(12)


def plume_hits(tree):
    """Thrusters whose jet cone hits something. Rays from the centre and the rim of
    the exit, up to half and full opening angle."""
    finds = []
    for d in thrusters.table():
        pos, r = d["pos"], d["direction"]
        u = r.orthogonal().normalized()
        v = r.cross(u)
        rays = []
        for k in range(24):
            w = 2 * math.pi * k / 24
            across = u * math.cos(w) + v * math.sin(w)
            for start, degrees in ((0, 0), (0, 1), (1, 0), (1, 0.5), (1, 1)):
                rays.append((pos + r * 0.02 + across * (start * thrusters.INNER),
                                 r * math.cos(degrees * PLUME_ANGLE) + across * math.sin(degrees * PLUME_ANGLE)))
        for a, direction in rays:
            hit = tree.ray_cast(a, direction, PLUME_LENGTH)[0]
            if hit is not None:
                finds.append((d["block"], d["kind"], hit))
                break
    return finds


def missing_bells(tree):
    """Thrusters of the table with no bell at their position: looking back the throat
    must be hit, and sideways the rim of the exit."""
    missing = []
    for d in thrusters.table():
        pos, r = d["pos"], d["direction"]
        back = tree.ray_cast(pos + r * 0.05, -r, 2.0)[3]
        rim = tree.ray_cast(pos - r * 0.05, r.orthogonal().normalized(), 1.0)[3]
        if back is None or not 0.6 < back < 1.0 or rim is None or not 0.9 * thrusters.INNER < rim <= thrusters.INNER:
            missing.append((d["block"], d["kind"]))
    return missing


def world_points(obj):
    """Vertices of a mesh object in world coordinates, and its faces."""
    m = obj.matrix_world
    return [m @ v.co for v in obj.data.vertices], [list(p.vertices) for p in obj.data.polygons]


def check_arrays(collection):
    """Pose the solar arrays and look for intersections; returns the violations."""
    errors = []

    def expect(condition, text):
        """Print one result line and remember a failed condition."""
        print(("  ok     " if condition else "  FAILED ") + text)
        if not condition:
            errors.append(text)

    objects = {o.name: o for o in collection.all_objects if o.type == "MESH"}
    moving = {n: o for n, o in objects.items() if n.startswith("Array")}
    wanted = {f"Array{n}" for n in (1, 2, 3)} | {name for n in (1, 2, 3) for name in fold.names(n)}
    tree_ok = set(moving) == wanted and all(
        (o.parent is None or not o.parent.name.startswith("Array")) if len(n) == 6 else
        (o.parent is not None and o.parent.name == n[:6]) for n, o in moving.items())
    expect(tree_ok, f"array nodes: {len(moving)} (three roots with lids, mast, bar and {fold.N} panel pairs)")
    if not tree_ok:
        return errors
    points, faces = [], []
    for name, o in objects.items():
        if name not in moving:
            p, f = world_points(o)
            faces += [[len(points) + i for i in face] for face in f]
            points += p
    ship = BVHTree.FromPolygons(points, faces)

    found, farthest, folded_out, stowed_out = [], 0.0, 0.0, []
    for share in SHARES:
        for turn in TURNS:
            fold.apply_blender(moving, share, math.radians(turn))
            bpy.context.view_layer.update()
            parts = []
            for name, o in moving.items():
                p, f = world_points(o)
                a = np.array(p)
                farthest = max(farthest, float(np.linalg.norm(a, axis=1).max()))
                if share == 0.0:
                    folded_out = max(folded_out, float(np.hypot(a[:, 1], a[:, 2]).max()))
                    part = name[6:]
                    if part.startswith("Panel") or part in ("Bar", "Mast"):
                        inverse = moving[name[:6]].matrix_world.inverted()
                        q = np.array([inverse @ v for v in p])
                        if (np.abs(q[:, 0]).max() > 4.56 or np.abs(q[:, 1]).max() > 1.1 or q[:, 2].min() < 0.14
                                or q[:, 2].max() > fold.DY - 0.033):
                            stowed_out.append(name)
                parts.append((name, BVHTree.FromPolygons(p, f), a.min(axis=0), a.max(axis=0)))
            for i, (name, tree, low, high) in enumerate(parts):
                if tree.overlap(ship):
                    found.append((share, turn, name, "ship"))
                for other, tree2, low2, high2 in parts[i + 1:]:
                    if np.all(low <= high2) and np.all(low2 <= high) and tree.overlap(tree2):
                        found.append((share, turn, name, other))
    expect(not found, f"arrays at {len(SHARES)} fold shares and {len(TURNS)} turns: {len(found)} intersections")
    for f in found[:12]:
        print("         share %.2f turn %.0f: %s runs through %s" % f)
    expect(not stowed_out, f"stowed, panels, bar and mast lie inside the box: {len(set(stowed_out))} parts stick out")
    expect(folded_out <= TANKS, f"folded, the arrays reach {folded_out:.2f} m from the axis (at most {TANKS})")
    expect(farthest <= REACH, f"farthest point of an array at any pose: {farthest:.2f} m (at most {REACH})")
    fold.apply_blender(moving, 1.0)
    bpy.context.view_layer.update()
    # the blankets out: area seen along their normal, tip and coplanar faces
    out = fold.stage(1.0)
    area = 2 * (fold.HALF_OUTER - fold.HALF_INNER) * fold.N * out[3]
    tip = fold.R + fold.Y0 + fold.N * out[4] + 0.2
    expect(225 <= area <= 240 and tip <= 45, f"blanket of an array {area:.0f} m2 (about 230), tip at {tip:.1f} m "
           "from the axis (at most 45)")
    fold.apply_blender(moving, 0.0)
    bpy.context.view_layer.update()
    return errors


def check_geometry(collection, welding=False):
    """Print the measurements and return the list of violations."""
    errors = []

    def expect(condition, text):
        """Print one result line and remember a failed condition."""
        print(("  ok     " if condition else "  FAILED ") + text)
        if not condition:
            errors.append(text)

    points, faces, material_names, names = gather(collection, welding)
    if not faces:
        expect(False, "collection contains no geometry")
        return errors
    x = points[:, 0]
    radius = np.hypot(points[:, 1], points[:, 2])
    farthest = np.linalg.norm(points, axis=1).max()
    expect(abs(x.min() + 50) < 0.005, f"stern at x = {x.min():.3f} (expected -50)")
    expect(abs(x.max() - 50) < 0.005, f"bow at x = {x.max():.3f} (expected +50)")
    expect(farthest < 58, f"largest distance from the origin {farthest:.2f} m (below 58)")
    middle = (x > -33) & (x < 32)
    expect(radius[middle].max() <= TANKS + 0.05,
           f"between shield and bow blocks nothing further out than the tanks: {radius[middle].max():.2f} m")
    mouth = radius[x < -49.999].max()
    expect(abs(mouth - 7.5) < 0.02, f"nozzle exit radius {mouth:.3f} (expected 7.5)")
    inner = radius[x < -49.0].min()
    expect(inner > 5.0, f"clear radius at the start of the plume x<-49: {inner:.2f} m (above 5)")
    tree = BVHTree.FromPolygons([Vector(v) for v in points], faces)
    hit = tree.ray_cast(Vector((-60, 0.01, 0.013)), Vector((1, 0, 0)))[0]
    expect(hit is not None and hit.x > -45, f"nozzle open inside up to x = {hit.x if hit else math.nan:.2f}")
    count = len(thrusters.table())
    missing = missing_bells(tree)
    expect(not missing, f"thrusters: {count - len(missing)} of {count} bells at the position in the table")
    finds = plume_hits(tree)
    expect(not finds, f"thruster jets (7 m, 12 degrees): {len(finds)} of {count} hit the ship")
    for b, kind, pos in finds[:8]:
        print("         at", b, kind, [round(a, 2) for a in pos])
    triangles = sum(len(f) - 2 for f in faces)
    expect(100_000 <= triangles <= 200_000, f"triangles {triangles} (100000 to 200000)")
    expect(1 <= len(material_names) <= 8 and "-" not in material_names, f"materials {len(material_names)}: {', '.join(sorted(material_names))} (at most 8)")
    degenerate = 0
    for f in faces:
        p = points[f] - points[f[0]]
        area = sum(np.linalg.norm(np.cross(p[i], p[i + 1])) for i in range(1, len(f) - 1)) / 2
        degenerate += area < 1e-6
    expect(degenerate == 0, f"degenerate faces: {degenerate}")
    groups = components(points, faces)
    open_parts, inverted = open_and_inverted(points, faces, groups)
    expect(not open_parts, f"open or inconsistently wound parts: {len(open_parts)} of {len(groups)}")
    expect(not inverted, f"closed parts with inward normals: {len(inverted)}")
    for number in (open_parts + inverted)[:5]:
        k = groups[number][0]
        print("         at", names[k], np.round(points[faces[k][0]], 2))
    piles = clusters(points, faces, groups)
    expect(len(piles) == 1, f"connected groups: {len(piles)} (1 = nothing floats, tolerance 2 cm)")
    for h in piles[1:9]:
        k = groups[h[0]][0]
        print("         loose:", names[k], np.round(points[faces[k]].mean(axis=0), 2), f"({len(h)} parts)")
    finds = coplanar_overlaps(points, faces, groups)
    expect(not finds, f"coplanar, overlapping face pairs: {len(finds)}")
    for a, b in finds[:8]:
        print("         at", np.round(a, 2), np.round(b, 2))
    return errors


def check_file(path):
    """What can only be seen in the .glb itself: layout, UVs, textures."""
    errors = []

    def expect(condition, text):
        """Print one result line and remember a failed condition."""
        print(("  ok     " if condition else "  FAILED ") + text)
        if not condition:
            errors.append(text)

    with open(path, "rb") as f:
        data = f.read()
    length = struct.unpack_from("<I", data, 12)[0]
    g = json.loads(data[20:20 + length])
    expect(len(data) < 80e6, f"file size {len(data) / 1e6:.1f} MB (below 80)")
    expect(not g.get("cameras") and "KHR_lights_punctual" not in g.get("extensionsUsed", []), "no cameras, no lamps")
    allowed = {"KHR_materials_emissive_strength", "KHR_materials_specular", "KHR_materials_ior"}
    expect(set(g.get("extensionsUsed", [])) <= allowed,
         f"extensions: {', '.join(g.get('extensionsUsed', [])) or 'none'} (no Draco, no Meshopt)")
    prims = [p for m in g["meshes"] for p in m["primitives"]]
    expect(all({"POSITION", "NORMAL", "TANGENT", "TEXCOORD_0"} <= set(p["attributes"]) for p in prims),
         f"{len(g['meshes'])} meshes, {len(prims)} primitives with position, normal, tangent, UV")
    expect(len(g["materials"]) <= 8, f"materials in the file: {len(g['materials'])}")
    for m in g["materials"]:
        pbr = m.get("pbrMetallicRoughness", {})
        complete = ("baseColorTexture" in pbr and "metallicRoughnessTexture" in pbr and "normalTexture" in m
                and "occlusionTexture" in m and "emissiveTexture" in m)
        expect(complete, f"Material {m['name']}: colour, roughness/metal, normal, AO, emission present")
    expect(all("bufferView" in i for i in g["images"]),
         "images embedded: " + ", ".join(f"{i['name']} ({i['mimeType'].split('/')[1]})" for i in g["images"]))
    return errors


def check_images_and_uvs(objects):
    """UVs within 0..1 and textures that are large enough and not uniform."""
    errors = []

    def expect(condition, text):
        """Print one result line and remember a failed condition."""
        print(("  ok     " if condition else "  FAILED ") + text)
        if not condition:
            errors.append(text)

    for o in objects:
        uv = np.zeros(len(o.data.loops) * 2, dtype=np.float32)
        o.data.uv_layers.active.data.foreach_get("uv", uv)
        expect(uv.min() >= 0 and uv.max() <= 1, f"UVs of {o.name} in 0..1: {uv.min():.4f} to {uv.max():.4f}")
    for img in bpy.data.images:
        if img.type != "IMAGE" or not img.size[0]:
            continue
        a = np.zeros(img.size[0] * img.size[1] * 4, dtype=np.float32)
        img.pixels.foreach_get(a)
        a = a.reshape(-1, 4)[:, :3]
        spread = float(a.std(axis=0).max())
        expect(img.size[0] >= 1024 and spread > 0.003 and a.max() > 0.05,
             f"texture {img.name}: {img.size[0]}x{img.size[1]}, mean {a.mean():.3f}, spread {spread:.3f}")
    return errors


def main():
    """Command line entry point; see the module docstring."""
    args = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    if "--glb" in args:
        path = os.path.abspath(args[args.index("--glb") + 1])
        for o in list(bpy.data.objects):
            bpy.data.objects.remove(o)
        errors = check_file(path)
        bpy.ops.import_scene.gltf(filepath=path)
        collection = bpy.context.scene.collection
        errors += check_geometry(collection, welding=True)
        errors += check_arrays(collection)
        meshes = {o.data: o for o in collection.all_objects if o.type == "MESH"}
        errors += check_images_and_uvs(list(meshes.values()))
    elif "--empty" in args:
        collection = bpy.data.collections.new("Kestrel")
        errors = check_geometry(collection)
    else:
        import kestrel
        first = fingerprint(kestrel.build(7))
        collection = kestrel.build(7)
        second = fingerprint(collection)
        errors = check_geometry(collection) + check_arrays(collection)
        same = first == second
        print(("  ok     " if same else "  FAILED ") + f"two runs identical: {first} / {second}")
        if not same:
            errors.append("not reproducible")
    print(f"RESULT: {'PASSED' if not errors else f'{len(errors)} violation(s)'}")
    sys.stdout.flush()
    sys.exit(1 if errors else 0)


if __name__ == "__main__":
    main()
