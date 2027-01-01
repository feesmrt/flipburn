"""Checks the stations and the finished hafen1.glb, depot2.glb, ceres.glb and vesta.glb. Exits with code 1
on a violation.

Connections, penetration, sun on wings and radiators, clearance for docked and
approaching ships, sweep of the rotating ring; for the .glb also node names,
limits, centroid and docking ports. Metres, Blender axes (up +Z, sun +Z).

Run: blender -b --factory-startup -P tools/station/check.py -- [--selftest]
  --selftest  builds deliberate faults; every one of them must be found
"""
import json
import math
import os
import struct
import sys

import bpy
import numpy as np
from mathutils import Matrix, Vector
from mathutils.bvhtree import BVHTree
from mathutils.geometry import intersect_ray_tri

sys.dont_write_bytecode = True
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import build
import export
import kit
import ship
from stations import STATIONS

CLEARANCE = 15.0  # free space around the ship
APPROACH = 120.0  # checked length of the straight approach
ARM_ZONE = 4.9  # radius about the docking axis behind the ring face: only the arm, exempt from the 15 m
ARM_GAP = 3.0  # even the arm keeps this much clear, more than 4 m behind the ring face
BUDGET = 300_000
SPACING = 0.8  # spacing of the sample points on surfaces
SUN = Vector((0, 0, 1))


def triangles_of(objects):
    """Vertices (n x 3) and triangles (m x 3) in world coordinates."""
    points, tris, base = [], [], 0
    for o in objects:
        mesh = o.data
        mesh.calc_loop_triangles()
        co = np.empty(len(mesh.vertices) * 3, dtype=np.float32)
        mesh.vertices.foreach_get("co", co)
        m = np.array(o.matrix_world)
        points.append(co.reshape(-1, 3) @ m[:3, :3].T + m[:3, 3])
        t = np.empty(len(mesh.loop_triangles) * 3, dtype=np.int32)
        mesh.loop_triangles.foreach_get("vertices", t)
        tris.append(t.reshape(-1, 3) + base)
        base += len(mesh.vertices)
    return np.concatenate(points).astype(float), np.concatenate(tris)


def samples(points, tris, spacing=SPACING):
    """Points on the faces, at most `spacing` apart, thinned out."""
    a, b, c = points[tris[:, 0]], points[tris[:, 1]], points[tris[:, 2]]
    longest = np.maximum.reduce([np.linalg.norm(b - a, axis=1), np.linalg.norm(c - b, axis=1),
                                 np.linalg.norm(a - c, axis=1)])
    steps = np.clip(np.ceil(longest / spacing).astype(int), 1, 160)
    out = [points]
    for n in np.unique(steps):
        sel = steps == n
        i, j = np.meshgrid(np.arange(n + 1), np.arange(n + 1), indexing="ij")
        keep = i + j <= n
        u, v = i[keep] / n, j[keep] / n
        p = a[sel][:, None] + (b - a)[sel][:, None] * u[None, :, None] + (c - a)[sel][:, None] * v[None, :, None]
        out.append(p.reshape(-1, 3))
    p = np.concatenate(out)
    _, first = np.unique(np.round(p / (spacing * 0.6)).astype(np.int64), axis=0, return_index=True)
    return p[first]


class Body:
    """Triangle soup of one part with a BVH tree and its bounding box."""
    def __init__(self, objects):
        self.points, self.tris = triangles_of(objects)
        self.tree = BVHTree.FromPolygons(self.points.tolist(), self.tris.tolist())
        self.lo, self.hi = self.points.min(axis=0), self.points.max(axis=0)


def crossing_points(p, q):
    """Intersections of the edges of one triangle with the other and vice versa."""
    for s, t in ((p, q), (q, p)):
        for i in range(3):
            a, d = s[i], s[(i + 1) % 3] - s[i]
            length = d.length
            if length < 1e-6:
                continue
            d = d / length
            hit = intersect_ray_tri(t[0], t[1], t[2], d, a, True)
            if hit is not None:
                along = (hit - a).dot(d)
                if 1e-4 < along < length - 1e-4:
                    yield hit


def inside(body, point):
    """Inside one of the closed shells if the first hit is mostly a back face."""
    votes = 0
    for d in (Vector((0.57, 0.53, 0.63)), Vector((-0.62, 0.71, -0.33)), Vector((0.21, -0.83, 0.52))):
        d = d.normalized()
        hit = body.tree.ray_cast(point, d)
        if hit[0] is not None and hit[1].dot(d) > 0.05:
            votes += 1
    return votes == 3


def check_joints(st, bodies):
    """Parts form one tree; mated ports coincide, face each other, match in size,
    have geometry nearby and are used once."""
    errors, used = [], {}
    roots = set(st.parts) - {j[2] for j in st.joints}
    if len(roots) != 1:
        errors.append(f"not connected, loose roots: {sorted(roots)}")
    for parent, pn, child, cn in st.joints:
        a, b = st.port(parent, pn), st.port(child, cn)
        label = f"{parent}.{pn} <- {child}.{cn}"
        if (a.pos - b.pos).length > 1e-3:
            errors.append(f"{label}: ports {(a.pos - b.pos).length:.2f} m apart")
        if a.direction.dot(b.direction) > -0.999:
            errors.append(f"{label}: not opposite")
        if a.size != b.size:
            errors.append(f"{label}: size {a.size} on {b.size}")
        for part, port, q in ((parent, pn, a), (child, cn, b)):
            used.setdefault((part, port), []).append(label)
            if bodies[part].tree.find_nearest(q.pos, q.reach)[0] is None:
                errors.append(f"{label}: {part} has no mesh at the port (floating in mid-air)")
    errors += [f"{p}.{n} used twice" for (p, n), labels in used.items() if len(labels) > 1]
    return errors


def check_penetration(st, bodies):
    """Parts may only touch at their common connection."""
    errors = []
    zones = {}
    for parent, pn, child, _ in st.joints:
        q = st.port(parent, pn)
        zones.setdefault(frozenset((parent, child)), []).append((q.pos, q.reach + 1.0))
    names = list(bodies)
    for i, na in enumerate(names):
        for nb in names[i + 1:]:
            a, b = bodies[na], bodies[nb]
            if np.any(a.lo > b.hi) or np.any(b.lo > a.hi):
                continue
            allowed = zones.get(frozenset((na, nb)), [])
            free = lambda p: any((p - c).length <= r for c, r in allowed)
            bad = None
            for ta, tb in a.tree.overlap(b.tree):
                p = [Vector(v) for v in a.points[a.tris[ta]]]
                q = [Vector(v) for v in b.points[b.tris[tb]]]
                bad = next((x for x in crossing_points(p, q) if not free(x)), None)
                if bad:
                    break
            if not bad:  # entirely inside the other
                for x, y in ((a, b), (b, a)):
                    sel = np.all((x.points >= y.lo) & (x.points <= y.hi), axis=1)
                    for v in x.points[sel][::max(int(sel.sum()) // 300, 1)]:
                        v = Vector(v)
                        if not free(v) and inside(y, v):
                            bad = v
                            break
                    if bad:
                        break
            if bad:
                errors.append(f"{na} penetrates {nb} at ({bad.x:.1f}, {bad.y:.1f}, {bad.z:.1f})")
    return errors


def check_sun(st, bodies):
    """Wings face the sun and are mostly unshaded, radiators stand edge-on. Returns (errors, unshaded share)."""
    errors, lit, total = [], 0, 0
    everything = list(bodies.items())
    for name, (part, m, _) in st.parts.items():
        normal = (m.to_3x3() @ Vector((0, 0, 1))).normalized()
        if part.role == "wing":
            if normal.dot(SUN) < 0.99:
                errors.append(f"{name}: wing not facing the sun")
            for local in part.panels:
                p = m @ local + SUN * 0.4
                total += 1
                lit += not any(b.tree.ray_cast(p, SUN)[0] for _, b in everything)
        if part.role == "radiator" and abs(normal.dot(SUN)) > 0.05:
            errors.append(f"{name}: radiator not edge-on to the sun")
    share = lit / total if total else 1.0
    if share < 0.9:
        errors.append(f"only {share:.0%} of the solar area unshaded")
    return errors, share


class Ship:
    """The docked ship as a distance field: BVH tree, sample points and a coarse grid as prefilter."""
    def __init__(self, meshes):
        self.points, self.tris = triangles_of(meshes)
        self.tree = BVHTree.FromPolygons(self.points.tolist(), self.tris.tolist())
        s = samples(self.points, self.tris, 1.0)
        self.samples = s
        # cells that can lie closer than CLEARANCE to the ship (prefilter)
        self.cell, reach = 4.0, CLEARANCE + 1.0
        self.lo = s.min(axis=0) - reach - self.cell
        shape = np.ceil((s.max(axis=0) + reach + self.cell - self.lo) / self.cell).astype(int) + 1
        grid = np.zeros(shape, dtype=bool)
        grid[tuple(np.floor((s - self.lo) / self.cell).astype(int).T)] = True
        n = int(math.ceil(reach / self.cell)) + 1
        for ax in range(3):
            grown = grid.copy()
            for k in range(1, n + 1):
                grown |= np.roll(grid, k, ax) | np.roll(grid, -k, ax)
            grid = grown
        self.grid = grid

    def near(self, p):
        """Indices of the points that can be near enough at all."""
        i = np.floor((p - self.lo) / self.cell).astype(int)
        ok = np.all((i >= 0) & (i < np.array(self.grid.shape)), axis=1)
        idx = np.nonzero(ok)[0]
        return idx[self.grid[tuple(i[idx].T)]]

    def distance(self, p, limit=CLEARANCE):
        """Smallest distance of the points (ship frame) below `limit` and the point that has it."""
        best, where = limit, None
        find = self.tree.find_nearest
        for v in p[self.near(p)].tolist():
            hit = find(v, best)
            if hit[3] is not None and hit[3] < best:
                best, where = hit[3], v
        return best, where


def in_ship(matrix, points):
    """World points in the frame of a ship placed by `matrix`."""
    m = np.array(matrix.inverted())
    return points @ m[:3, :3].T + m[:3, 3]


def span(d):
    """Text for a distance that is only measured up to CLEARANCE."""
    return f"at least {CLEARANCE:.0f} m" if d >= CLEARANCE - 1e-6 else f"{d:.1f} m"


def check_docking(st, craft, station_points):
    """Ring meets ring at every port, clearance docked and on approach, neighbouring
    ships. Returns (errors, report lines, closest ship distance)."""
    errors, report = [], []
    poses = [ship.docked(d) for _, d, _ in st.docks]
    for k, (dock_name, dock, arm) in enumerate(st.docks):
        pose = poses[k]
        origin = np.array(dock.translation)
        out = np.array(dock.to_3x3().col[0].normalized())
        rel = station_points - origin
        axial = rel @ out
        radial = np.linalg.norm(rel - np.outer(axial, out), axis=1)
        zone = (axial <= 0.02) & (radial <= ARM_ZONE)
        local = in_ship(pose, station_points)

        # ring meets ring
        head = (radial > 2.3) & (radial < 2.7) & (axial > -1) & (axial < 1)
        face = axial[head].max() if head.any() else float("nan")
        world = craft.samples @ np.array(pose)[:3, :3].T + np.array(pose)[:3, 3]
        r2 = world - origin
        a2 = r2 @ out
        rr = np.linalg.norm(r2 - np.outer(a2, out), axis=1)
        ring_ = (rr > 2.36) & (rr < 2.42) & (a2 < 1.0)
        gap = a2[ring_].min() if ring_.any() else float("nan")
        if not (abs(face) < 0.02 and abs(gap) < 0.03):
            errors.append(f"{dock_name}: ring does not meet ring (station {face:.3f}, ship {gap:.3f} m)")
        deep = a2[(rr < 2.36) & (a2 < 1)]
        if len(deep) and deep.min() < -0.9:
            errors.append(f"{dock_name}: ship module dips in {-deep.min():.2f} m, socket too shallow")

        # clearance outside the arm, docked and over the whole approach
        rest = local[~zone]
        docked_d, _ = craft.distance(rest, 30.0)
        approach_d, where = CLEARANCE, None
        for s in np.arange(0.0, APPROACH + 1, 2.0):
            d, w = craft.distance(rest - np.array((0.0, s, 0.0)), approach_d)
            if d < approach_d:
                approach_d, where = d, (w, s)
        if docked_d < CLEARANCE:
            errors.append(f"{dock_name}: docked only {docked_d:.1f} m clear (clearance)")
        if approach_d < CLEARANCE - 1e-6:
            errors.append(f"{dock_name}: on approach only {approach_d:.1f} m clear at {where[1]:.0f} m (approach)")
        arm_points = local[zone & (axial < -4.0)]
        arm_d, _ = craft.distance(arm_points, 20.0)
        if arm_d < ARM_GAP:
            errors.append(f"{dock_name}: arm only {arm_d:.1f} m from the ship (clearance)")
        touch, _ = craft.distance(local[zone & (axial < -0.3)], 1.0)
        if touch < 0.02:
            errors.append(f"{dock_name}: docking head penetrates the ship")
        report.append(f"{dock_name} ({arm}): docked {docked_d:.1f} m, approach {span(min(approach_d, docked_d))}, "
                      f"arm {arm_d:.1f} m, ring face {face:+.3f}/{gap:+.3f} m")

    # neighbouring ports: both occupied, and each can approach while the others are docked
    closest = 99.0
    for i in range(len(poses)):
        for j in range(len(poses)):
            if i == j:
                continue
            other = craft.samples @ np.array(poses[j])[:3, :3].T + np.array(poses[j])[:3, 3]
            local = in_ship(poses[i], other)
            d = CLEARANCE
            for s in np.arange(0.0, APPROACH + 1, 2.0):
                d = craft.distance(local - np.array((0.0, s, 0.0)), d)[0]
            closest = min(closest, d)
            if d < CLEARANCE - 1e-6 and i < j:
                errors.append(f"dock_{i + 1}/dock_{j + 1}: ships only {d:.1f} m apart (neighbours)")
    return errors, report, closest


def check_ring(st, craft, bodies):
    """The ring sweeps a solid of revolution about the X axis; nothing may be in it."""
    if not st.ring:
        return [], []
    cell = 0.5
    axis_y, axis_z = st.parts[st.ring][1].translation.yz

    def xr(p):
        """Points in the (x, distance from the ring axis) half plane."""
        return np.column_stack([p[:, 0], np.hypot(p[:, 1] - axis_y, p[:, 2] - axis_z)])

    wheel = bodies[st.ring]
    wheel_xr = xr(samples(wheel.points, wheel.tris, 0.4))
    cells = set()
    for x, r in np.unique(np.floor(wheel_xr / cell).astype(int), axis=0).tolist():
        cells.update((x + i, r + j) for i in (-1, 0, 1) for j in (-1, 0, 1))
    errors, report = [], []
    for name, body in bodies.items():
        if name == st.ring:
            continue
        q = np.unique(np.floor(xr(samples(body.points, body.tris, 0.4)) / cell).astype(int), axis=0)
        hits = [c for c in map(tuple, q.tolist()) if c in cells]
        if hits:
            errors.append(f"ring grazes {name} at x={hits[0][0] * cell:.1f}, r={hits[0][1] * cell:.1f}")
    # ships including approach: the distance in the (x, r) half plane is the true distance
    ring_cells = np.unique(np.round(wheel_xr), axis=0)
    nearest = 1e9
    for _, dock, _ in st.docks:
        pose = np.array(ship.docked(dock))
        world = craft.samples[::3] @ pose[:3, :3].T + pose[:3, 3]
        out = np.array(dock.to_3x3().col[0].normalized())
        for s in np.arange(0.0, APPROACH + 1, 3.0):
            q = xr(world + out * s)
            q = q[(q[:, 0] > ring_cells[:, 0].min() - 40) & (q[:, 0] < ring_cells[:, 0].max() + 40)
                  & (q[:, 1] < ring_cells[:, 1].max() + 40)]
            if len(q):
                q = np.unique(np.round(q), axis=0)
                for part in np.array_split(q, len(q) // 500 + 1):
                    d = np.linalg.norm(part[:, None] - ring_cells[None], axis=2)
                    nearest = min(nearest, d.min())
    if nearest < CLEARANCE:
        errors.append(f"ship or approach only {nearest:.1f} m from the rotating ring (ring)")
    report.append(f"ring: nearest ship including approach {'over 40' if nearest > 40 else f'{nearest:.1f}'} m")
    return errors, report


def check(st, craft, quiet=False):
    """Returns {check: [errors]} and report lines."""
    bpy.context.view_layer.update()
    bodies = {name: Body(objs) for name, (_, _, objs) in st.parts.items()}
    result, report = {}, []
    tris = build.triangles(st)
    result["triangles"] = [] if tris <= BUDGET else [f"{tris} triangles, at most {BUDGET}"]
    result["joints"] = check_joints(st, bodies)
    result["penetration"] = check_penetration(st, bodies)
    result["sun"], lit = check_sun(st, bodies)
    points = np.concatenate([samples(b.points, b.tris) for b in bodies.values()])
    result["docking"], lines, closest = check_docking(st, craft, points)
    result["ring"], ring_lines = check_ring(st, craft, bodies)
    report += [f"{len(st.joints)} joints, {tris} triangles, {lit:.0%} of the solar area unshaded"] + lines
    report += ["neighbouring ships: " + ("over 15 m" if closest >= CLEARANCE else f"{closest:.1f} m")] + ring_lines
    return result, report


def load_craft():
    """The Kestrel as a `Ship`, without leaving objects in the scene."""
    meshes = ship.load()
    craft = Ship(meshes)
    for o in meshes:
        bpy.data.objects.remove(o)
    return craft


MAX_BYTES = 40_000_000


class Exported:
    """The re-imported .glb in the form the docking checks expect."""

    def __init__(self, path, name="hub", tamper=None):
        build.clear()
        with open(path, "rb") as f:
            data = f.read()
        self.bytes = len(data)
        length = struct.unpack("<I", data[12:16])[0]
        self.doc = json.loads(data[20:20 + length])
        self.blob = data[28 + length:]
        bpy.ops.import_scene.gltf(filepath=os.path.abspath(path))
        if tamper:
            tamper()
        bpy.context.view_layer.update()
        objects = bpy.data.objects
        self.name = name
        self.root, ring = objects.get(name), objects.get(f"{name}.ring")
        self.docks = [(f"dock_{k}", objects[f"{name}.dock_{k}"].matrix_world.copy(), "glb") for k in range(1, 5)
                      if f"{name}.dock_{k}" in objects]
        self.meshes = [o for o in objects if o.type == "MESH"]
        self.turning = [o for o in self.meshes if ring and o.parent == ring]
        self.ring = "ring" if ring else None
        self.parts = {"ring": (None, ring.matrix_world.copy() if ring else Matrix(), [])}


def check_names(st, ports, ringed):
    """Node names and hierarchy the game relies on: `ports` docking ports, a ring node only if `ringed`."""
    errors = []
    nodes = st.doc["nodes"]
    index = {n["name"]: i for i, n in enumerate(nodes)}
    root, ring = st.name, f"{st.name}.ring"
    wanted = [root] + ([ring] if ringed else []) + [f"{root}.dock_{k}" for k in range(1, ports + 1)]
    errors += [f"node {name} missing" for name in wanted if name not in index or name not in bpy.data.objects]
    if errors:
        return errors
    if st.doc["scenes"][0]["nodes"] != [index[root]]:
        errors.append(f"{root} is not the only root")
    if set(nodes[index[root]]) & {"translation", "rotation", "scale", "matrix"}:
        errors.append(f"{root} is translated or rotated")
    errors += [f"{n} is not a child of {root}" for n in wanted[1:]
               if index[n] not in nodes[index[root]].get("children", [])]
    if not ringed:
        return errors + ([f"{ring} on a station without a ring"] if ring in index else [])
    if set(nodes[index[ring]]) & {"rotation", "scale", "matrix"}:
        errors.append(f"{ring} is rotated: the rotation axis would not be +X")
    if not st.turning:
        errors.append(f"{ring} has no meshes")
    return errors


def check_limits(st):
    """Triangle budget, file size and samplers. Returns (errors, triangles)."""
    doc = st.doc
    triangles = sum(doc["accessors"][p["indices"]]["count"] // 3
                    for n in doc["nodes"] if "mesh" in n for p in doc["meshes"][n["mesh"]]["primitives"])
    errors = []
    if triangles > BUDGET:
        errors.append(f"{triangles} triangles, at most {BUDGET}")
    if st.bytes > MAX_BYTES:
        errors.append(f"{st.bytes / 1e6:.1f} MB, at most {MAX_BYTES / 1e6:.0f}")
    if any(s.get("wrapS", 10497) != 10497 or s.get("wrapT", 10497) != 10497 for s in doc.get("samplers", [])):
        errors.append("samplers not set to REPEAT")
    return errors, triangles


def file_triangles(st, mesh):
    """Corners (n x 3 x 3, Blender axes) of all triangles of a mesh, read from the file."""
    def values(number):
        """The array behind an accessor of this file's own writer (tightly packed)."""
        a = st.doc["accessors"][number]
        view = st.doc["bufferViews"][a["bufferView"]]
        kind = {export.glb.FLOAT: np.float32, export.glb.USHORT: np.uint16, export.glb.UINT: np.uint32}
        width = {"SCALAR": 1, "VEC3": 3}[a["type"]]
        return np.frombuffer(st.blob, kind[a["componentType"]], a["count"] * width,
                             view["byteOffset"]).reshape(-1, width)

    corners = [values(p["attributes"]["POSITION"])[values(p["indices"]).ravel()]
               for p in st.doc["meshes"][mesh]["primitives"]]
    return np.concatenate(corners).reshape(-1, 3, 3).astype(float) @ export.C


def check_centroid(st):
    """The origin is the area weighted centroid. Returns (errors, offset in metres).

    Triangles come from the file, not from the imported meshes: the importer drops
    coincident triangles (lattice struts of the kit), which the game draws."""
    total, moment = 0.0, np.zeros(3)
    for node in st.doc["nodes"]:
        if "mesh" not in node:
            continue
        m = np.array(bpy.data.objects[node["name"]].matrix_world)
        p = file_triangles(st, node["mesh"]) @ m[:3, :3].T + m[:3, 3]
        area = np.linalg.norm(np.cross(p[:, 1] - p[:, 0], p[:, 2] - p[:, 0]), axis=1) / 2
        total += area.sum()
        moment += (p.mean(axis=1) * area[:, None]).sum(axis=0)
    off = float(np.linalg.norm(moment / total))
    return ([] if off < 0.05 else [f"centroid {off:.2f} m off the origin"]), off


def check_docks(st, expected):
    """Position, approach axis and nose as in the build scene (shifted by the centroid)."""
    errors = []
    if len(st.docks) != len(expected):
        return [f"{len(st.docks)} instead of {len(expected)} docking ports"]
    for (name, got, _), want in zip(st.docks, expected):
        if (got.translation - want.translation).length > 0.01:
            errors.append(f"{name}: {(got.translation - want.translation).length:.2f} m off the expected position")
        for column, label in ((0, "approach axis"), (2, "nose")):
            if got.to_3x3().col[column].normalized().dot(want.to_3x3().col[column].normalized()) < 0.99999:
                errors.append(f"{name}: {label} rotated wrongly")
    return errors


def expected_docks(name="hub"):
    """Docking frames the .glb must have, and whether it has a ring, from the build scene."""
    st = build.build([name])[name]
    shift = Matrix.Translation(-Vector(export.centroid(export.units(st))))
    return [shift @ matrix for _, matrix, _ in st.docks], bool(st.ring)


def check_glb(path, craft, expected, name="hub", tamper=None):
    """All checks on the exported file; `tamper` alters the imported scene for the self test."""
    docks, ringed = expected
    st = Exported(path, name, tamper)
    result = {"names": check_names(st, len(docks), ringed)}
    result["limits"], triangles = check_limits(st)
    result["centroid"], off = check_centroid(st)
    result["docks"] = check_docks(st, docks)
    bodies = {"rest": Body([o for o in st.meshes if o not in st.turning])}
    points = [samples(b.points, b.tris) for b in bodies.values()]
    if st.turning:
        bodies["ring"] = Body(st.turning)
        points.append(samples(bodies["ring"].points, bodies["ring"].tris))
    result["docking"], lines, closest = check_docking(st, craft, np.concatenate(points))
    result["ring"], ring_lines = check_ring(st, craft, bodies)
    report = [f"{st.bytes / 1e6:.1f} MB, {triangles} triangles, {len(st.meshes)} mesh nodes, "
              f"centroid {off:.3f} m off the origin"] + lines
    report += ["neighbouring ships: " + ("over 15 m" if closest >= CLEARANCE else f"{closest:.1f} m")] + ring_lines
    return result, report


def show(name, result, report):
    """Print one section; True if it has no errors."""
    print(f"== {name}")
    for line in report:
        print("  ", line)
    for kind, errors in result.items():
        for e in errors:
            print(f"   FAILED [{kind}] {e}")
    return not any(result.values())


def run():
    """All checks of the built stations and the exported .glb."""
    ok = True
    craft = None
    for name, st in build.build().items():
        craft = craft or load_craft()
        ok &= show(name, *check(st, craft))
    for name, target in export.TARGETS.items():
        title = os.path.basename(target)
        if os.path.exists(target):
            ok &= show(title, *check_glb(target, craft, expected_docks(name), name))
        else:
            print(f"== {title}\n   FAILED {target} is missing")
            ok = False
    print("RESULT", "OK" if ok else "FAILED")
    return ok


def selftest():
    """Each row: name, station, change of the parts list, check, text in the error."""
    import parts
    from stations import on

    def replace(rows, name, part=None, **attach):
        """Parts list with another part or attachment in the row `name`."""
        return [(n, part or p, {**a, **attach}) if n == name else (n, p, a) for n, p, a in rows]

    def stray(rows, name, part, at, offset):
        """Parts list with one more row, attached at `at` and shifted by `offset`."""
        return rows + [(name, part, {**on(at), "offset": offset})]

    def block():
        """A small cube as a part."""
        p = kit.Part()
        p.piece("test_block", lambda t, r: kit.geo.box(t, (0, 0, 0), (2, 2, 2), "Metal"))
        p.port("root", (0, 0, 0), "-x", "S")
        return p

    cases = [
        ("arm too short", "hub", lambda r: replace(r, "arm_+y", parts.dock_arm(14)), "docking", "clearance"),
        ("part beside the port", "depot", lambda r: replace(r, "wing_a", offset=(0, 3.0, 0)), "joints",
         "apart"),
        ("port without mesh", "depot", lambda r: replace(r, "sign", part=_hollow(parts)), "joints", "in mid-air"),
        ("cargo inside the core", "yard", lambda r: replace(r, "cargo", offset=(0, 0, 6.0)), "penetration", "penetrates"),
        ("block entirely inside a tank", "depot",
         lambda r: stray(r, "stray", block(), "stern.root", (-10.0, 4.0, 4.0)), "penetration", "penetrates"),
        ("mast in the approach", "depot", lambda r: stray(r, "stray", parts.antenna(), "arm_a.root", (0, -90.0, 0)),
         "docking", "approach"),
        ("ports too close", "depot", lambda r: _move_arm(r, parts), "docking", "neighbours"),
        ("mast in the way of the ring", "hub", lambda r: stray(r, "stray", parts.antenna(), "axle.root", (10.0, 0, 92.0)),
         "ring", "grazes stray"),
        ("wing rotated", "hub", lambda r: replace(r, "wing_0", up="+x"), "sun", "not facing the sun"),
        ("too many triangles", "hub", lambda r: r + [
            (f"extra{i}", parts.wheel(100.0, 24, 6), {"offset": (400.0 + 30 * i, 0, 0)}) for i in range(2)],
         "triangles", "at most"),
        ("block inside a water tank", "ceres",
         lambda r: stray(r, "stray", block(), "farm.root", (0.0, 24.0, 16.0)), "penetration", "penetrates"),
        ("mast before the quay", "ceres",
         lambda r: stray(r, "stray", parts.antenna(), "arm_a.root", (0, -90.0, 0)), "docking", "approach"),
        ("frame beside the module", "vesta", lambda r: replace(r, "frame", offset=(0, 3.0, 0)), "joints",
         "apart"),
        ("block in the wall of the leaning module", "vesta",
         lambda r: stray(r, "stray", block(), "loft.root", (-5.3, -4.8, 8.5)), "penetration", "penetrates"),
    ]
    craft, missed = None, 0
    for label, name, change, kind, text in cases:
        kit.reset()
        rows = change(STATIONS[name][0]())
        st = build.build([name], {name: rows})[name]
        craft = craft or load_craft()
        result, _ = check(st, craft)
        found = [e for e in result[kind] if text in e]
        print(f"COUNTER TEST {label}: {'found: ' + found[0] if found else 'NOT FOUND'}", flush=True)
        missed += not found
    missed += selftest_glb(craft)
    print("RESULT", "OK" if not missed else f"{missed} not found")
    return not missed


def selftest_glb(craft):
    """Corrupts the imported .glb; every check has to notice."""
    def move(name, offset):
        """Shift a node."""
        o = bpy.data.objects[name]
        o.location = o.location + Vector(offset)

    def shift_all():
        """Shift everything below the root, away from the centroid."""
        for o in list(bpy.data.objects["hub"].children):
            o.location = o.location + Vector((1.0, 0, 0))

    def block():
        """Put a stray mesh into the approach of port 1."""
        dock = bpy.data.objects["hub.dock_1"]
        mesh = next(o.data for o in bpy.data.objects if o.type == "MESH")
        stray = bpy.data.objects.new("stray", mesh)
        bpy.context.scene.collection.objects.link(stray)
        stray.location = dock.location + Vector((0, 60, 0))

    def rename():
        """Rename a docking node."""
        bpy.data.objects["hub.dock_3"].name = "hub.gate_3"

    cases = [
        ("glb: origin moved", shift_all, "centroid", "centroid"),
        ("glb: port moved", lambda: move("hub.dock_2", (0, 0, -2.0)), "docks", "expected position"),
        ("glb: port too close to the tower", lambda: move("hub.dock_2", (0, 0, -18.0)), "docking", "clearance"),
        ("glb: part in the approach", block, "docking", "approach"),
        ("glb: node misnamed", rename, "docks", "instead of"),
    ]
    expected, missed = expected_docks(), 0
    for label, tamper, kind, text in cases:
        result, _ = check_glb(export.TARGETS["hub"], craft, expected, tamper=tamper)
        found = [e for e in result[kind] if text in e]
        print(f"COUNTER TEST {label}: {'found: ' + found[0] if found else 'NOT FOUND'}", flush=True)
        missed += not found
    return missed


def _hollow(parts):
    """Sign whose port lies far beside its mesh."""
    p = parts.sign("DEPOT 2", 4.0)
    p.ports["root"].pos = Vector((-6.0, 0, 0))
    return p


def _move_arm(rows, parts):
    """Second arm of the tank station right beside the first."""
    out = []
    for name, part, attach in rows:
        if name == "spine":
            part = parts.truss(210, 9.0, [(78.0, "-y", "L"), (130.0, "-y", "L")] + _spine_rest(part))
        out.append((name, part, attach))
    return out


def _spine_rest(spine):
    """The other mounting plates of the truss, in their order."""
    rest = []
    for name, port in list(spine.ports.items())[4:]:
        rest.append((round(port.pos.x, 3), name[:2], port.size))
    return rest


if __name__ == "__main__":
    ok = selftest() if "--selftest" in sys.argv else run()
    sys.exit(0 if ok else 1)
