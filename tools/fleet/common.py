"""Shared building blocks of the models of Swift, Albatross and Heron.

The kit of `tools/ship` is imported unchanged; where it is fixed to the Kestrel,
the module globals are replaced at run time here (extra material slots, object
space coordinates in the material trees, soot and wear zones per ship, the
measures of `fold`, more stencil letters).

Metres; nose +X, up +Z, starboard -Y.
"""
import math
import os
import random
import sys

sys.dont_write_bytecode = True
HERE = os.path.dirname(os.path.abspath(__file__))
SHIP = os.path.normpath(os.path.join(HERE, "..", "ship"))
PDC = os.path.normpath(os.path.join(HERE, "..", "pdc"))
for _p in (SHIP, PDC):
    if _p not in sys.path:
        sys.path.append(_p)

import bpy
import numpy as np
from mathutils import Matrix, Vector

import arrays
import atlas
import check
import fold
import geo
import hull as kestrel_hull
import kestrel
import lift as lifting
import surface
import thrusters
from geo import (X, Y, Z, Shells, arc_shell, box, cylinder, frame_matrix, hull, lathe, loft, panel, pipe, plate,
                 pol, polygon, radial, ring)

BASE = tuple(geo.MATERIALS[:8])
EXTRA = ("Radiator", "RadiatorPipe", "Glass", "Matte", "Steel")
for _n in EXTRA:
    if _n not in geo.MATERIALS:
        geo.MATERIALS.append(_n)

# the hatch of the Kestrel (crates/sim/src/docking.rs)
HATCH = Vector((27.0, -9.4, 0.2))


# ---------------------------------------------------------------- materials

def _object_space_tree():
    """Let the procedural materials use object coordinates, so that ships can stand
    anywhere in a picture and moving parts keep their paint."""
    original = surface.Tree.__init__

    def init(self, material):
        original(self, material)
        tex = self.node("ShaderNodeTexCoord")
        self.positions = surface.W(self.b, tex.outputs["Object"])
        geom = self.node("ShaderNodeNewGeometry")
        turn = self.node("ShaderNodeVectorTransform")
        turn.vector_type = "NORMAL"
        turn.convert_from, turn.convert_to = "WORLD", "OBJECT"
        self.b.links.new(geom.outputs["True Normal"], turn.inputs[0])
        self.face_normal = surface.W(self.b, turn.outputs[0])
        self.x, self.y, self.z = self.split(self.positions)
        self.nx, self.ny, self.nz = self.split(self.face_normal)
        self.radius = (self.y * self.y + self.z * self.z).sqrt()
        self.angles = self.z._m("ARCTAN2", self.y)

    surface.Tree.__init__ = init


_object_space_tree()


def make_materials(name, hatch, exits, stern, nose, drive_x, bake=False, unbroken=False):
    """The materials of one ship in the order of `geo.MATERIALS`.

    `hatch` is the ring face, `exits` the thruster exits, soot grows from x = `nose`
    towards `stern`, nozzle metal is tempered from the exit plane x = `drive_x`.
    With `unbroken` the painted plates have no rows, so no seam runs the length of
    the ship. With `bake` the materials keep the plain names of `geo.MATERIALS` and
    their trees are returned too, ready for `surface.bake`; without it they are
    wired into a BSDF for pictures."""
    surface.NOZZLE_EXITS = [tuple(p) for p in exits]
    hx, hy, hz = hatch

    def airlock_zone(m):
        return surface.distance(m, (hx, hy + 1.4, hz), (1.0, 3.0, 1.0)).smoothstep(4.6, 3.2)

    def stern_soot(m):
        plume = m.noise_at(m.x * 0.11, m.y * 0.75, m.z * 0.75, detail=4).smoothstep(0.42, 0.68)
        blotches = m.noise(0.32, detail=4, shift=57.0).smoothstep(0.38, 0.66)
        reach = m.x.smoothstep(stern + (nose - stern) * 0.55, stern + (nose - stern) * 0.05)
        return (reach * (plume * 0.75 + blotches * 0.55)).min(1.0)

    def heat(m):
        streaks = m.noise(1.0, (0.12, 0.55, 0.55), 3, 31.0).smoothstep(0.4, 0.68)
        return m.x.smoothstep(drive_x + 9.0, drive_x + 0.5) * (0.35 + 0.65 * streaks)

    surface.airlock_zone, surface.stern_soot, surface.heat = airlock_zone, stern_soot, heat
    if unbroken:
        rows = surface.plate_seams

        def plate_seams(m, width, height, salt, bolt=True):
            y, z = m.y, m.z
            m.y, m.z = y + 53.0, z + 53.0
            try:
                return rows(m, width, 200.0, salt, bolt)
            finally:
                m.y, m.z = y, z

        surface.plate_seams = plate_seams

    plain = [geo.material(n if n in BASE else "Hull") for n in geo.MATERIALS]
    for m, n in zip(plain, geo.MATERIALS):
        m.name = n if bake else f"{name}.{n}"

    def flat(material, colour, roughness, metalness, ao=None):
        m = surface.Tree(material)
        tone = m.scale_colour(m.colour(colour), 1.0 + (m.noise(1.1, detail=4) - 0.5) * 0.25)
        rough = roughness + (m.noise(2.4, detail=3, shift=5.0) - 0.5) * 0.12
        return surface.outputs(m, tone, rough, surface.constant(m, metalness), surface.constant(m, 0.0), None,
                               ao=ao if ao is None else surface.constant(m, ao))

    def nozzle(material):
        original = surface.Tree

        class Shifted(original):
            def __init__(self, mat):
                original.__init__(self, mat)
                self.x = self.x - (drive_x + 50.0)

        surface.Tree = Shifted
        try:
            return surface.nozzle(material)
        finally:
            surface.Tree = original

    def glow(material):
        m = surface.Tree(material)
        hot = 0.30 * (0.82 + 0.36 * m.noise(1.4, detail=2))
        light = m.scale_colour(m.mix((0.85, 0.035, 0.0), (1.0, 0.16, 0.004), hot.smoothstep(0.3, 0.65)), hot)
        return surface.outputs(m, m.colour((0.018, 0.008, 0.006)), surface.constant(m, 0.55), 0.0,
                               surface.constant(m, 0.0), None, light, ao=surface.constant(m, 1.0))

    builders = {"Hull": lambda s: surface.paint(s, "Hull"), "HullDark": lambda s: surface.paint(s, "HullDark"),
                "Accent": lambda s: surface.paint(s, "Accent"), "Metal": surface.bare_metal, "Tank": surface.tank,
                "Nozzle": nozzle, "Window": surface.window, "Glow": glow, "Radiator": surface.radiator,
                "RadiatorPipe": surface.radiator_pipe,
                "Glass": lambda s: flat(s, (0.004, 0.008, 0.016), 0.08, 0.35, ao=1.0),
                "Matte": lambda s: flat(s, (0.016, 0.018, 0.022), 0.62, 0.25),
                "Steel": lambda s: flat(s, (0.085, 0.09, 0.10), 0.38, 0.85)}
    if bake:
        return plain, {n: builders[n](m) for m, n in zip(plain, geo.MATERIALS) if n in builders}
    for m, n in zip(plain, geo.MATERIALS):
        if n not in builders:  # slots the station kit appends
            continue
        d = builders[n](m)
        tree, bsdf = d["m"], d["bsdf"]
        link = tree.b.links.new
        link(d["farbe"].q, bsdf.inputs["Base Color"])
        orm = tree.node("ShaderNodeSeparateXYZ")
        link(d["orm"].q, orm.inputs[0])
        link(orm.outputs[1], bsdf.inputs["Roughness"])
        link(orm.outputs[2], bsdf.inputs["Metallic"])
        link(d["leuchten"].q, bsdf.inputs["Emission Color"])
        bsdf.inputs["Emission Strength"].default_value = 1.6 if n in ("Window", "Glow") else 0.0
        link(bsdf.outputs[0], d["out"].inputs["Surface"])
    return plain


def shell_values(mesh, seed):
    """The face attributes the paint reads (see `atlas.shell_attributes`)."""
    rng = random.Random(seed)
    points = np.array([v.co for v in mesh.vertices])
    faces = [list(p.vertices) for p in mesh.polygons]
    values, sizes, widths = (np.zeros(len(faces), dtype=np.float32) for _ in range(3))
    for g in check.components(points, faces):
        z = rng.random()
        extent, across = atlas.shell_measures(points, faces, g)
        for k in g:
            values[k], sizes[k], widths[k] = z, extent, across
    for name, data in (("shell_random", values), ("shell_size", sizes), ("shell_width", widths)):
        mesh.attributes.new(name, "FLOAT", "FACE").data.foreach_set("value", data)


# ---------------------------------------------------------------- a ship

class Ship:
    """One ship: fixed parts, repeated parts that share a mesh, the folding arrays
    and the places the game needs to know (hatch, engines, thrusters, guns)."""

    def __init__(self, name, hatch, stern, nose, drive_x, unbroken=False):
        self.name, self.hatch = name, Vector(hatch)
        self.stern, self.nose, self.drive_x = stern, nose, drive_x
        self.unbroken = unbroken
        self.wear_at = None
        self.parts = {}       # name -> Shells of the fixed hull
        self.meshes = {}      # key -> Shells of a repeated part
        self.instances = []   # (mesh key, matrix)
        self.thrusters = []   # nozzles: pos, direction, bow or stern, angle, kind, scale
        self.nozzles = []     # (middle of the mouth, exit radius) of the main engines
        self.mounts = []      # guns: name, pos, up, scale, forward limit
        self.array = None     # measures of the folding arrays, see `arrays_of`
        self.hatch_radius = 2.4
        self.seed = sum(map(ord, name))
        self.rng = random.Random(self.seed)

    def shells(self, name):
        """The collector of the fixed part `name`."""
        if name not in self.parts:
            self.parts[name] = Shells(name)
        return self.parts[name]

    def mesh(self, key, builder):
        """A shared mesh, built once by `builder(shells)`."""
        if key not in self.meshes:
            t = Shells(key)
            builder(t)
            self.meshes[key] = t
        return key

    def instance(self, key, matrix):
        self.instances.append((key, matrix.copy()))

    def arrays_of(self, azimuths, station, root, n, h, a, b, mast=0.24, gap=0.09, lift=0.0, lift_share=0.0):
        """Equal folding arrays at `azimuths` (degrees from +Y towards +Z): the box
        underside `root` from the axis at `station`, `n` panel pairs of height `h`,
        each half from `a` to `b` beside the mast. A sunk box rises by `lift` in the
        first `lift_share` of the fold share (see `lift.py`)."""
        self.array = dict(azimuths=tuple(azimuths), station=station, root=root, n=n, h=h, a=a, b=b, mast=mast, gap=gap,
                          lift=lift, lift_share=lift_share)

    def recentre(self, dx):
        """Move the whole ship by `dx` along its axis, before `finish`."""
        move = Vector((dx, 0, 0))
        for t in self.parts.values():
            t.points = [p + move for p in t.points]
        step = Matrix.Translation(move)
        self.instances = [(k, step @ m) for k, m in self.instances]
        if self.array:
            self.array["station"] += dx
        self.hatch += move
        self.stern, self.nose, self.drive_x = self.stern + dx, self.nose + dx, self.drive_x + dx
        for d in self.thrusters:
            d["pos"] = d["pos"] + move
        self.nozzles = [(p + move, r) for p, r in self.nozzles]
        self.mounts = [dict(m, pos=m["pos"] + move) for m in self.mounts]

    def finish(self, bake=False):
        """Create materials and objects: fixed parts in the collection `name`,
        repeated parts in its child `<name>.Shared`, the arrays in `<name>.Arrays`,
        folded."""
        exits = [d["pos"] for d in self.thrusters]
        wear = self.hatch if self.wear_at is None else self.wear_at
        made = make_materials(self.name, wear, exits, self.stern, self.nose, self.drive_x, bake, self.unbroken)
        self.materials, self.trees = made if bake else (made, None)
        self.collection = bpy.data.collections.new(self.name)
        bpy.context.scene.collection.children.link(self.collection)
        self.shared = bpy.data.collections.new(f"{self.name}.Shared")
        self.moving = bpy.data.collections.new(f"{self.name}.Arrays")
        self.collection.children.link(self.shared)
        self.collection.children.link(self.moving)
        self.objects = []
        for n, t in enumerate(self.parts.values()):
            if not t.faces:
                continue
            o = t.to_object(self.collection, self.materials)
            shell_values(o.data, self.seed + n)
            self.objects.append(o)
        self.shared_meshes = {}
        for n, (key, t) in enumerate(sorted(self.meshes.items())):
            holder = bpy.data.collections.new("Holder")
            o = t.to_object(holder, self.materials)
            shell_values(o.data, self.seed + 100 + n)
            kestrel.number_shells(o.data, 200_000 + 2000 * n)
            self.shared_meshes[key] = o.data
            bpy.data.objects.remove(o)
            bpy.data.collections.remove(holder)
        count = {}
        for key, matrix in self.instances:
            count[key] = count.get(key, 0) + 1
            o = bpy.data.objects.new(f"{key}{count[key]:02}", self.shared_meshes[key])
            self.shared.objects.link(o)
            o.matrix_basis = matrix
        if self.array:
            self.use_fold()
            meshes = {}
            for number, (role, t) in enumerate(array_meshes(self.array).items()):
                holder = bpy.data.collections.new("Holder")
                meshes[role] = t.to_object(holder, self.materials).data
                shell_values(meshes[role], self.seed + 200 + number)
                kestrel.number_shells(meshes[role], 100_000 + 2000 * number)
                if role == "Panel" and not bake:
                    arrays.pair(meshes[role])
                bpy.data.objects.remove(holder.objects[0])
                bpy.data.collections.remove(holder)
            self.moving_objects = arrays.assemble(self.moving, meshes)
        return self

    def use_fold(self):
        """Give `tools/ship/fold.py`, the formula of the Kestrel's arrays, the
        numbers of this ship's."""
        a = self.array
        fold.N, fold.H, fold.D = a["n"], a["h"], a["gap"]
        fold.AZIMUTHS, fold.X0, fold.R = a["azimuths"], a["station"], a["root"]
        fold.DY, fold.DZ = box_depth(a) + 0.06, a["h"] / 2 + 0.25 - 0.01
        fold.HALF_INNER, fold.HALF_OUTER = a["a"], a["b"]
        lifting.LIFT, lifting.LIFT_SHARE = a["lift"], a["lift_share"]

    def fold(self, share, turn=0.0):
        """Pose the arrays: share 0 = stowed, 1 = out; `turn` in radians."""
        if self.array:
            self.use_fold()
            lifting.apply_blender(self.moving_objects, share, turn)

    def all_objects(self):
        return list(self.collection.all_objects)

    def world_points(self):
        bpy.context.view_layer.update()
        out = []
        for o in self.all_objects():
            co = np.empty(len(o.data.vertices) * 3, dtype=np.float32)
            o.data.vertices.foreach_get("co", co)
            m = np.array(o.matrix_world)
            out.append(co.reshape(-1, 3) @ m[:3, :3].T + m[:3, 3])
        return np.concatenate(out)

    def triangles(self):
        return sum(len(p.vertices) - 2 for o in self.all_objects() for p in o.data.polygons)


# ---------------------------------------------------------------- hatch, thrusters, guns

def hatch(ship):
    """The airlock of the Kestrel, its ring face moved to `ship.hatch`."""
    t = kestrel_hull.airlock()
    t.name = "Airlock"
    move = ship.hatch - HATCH
    t.points = [p + move for p in t.points]
    ship.parts["Airlock"] = t
    return t


def add_thruster(ship, t, centre, angle, end, scale):
    """A thruster block of the Kestrel, scaled, centred at `centre` with its radial
    side at `angle`; `end` = +1 bow, -1 stern. Records its four nozzles."""
    thrusters.X_BLOCK, thrusters.R_BLOCK = 0.0, 0.0
    tmp = Shells("tmp")
    kestrel_hull.thruster_block(tmp, end, angle)
    n = len(t.points)
    t.points.extend(centre + p * scale for p in tmp.points)
    t.faces.extend([[n + i for i in f] for f in tmp.faces])
    t.material_ids.extend(tmp.material_ids)
    m = thrusters.block(end, angle)
    for d, pos in thrusters.local_nozzles():
        direction = m.to_3x3() @ d
        if abs(direction.x) > 0.5:
            kind = "axial"
        elif abs(direction.dot(radial(angle))) > 0.5:
            kind = "radial"
        else:
            kind = "tplus" if direction.dot(radial(angle + 90)) > 0 else "tminus"
        ship.thrusters.append(dict(pos=centre + (m @ pos) * scale, direction=direction, end=end, angle=angle,
                                   kind=kind, scale=scale))


def thruster(ship, t, x, r, angle, end, scale=1.0):
    """`add_thruster` at station x, `r` from the axis at `angle`."""
    add_thruster(ship, t, pol(x, r, angle), angle, end, scale)


def outrigger(t, x, r_in, r_out, angle, width=1.0, sweep=1.5):
    """Pylon from the hull (radius r_in) to a thruster block at r_out, with braces."""
    def p(px, pr, across=0.0):
        return pol(px, pr, angle) + radial(angle + 90) * across

    hull(t, [p(px, pr, s * q) for px, pr, q in ((x - sweep, r_in, 0.62 * width), (x + sweep, r_in, 0.5 * width),
                                              (x - 0.8 * width, r_out, 0.4 * width), (x + 0.8 * width, r_out, 0.4 * width))
             for s in (-1, 1)], "Metal")
    for s in (-1, 1):
        cylinder(t, p(x - sweep - 0.4, r_in, s * 1.5 * width), p(x - 0.3, r_out, s * 0.55 * width), 0.16 * width,
                 "Metal", 8)
        pipe(t, [p(x + sweep * 0.6, r_in, s * 0.6 * width), p(x + 0.8, (r_in + r_out) / 2, s * 0.7 * width),
                 p(x + 0.5, r_out, s * 0.5 * width)], 0.1 * width, "Accent" if s > 0 else "HullDark", 6, rounded=False)


# ---------------------------------------------------------------- faceted hull

class Faceted:
    """A faceted armoured hull like the forward hull of the Kestrel: dark core,
    stepped plates, cross seams with conduits.

    `frames` = [(x, half width, half height, chamfer across, chamfer up, z)]."""

    def __init__(self, frames, centre_y=0.0):
        self.frames = frames
        self.cy = centre_y
        self.kinks = [f[0] for f in frames]

    def skin(self, x, ab=0.0):
        a, b, ky, kz, cz = (geo.curve([(f[0], f[i]) for f in self.frames], x) for i in range(1, 6))
        a, b = a - ab, b - ab
        ky, kz = max(ky - ab * 0.5, 0.05), max(kz - ab * 0.5, 0.05)
        cy = self.cy
        return [Vector((x, cy + y, cz + z)) for y, z in
                [(a, b - kz), (a - ky, b), (-a + ky, b), (-a, b - kz), (-a, -b + kz), (-a + ky, -b), (a - ky, -b),
                 (a, -b + kz)]]

    def facet(self, i, x0, x1):
        """(matrix, width) on the flat of facet i; u along +X, v across."""
        p = self.skin((x0 + x1) / 2)
        a, b = p[i], p[(i + 1) % 8]
        centre = (a + b) / 2
        v = (b - a).normalized()
        n = Vector((0, v.z, -v.y))
        mid = sum(p, Vector()) / 8
        if n.dot(centre - mid) < 0:
            n = -n
        v = n.cross(X)
        width = (b - a).length
        return frame_matrix(Vector((x0, centre.y, centre.z)) - v * width / 2, X.copy(), v, n), width

    def build(self, t, seams, rng, colours, thick=1.0, core=0.9, split_every=3, steps=True, stripes=()):
        """Core and plates between the stations `seams` (deck borders)."""
        d = thick
        loft(t, [self.skin(x, core * d) for x in self.kinks], "HullDark")
        for i in range(8):
            g = (0.14 if i % 2 else 0.17) * d
            for s, (x0, x1) in enumerate(zip(seams, seams[1:])):
                material = "HullDark" if colours[i % len(colours)][s % len(colours[0])] == "D" else "Hull"
                if (i, s) in stripes:
                    material = "Accent"
                rise = (0.0, 0.22)[(i // 2 + s) % 2] * d
                a, b = x0 + g, x1 - g
                split = [(0.035, 0.965)]
                if (i + s) % split_every == 0:
                    split = [(0.035, 0.57), (0.62, 0.965)]
                for number, (fa, fb) in enumerate(split):
                    panel(t, self.skin, i, (a, b), (a, b), material, fa, fb, rise - 0.04 * number, 1.0 * d, 0.16 * d, 1,
                          self.kinks)
                if steps and (i + 2 * s) % 3 != 1 and b - a > 2.4 * d:
                    other = material if (i + s) % 4 else ("Metal" if material == "Hull" else "Hull")
                    fa, fb = (0.13, 0.48) if len(split) == 2 or s % 2 else (0.15, 0.85)
                    e = min(0.45 * d, (b - a) * 0.15)
                    panel(t, self.skin, i, (a + e, b - e * 2), (a + e, b - e), other, fa, fb, rise + 0.15 * d,
                          0.12 * d - rise, 0.08 * d, 1, self.kinks)
                    panel(t, self.skin, i, (a + e * 1.7, b - e * 3), (a + e * 1.7, b - e * 3), "Metal", fb - 0.09,
                          fb - 0.055, rise + 0.22 * d, -rise - 0.07, 0.03, 1, self.kinks)
                    for x in (a + e * 2.2, (a + b) / 2, b - e * 3) if b - a > 3.6 * d else ((a + b) / 2,):
                        panel(t, self.skin, i, (x, x + 0.3), (x, x + 0.3), "HullDark" if other != "HullDark" else "Metal",
                              fa + 0.04, fa + 0.1, rise + 0.21 * d, -rise - 0.08, 0.03, 1)
        # conduits at the bottom of the seams
        for x in seams[1:-1]:
            outer, inner = self.skin(x, 0.66 * d), self.skin(x - 0.14 * d, 0.82 * d)
            for i in range(8):
                cylinder(t, outer[i], outer[(i + 1) % 8], 0.19 * d, "Metal", 8)
                cylinder(t, inner[i] + X * 0.3 * d, inner[(i + 1) % 8] + X * 0.3 * d, 0.11 * d,
                         "Accent" if i % 4 == 1 else "Metal", 6)
                e = outer[(i + 1) % 8] - outer[i]
                for f in (0.28, 0.72):
                    p = outer[i] + e * f
                    cylinder(t, p - e.normalized() * 0.2 * d, p + e.normalized() * 0.2 * d, 0.27 * d, "HullDark", 8, 0.05)
                lathe(t, [(-0.28 * d, 0.0), (-0.22 * d, 0.29 * d), (0.22 * d, 0.29 * d), (0.28 * d, 0.0)], 8, "HullDark",
                      Matrix.Translation(outer[i]))
        # longitudinal pipes inside the joints
        for i, material in ((0, "Metal"), (2, "Metal"), (4, "Accent"), (5, "Metal"), (7, "Metal")):
            for ab, r in ((0.55, 0.18), (0.72, 0.11)):
                path = [self.skin(x, ab * d)[i] for x in [seams[0]] + [k for k in self.kinks if seams[0] < k < seams[-1]]
                        + [seams[-1]]]
                pipe(t, path, r * d, material, 6, rounded=False)

    def windows(self, t, i, x, rng, size=1.0, lit=0.62):
        """A window band across facet i at station x."""
        s = size
        panel(t, self.skin, i, (x - 0.5 * s, x + 0.5 * s), (x - 0.5 * s, x + 0.5 * s), "Metal", 0.093, 0.907, 0.5 * s,
              -0.005, 0.1, 1, self.kinks)
        p = self.skin(x)
        count = max(int((p[(i + 1) % 8] - p[i]).length / (0.85 * s)), 2)
        for k in range(count):
            fa = 0.14 + 0.72 * k / count + 0.012
            fb = 0.14 + 0.72 * (k + 1) / count - 0.012
            material = "Window" if rng.random() < lit else "HullDark"
            panel(t, self.skin, i, (x - 0.14 * s, x + 0.14 * s), (x - 0.14 * s, x + 0.14 * s), material, fa, fb,
                  0.55 * s, -0.36 * s, 0.03, 1)

    def details(self, t, i, x0, x1, rng, count, rise=0.24, size=1.0):
        """Small fittings on the flat of facet i: hatches with hinges, grilles,
        bolted covers, boxes with cables, pipe runs."""
        m, width = self.facet(i, x0, x1)
        length = x1 - x0
        cell = 2.1 * size
        cols, rows = max(int(length / cell), 1), max(int(width * 0.8 / cell), 1)
        cells = [(a, b) for a in range(cols) for b in range(rows)]
        rng.shuffle(cells)
        for a, b in cells[:count]:
            u = (a + 0.5) * length / cols
            v = width * 0.1 + (b + 0.5) * width * 0.8 / rows
            fitting(t, m @ Matrix.Translation((u, v, rise)), rng, min(length / cols, width * 0.8 / rows) * 0.42, size)


def fitting(t, m, rng, half, size=1.0):
    """One small fitting in the plane of `m`, within +-half metres; reaches 0.5 m below
    the plane so that it never floats over a lower plate."""
    h = min(half, 1.2 * size)
    kind = rng.randrange(5)
    s = size
    if kind == 0:  # access hatch with hinges and handle
        plate(t, m, -h * 0.7, -h * 0.8, h * 0.7, h * 0.8, 0.07 * s, "Metal", 0.03, depth=0.5, corner=0.2 * h)
        plate(t, m, -h * 0.56, -h * 0.66, h * 0.56, h * 0.66, 0.11 * s, "Hull", 0.02, depth=0.0, corner=0.18 * h)
        for v in (-h * 0.4, h * 0.4):
            cylinder(t, m @ Vector((-h * 0.66, v - 0.16 * h, 0.12 * s)), m @ Vector((-h * 0.66, v + 0.16 * h, 0.12 * s)),
                     0.055 * s, "Metal", 6)
        pipe(t, [m @ Vector((h * 0.3, -h * 0.22, 0.08 * s)), m @ Vector((h * 0.3, -h * 0.18, 0.22 * s)),
                 m @ Vector((h * 0.3, h * 0.18, 0.22 * s)), m @ Vector((h * 0.3, h * 0.22, 0.08 * s))], 0.03 * s,
             "Metal", 5, rounded=False)
    elif kind == 1:  # vent grille
        plate(t, m, -h * 0.8, -h * 0.6, h * 0.8, h * 0.6, 0.06 * s, "HullDark", 0.03, depth=0.5)
        for k in range(6):
            u = -h * 0.62 + k * h * 0.25
            plate(t, m, u - h * 0.055, -h * 0.46, u + h * 0.055, h * 0.46, 0.13 * s, "Metal", 0.02, depth=-0.03)
    elif kind == 2:  # bolted cover
        plate(t, m, -h * 0.65, -h * 0.55, h * 0.65, h * 0.55, 0.1 * s, "HullDark" if rng.random() < 0.5 else "Hull", 0.04,
              depth=0.5, corner=0.25 * h)
        for u in (-h * 0.45, 0.0, h * 0.45):
            for v in (-h * 0.38, h * 0.38):
                geo.bolt(t, m, u, v, 0.11 * s, "Metal", 0.06 * s)
    elif kind == 3:  # box with cable
        plate(t, m, -h * 0.5, -h * 0.35, h * 0.2, h * 0.35, 0.3 * s, "Metal", 0.07, depth=0.5)
        plate(t, m, -h * 0.4, -h * 0.25, -h * 0.15, h * 0.25, 0.36 * s, "Accent", 0.02, depth=0.0)
        pipe(t, [m @ Vector((h * 0.2, 0, 0.16 * s)), m @ Vector((h * 0.55, 0, 0.14 * s)),
                 m @ Vector((h * 0.6, h * 0.6, 0.1 * s)), m @ Vector((h * 0.9, h * 0.62, -0.2))], 0.055 * s,
             "HullDark", 6)
    else:  # pipe run with clamps
        for k, v in enumerate((-h * 0.25, h * 0.05)):
            pipe(t, [m @ Vector((-h, v, -0.2)), m @ Vector((-h * 0.8, v, 0.15 * s)), m @ Vector((h * 0.8, v, 0.15 * s)),
                     m @ Vector((h, v, -0.2))], 0.075 * s, "Accent" if k and rng.random() < 0.4 else "Metal", 6)
        for u in (-h * 0.45, h * 0.45):
            plate(t, m, u - 0.09 * s, -h * 0.4, u + 0.09 * s, h * 0.2, 0.25 * s, "HullDark", 0.03, depth=0.5)


# ---------------------------------------------------------------- lettering

LETTERS = {
    "A": (4, ["0,0,1,5.75", "3,0,4,5.75", "0,6,4,7", "1.25,3,2.75,4"]),
    "B": (4, ["0,0,1,7", "1.25,6,3.4,7", "1.25,3,3.4,4", "1.25,0,3.4,1", "3,4.25,4,5.75", "3,1.25,4,2.75"]),
    "F": (4, ["0,0,1,7", "1.25,6,4,7", "1.25,3,3.4,4"]),
    "H": (4, ["0,0,1,7", "3,0,4,7", "1.2,3,2.8,4"]),
    "I": (3, ["0,6,3,7", "1,1.25,2,5.75", "0,0,3,1"]),
    "O": (4, ["0,0,1,7", "3,0,4,7", "1.2,6,2.8,7", "1.2,0,2.8,1"]),
    "W": (5, ["0,0,1,7", "4,0,5,7", "2,1.25,3,4.5", "1.2,0,1.8,1", "3.2,0,3.8,1"]),
    "N": (4, ["0,0,1,7", "3,0,4,7"]),
}
for _c, (_w, _s) in LETTERS.items():
    geo._STROKES.setdefault(_c, _s)
geo._DIAGONALS.setdefault("N", [[(1.1, 7), (2.2, 7), (2.9, 0), (1.8, 0)]])


def letter_width(c):
    return LETTERS[c][0] if c in LETTERS else (5 if c in "KT" else 4)


def words(t, m, text, u, v, height, material, thickness=0.06):
    """Like `geo.lettering`, with letters of their own widths."""
    s = height / 7.0
    for char in text:
        geo.lettering(t, m, char, u, v, height, material, thickness)
        u += (letter_width(char) + 1.3) * s


def words_width(text, height):
    return (sum(letter_width(c) + 1.3 for c in text) - 1.3) * height / 7.0


def name_plate(t, hull_, i, x0, text, height, rise, plate_material="Hull", ink="HullDark"):
    """Raised plate with the name on facet i, starting at station x0. On the +Y
    side (facets 0 and 7) the facet's frame runs top down, so plate and letters are
    turned by half a turn."""
    w = words_width(text, height) + height * 0.8
    m, width = hull_.facet(i, x0, x0 + w)
    if i in (0, 7):
        m = m @ Matrix.Translation((w, width, 0)) @ Matrix.Rotation(math.pi, 4, "Z")
    half = min(height * 0.85, width * 0.48)
    plate(t, m, 0.0, width / 2 - half, w, width / 2 + half, rise, plate_material, 0.1, depth=0.3, corner=height * 0.2)
    words(t, m @ Matrix.Translation((0, 0, rise)), text, height * 0.4, width / 2 - height / 2, height, ink, 0.05)


# ---------------------------------------------------------------- drive

def engine(t, ship, x, cy, cz, r, length, struts=8, fine=1.0):
    """A fusion drive: magnetic nozzle with exit plane at x, coil rings, struts and
    the reactor housing ahead of it (to x + length). Returns the front station."""
    shift = Matrix.Translation((0, cy, cz))
    bell = length * 0.62
    wall = [(x + 0.06 * r, r * 0.88), (x + bell * 0.22, r * 0.70), (x + bell * 0.5, r * 0.52),
            (x + bell * 0.8, r * 0.37), (x + bell, r * 0.31)]
    sides = max(int(48 * fine), 18)
    lean = fine < 0.5  # small drives: rounder parts with fewer faces, no chamfers
    across = 4 if lean else 6
    th = r * 0.04
    outer = [(px, pr + th) for px, pr in wall]
    lathe(t, outer + [(x + bell, 0.0), (x + bell - th * 2, 0.0), (x + bell - th * 2, r * 0.27)]
          + [(px, pr) for px, pr in reversed(wall[:-1])], sides, "Nozzle", shift, closed=True)
    lathe(t, [(x, r * 0.893), (x, r), (x + r * 0.07, r), (x + r * 0.15, r * 0.93), (x + r * 0.15, r * 0.81),
              (x + r * 0.05, r * 0.86)], sides, "HullDark", shift, closed=True)
    lathe(t, [(x + r * 0.077, r * 0.962), (x + r * 0.093, r * 0.984), (x + r * 0.127, r * 0.95),
              (x + r * 0.11, r * 0.933)], sides, "Glow", shift, closed=True)
    c = Vector((0, cy, cz))
    vanes = int(32 * fine)
    for k in range(vanes):
        w = k * 360 / vanes
        hull(t, [(px, y, z) for px, b, z in ((x + r * 0.08, r * 0.022, r * 0.94), (x + r * 0.08, r * 0.022, r * 0.99),
                                              (x + r * 0.155, r * 0.018, r * 0.9), (x + r * 0.155, r * 0.018, r * 0.935))
                 for y in (-b, b)], "Metal", frame_matrix(c, X, radial(w + 90), radial(w)))
    curve = [(x, r * 0.93)] + wall
    for f in (0.18, 0.5, 0.8):
        px = x + bell * f
        ring(t, px, geo.curve(curve, px) + th * 1.1, r * 0.016 + 0.03, "Metal", sides, across, shift)
    feeds = int(12 * fine)
    for k in range(feeds):
        w = k * 360 / feeds
        pipe(t, [c + pol(px, geo.curve(curve, px) + th * 1.2, w) for px in
                 (x + r * 0.2, x + bell * 0.25, x + bell * 0.6, x + bell)], r * 0.012 + 0.02,
             "Accent" if k % 4 == 0 else "Metal", 4 if lean else 6, rounded=False)
    for f, rr, b in ((0.42, 0.80, 0.13), (0.68, 0.66, 0.12), (0.93, 0.55, 0.11)):
        px, rr, b = x + bell * f, rr * r, b * r
        inner = geo.curve(curve, px) + th
        for dx in (-b / 2, b / 2 - b * 0.22):
            lathe(t, [(px + dx, rr - r * 0.09), (px + dx, rr - r * 0.02), (px + dx + b * 0.07, rr),
                      (px + dx + b * 0.15, rr), (px + dx + b * 0.22, rr - r * 0.02), (px + dx + b * 0.22, rr - r * 0.09)],
                  sides, "HullDark", shift, closed=True)
        for dx in (-b * 0.27, b * 0.27):
            for k, q in enumerate((rr - r * 0.025, rr - r * 0.06)[:1 if lean else 2]):
                ring(t, px + dx + k * 0.02, q, r * 0.017, "Metal", sides, across, shift)
        for k in range(8 if lean else 12):
            w = k * (45 if lean else 30) + 15
            box(t, (0, 0, 0), (b * 1.2, r * 0.045, r * 0.07), "HullDark", 0.0 if lean else r * 0.01,
                frame_matrix(c + pol(px, rr - r * 0.04, w), X, radial(w + 90), radial(w)))
        lathe(t, [(px - b * 0.09, rr - r * 0.08), (px - b * 0.09, rr - r * 0.012), (px + b * 0.09, rr - r * 0.012),
                  (px + b * 0.09, rr - r * 0.08)], sides, "Glow", shift, closed=True)
        for k in range(6):
            w = k * 60
            depth = max(rr - r * 0.05 - inner, r * 0.06)
            box(t, (0, 0, 0), (b * 0.8, r * 0.07, depth), "Metal", 0.0 if lean else r * 0.01,
                frame_matrix(c + pol(px, (rr - r * 0.05 + inner) / 2, w), X, radial(w + 90), radial(w)))
    for k in range(struts):
        w = 22.5 + k * 360 / struts
        m = frame_matrix(c, X, radial(w), X.cross(radial(w)))
        shape = [(x + r * 0.03, r * 0.93), (x + r * 0.11, r * 0.995), (x + bell * 0.6, r * 0.76),
                 (x + bell * 1.12, r * 0.6), (x + bell * 1.14, r * 0.45), (x + bell * 0.6, r * 0.62)]
        for part in (shape[:3] + [shape[5]], shape[2:]):
            hull(t, [(px, pr, z) for px, pr in part for z in (-r * 0.028, r * 0.028)], "Hull", m)
    # reactor housing
    a, b_ = x + bell - r * 0.02, x + length
    d = b_ - a
    prof = [(a, 0.0), (a, r * 0.38), (a + d * 0.16, r * 0.5), (a + d * 0.72, r * 0.5), (a + d * 0.9, r * 0.4),
            (b_, r * 0.4), (b_, 0.0)]
    lathe(t, prof, 8, "HullDark", shift, math.pi / 8)

    def skin(px):
        return [p + c for p in polygon(px, geo.curve([(a, r * 0.42), (a + d * 0.16, r * 0.535),
                                                      (a + d * 0.72, r * 0.535), (a + d * 0.9, r * 0.43)], px), 8, 22.5)]

    for i in range(8):
        panel(t, skin, i, (a + d * 0.08, a + d * 0.8), (a + d * 0.18, a + d * 0.86), "Hull" if i % 2 else "Metal", 0.08,
              0.92, r * 0.012, r * 0.07, r * 0.015, kinks=(a + d * 0.16, a + d * 0.72))
    for k in range(8):
        w = k * 45
        pipe(t, [c + pol(a + d * 0.9, r * 0.4, w), c + pol(a + d * 0.8, r * 0.62, w), c + pol(a + d * 0.2, r * 0.63, w),
                 c + pol(a + d * 0.04, r * 0.4, w)], r * 0.024, "Accent" if k % 4 == 0 else "Metal", 5 if lean else 8)
    for f, rr in ((0.22, 0.52), (0.45, 0.54), (0.68, 0.52)):
        ring(t, a + d * f, r * rr, r * 0.022, "HullDark", sides, across + 2, shift)
    ship.nozzles.append((Vector((x, cy, cz)), r))
    return b_


def radiator_drum(t, x0, x1, r_in, r_out, fins=6, cy=0.0, cz=0.0, sectors=8):
    """A compact heat radiator: short annular plates around the drive shaft."""
    c = (cy, cz)
    shift = Matrix.Translation((0, cy, cz))
    cylinder(t, (x0 - 0.2, cy, cz), (x1 + 0.2, cy, cz), r_in, "HullDark", 16, 0.05)
    half = 180 / sectors - 180 / sectors * 0.12
    for k in range(fins):
        x = x0 + (x1 - x0) * k / (fins - 1)
        for s in range(sectors):
            w = s * 360 / sectors
            arc_shell(t, [x - 0.05, x + 0.05], lambda x: r_out, lambda x: r_in - 0.05,
                      [w - half, w - half / 2, w, w + half / 2, w + half], "Radiator", c)
    for s in range(sectors):
        w = s * 360 / sectors + 180 / sectors
        base = Vector((0, cy, cz))
        cylinder(t, base + pol(x0 - 0.3, r_out * 0.86, w), base + pol(x1 + 0.3, r_out * 0.86, w), r_out * 0.028 + 0.03,
                 "RadiatorPipe", 6)
        for x in (x0 - 0.25, x1 + 0.25):
            cylinder(t, base + pol(x, r_in - 0.1, w), base + pol(x, r_out * 0.88, w), r_out * 0.022 + 0.02, "Metal", 6)
    for x in (x0 + (x1 - x0) * 0.1, x1 - (x1 - x0) * 0.1):
        ring(t, x, r_in + 0.12, 0.09, "Glow", 32, 6, shift)


def shield(t, x, radius, cy=0.0, cz=0.0, sides=8, thick=2.0, phase=22.5):
    """Shadow shield: a faceted disc between x (aft face) and x + thick, with
    segment plates on the front and tiles and coolant channels on the back."""
    c = Vector((0, cy, cz))
    shift = Matrix.Translation(c)
    lathe(t, [(x, 0.0), (x, radius * 0.9), (x + thick * 0.3, radius), (x + thick * 0.5, radius),
              (x + thick * 0.8, radius * 0.75), (x + thick, radius * 0.4), (x + thick, 0.0)], sides, "HullDark", shift,
          math.radians(phase))

    def skin(px):
        return [p + c for p in polygon(px, geo.curve([(x + thick * 0.5, radius), (x + thick * 0.8, radius * 0.75),
                                                      (x + thick, radius * 0.4)], px), sides, phase)]

    for i in range(sides):
        panel(t, skin, i, (x + thick * 0.53, x + thick * 0.76), (x + thick * 0.53, x + thick * 0.76),
              "Metal" if i % 3 == 0 else "Hull", 0.06, 0.94, 0.12, 0.25, 0.06, 2)
        panel(t, skin, i, (x + thick * 0.82, x + thick * 0.97), (x + thick * 0.82, x + thick * 0.97),
              "HullDark" if i % 3 else "Accent", 0.1, 0.9, 0.11, 0.25, 0.05, 2)
    half = math.tan(math.pi / sides)
    for i in range(sides):
        w = phase + 180 / sides + i * 360 / sides
        m = frame_matrix(c, X, radial(w + 90), radial(w))
        for r0, r1, d, material in ((0.40, 0.60, 0.22, "Metal" if i % 3 == 1 else "HullDark"),
                                    (0.64, 0.84, 0.28, "HullDark" if i % 3 else "Metal")):
            hull(t, [(px, s * (radius * q * half - 0.18), radius * q) for px in (x + 0.1, x - d) for q in (r0, r1)
                     for s in (-1, 1)], material, m)
        g = phase + i * 360 / sides
        cylinder(t, c + pol(x - 0.2, radius * 0.3, g), c + pol(x - 0.2, radius * 0.86, g), 0.15, "Metal", 8)
        for r in (0.62, 0.86):
            cylinder(t, c + pol(x - 0.4, radius * r, g), c + pol(x + 0.1, radius * r, g), 0.3,
                     "Accent" if i % 4 == 0 and r < 0.7 else "HullDark", 10, 0.06)


# ---------------------------------------------------------------- tanks

def tank(t, x0, x1, cy, cz, r, bands=3, colour="Tank"):
    """A pressure tank along the ship with domed ends, hoops and fittings."""
    shift = Matrix.Translation((0, cy, cz))
    length = x1 - x0
    d = min(r * 0.8, length * 0.3)
    prof = [(x0, 0.0), (x0, r * 0.55), (x0 + d * 0.25, r * 0.8), (x0 + d * 0.6, r * 0.95), (x0 + d, r), (x1 - d, r),
            (x1 - d * 0.6, r * 0.95), (x1 - d * 0.25, r * 0.8), (x1, r * 0.55), (x1, 0.0)]
    lathe(t, prof, 24, colour, shift)
    for k in range(bands):
        x = x0 + d + (length - 2 * d) * k / max(bands - 1, 1)
        geo.band(t, x - 0.12, x + 0.12, r - 0.08, r + 0.09, "Metal", 24, shift)
    for x, s in ((x0, -1), (x1, 1)):
        p = Vector((x, cy, cz))
        cylinder(t, p - X * s * 0.2, p + X * s * 0.35, r * 0.36, "Metal", 16, 0.08)
        cylinder(t, p, p + X * s * 0.65, r * 0.18, "HullDark", 12, 0.06)
        ring(t, x + s * 0.3, r * 0.28, 0.07, "Accent", 24, 6, shift)
        for i in range(8):
            q = p + X * s * 0.28 + radial(i * 45) * r * 0.29
            cylinder(t, q, q + X * s * 0.18, 0.07, "HullDark", 6)


# ---------------------------------------------------------------- folding arrays

def box_depth(a):
    """Height of the stowage box above its underside, m."""
    return fold.Y0 + a["n"] * a["gap"] + 0.25


def array_meshes(a):
    """{role: Shells} of the moving parts, in their node frames as in
    `tools/ship/arrays.py`: X along the ship, Z outwards along the mast, -Y the
    cell side. "Panel" is one half of a pair."""
    n, h, inner, outer, m, gap = a["n"], a["h"], a["a"], a["b"], a["mast"], a["gap"]
    bx, by, depth = outer + 0.32, h / 2 + 0.25, box_depth(a)
    pitch = h * math.cos(fold.FOLD_OUT) + gap

    def stowage(t):
        box(t, (0, 0, 0.075), (2 * bx, 2 * by, 0.13), "HullDark")
        for s in (-1, 1):
            box(t, (0, s * (by - 0.055), (0.1 + depth) / 2), (2 * bx - 0.05, 0.09, depth - 0.1), "Hull")
            box(t, (s * (bx - 0.06), 0, (0.09 + depth) / 2), (0.1, 2 * by - 0.13, depth - 0.1), "Hull")
            box(t, (0, s * (by + 0.012), depth * 0.8), (2 * bx - 0.4, 0.05, 0.14), "Accent")
            pipe(t, [(-bx + 0.4, s * (by + 0.06), depth * 0.3), (bx - 0.4, s * (by + 0.06), depth * 0.3)], 0.055, "Metal")
            for q in (-0.92, -0.33, 0.33, 0.92):
                box(t, (q * bx, s * by, depth * 0.5), (0.22, 0.1, depth * 0.9), "HullDark")
                cylinder(t, (q * bx * 0.8 - 0.2, s * by, depth + 0.06), (q * bx * 0.8 + 0.2, s * by, depth + 0.06), 0.06,
                         "Metal", 6)
        # the spindle in the bore; a lifting box stands on it like on a ram
        cylinder(t, (0, 0, -0.24 - a["lift"]), (0, 0, 0.05), min(0.5, by * 0.5), "Metal", 16)
        if a["lift"]:
            for z in (-0.3, -a["lift"] * 0.5, -a["lift"]):
                cylinder(t, (0, 0, z - 0.05), (0, 0, z + 0.05), min(0.5, by * 0.5) + 0.025, "HullDark", 16)

    def lid(side):
        def make(t):
            reach = by - 0.018
            box(t, (0, side * (0.07 + reach) / 2, 0), (2 * bx, reach - 0.07, 0.066), "HullDark" if side > 0 else "Hull", 0.02)
            for q in (-0.7, 0.0, 0.7):
                cylinder(t, (q * bx - bx * 0.14, 0, 0), (q * bx + bx * 0.14, 0, 0), 0.046, "Metal", 6)
                box(t, (q * bx, side * reach / 2, 0.044), (0.16, reach - 0.2, 0.035), "Metal")
            box(t, (0, side * (reach - 0.13), 0.03), (2 * bx - 0.4, 0.12, 0.02), "Accent")
        return make

    def mast(t):
        length = n * pitch
        for sx in (-1, 1):
            for sy in (-1, 1):
                cylinder(t, (sx * m, sy * m, 0), (sx * m, sy * m, length), 0.04 + m * 0.02, "Metal", 6)
        for j in range(n):
            z0, z1 = j * pitch + 0.09, (j + 1) * pitch - 0.05
            for s in (-1, 1):
                cylinder(t, (-m, s * m, z0), (m, s * m, z0), 0.028, "Hull", 4)
                p, q = (-m, m) if j % 2 else (m, -m)
                cylinder(t, (p, s * m, z0 + 0.04), (q, s * m, z1), 0.02, "Metal", 4)
        for s in (-1, 1):
            cylinder(t, (s * (outer + 0.1), 0, 0), (s * (outer + 0.1), 0, length), 0.02, "Metal", 4)

    def end_bar(t):
        box(t, (0, 0, 0.092), (2 * outer + 0.33, 0.54, 0.176), "Accent", 0.05)
        box(t, (0, 0, 0.11), (0.72, 0.72, 0.15), "HullDark", 0.05)
        for s in (-1, 1):
            box(t, (s * (outer + 0.1), 0, 0.1), (0.16, 0.66, 0.15), "HullDark")
            box(t, (s * outer * 0.5, 0, 0.185), (outer * 0.42, 0.2, 0.025), "HullDark")
            box(t, (s * (outer + 0.1), s * 0.2, 0.19), (0.11, 0.11, 0.05), "Window")

    def panel_half(t):
        half = h / 2
        mid = (inner + outer) / 2
        box(t, (mid, 0, 0), (outer - inner - 0.1, 0.024, h - 0.1), "HullDark")
        arrays.frame(t, (inner, outer, -half + 0.004, half - 0.004),
                     (inner + 0.066, outer - 0.066, -half + 0.07, half - 0.07), 0.022)
        box(t, (mid, 0, 0), (0.066, 0.044, h - 0.02), "Hull")
        for z, at in ((-half, 0.27), (half, 0.73)):
            x = inner + (outer - inner) * at
            cylinder(t, (x - (outer - inner) * 0.13, 0, z), (x + (outer - inner) * 0.13, 0, z), 0.03, "Metal", 4)

    result = {}
    for role, make in (("Box", stowage), ("DoorA", lid(1)), ("DoorB", lid(-1)), ("Mast", mast), ("Bar", end_bar),
                       ("Panel", panel_half)):
        t = Shells("Array" + role)
        make(t)
        result[role] = t
    return result


def turntable(t, angle, station, root, height, by, radius=None):
    """The fixed ring under an array box: from `root - height` up to just below the
    box, with a bore for the spindle."""
    bore = min(0.5, by * 0.5) + 0.04
    outer = radius or bore + 0.45
    m = frame_matrix(pol(station, 0.0, angle), radial(angle), X, radial(angle).cross(X))
    top = root - 0.02
    lathe(t, [(root - height, bore), (root - height, outer), (top - 0.1, outer), (top, outer - 0.1), (top, bore)], 20,
          "Metal", m, closed=True)
    lathe(t, [(top - 0.2, outer - 0.02), (top - 0.2, outer + 0.08), (top - 0.12, outer + 0.08), (top - 0.12, outer - 0.02)],
          20, "HullDark", m, closed=True)
