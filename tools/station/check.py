"""Prüft die Stationen und die fertige hafen1.glb. Endet mit Code 1 bei Verletzung.

Aufruf: blender -b --factory-startup -P tools/station/check.py -- [--selftest]
  --selftest  baut absichtliche Fehler ein; jeder muss gefunden werden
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

CLEARANCE = 15.0  # Luft um das Schiff
APPROACH = 120.0  # geprüfte Länge des geraden Anflugs
ARM_ZONE = 4.9  # Radius um die Andockachse hinter der Ringfläche: nur der Arm, von den 15 m ausgenommen
ARM_GAP = 3.0  # so viel Luft behält auch der Arm, weiter als 4 m hinter der Ringfläche
BUDGET = 300_000
SPACING = 0.8  # Abstand der Probepunkte auf Flächen
SUN = Vector((0, 0, 1))


def triangles_of(objects):
    """Ecken (n x 3) und Dreiecke (m x 3) in Weltkoordinaten."""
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
    """Punkte auf den Flächen, höchstens `spacing` auseinander, ausgedünnt."""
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
    def __init__(self, objects):
        self.points, self.tris = triangles_of(objects)
        self.tree = BVHTree.FromPolygons(self.points.tolist(), self.tris.tolist())
        self.lo, self.hi = self.points.min(axis=0), self.points.max(axis=0)


def crossing_points(p, q):
    """Schnittpunkte der Kanten eines Dreiecks mit dem anderen und umgekehrt."""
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
    """In einer der geschlossenen Schalen, wenn der erste Treffer meist eine Rückseite ist."""
    votes = 0
    for d in (Vector((0.57, 0.53, 0.63)), Vector((-0.62, 0.71, -0.33)), Vector((0.21, -0.83, 0.52))):
        d = d.normalized()
        hit = body.tree.ray_cast(point, d)
        if hit[0] is not None and hit[1].dot(d) > 0.05:
            votes += 1
    return votes == 3


def check_joints(st, bodies):
    errors, used = [], {}
    roots = set(st.parts) - {j[2] for j in st.joints}
    if len(roots) != 1:
        errors.append(f"nicht zusammenhängend, lose Wurzeln: {sorted(roots)}")
    for parent, pn, child, cn in st.joints:
        a, b = st.port(parent, pn), st.port(child, cn)
        label = f"{parent}.{pn} <- {child}.{cn}"
        if (a.pos - b.pos).length > 1e-3:
            errors.append(f"{label}: Anschlüsse {(a.pos - b.pos).length:.2f} m auseinander")
        if a.direction.dot(b.direction) > -0.999:
            errors.append(f"{label}: nicht entgegengesetzt")
        if a.size != b.size:
            errors.append(f"{label}: Größe {a.size} an {b.size}")
        for part, port, q in ((parent, pn, a), (child, cn, b)):
            used.setdefault((part, port), []).append(label)
            if bodies[part].tree.find_nearest(q.pos, q.reach)[0] is None:
                errors.append(f"{label}: {part} hat am Anschluss kein Netz (hängt in der Luft)")
    errors += [f"{p}.{n} doppelt belegt" for (p, n), labels in used.items() if len(labels) > 1]
    return errors


def check_penetration(st, bodies):
    """Teile dürfen sich nur an ihrem gemeinsamen Anschluss berühren."""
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
            if not bad:  # ganz im Inneren des anderen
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
                errors.append(f"{na} durchdringt {nb} bei ({bad.x:.1f}, {bad.y:.1f}, {bad.z:.1f})")
    return errors


def check_sun(st, bodies):
    errors, lit, total = [], 0, 0
    everything = list(bodies.items())
    for name, (part, m, _) in st.parts.items():
        normal = (m.to_3x3() @ Vector((0, 0, 1))).normalized()
        if part.role == "wing":
            if normal.dot(SUN) < 0.99:
                errors.append(f"{name}: Flügel nicht zur Sonne")
            for local in part.panels:
                p = m @ local + SUN * 0.4
                total += 1
                lit += not any(b.tree.ray_cast(p, SUN)[0] for _, b in everything)
        if part.role == "radiator" and abs(normal.dot(SUN)) > 0.05:
            errors.append(f"{name}: Radiator nicht hochkant zur Sonne")
    share = lit / total if total else 1.0
    if share < 0.9:
        errors.append(f"nur {share:.0%} der Solarfläche unverschattet")
    return errors, share


class Ship:
    def __init__(self, meshes):
        self.points, self.tris = triangles_of(meshes)
        self.tree = BVHTree.FromPolygons(self.points.tolist(), self.tris.tolist())
        s = samples(self.points, self.tris, 1.0)
        self.samples = s
        # Zellen, die näher als CLEARANCE am Schiff liegen können (Vorfilter)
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
        """Indizes der Punkte, die überhaupt nahe genug sein können."""
        i = np.floor((p - self.lo) / self.cell).astype(int)
        ok = np.all((i >= 0) & (i < np.array(self.grid.shape)), axis=1)
        idx = np.nonzero(ok)[0]
        return idx[self.grid[tuple(i[idx].T)]]

    def distance(self, p, limit=CLEARANCE):
        """Kleinster Abstand der Punkte (Schiffsrahmen) unter `limit` und der Punkt dazu."""
        best, where = limit, None
        find = self.tree.find_nearest
        for v in p[self.near(p)].tolist():
            hit = find(v, best)
            if hit[3] is not None and hit[3] < best:
                best, where = hit[3], v
        return best, where


def in_ship(matrix, points):
    m = np.array(matrix.inverted())
    return points @ m[:3, :3].T + m[:3, 3]


def span(d):
    return f"mindestens {CLEARANCE:.0f} m" if d >= CLEARANCE - 1e-6 else f"{d:.1f} m"


def check_docking(st, craft, station_points):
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

        # Ring trifft Ring
        head = (radial > 2.3) & (radial < 2.7) & (axial > -1) & (axial < 1)
        face = axial[head].max() if head.any() else float("nan")
        world = craft.samples @ np.array(pose)[:3, :3].T + np.array(pose)[:3, 3]
        r2 = world - origin
        a2 = r2 @ out
        rr = np.linalg.norm(r2 - np.outer(a2, out), axis=1)
        ring_ = (rr > 2.36) & (rr < 2.42) & (a2 < 1.0)
        gap = a2[ring_].min() if ring_.any() else float("nan")
        if not (abs(face) < 0.02 and abs(gap) < 0.03):
            errors.append(f"{dock_name}: Ring trifft nicht auf Ring (Station {face:.3f}, Schiff {gap:.3f} m)")
        deep = a2[(rr < 2.36) & (a2 < 1)]
        if len(deep) and deep.min() < -0.9:
            errors.append(f"{dock_name}: Schiffsmodul taucht {-deep.min():.2f} m ein, Kelch zu flach")

        # Abstand außerhalb des Arms, angedockt und über den ganzen Anflug
        rest = local[~zone]
        docked_d, _ = craft.distance(rest, 30.0)
        approach_d, where = CLEARANCE, None
        for s in np.arange(0.0, APPROACH + 1, 2.0):
            d, w = craft.distance(rest - np.array((0.0, s, 0.0)), approach_d)
            if d < approach_d:
                approach_d, where = d, (w, s)
        if docked_d < CLEARANCE:
            errors.append(f"{dock_name}: angedockt nur {docked_d:.1f} m Luft (Abstand)")
        if approach_d < CLEARANCE - 1e-6:
            errors.append(f"{dock_name}: im Anflug nur {approach_d:.1f} m Luft bei {where[1]:.0f} m (Anflug)")
        arm_points = local[zone & (axial < -4.0)]
        arm_d, _ = craft.distance(arm_points, 20.0)
        if arm_d < ARM_GAP:
            errors.append(f"{dock_name}: Arm nur {arm_d:.1f} m vom Schiff (Abstand)")
        touch, _ = craft.distance(local[zone & (axial < -0.3)], 1.0)
        if touch < 0.02:
            errors.append(f"{dock_name}: Andockkopf durchdringt das Schiff")
        report.append(f"{dock_name} ({arm}): angedockt {docked_d:.1f} m, Anflug {span(min(approach_d, docked_d))}, "
                      f"Arm {arm_d:.1f} m, Ringfläche {face:+.3f}/{gap:+.3f} m")

    # Nachbarplätze: beide belegt, und jeder kann anfliegen, während die anderen liegen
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
                errors.append(f"dock_{i + 1}/dock_{j + 1}: Schiffe nur {d:.1f} m auseinander (Nachbarn)")
    return errors, report, closest


def check_ring(st, craft, bodies):
    """Der Ring überstreicht einen Drehkörper um die X-Achse; dort darf nichts sein."""
    if not st.ring:
        return [], []
    cell = 0.5
    axis_y, axis_z = st.parts[st.ring][1].translation.yz

    def xr(p):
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
            errors.append(f"Ring streift {name} bei x={hits[0][0] * cell:.1f}, r={hits[0][1] * cell:.1f}")
    # Schiffe samt Anflug: Abstand in der (x, r)-Halbebene ist der wahre Abstand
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
        errors.append(f"Schiff oder Anflug nur {nearest:.1f} m vom drehenden Ring (Ring)")
    report.append(f"Ring: nächstes Schiff samt Anflug {'über 40' if nearest > 40 else f'{nearest:.1f}'} m")
    return errors, report


def check(st, craft, quiet=False):
    """Liefert {Prüfung: [Fehler]} und Berichtszeilen."""
    bpy.context.view_layer.update()
    bodies = {name: Body(objs) for name, (_, _, objs) in st.parts.items()}
    result, report = {}, []
    tris = build.triangles(st)
    result["triangles"] = [] if tris <= BUDGET else [f"{tris} Dreiecke, höchstens {BUDGET}"]
    result["joints"] = check_joints(st, bodies)
    result["penetration"] = check_penetration(st, bodies)
    result["sun"], lit = check_sun(st, bodies)
    points = np.concatenate([samples(b.points, b.tris) for b in bodies.values()])
    result["docking"], lines, closest = check_docking(st, craft, points)
    result["ring"], ring_lines = check_ring(st, craft, bodies)
    report += [f"{len(st.joints)} Anschlüsse, {tris} Dreiecke, {lit:.0%} der Solarfläche unverschattet"] + lines
    report += ["Nachbarschiffe: " + ("über 15 m" if closest >= CLEARANCE else f"{closest:.1f} m")] + ring_lines
    return result, report


def load_craft():
    meshes = ship.load()
    craft = Ship(meshes)
    for o in meshes:
        bpy.data.objects.remove(o)
    return craft


MAX_BYTES = 40_000_000


class Exported:
    """Die wieder eingelesene .glb in der Form, die die Andockprüfungen erwarten."""

    def __init__(self, path, tamper=None):
        build.clear()
        with open(path, "rb") as f:
            data = f.read()
        self.bytes = len(data)
        self.doc = json.loads(data[20:20 + struct.unpack("<I", data[12:16])[0]])
        bpy.ops.import_scene.gltf(filepath=os.path.abspath(path))
        if tamper:
            tamper()
        bpy.context.view_layer.update()
        objects = bpy.data.objects
        self.root, ring = objects.get("hub"), objects.get("hub.ring")
        self.docks = [(f"dock_{k}", objects[f"hub.dock_{k}"].matrix_world.copy(), "glb") for k in range(1, 5)
                      if f"hub.dock_{k}" in objects]
        self.meshes = [o for o in objects if o.type == "MESH"]
        self.turning = [o for o in self.meshes if ring and o.parent == ring]
        self.ring = "ring" if ring else None
        self.parts = {"ring": (None, ring.matrix_world.copy() if ring else Matrix(), [])}


def check_names(st):
    errors = []
    nodes = st.doc["nodes"]
    index = {n["name"]: i for i, n in enumerate(nodes)}
    wanted = ["hub", "hub.ring"] + [f"hub.dock_{k}" for k in range(1, 5)]
    errors += [f"Knoten {name} fehlt" for name in wanted if name not in index or name not in bpy.data.objects]
    if errors:
        return errors
    if st.doc["scenes"][0]["nodes"] != [index["hub"]]:
        errors.append("hub ist nicht die einzige Wurzel")
    if set(nodes[index["hub"]]) & {"translation", "rotation", "scale", "matrix"}:
        errors.append("hub ist verschoben oder gedreht")
    errors += [f"{n} ist kein Kind von hub" for n in wanted[1:]
               if index[n] not in nodes[index["hub"]].get("children", [])]
    if set(nodes[index["hub.ring"]]) & {"rotation", "scale", "matrix"}:
        errors.append("hub.ring ist gedreht: die Drehachse wäre nicht +X")
    if not st.turning:
        errors.append("hub.ring hat keine Netze")
    return errors


def check_limits(st):
    doc = st.doc
    triangles = sum(doc["accessors"][p["indices"]]["count"] // 3
                    for n in doc["nodes"] if "mesh" in n for p in doc["meshes"][n["mesh"]]["primitives"])
    errors = []
    if triangles > BUDGET:
        errors.append(f"{triangles} Dreiecke, höchstens {BUDGET}")
    if st.bytes > MAX_BYTES:
        errors.append(f"{st.bytes / 1e6:.1f} MB, höchstens {MAX_BYTES / 1e6:.0f}")
    if any(s.get("wrapS", 10497) != 10497 or s.get("wrapT", 10497) != 10497 for s in doc.get("samplers", [])):
        errors.append("Sampler nicht auf REPEAT")
    return errors, triangles


def check_centroid(st):
    total, moment = 0.0, np.zeros(3)
    for o in st.meshes:
        points, tris = triangles_of([o])
        a, b, c = points[tris[:, 0]], points[tris[:, 1]], points[tris[:, 2]]
        area = np.linalg.norm(np.cross(b - a, c - a), axis=1) / 2
        total += area.sum()
        moment += ((a + b + c) / 3 * area[:, None]).sum(axis=0)
    off = float(np.linalg.norm(moment / total))
    return ([] if off < 0.05 else [f"Schwerpunkt {off:.2f} m neben dem Ursprung"]), off


def check_docks(st, expected):
    """Lage, Anflugachse und Nase wie in der Bauszene (um den Schwerpunkt verschoben)."""
    errors = []
    if len(st.docks) != len(expected):
        return [f"{len(st.docks)} statt {len(expected)} Andockplätze"]
    for (name, got, _), want in zip(st.docks, expected):
        if (got.translation - want.translation).length > 0.01:
            errors.append(f"{name}: {(got.translation - want.translation).length:.2f} m neben dem Sollort")
        for column, label in ((0, "Anflugachse"), (2, "Nase")):
            if got.to_3x3().col[column].normalized().dot(want.to_3x3().col[column].normalized()) < 0.99999:
                errors.append(f"{name}: {label} verdreht")
    return errors


def expected_docks():
    st = build.build(["hub"])["hub"]
    shift = Matrix.Translation(-Vector(export.centroid(export.units(st))))
    return [shift @ matrix for _, matrix, _ in st.docks]


def check_glb(path, craft, expected, tamper=None):
    st = Exported(path, tamper)
    result = {"names": check_names(st)}
    result["limits"], triangles = check_limits(st)
    result["centroid"], off = check_centroid(st)
    result["docks"] = check_docks(st, expected)
    bodies = {"rest": Body([o for o in st.meshes if o not in st.turning])}
    points = [samples(b.points, b.tris) for b in bodies.values()]
    if st.turning:
        bodies["ring"] = Body(st.turning)
        points.append(samples(bodies["ring"].points, bodies["ring"].tris))
    result["docking"], lines, closest = check_docking(st, craft, np.concatenate(points))
    result["ring"], ring_lines = check_ring(st, craft, bodies)
    report = [f"{st.bytes / 1e6:.1f} MB, {triangles} Dreiecke, {len(st.meshes)} Netzknoten, "
              f"Schwerpunkt {off:.3f} m neben dem Ursprung"] + lines
    report += ["Nachbarschiffe: " + ("über 15 m" if closest >= CLEARANCE else f"{closest:.1f} m")] + ring_lines
    return result, report


def show(name, result, report):
    print(f"== {name}")
    for line in report:
        print("  ", line)
    for kind, errors in result.items():
        for e in errors:
            print(f"   FEHLER [{kind}] {e}")
    return not any(result.values())


def run():
    ok = True
    craft = None
    for name, st in build.build().items():
        craft = craft or load_craft()
        ok &= show(name, *check(st, craft))
    if os.path.exists(export.TARGET):
        ok &= show("hafen1.glb", *check_glb(export.TARGET, craft, expected_docks()))
    else:
        print(f"== hafen1.glb\n   FEHLER {export.TARGET} fehlt")
        ok = False
    print("ERGEBNIS", "OK" if ok else "FEHLER")
    return ok


def selftest():
    """Jede Zeile: Name, Station, Änderung der Bauliste, Prüfung, Text im Fehler."""
    import parts
    from stations import on

    def replace(rows, name, part=None, **attach):
        return [(n, part or p, {**a, **attach}) if n == name else (n, p, a) for n, p, a in rows]

    def stray(rows, name, part, at, offset):
        return rows + [(name, part, {**on(at), "offset": offset})]

    def block():
        p = kit.Part()
        p.piece("test_block", lambda t, r: kit.geo.kasten(t, (0, 0, 0), (2, 2, 2), "Metal"))
        p.port("root", (0, 0, 0), "-x", "S")
        return p

    cases = [
        ("Arm zu kurz", "hub", lambda r: replace(r, "arm_+y", parts.dock_arm(18)), "docking", "Abstand"),
        ("Teil neben dem Anschluss", "depot", lambda r: replace(r, "wing_a", offset=(0, 3.0, 0)), "joints",
         "auseinander"),
        ("Anschluss ohne Netz", "depot", lambda r: replace(r, "sign", part=_hollow(parts)), "joints", "in der Luft"),
        ("Fracht im Kern", "yard", lambda r: replace(r, "cargo", offset=(0, 0, 6.0)), "penetration", "durchdringt"),
        ("Klotz ganz im Tank", "depot",
         lambda r: stray(r, "stray", block(), "stern.root", (-10.0, 4.0, 4.0)), "penetration", "durchdringt"),
        ("Mast im Anflug", "depot", lambda r: stray(r, "stray", parts.antenna(), "arm_a.root", (0, -90.0, 0)),
         "docking", "Anflug"),
        ("Plätze zu nah", "depot", lambda r: _move_arm(r, parts), "docking", "Nachbarn"),
        ("Mast im Weg des Rings", "hub", lambda r: stray(r, "stray", parts.antenna(), "axle.root", (10.0, 0, 92.0)),
         "ring", "streift stray"),
        ("Flügel verdreht", "hub", lambda r: replace(r, "wing_0", up="+x"), "sun", "nicht zur Sonne"),
        ("Zu viele Dreiecke", "hub", lambda r: r + [
            (f"extra{i}", parts.wheel(100.0, 24, 6), {"offset": (400.0 + 30 * i, 0, 0)}) for i in range(2)],
         "triangles", "höchstens"),
    ]
    craft, missed = None, 0
    for label, name, change, kind, text in cases:
        kit.reset()
        rows = change(STATIONS[name][0]())
        st = build.build([name], {name: rows})[name]
        craft = craft or load_craft()
        result, _ = check(st, craft)
        found = [e for e in result[kind] if text in e]
        print(f"GEGENPROBE {label}: {'gefunden: ' + found[0] if found else 'NICHT GEFUNDEN'}", flush=True)
        missed += not found
    missed += selftest_glb(craft)
    print("ERGEBNIS", "OK" if not missed else f"{missed} nicht gefunden")
    return not missed


def selftest_glb(craft):
    """Verfälscht die eingelesene .glb; jede Prüfung muss das merken."""
    def move(name, offset):
        o = bpy.data.objects[name]
        o.location = o.location + Vector(offset)

    def shift_all():
        for o in list(bpy.data.objects["hub"].children):
            o.location = o.location + Vector((1.0, 0, 0))

    def block():
        dock = bpy.data.objects["hub.dock_1"]
        mesh = next(o.data for o in bpy.data.objects if o.type == "MESH")
        stray = bpy.data.objects.new("stray", mesh)
        bpy.context.scene.collection.objects.link(stray)
        stray.location = dock.location + Vector((0, 60, 0))

    def rename():
        bpy.data.objects["hub.dock_3"].name = "hub.gate_3"

    cases = [
        ("glb: Ursprung verschoben", shift_all, "centroid", "Schwerpunkt"),
        ("glb: Platz verschoben", lambda: move("hub.dock_2", (0, 0, -2.0)), "docks", "Sollort"),
        ("glb: Platz zu nah am Turm", lambda: move("hub.dock_2", (0, 0, -18.0)), "docking", "Abstand"),
        ("glb: Teil im Anflug", block, "docking", "Anflug"),
        ("glb: Knoten falsch benannt", rename, "docks", "statt"),
    ]
    expected, missed = expected_docks(), 0
    for label, tamper, kind, text in cases:
        result, _ = check_glb(export.TARGET, craft, expected, tamper)
        found = [e for e in result[kind] if text in e]
        print(f"GEGENPROBE {label}: {'gefunden: ' + found[0] if found else 'NICHT GEFUNDEN'}", flush=True)
        missed += not found
    return missed


def _hollow(parts):
    """Schild, dessen Anschluss weit neben seinem Netz liegt."""
    p = parts.sign("DEPOT 2", 4.0)
    p.ports["root"].pos = Vector((-6.0, 0, 0))
    return p


def _move_arm(rows, parts):
    """Zweiter Arm der Tankstation dicht neben den ersten."""
    out = []
    for name, part, attach in rows:
        if name == "spine":
            part = parts.truss(210, 9.0, [(78.0, "-y", "L"), (130.0, "-y", "L")] + _spine_rest(part))
        out.append((name, part, attach))
    return out


def _spine_rest(spine):
    """Die übrigen Montageplatten des Trägers, in ihrer Reihenfolge."""
    rest = []
    for name, port in list(spine.ports.items())[4:]:
        rest.append((round(port.pos.x, 3), name[:2], port.size))
    return rest


if __name__ == "__main__":
    ok = selftest() if "--selftest" in sys.argv else run()
    sys.exit(0 if ok else 1)
