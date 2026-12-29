"""Small geometry building blocks shared by the ship and the station scripts.

Everything is in metres. Axes are Blender's: nose +X, up +Z, starboard -Y. Each
building block adds one closed shell with outward facing normals to a `Shells`
collector; shells may penetrate each other, nothing is unioned. `Shells.to_object`
turns the collected shells into one Blender mesh object.

The conversion to glTF (+Y up) happens at export time:
gltf = (blender.x, blender.z, -blender.y).
"""
import math

import bmesh
import bpy
from mathutils import Matrix, Vector

MATERIALS = ["Hull", "HullDark", "Accent", "Metal", "Tank", "Nozzle", "Window", "Glow"]
MARK = "flipburn_ship"

X = Vector((1, 0, 0))
Y = Vector((0, 1, 0))
Z = Vector((0, 0, 1))


def radial(angles):
    """Unit vector across the ship axis; 0 degrees = +Y, 90 degrees = +Z."""
    w = math.radians(angles)
    return Vector((0, math.cos(w), math.sin(w)))


def pol(x, r, angles):
    """Point at station `x`, distance `r` from the X axis, at angle `angles` (degrees, see `radial`)."""
    return Vector((x, 0, 0)) + radial(angles) * r


def frame_matrix(origin, u, v, n):
    """4x4 matrix from three axes (the local X, Y, Z in the outer frame) and an origin."""
    m = Matrix((u, v, n)).transposed().to_4x4()
    m.translation = origin
    return m


def along(origin, direction):
    """Frame at `origin` whose local X axis points in `direction`; the roll about it is chosen automatically."""
    d = Vector(direction).normalized()
    helper = Z if abs(d.z) < 0.9 else Y
    v = helper.cross(d).normalized()
    return frame_matrix(Vector(origin), d, v, d.cross(v))


class Shells:
    """Collects closed shells for one object."""

    def __init__(self, name):
        self.name = name
        self.points = []
        self.faces = []
        self.material_ids = []

    def shell(self, points, faces, material, matrix=None):
        """Add one closed shell. `faces` index into `points`; `material` is a name from
        `MATERIALS`. The winding is flipped if the signed volume is negative, so the
        normals always point outwards. `matrix` places the local points."""
        points = [Vector(p) for p in points]
        if matrix is not None:
            points = [matrix @ p for p in points]
        centre = sum(points, Vector()) / len(points)
        volume = 0.0
        for f in faces:
            a = points[f[0]] - centre
            for i in range(1, len(f) - 1):
                volume += a.dot((points[f[i]] - centre).cross(points[f[i + 1]] - centre))
        if volume < 0:
            faces = [f[::-1] for f in faces]
        n = len(self.points)
        self.points.extend(points)
        self.faces.extend([[n + i for i in f] for f in faces])
        number = MATERIALS.index(material)
        self.material_ids.extend([number] * len(faces))

    def to_object(self, collection, materials):
        """Create the mesh object in `collection`, with all `materials` as slots, smooth
        shading and sharp edges above 29 degrees."""
        mesh = bpy.data.meshes.new(self.name)
        mesh.from_pydata([tuple(p) for p in self.points], [], self.faces)
        for m in materials:
            mesh.materials.append(m)
        mesh.polygons.foreach_set("material_index", self.material_ids)
        mesh.polygons.foreach_set("use_smooth", [True] * len(self.faces))
        mesh.set_sharp_from_angle(angle=math.radians(29))
        mesh.update()
        mesh[MARK] = True
        obj = bpy.data.objects.new(self.name, mesh)
        obj[MARK] = True
        collection.objects.link(obj)
        return obj


def hull(t, points, material, matrix=None):
    """Convex hull of the points, with nearly coplanar faces dissolved."""
    bm = bmesh.new()
    for p in points:
        bm.verts.new(p)
    bmesh.ops.convex_hull(bm, input=bm.verts)
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    bmesh.ops.dissolve_limit(bm, angle_limit=0.002, verts=bm.verts, edges=bm.edges)
    loose = [v for v in bm.verts if not v.link_faces]
    bmesh.ops.delete(bm, geom=loose, context="VERTS")
    bm.verts.index_update()
    v = [p.co.copy() for p in bm.verts]
    f = [[q.index for q in fl.verts] for fl in bm.faces]
    bm.free()
    t.shell(v, f, material, matrix)


def box(t, centre, dims, material, chamfer=0.0, matrix=None):
    """Cuboid (centre, full edge lengths) with chamfered edges; `matrix` rotates and moves it locally.
The chamfer is limited to 0.4 of the shortest edge."""
    c = Vector(centre)
    h = [m / 2 for m in dims]
    f = min(chamfer, min(h) * 0.8)
    points = []
    for sx in (-1, 1):
        for sy in (-1, 1):
            for sz in (-1, 1):
                s = (sx, sy, sz)
                if f <= 0:
                    points.append(c + Vector([s[i] * h[i] for i in range(3)]))
                    continue
                for axis in range(3):
                    points.append(c + Vector([s[i] * (h[i] - (0 if i == axis else f)) for i in range(3)]))
    hull(t, points, material, matrix)


def loft(t, rings, material, matrix=None):
    """Connect point rings of equal size one after the other and cap both ends."""
    n = len(rings[0])
    points = [p for r in rings for p in r]
    faces = []
    for a in range(len(rings) - 1):
        for i in range(n):
            j = (i + 1) % n
            faces.append([a * n + i, a * n + j, (a + 1) * n + j, (a + 1) * n + i])
    faces.append([i for i in range(n)][::-1])
    faces.append([(len(rings) - 1) * n + i for i in range(n)])
    t.shell(points, faces, material, matrix)


def lathe(t, profile, sides, material, matrix=None, phase=0.0, closed=False):
    """Body of revolution about the local X axis. profile: list of (x, r).

Points with r = 0 become a pole; closed=True connects the end of the profile to
its start instead of capping. `phase` (radians) rotates the first vertex."""
    points, rings = [], []
    for x, r in profile:
        if r <= 1e-9:
            rings.append([len(points)])
            points.append(Vector((x, 0, 0)))
        else:
            rings.append(list(range(len(points), len(points) + sides)))
            for i in range(sides):
                w = phase + 2 * math.pi * i / sides
                points.append(Vector((x, r * math.cos(w), r * math.sin(w))))
    faces = []
    pairs = list(zip(rings, rings[1:]))
    if closed:
        pairs.append((rings[-1], rings[0]))
    for a, b in pairs:
        for i in range(sides):
            j = (i + 1) % sides
            if len(a) > 1 and len(b) > 1:
                faces.append([a[i], a[j], b[j], b[i]])
            elif len(a) > 1:
                faces.append([a[i], a[j], b[0]])
            elif len(b) > 1:
                faces.append([a[0], b[j], b[i]])
    if not closed:
        if len(rings[0]) > 1:
            faces.append(rings[0][::-1])
        if len(rings[-1]) > 1:
            faces.append(list(rings[-1]))
    t.shell(points, faces, material, matrix)


def cylinder(t, a, b, r, material, sides=12, chamfer=0.0, r2=None):
    """Cylinder or cone from point `a` to point `b` with radius `r` at `a` and `r2`
    (default `r`) at `b`, chamfered at the ends."""
    a, b = Vector(a), Vector(b)
    length = (b - a).length
    r2 = r if r2 is None else r2
    f = min(chamfer, r * 0.4, r2 * 0.4, length * 0.3)
    if f > 0:
        profile = [(0, r - f), (f, r), (length - f, r2), (length, r2 - f)]
    else:
        profile = [(0, r), (length, r2)]
    lathe(t, profile, sides, material, along(a, b - a))


def ring(t, x, major, minor, material, sides=48, across=8, matrix=None):
    """Torus about the local X axis at station `x`: ring radius `major`, tube radius `minor`."""
    profile = [(x + minor * math.cos(2 * math.pi * i / across), major + minor * math.sin(2 * math.pi * i / across))
              for i in range(across)]
    lathe(t, profile, sides, material, matrix, closed=True)


def band(t, x0, x1, inner, outer, material, sides=48, matrix=None, chamfer=0.02):
    """Flat hoop with a rectangular cross section about the X axis, from x0 to x1."""
    profile = [(x0, inner), (x0, outer - chamfer), (x0 + chamfer, outer), (x1 - chamfer, outer), (x1, outer - chamfer),
              (x1, inner)]
    if chamfer <= 0:
        profile = [(x0, inner), (x0, outer), (x1, outer), (x1, inner)]
    lathe(t, profile, sides, material, matrix, closed=True)


def pipe(t, path, r, material, sides=6, rounded=True):
    """Pipe of radius `r` along a polyline; with `rounded` the corners are smoothed."""
    path = [Vector(p) for p in path]
    if rounded and len(path) > 2:
        rounded_path = [path[0]]
        for i in range(1, len(path) - 1):
            prev, p, next_ = path[i - 1], path[i], path[i + 1]
            d = min(r * 3, (p - prev).length * 0.45, (next_ - p).length * 0.45)
            a = p + (prev - p).normalized() * d
            b = p + (next_ - p).normalized() * d
            rounded_path += [a, a * 0.25 + p * 0.5 + b * 0.25, b]
        rounded_path.append(path[-1])
        path = rounded_path
    directions = [(b - a).normalized() for a, b in zip(path, path[1:])]
    rings = []
    u = None
    for i, p in enumerate(path):
        if i == 0:
            d = directions[0]
        elif i == len(path) - 1:
            d = directions[-1]
        else:
            d = (directions[i - 1] + directions[i]).normalized()
        if u is None:
            u = (Z if abs(d.z) < 0.9 else Y).cross(d).normalized()
        else:
            u = (u - d * u.dot(d)).normalized()
        v = d.cross(u)
        rings.append([p + (u * math.cos(2 * math.pi * k / sides) + v * math.sin(2 * math.pi * k / sides)) * r
                      for k in range(sides)])
    loft(t, rings, material)


def plate(t, m, u0, v0, u1, v1, height, material, chamfer=0.05, depth=None, corner=0.0):
    """Raised plate in the plane of the frame `m` (corners u0, v0, u1, v1; height along its Z axis).

The underside lies `depth` below the surface so that nothing z-fights."""
    # Each height dips to a different depth, so that nested plates do not z-fight.
    depth = 0.03 + height * 0.35 if depth is None else depth
    f = min(chamfer, (u1 - u0) * 0.3, (v1 - v0) * 0.3)

    def outline(inset, z):
        """Outline pulled in by `inset` at height `z`; an octagon if `corner` is set."""
        a, b, c, d = u0 + inset, v0 + inset, u1 - inset, v1 - inset
        if corner <= 0:
            return [(a, b, z), (c, b, z), (c, d, z), (a, d, z)]
        e = min(corner, (c - a) * 0.3, (d - b) * 0.3)
        return [(a + e, b, z), (c - e, b, z), (c, b + e, z), (c, d - e, z), (c - e, d, z), (a + e, d, z),
                (a, d - e, z), (a, b + e, z)]

    loft(t, [outline(0, -depth), outline(0, height - f), outline(f, height)], material, m)


def bolt(t, m, u, v, height, material="Metal", r=0.07):
    """Hex bolt head on a surface, at (u, v) of the frame `m`."""
    lathe(t, [(height - 0.05, r), (height + 0.045, r * 0.8)], 6, material,
         m @ Matrix.Translation((u, v, 0)) @ Matrix.Rotation(-math.pi / 2, 4, "Y"))


def panel(t, skin, i, xa, xb, material, fa=0.04, fb=0.96, rise=0.0, depth=0.6, chamfer=0.14, steps=8, kinks=()):
    """Armour shell on facet `i` of a hull surface.

`skin(x)` returns the cross section at station x as a list of points. xa and xb
are (start x, end x) of the two long edges; different values give slanted cut
edges. fa and fb place those edges across the facet (0..1), `rise` and `depth`
are how far the shell stands out of and reaches into the surface, `steps` splits
it lengthwise and `kinks` lists stations where `skin` bends."""
    fractions = {k / steps for k in range(steps + 1)}
    for x0, x1 in (xa, xb):
        fractions |= {(k - x0) / (x1 - x0) for k in kinks if x0 < k < x1}
    last, rings = -1.0, []
    for s in sorted(fractions):
        if s - last < 0.004:
            continue
        last = s
        x_a, x_b = xa[0] + s * (xa[1] - xa[0]), xb[0] + s * (xb[1] - xb[0])
        pa, pb = skin(x_a), skin(x_b)
        j = (i + 1) % len(pa)
        p, q = pa[i].lerp(pa[j], fa), pb[i].lerp(pb[j], fb)
        m = skin((x_a + x_b) / 2)
        edge = m[j] - m[i]
        n = Vector((0, edge.z, -edge.y)).normalized()
        if n.dot((m[i] + m[j]) / 2 - sum(m, Vector()) / len(m)) < 0:
            n = -n
        d = (q - p).normalized() * min(chamfer, (q - p).length * 0.3)
        rings.append([p - n * depth, p + n * (rise - chamfer * 0.7), p + d + n * rise, q - d + n * rise,
                      q + n * (rise - chamfer * 0.7), q - n * depth])
    loft(t, rings, material)


def polygon(x, r, sides, phase=0.0, centre=(0.0, 0.0)):
    """Regular polygon cross section around the X axis; centre = (y, z), phase in degrees."""
    return [Vector((x, centre[0] + r * math.cos(math.radians(phase) + 2 * math.pi * k / sides),
                    centre[1] + r * math.sin(math.radians(phase) + 2 * math.pi * k / sides))) for k in range(sides)]


def curve(points, x):
    """Piecewise linear curve [(x, value), ...], constant beyond both ends."""
    if x <= points[0][0]:
        return points[0][1]
    for (a, va), (b, vb) in zip(points, points[1:]):
        if x <= b:
            return va + (vb - va) * (x - a) / (b - a)
    return points[-1][1]


def arc_shell(t, xs, ra, ri, angles, material, centre=(0.0, 0.0)):
    """Curved half shell: circular arc over `angles` (degrees) around centre = (y, z),
with outer radius ra(x) and inner radius ri(x), sampled at the stations xs."""
    n = len(angles)
    points = []
    for x in xs:
        for r in (ra(x), ri(x)):
            for w in angles:
                w = math.radians(w)
                points.append(Vector((x, centre[0] + r * math.cos(w), centre[1] + r * math.sin(w))))
    faces = []
    idx = lambda s, inner, k: (s * 2 + inner) * n + k
    for s in range(len(xs) - 1):
        for k in range(n - 1):
            for inner in (0, 1):
                faces.append([idx(s, inner, k), idx(s, inner, k + 1), idx(s + 1, inner, k + 1),
                                 idx(s + 1, inner, k)][::-1 if inner else 1])
        faces.append([idx(s, 0, 0), idx(s + 1, 0, 0), idx(s + 1, 1, 0), idx(s, 1, 0)])
        faces.append([idx(s, 0, n - 1), idx(s, 1, n - 1), idx(s + 1, 1, n - 1), idx(s + 1, 0, n - 1)])
    for k in range(n - 1):
        faces.append([idx(0, 0, k), idx(0, 1, k), idx(0, 1, k + 1), idx(0, 0, k + 1)])
        s = len(xs) - 1
        faces.append([idx(s, 0, k), idx(s, 0, k + 1), idx(s, 1, k + 1), idx(s, 1, k)])
    t.shell(points, faces, material)


# 5x7 stencil font: strokes are rectangles "u0,v0,u1,v1" that do not overlap.
_STROKES = {
    "K": ["0,0,1,7"],
    "E": ["0,0,1,7", "1.25,6,4,7", "1.25,3,3.4,4", "1.25,0,4,1"],
    "S": ["0,6,4,7", "0,4.1,1,5.8", "0,3,4,3.9", "3,1.2,4,2.8", "0,0,4,1"],
    "T": ["0,6,5,7", "2,0,3,5.75"],
    "R": ["0,0,1,7", "1.25,6,3.6,7", "3,4.1,4,5.75", "1.25,3,4,3.9"],
    "L": ["0,0,1,7", "1.25,0,4,1"],
    "0": ["0,0,1,7", "3,0,4,7", "1.2,6,2.8,7", "1.2,0,2.8,1"],
    "1": ["1.5,0,2.5,7", "0.5,5,1.3,6"],
    "2": ["0,6,4,7", "3,4,4,5.8", "0,3,4,3.8", "0,1.2,1,2.8", "0,0,4,1"],
    "3": ["0,6,4,7", "3,4,4,5.8", "0.8,3,4,3.8", "3,1.2,4,2.8", "0,0,4,1"],
    "4": ["0,3.2,1,7", "3,0,4,7", "1.2,3.2,2.8,4.2"],
    "7": ["0,6,4,7", "3,0,4,5.8"],
    "-": ["0.5,3,3.5,4"],
    "5": ["0,6,4,7", "0,4.1,1,5.8", "0,3,4,3.9", "3,1.2,4,2.8", "0,0,4,1"],
    "6": ["0,0,1,7", "1.2,6,4,7", "1.2,3,4,3.9", "3,1.2,4,2.8", "1.2,0,4,1"],
}
_DIAGONALS = {
    "K": [[(1.25, 3.0), (2.6, 3.0), (5, 7), (3.65, 7)], [(1.9, 2.75), (3.25, 2.75), (5, 0), (3.65, 0)]],
    "R": [[(1.6, 2.75), (2.8, 2.75), (4.3, 0), (3.1, 0)]],
}


def lettering(t, m, text, u, v, height, material, thickness=0.06):
    """Write `text` in the XY plane of `m`: u runs to the right, v upwards; `height` is the letter height."""
    s = height / 7.0
    for char in text:
        width = 5 if char in "KT" else 4
        for stroke in _STROKES.get(char, []):
            a, b, c, d = (float(w) for w in stroke.split(","))
            loft(t, [[(u + a * s, v + b * s, z), (u + c * s, v + b * s, z), (u + c * s, v + d * s, z),
                         (u + a * s, v + d * s, z)] for z in (-0.017, thickness)], material, m)
        for shape in _DIAGONALS.get(char, []):
            loft(t, [[(u + a * s, v + b * s, z) for a, b in shape] for z in (-0.023, thickness - 0.008)], material, m)
        u += (width + 1.3) * s


def text_width(text, height):
    """Width of `text` as written by `lettering` at this letter height."""
    return sum((5 if z in "KT" else 4) + 1.3 for z in text) * height / 7.0 - 1.3 * height / 7.0


def material(name):
    """Plain Principled material `name` of the source scene (the textured materials
    of the export are baked from `surface.materials`)."""
    values = {
        # base colour, metalness, roughness
        "Hull": ((0.55, 0.53, 0.49), 0.1, 0.55),
        "HullDark": ((0.035, 0.038, 0.045), 0.3, 0.5),
        "Accent": ((0.52, 0.25, 0.025), 0.1, 0.5),
        "Metal": ((0.22, 0.22, 0.23), 0.9, 0.38),
        "Tank": ((0.38, 0.39, 0.38), 0.55, 0.42),
        "Nozzle": ((0.16, 0.115, 0.085), 0.85, 0.36),
        "Window": ((0.85, 0.72, 0.45), 0.0, 0.2),
        "Glow": ((0.5, 0.08, 0.015), 0.0, 0.5),
    }
    colour, metalness, roughness = values[name]
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    m[MARK] = True
    p = m.node_tree.nodes["Principled BSDF"]
    p.inputs["Base Color"].default_value = (*colour, 1)
    p.inputs["Metallic"].default_value = metalness
    p.inputs["Roughness"].default_value = roughness
    if name == "Window":
        p.inputs["Emission Color"].default_value = (1.0, 0.78, 0.45, 1)
        p.inputs["Emission Strength"].default_value = 1.4
    if name == "Glow":
        p.inputs["Emission Color"].default_value = (1.0, 0.17, 0.025, 1)
        p.inputs["Emission Strength"].default_value = 2.2
    m.diffuse_color = (*colour, 1)
    m.metallic = metalness
    m.roughness = roughness
    return m
