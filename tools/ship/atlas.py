"""Two UV atlases for the ship, with their own packing.

Hidden faces get little space, and identical pieces (rotational symmetry about the
thrust axis) share it. Works on the source scene of `kestrel.build` in metres
(nose +X, up +Z, starboard -Y). `unwrap` writes the UVs, `shell_attributes` the per
face values the materials read, `join_groups` merges each atlas group into one
object. The atlas names and their image suffixes end up in kestrel.glb.
"""
import math
import random

import bmesh
import bpy
import numpy as np
from mathutils import Matrix, Vector
from mathutils.bvhtree import BVHTree
from mathutils.kdtree import KDTree

import check

# The order in which the shells draw their random values. It is part of the result:
# changing it changes the baked textures.
SHELL_ORDER = ("Superstructure", "Nose", "Nozzle", "Truss", "Nacelle", "Radiators", "Hull", "Shield", "Airlock",
               "Thrusters", "Tanks", "Mounts")
# The radiators of an earlier model had this many shells. They have their own random
# numbers now and the old ones are thrown away, so that the parts drawn after them
# keep their tones.
OLD_RADIATOR_SHELLS = 159
# atlas name (object, material and image names in the .glb) -> source objects
ATLASES = {
    "Rumpf": ("Hull", "Nacelle", "Superstructure", "Airlock", "Thrusters", "Nose"),
    "Technik": ("Nozzle", "Shield", "Truss", "Tanks", "Radiators", "Mounts"),
}
# Rotational symmetry per object: (step in degrees, start of the sector that owns the area)
SYMMETRY = {
    "Nozzle": (90.0, -2.0),
    "Shield": (120.0, -2.0),
    "Truss": (120.0, -2.0),
    "Tanks": (120.0, -2.0),
    "Radiators": (60.0, -30.0),
    "Thrusters": (90.0, 0.0),
}
GAP = 8  # pixels between the islands at 4096
RAYS = 96


def shell_attributes(collection, seed=11):
    """Face attributes for the materials: a random value and the size of each shell.
    The radiator fins and their pipes get materials of their own."""
    rng = random.Random(seed)
    radiator_mat = bpy.data.materials.new("Radiator")
    pipe_mat = bpy.data.materials.new("RadiatorPipe")
    shell_count = 0
    for obj in [collection.objects[n] for n in SHELL_ORDER]:
        mesh = obj.data
        points = np.array([v.co for v in mesh.vertices])
        faces = [list(p.vertices) for p in mesh.polygons]
        values = np.zeros(len(faces), dtype=np.float32)
        sizes = np.zeros(len(faces), dtype=np.float32)
        widths = np.zeros(len(faces), dtype=np.float32)
        shell_number = np.zeros(len(points), dtype=np.float32)
        groups = check.components(points, faces)
        removed = set(obj.get("removed", ()))
        own = random.Random(seed + 1)
        if obj.name == "Radiators":
            for _ in range(OLD_RADIATOR_SHELLS):
                rng.random()
        kept = iter(groups)
        for number in range(len(groups) + len(removed)):
            z = own.random() if obj.name == "Radiators" else rng.random()
            if number in removed:
                continue
            g = next(kept)
            shell_count += 1
            ids = sorted({i for k in g for i in faces[k]})
            extent, across = shell_measures(points, faces, g)
            for k in g:
                values[k], sizes[k], widths[k] = z, extent, across
            shell_number[ids] = shell_count
        # stays in the .glb: check.py recognises the shells by it
        mesh.attributes.new("_SCHALE", "FLOAT", "POINT").data.foreach_set("value", shell_number)
        for name, data in (("shell_random", values), ("shell_size", sizes), ("shell_width", widths)):
            mesh.attributes.new(name, "FLOAT", "FACE").data.foreach_set("value", data)
        if obj.name == "Radiators":
            for old, new in (("HullDark", radiator_mat), ("Metal", pipe_mat)):
                mesh.materials.append(new)
                number = len(mesh.materials) - 1
                from_ = mesh.materials.find(old)
                for p in mesh.polygons:
                    if p.material_index == from_:
                        p.material_index = number


def shell_measures(points, faces, group):
    """(largest extent, width) of one shell; the width is the second largest extent
    along its principal axes, small for pipes."""
    ids = sorted({i for k in group for i in faces[k]})
    position = points[ids] - points[ids].mean(axis=0)
    axes = np.linalg.svd(position, full_matrices=False)[2]
    return float(np.ptp(points[ids], axis=0).max()), float(np.sort(np.ptp(position @ axes.T, axis=0))[1])


def hidden_faces(collection):
    """Per object: which faces cannot be seen from any side."""
    points, faces = [], []
    for o in collection.objects:
        n = len(points)
        points += [v.co.copy() for v in o.data.vertices]
        faces += [[n + i for i in p.vertices] for p in o.data.polygons]
    tree = BVHTree.FromPolygons(points, faces)
    directions = []
    for i in range(RAYS):
        z = 1 - 2 * (i + 0.5) / RAYS
        r, a = math.sqrt(1 - z * z), i * 2.399963
        directions.append(Vector((r * math.cos(a), r * math.sin(a), z)))
    result = {}
    for o in collection.objects:
        mesh = o.data
        covered = np.zeros(len(mesh.polygons), dtype=bool)
        for p in mesh.polygons:
            c, n = p.center, p.normal
            visible = False
            prev = [d for d in directions if d.dot(n) > 0.05]
            for q in [c] + [mesh.vertices[i].co.lerp(c, 0.12) for i in p.vertices]:
                q = q + n * 0.004
                if any(tree.ray_cast(q, d)[0] is None for d in prev):
                    visible = True
                    break
            covered[p.index] = not visible
        result[o.name] = covered
    return result


def duplicates(obj):
    """Map every face to its identical representative (else to itself).

    Returns {face: (representative, [corner of the representative for each corner])}."""
    if obj.name not in SYMMETRY:
        return {}
    step, start = SYMMETRY[obj.name]
    mesh = obj.data
    tree = KDTree(len(mesh.polygons))
    for p in mesh.polygons:
        tree.insert(p.center, p.index)
    tree.balance()

    def sector_angle(p):
        """Angle of the face centre about the X axis in degrees, counted from the sector start."""
        c = p.center
        return (math.degrees(math.atan2(c.z, c.y)) - start) % 360.0

    result = {}
    for p in mesh.polygons:
        if math.hypot(p.center.y, p.center.z) < 0.05 or sector_angle(p) < step:
            continue
        for k in range(1, int(round(360 / step))):
            turn = Matrix.Rotation(math.radians(-step * k), 3, "X")
            goal = turn @ p.center
            found = None
            for _, i, _ in tree.find_range(goal, 0.002):
                q = mesh.polygons[i]
                if (sector_angle(q) >= step or q.material_index != p.material_index
                        or len(q.vertices) != len(p.vertices)):
                    continue
                q_corners = [mesh.vertices[v].co for v in q.vertices]
                mapping = []
                for v in p.vertices:
                    pv = turn @ mesh.vertices[v].co
                    gaps = [(e - pv).length for e in q_corners]
                    j = int(np.argmin(gaps))
                    if gaps[j] > 0.003:
                        break
                    mapping.append(j)
                if len(mapping) == len(q_corners) and len(set(mapping)) == len(q_corners):
                    found = (i, mapping)
                    break
            if found:
                result[p.index] = found
                break
    return result


def islands(obj, covered, dup):
    """Grow charts from neighbouring faces of similar direction. Large rings are
    split into sectors so that the packing does not drag holes along."""
    mesh = obj.data
    edges = {}
    for p in mesh.polygons:
        for k in p.edge_keys:
            edges.setdefault(k, []).append(p.index)

    def sector(p):
        """30 degree sector of a face around the axis; 0 for faces close to the axis."""
        c = p.center
        if math.hypot(c.y, c.z) < 2.5:
            return 0
        return int(((math.degrees(math.atan2(c.z, c.y)) + 1.0) % 360) // 30)

    keys = [(bool(covered[p.index]), sector(p)) for p in mesh.polygons]
    exposed = [p.index not in dup for p in mesh.polygons]
    done = [not f for f in exposed]
    charts = []
    # large faces first as seeds: their direction defines the chart
    for start in sorted(range(len(mesh.polygons)), key=lambda i: -mesh.polygons[i].area):
        if done[start]:
            continue
        done[start] = True
        n = mesh.polygons[start].normal.copy()
        chart, stack = [start], [start]
        while stack:
            a = stack.pop()
            for k in mesh.polygons[a].edge_keys:
                for b in edges[k]:
                    if done[b] or keys[b] != keys[start] or mesh.polygons[b].normal.dot(n) < 0.62:
                        continue
                    done[b] = True
                    chart.append(b)
                    stack.append(b)
        charts.append((n, chart, bool(covered[start])))
    return charts


def project(mesh, corners, n, chart):
    """Planar projection in metres, rotated into the smallest enclosing box."""
    t = Vector((1, 0, 0)) if abs(n.x) < 0.9 else Vector((0, 1, 0))
    t = (t - n * t.dot(n)).normalized()
    b = n.cross(t)
    ids = [v for i in chart for v in mesh.polygons[i].vertices]
    uv = np.array([(corners[v].dot(t), corners[v].dot(b)) for v in ids])
    best = None
    for degrees in range(0, 90, 6):
        c, s = math.cos(math.radians(degrees)), math.sin(math.radians(degrees))
        r = uv @ np.array([[c, s], [-s, c]])
        extent = np.ptp(r, axis=0)
        area = (extent[0] + 0.05) * (extent[1] + 0.05)
        if best is None or area < best[0] - 1e-9:
            best = (area, r, extent)
    _, r, extent = best
    r = r - r.min(axis=0)
    if extent[1] > extent[0]:
        r = np.stack([r[:, 1], extent[0] - r[:, 0]], axis=1)
        extent = extent[::-1]
    return r, extent


def pack(dims, s, gap, side=4096):
    """Shelf packing, tallest first. dims in metres, s in pixels per metre.

    Returns the positions, or None if the charts do not fit."""
    widths = np.ceil(dims[:, 0] * s).astype(int) + 1 + gap
    heights = np.ceil(dims[:, 1] * s).astype(int) + 1 + gap
    if widths.max() > side:
        return None
    positions = np.zeros((len(dims), 2))
    shelves = []  # [y, height, used width]
    upper = 0
    for i in np.lexsort((-widths, -heights)):
        w, h = int(widths[i]), int(heights[i])
        for r in shelves[-40:]:
            if r[2] + w <= side and h <= r[1]:
                break
        else:
            if upper + h > side:
                return None
            r = [upper, h, 0]
            shelves.append(r)
            upper += h
        positions[i] = (r[2] + gap / 2, r[0] + gap / 2)
        r[2] += w
    return positions


def unwrap(collection):
    """Write the UVs of all objects. Returns statistics per atlas and per object the
    faces that only share space (hidden while baking)."""
    covered = hidden_faces(collection)
    objects = {o.name: o for o in collection.objects}
    copies, values = {}, {}
    for atlas, names in ATLASES.items():
        charts, dims, visible_area, uv_area = [], [], 0.0, 0.0
        for name in names:
            obj = objects[name]
            mesh = obj.data
            mesh.uv_layers.new(name="UVMap")
            dup = duplicates(obj)
            copies[name] = dup
            flags = np.zeros(len(mesh.polygons), dtype=np.float32)
            flags[list(dup)] = 1.0
            mesh.attributes.new("uv_copy", "FLOAT", "FACE").data.foreach_set("value", flags)
            corners = [v.co for v in mesh.vertices]
            for n, chart, hidden in islands(obj, covered[name], dup):
                uv, extent = project(mesh, corners, n, chart)
                factor = 0.12 if hidden else 1.0
                charts.append((name, chart, uv * factor, factor))
                dims.append(extent * factor)
                if not hidden:
                    visible_area += sum(mesh.polygons[i].area for i in chart)
        dims = np.array(dims)
        lower, upper = 1.0, 200.0
        for _ in range(22):
            middle = (lower + upper) / 2
            if pack(dims, middle, GAP) is None:
                upper = middle
            else:
                lower = middle
        s = lower
        positions = pack(dims, s, GAP)
        for (name, chart, uv, factor), p in zip(charts, positions):
            mesh = objects[name].data
            loft = mesh.uv_layers["UVMap"].data
            k = 0
            for i in chart:
                for l in mesh.polygons[i].loop_indices:
                    loft[l].uv = (p + uv[k] * s + 0.5) / 4096
                    k += 1
            uv_area += sum(mesh.polygons[i].area for i in chart) * (factor * s) ** 2
        for name in names:
            mesh = objects[name].data
            loft = mesh.uv_layers["UVMap"].data
            for i, (j, mapping) in copies[name].items():
                source = list(mesh.polygons[j].loop_indices)
                for l, q in zip(mesh.polygons[i].loop_indices, mapping):
                    loft[l].uv = loft[source[q]].uv.copy()
        values[atlas] = {
            "cm_per_pixel": 100.0 / s, "charts": len(charts), "visible_m2": visible_area,
            "coverage": uv_area / 4096 ** 2, "shared_faces": sum(len(copies[n]) for n in names),
        }
    return values


def shift_copies(obj, by):
    """Shift the UVs of the sharing faces out of the image (and back with -by)."""
    loft = obj.data.uv_layers["UVMap"].data
    flags = np.zeros(len(obj.data.polygons), dtype=np.float32)
    obj.data.attributes["uv_copy"].data.foreach_get("value", flags)
    for i in np.nonzero(flags > 0.5)[0]:
        for l in obj.data.polygons[int(i)].loop_indices:
            loft[l].uv.x += by


def join_groups(collection):
    """Triangulate and join every atlas group into one object. UVs and face
    attributes are kept."""
    result = {}
    for atlas, names in ATLASES.items():
        objects = [collection.objects[n] for n in names]
        for o in objects:
            bm = bmesh.new()
            bm.from_mesh(o.data)
            bmesh.ops.triangulate(bm, faces=bm.faces)
            bm.to_mesh(o.data)
            bm.free()
        bpy.ops.object.select_all(action="DESELECT")
        for o in objects:
            o.select_set(True)
        bpy.context.view_layer.objects.active = objects[0]
        bpy.ops.object.join()
        obj = bpy.context.view_layer.objects.active
        obj.name = obj.data.name = atlas
        result[atlas] = obj
    return result
