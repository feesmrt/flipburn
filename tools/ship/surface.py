"""Procedural surfaces of the Kestrel and the baking into the two atlases.

Every pattern is computed from the world position in metres (nose +X, up +Z,
starboard -Y), so it is continuous across UV seams. Nothing comes from foreign
textures. Cycles node trees are built with the small wrapper `W`/`Tree`, then
baked into colour, normal, ORM (occlusion, roughness, metal) and emission images.

The pass keys "farbe", "normal", "orm" and "leuchten" (colour, normal, ORM,
emission) stay German: they are the suffixes of the image names inside
kestrel.glb.
"""
import math
import os
import time

import bpy
import numpy as np
from mathutils import Vector
from mathutils.bvhtree import BVHTree

import atlas
import thrusters
import geo

PI = math.pi


# ---------------------------------------------------------------- nodes

class W:
    """One output in a material tree; the arithmetic operators create nodes."""

    def __init__(self, tree, source):
        self.b, self.q = tree, source

    def _m(self, op, *other):
        """Math node `op` with this output and `others` (outputs or constants) as inputs."""
        k = self.b.nodes.new("ShaderNodeMath")
        k.operation = op
        for i, a in enumerate((self,) + other):
            set_input(self.b, k.inputs[i], a)
        return W(self.b, k.outputs[0])

    def __add__(s, o): return s._m("ADD", o)
    def __radd__(s, o): return s._m("ADD", o)
    def __sub__(s, o): return s._m("SUBTRACT", o)
    def __rsub__(s, o): return W(s.b, value(s.b, o))._m("SUBTRACT", s)
    def __mul__(s, o): return s._m("MULTIPLY", o)
    def __rmul__(s, o): return s._m("MULTIPLY", o)
    def __truediv__(s, o): return s._m("DIVIDE", o)
    def __neg__(s): return s._m("MULTIPLY", -1.0)
    def __abs__(s): return s._m("ABSOLUTE")
    def floor(s): return s._m("FLOOR")
    def fract(s): return s._m("FRACT")
    def min(s, o): return s._m("MINIMUM", o)
    def max(s, o): return s._m("MAXIMUM", o)
    def power(s, o): return s._m("POWER", o)
    def sqrt(s): return s._m("SQRT")
    def greater(s, o): return s._m("GREATER_THAN", o)
    def less(s, o): return s._m("LESS_THAN", o)

    def smoothstep(s, a, b):
        """Smooth transition 0 -> 1 between a and b (also falling, if a > b)."""
        k = s.b.nodes.new("ShaderNodeMapRange")
        k.interpolation_type = "SMOOTHSTEP"
        if a > b:
            a, b, v, w = b, a, 1.0, 0.0
        else:
            v, w = 0.0, 1.0
        set_input(s.b, k.inputs["Value"], s)
        k.inputs["From Min"].default_value = a
        k.inputs["From Max"].default_value = b
        k.inputs["To Min"].default_value = v
        k.inputs["To Max"].default_value = w
        return W(s.b, k.outputs["Result"])


def value(tree, x):
    """Output socket of a new constant value node."""
    k = tree.nodes.new("ShaderNodeValue")
    k.outputs[0].default_value = x
    return k.outputs[0]


def set_input(tree, socket, a):
    """Link an output to the socket, or set it to the constant."""
    if isinstance(a, W):
        tree.links.new(a.q, socket)
    else:
        socket.default_value = a


class Tree:
    """Node tree of one material with the common inputs: position, normals, x/y/z, radius and angle about the X axis."""
    def __init__(self, material):
        material.use_nodes = True
        self.b = material.node_tree
        self.b.nodes.clear()
        g = self.node("ShaderNodeNewGeometry")
        self.positions = W(self.b, g.outputs["Position"])
        self.normal = W(self.b, g.outputs["Normal"])
        self.face_normal = W(self.b, g.outputs["True Normal"])
        self.x, self.y, self.z = self.split(self.positions)
        self.nx, self.ny, self.nz = self.split(self.face_normal)
        self.radius = (self.y * self.y + self.z * self.z).sqrt()
        self.angles = self.z._m("ARCTAN2", self.y)

    def node(self, kind):
        """New node of the given type."""
        return self.b.nodes.new(kind)

    def split(self, v):
        """Separate a vector into x, y, z."""
        k = self.node("ShaderNodeSeparateXYZ")
        set_input(self.b, k.inputs[0], v)
        return [W(self.b, o) for o in k.outputs]

    def vector(self, x, y, z):
        """Combine three outputs or constants into a vector."""
        k = self.node("ShaderNodeCombineXYZ")
        for i, a in enumerate((x, y, z)):
            set_input(self.b, k.inputs[i], a)
        return W(self.b, k.outputs[0])

    def dot(self, a, b):
        """Dot product of two vectors."""
        k = self.node("ShaderNodeVectorMath")
        k.operation = "DOT_PRODUCT"
        for i, v in enumerate((a, b)):
            set_input(self.b, k.inputs[i], v)
        return W(self.b, k.outputs["Value"])

    def noise(self, scale, stretch=(1, 1, 1), detail=2, shift=0.0):
        """Noise of the world position, optionally stretched per axis and shifted along x."""
        k = self.node("ShaderNodeTexNoise")
        set_input(self.b, k.inputs["Vector"], self.vector(self.x * stretch[0] + shift, self.y * stretch[1],
                                                     self.z * stretch[2]))
        k.inputs["Scale"].default_value = scale
        k.inputs["Detail"].default_value = detail
        return W(self.b, k.outputs["Fac"])

    def noise_at(self, x, y, z=0.0, detail=2):
        """Noise in coordinates of one's own (stretched or rotated)."""
        k = self.node("ShaderNodeTexNoise")
        set_input(self.b, k.inputs["Vector"], self.vector(x, y, z))
        k.inputs["Scale"].default_value = 1.0
        k.inputs["Detail"].default_value = detail
        return W(self.b, k.outputs["Fac"])

    def rng(self, a, b, c=0.0):
        """White noise 0..1 that depends only on (a, b, c)."""
        k = self.node("ShaderNodeTexWhiteNoise")
        set_input(self.b, k.inputs["Vector"], self.vector(a, b, c))
        return W(self.b, k.outputs["Value"])

    def attribute(self, name):
        """Value of a mesh attribute."""
        k = self.node("ShaderNodeAttribute")
        k.attribute_name = name
        return W(self.b, k.outputs["Fac"])

    def colour(self, rgb):
        """Constant RGB colour."""
        k = self.node("ShaderNodeRGB")
        k.outputs[0].default_value = (*rgb, 1)
        return W(self.b, k.outputs[0])

    def mix(self, a, b, f):
        """Colour mix; a, b as triples or outputs."""
        k = self.node("ShaderNodeMix")
        k.data_type = "RGBA"
        set_input(self.b, k.inputs[0], f)
        for socket, c in ((k.inputs[6], a), (k.inputs[7], b)):
            set_input(self.b, socket, (*c, 1) if isinstance(c, tuple) else c)
        return W(self.b, k.outputs[2])

    def scale_colour(self, colour, f):
        """Colour times the factor `f`."""
        k = self.node("ShaderNodeVectorMath")
        k.operation = "SCALE"
        set_input(self.b, k.inputs[0], colour)
        set_input(self.b, k.inputs["Scale"], f)
        return W(self.b, k.outputs["Vector"])

    def ao(self, distance):
        """Ambient occlusion within `distance` metres, 1 = open."""
        k = self.node("ShaderNodeAmbientOcclusion")
        k.samples = 16
        k.inputs["Distance"].default_value = distance
        return W(self.b, k.outputs["AO"])

    def edge(self, radius):
        """Rounded normal and a measure of how far it deviates from the geometric one."""
        k = self.node("ShaderNodeBevel")
        k.samples = 6
        k.inputs["Radius"].default_value = radius
        rounded_path = W(self.b, k.outputs["Normal"])
        return rounded_path, 1.0 - self.dot(rounded_path, self.normal)


# ---------------------------------------------------------------- patterns

def box_coords(m):
    """Two dimensional coordinates depending on the direction the face looks: (u, v, axis)."""
    end_on = abs(m.nx).greater(0.75)
    side = abs(m.ny).greater(abs(m.nz))
    u = m.x + (m.y - m.x) * end_on
    v_across = m.y + (m.z - m.y) * side
    v = v_across + (m.z - v_across) * end_on
    axis = end_on * 2.0 + side * (1.0 - end_on)
    return u, v, axis


def plate_seams(m, width, height, salt, bolt=True):
    """Plate grid: (seam 0..1, rivet 0..1, random per plate, position in the plate)."""
    u, v, axis = box_coords(m)
    row = (v / height).floor()
    u = u + m.rng(row, axis, salt) * width * 3.0
    column = (u / width).floor()
    # only some of the joints are open: plates get different lengths. The even
    # joints always are, so a plate is at most two grid cells long and the tone
    # never changes without a seam.
    def open_at(k):
        """1 if the joint k of this row is an open seam."""
        even = 1.0 - (k * 0.5).fract().greater(0.25)
        return even.max(m.rng(k, row, salt + 8.1).greater(0.85))

    visible = open_at((u / width + 0.5).floor())
    du = (u / width).fract()
    dv = (v / height).fract()
    du = du.min(1.0 - du) * width + (1.0 - visible) * 10.0
    dv = dv.min(1.0 - dv) * height
    line = du.min(dv).smoothstep(0.04, 0.016)
    facet = column - (1.0 - open_at(column))
    cell = m.rng(facet, row, axis * 7.0 + salt)
    # distance to the seam towards the bow: the streaks run aft from there
    layout = {"du": du, "dv": dv, "aft": (1.0 - (u / width).fract()) * width,
            "next_open": open_at(column + 1.0)}
    if not bolt:
        return line, None, cell, layout

    def dot_row(along_, across, distance=0.42):
        """Rivet dots spaced along one seam, at a fixed distance from it."""
        a = ((along_ / distance).fract() - 0.5) * distance
        b = across - 0.15
        return (a * a + b * b).sqrt().smoothstep(0.062, 0.028)

    n = dot_row(u, dv).max(dot_row(v, du))
    n = n * m.rng(column, row, salt + 3.3).greater(0.62)
    return line, n, cell, layout


# ---------------------------------------------------------------- wear

def turned(m, lot):
    """Surface coordinates, turned differently for each plate: marks never all run
    the same way."""
    u, v, _ = box_coords(m)
    w = (m.rng(lot * 77.0, 4.0) - 0.5) * 2.4
    c, s = w._m("COSINE"), w._m("SINE")
    return u * c + v * s, v * c - u * s


def scratches(m, a, b, salt, width=0.011, share=0.58):
    """Long thin lines along a (contour lines of a stretched noise), only in patches. 0..1"""
    n = m.noise_at(a * 0.55, b * 2.6, salt, detail=2)
    line = abs(n - 0.5).smoothstep(width, width * 0.35)
    patch = m.noise_at(a * 0.6, b * 0.9, salt + 13.0, detail=3).smoothstep(share, share + 0.08)
    return line * patch


def smears(m, a, b, salt):
    """Broad wipe marks, -0.5 .. 0.5."""
    return m.noise_at(a * 0.45, b * 1.2, salt, detail=5) - 0.5


def distance(m, pos, extent=(1.0, 1.0, 1.0)):
    """Elliptic distance to `pos`, each axis divided by its extent."""
    a, b, c = ((k - o) / s for k, o, s in zip((m.x, m.y, m.z), pos, extent))
    return (a * a + b * b + c * c).sqrt()


# exits of the thrusters
NOZZLE_EXITS = [tuple(d["pos"]) for d in thrusters.table()]


def exit_distance(m):
    """Distance to the nearest thruster exit, capped at 9 m."""
    reach = constant(m, 9.0)
    for pos in NOZZLE_EXITS:
        reach = reach.min(distance(m, pos))
    return reach


def thruster_soot(m):
    """(soot 0..1, yellow brown rim 0..1) around the thruster exits."""
    reach = exit_distance(m)
    streaks = m.noise_at(m.x * 1.1, m.y * 1.5, m.z * 1.5, detail=3)
    reach = reach + (streaks - 0.5) * 1.1
    return reach.smoothstep(1.7, 0.8), reach.smoothstep(2.1, 1.5) * reach.smoothstep(1.0, 1.6)


def airlock_zone(m):
    """1 around docking ring and hatch (hull.airlock)."""
    return distance(m, (27.0, -8.0, 0.2), (1.0, 3.0, 1.0)).smoothstep(4.6, 3.2)


def stern_soot(m):
    """Soot increasing towards the stern, in plumes along the thrust axis."""
    plume = m.noise_at(m.x * 0.11, m.y * 0.75, m.z * 0.75, detail=4).smoothstep(0.42, 0.68)
    blotches = m.noise(0.32, detail=4, shift=57.0).smoothstep(0.38, 0.66)
    reach = m.x.smoothstep(8.0, -42.0)
    return (reach * (plume * 0.75 + blotches * 0.55)).min(1.0)


def heat(m):
    """Heat marks on nozzle and back of the shield: 0 = cold."""
    nozzle = m.x.smoothstep(-38.0, -48.0) * m.radius.smoothstep(9.5, 7.0)
    shield = m.x.smoothstep(-34.2, -34.8) * m.radius.smoothstep(10.5, 3.0)
    mouth = m.x.smoothstep(-47.5, -49.8)
    streaks = m.noise(1.0, (0.12, 0.55, 0.55), 3, 31.0).smoothstep(0.4, 0.68)
    return (nozzle.max(shield) * (0.35 + 0.65 * streaks) + mouth * 0.4).min(1.0)


def outputs(m, colour, roughness, metalness, height, rounded_path, light=None, ao=None):
    """Collect the outputs that are baked, and wire bump and normal into a BSDF."""
    if ao is None:
        ao = m.ao(2.5)
    orm = m.vector(0.28 + 0.72 * ao, roughness, metalness)
    bsdf = m.node("ShaderNodeBsdfPrincipled")
    bump = m.node("ShaderNodeBump")
    bump.inputs["Strength"].default_value = 1.0
    bump.inputs["Distance"].default_value = 1.0
    set_input(m.b, bump.inputs["Height"], height)
    if rounded_path is not None:
        set_input(m.b, bump.inputs["Normal"], rounded_path)
    m.b.links.new(bump.outputs["Normal"], bsdf.inputs["Normal"])
    out = m.node("ShaderNodeOutputMaterial")
    emission = m.node("ShaderNodeEmission")
    target = m.node("ShaderNodeTexImage")
    m.b.nodes.active = target
    return {"m": m, "out": out, "bsdf": bsdf, "emission": emission, "target": target, "farbe": colour, "orm": orm,
            "leuchten": light if light is not None else m.colour((0, 0, 0))}


# ---------------------------------------------------------------- materials

PAINTS = {
    "Hull": ((0.58, 0.555, 0.505), 0.43, 1),
    "HullDark": ((0.050, 0.054, 0.064), 0.45, 2),
    "Accent": ((0.56, 0.27, 0.028), 0.41, 3),
}


def paint(material, name):
    """Painted sheet metal: each plate with its own tone and gloss (some replaced),
    scratches and wipe marks, wear down to the metal, dirt and streaks running aft,
    soot at thrusters and stern, slightly buckled sheets."""
    m = Tree(material)
    base, base_roughness, salt = PAINTS[name]
    line, rivet, cell, layout = plate_seams(m, 3.4, 2.3, salt)
    # pipes and struts get no plate seams
    flat = m.attribute("shell_width").smoothstep(1.0, 1.4)
    line, rivet = line * flat, rivet * flat
    shell = m.attribute("shell_random")
    lot = m.rng(shell * 57.0, cell * 31.0, salt)
    lot2 = m.rng(shell * 23.0, cell * 43.0, salt + 5.0)
    fresh = m.rng(shell * 13.0, cell * 71.0, salt + 9.0).greater(0.91)
    wear = 1.0 - fresh * 0.85  # how strongly wear shows

    # tone per plate: light, warm or cool
    colour = m.mix(base, (base[0] * 1.05, base[1] * 0.99, base[2] * 0.87), lot.smoothstep(0.45, 1.0))
    colour = m.mix(colour, (base[0] * 0.91, base[1] * 0.96, base[2] * 1.04), lot.smoothstep(0.4, 0.0))
    colour = m.scale_colour(colour, 1.0 + (shell - 0.5) * 0.16 + (lot2 - 0.5) * 0.14)
    spare = {"Hull": (0.45, 0.47, 0.465), "HullDark": (0.085, 0.092, 0.10), "Accent": (0.62, 0.33, 0.035)}[name]
    colour = m.mix(colour, spare, fresh)
    cloud = m.noise(0.55, detail=4, shift=salt * 7.0)
    colour = m.scale_colour(colour, 1.0 + (cloud - 0.5) * 0.09 * wear)

    # gloss: per plate, wipe marks, matte (chalked) patches, scratches
    pa, pb = turned(m, lot)
    smear = smears(m, pa, pb, salt * 3.1)
    matte = (m.noise(0.42, detail=5, shift=salt * 11.0).smoothstep(0.55, 0.64) * wear)
    scratch = scratches(m, pa, pb, salt * 5.7)
    across = scratches(m, pb, pa, salt * 9.3, 0.008, 0.63)
    scratch = (scratch.max(across) * wear)
    calm = 0.6 if name == "HullDark" else 1.0  # cloudiness stands out more on dark paint
    roughness = base_roughness + (lot2 - 0.5) * 0.22 - fresh * 0.12 + (smear * 0.18 * wear + matte * 0.18) * calm
    roughness = roughness + (m.noise(2.2, detail=3, shift=8.0) - 0.5) * 0.12 - scratch * 0.14
    # part metallic gloss: effect paint, dull where matte
    # otherwise dark plates mirror like wet glass
    base_metal = 0.07 if name == "HullDark" else 0.17
    metalness = base_metal + (lot - 0.5) * 0.08 + fresh * 0.06 - matte * 0.08
    colour = m.mix(colour, (base[0] * 0.5 + 0.22, base[1] * 0.5 + 0.21, base[2] * 0.5 + 0.20), matte * 0.14)
    bare = (0.22, 0.22, 0.215) if name == "HullDark" else (0.56, 0.55, 0.52)
    colour = m.mix(colour, bare, scratch * 0.35)
    metalness = metalness + scratch * 0.25

    # dirt in corners and seams, with a fringe beside the seam
    ao_near = m.ao(0.7)
    grain = m.noise(1.6, detail=4)
    dirt = (1.0 - ao_near).smoothstep(0.18, 0.8) * (0.3 + 0.7 * grain.smoothstep(0.36, 0.64))
    halo = (layout["du"].min(layout["dv"]).smoothstep(0.22, 0.02) * m.noise(0.9, detail=3, shift=29.0).smoothstep(0.44, 0.64)
           * flat * wear)
    dirt = dirt.max(halo * 0.5)
    # streaks: from the seam towards the bow running aft, the thrust drags them there
    thread = m.noise_at(m.x * 0.16, m.y * 3.1, m.z * 3.1, detail=3).smoothstep(0.52, 0.68)
    long_ = m.noise_at(m.y * 1.3, m.z * 1.3, salt * 2.0, detail=1)
    runs = (thread * (layout["aft"] + (0.6 - long_) * 3.0).smoothstep(2.3, 0.0) * layout["next_open"]
               * abs(m.nx).less(0.6) * flat * wear)
    # and aft below the airlock
    plume = (thread * m.x.smoothstep(14.0, 24.5) * m.x.less(24.5) * m.y.less(-5.0)
             * abs(m.z - 0.2).smoothstep(4.2, 2.0))
    runs = runs.max(plume)
    colour = m.mix(colour, (0.075, 0.056, 0.038) if name != "HullDark" else (0.15, 0.13, 0.10), runs * 0.55)
    colour = m.mix(colour, (0.060, 0.047, 0.032), dirt * 0.55)
    colour = m.mix(colour, (0.012, 0.011, 0.010), line * 0.75)
    roughness = roughness + dirt * 0.24 + runs * 0.16
    metalness = metalness * (1.0 - dirt.max(runs * 0.6))

    # wear: a rim of primer, bare metal inside
    rounded_path, _ = m.edge(0.06)
    _, edge = m.edge(0.17)
    breakup = m.noise(3.2, detail=5, shift=2.0)
    zone = airlock_zone(m)
    spot = m.noise(0.6, detail=2, shift=19.0).smoothstep(0.40, 0.56).max(zone * 0.6)
    exposed = ao_near.smoothstep(0.42, 0.72)
    extent = edge + (breakup - 0.5) * 0.30 + zone * 0.015
    primer = extent.smoothstep(0.035, 0.075) * exposed * spot * wear
    wear_through = extent.smoothstep(0.085, 0.115) * exposed * spot * wear
    # single chips, more frequent at seams and around the airlock
    chips = (m.noise(4.2, detail=4, shift=43.0).smoothstep(0.655, 0.685)
                * m.noise(0.45, shift=3.0).smoothstep(0.50, 0.64)
                * (0.2 + halo * 2.0 + line + zone).min(1.0) * wear)
    primer = primer.max((chips * 3.0).min(1.0))
    wear_through = wear_through.max(chips)
    # grinding marks around the docking ring
    ring = distance(m, (27.0, -8.0, 0.2), (1.0, 40.0, 1.0))
    angles = (m.z - 0.2)._m("ARCTAN2", m.x - 27.0)
    grinding = (abs(m.noise_at(angles * 1.6, ring * 5.0, 3.0, detail=2) - 0.5).smoothstep(0.05, 0.01)
               * m.noise(0.7, detail=2, shift=66.0).smoothstep(0.45, 0.6) * zone)
    wear_through = wear_through.max(grinding)
    colour = m.mix(colour, (0.19, 0.115, 0.075), primer * 0.85)
    colour = m.mix(colour, (0.52, 0.50, 0.47), wear_through)
    roughness = roughness + primer * 0.12 - wear_through * (0.14 + primer * 0.12)
    metalness = (metalness * (1.0 - primer)).max(wear_through)

    # thrusters and stern
    soot, rim = thruster_soot(m)
    colour = m.mix(colour, (0.20, 0.13, 0.065), rim * 0.30)
    colour = m.mix(colour, (0.040, 0.032, 0.026), soot * 0.62)
    stern = stern_soot(m)
    colour = m.mix(colour, (0.040, 0.033, 0.027), stern * 0.70)
    h = heat(m)
    colour = m.mix(colour, (0.045, 0.024, 0.014), h * 0.72)
    grime_ = soot.max(stern).max(h)
    roughness = roughness + soot * 0.22 + stern * 0.22
    metalness = metalness * (1.0 - grime_ * 0.7)

    # sheets slightly wavy and bulging between the seams
    ripple = (m.noise(0.55, detail=1, shift=salt * 17.0) - 0.5) * 0.050
    pillow = layout["du"].min(layout["dv"]).smoothstep(0.0, 0.8) * (lot - 0.35) * 0.016
    height = line * -0.024 + rivet * 0.016 - primer * 0.0025 - wear_through * 0.002 + (ripple + pillow) * flat
    return outputs(m, colour, roughness.max(0.18).min(0.92), metalness.max(0.03).min(1.0), height, rounded_path)


def bare_metal(material):
    """Bare structural metal with dirt, worn edges, heat tint and soot."""
    m = Tree(material)
    tone = 1.0 + (m.attribute("shell_random") - 0.5) * 0.3
    colour = m.scale_colour(m.colour((0.33, 0.325, 0.32)), tone * (1.0 + (m.noise(1.3, detail=4) - 0.5) * 0.3))
    ao_near = m.ao(0.6)
    dirt = (1.0 - ao_near).smoothstep(0.2, 0.85) * m.noise(1.8, detail=3, shift=4.0).smoothstep(0.3, 0.7)
    colour = m.mix(colour, (0.05, 0.040, 0.030), dirt * 0.65)
    rounded_path, edge = m.edge(0.05)
    bare = edge.smoothstep(0.07, 0.16) * ao_near.smoothstep(0.5, 0.8)
    colour = m.mix(colour, (0.55, 0.54, 0.52), bare * 0.6)
    h = heat(m)
    colour = m.mix(colour, (0.10, 0.045, 0.022), h * 0.7)
    lot = m.attribute("shell_random")
    pa, pb = turned(m, lot)
    smear = smears(m, pa, pb, 41.0)
    matte = m.noise(0.5, detail=5, shift=37.0).smoothstep(0.50, 0.62)
    scratch = scratches(m, pa, pb, 47.0)
    zone = airlock_zone(m)
    handled = m.noise(2.4, detail=4, shift=12.0).smoothstep(0.55, 0.66) * zone
    colour = m.scale_colour(colour, 1.0 - matte * 0.10)
    colour = m.mix(colour, (0.55, 0.53, 0.50), scratch.max(handled) * 0.4)
    soot, rim = thruster_soot(m)
    stern = stern_soot(m)
    colour = m.mix(colour, (0.22, 0.13, 0.055), rim * 0.35)
    colour = m.mix(colour, (0.035, 0.028, 0.023), (soot * 0.6 + stern * 0.45).min(1.0))
    roughness = 0.40 + (m.noise(2.3, detail=3, shift=6.0) - 0.5) * 0.20 + dirt * 0.25 - bare * 0.12 + h * 0.1
    roughness = roughness + (lot - 0.5) * 0.18 + smear * 0.16 + matte * 0.14 - scratch * 0.15 - handled * 0.14 + (soot + stern) * 0.2
    height = (m.noise(5.0, detail=2) - 0.5) * 0.003
    return outputs(m, colour, roughness.max(0.16).min(0.92), (1.0 - dirt * 0.6) * (1.0 - (soot + stern).min(1.0) * 0.5),
                     height, rounded_path)


def tank(material):
    """Brushed metal: grain around the circumference, weld seams, each segment with
    its own roughness. No disturbed normal on the domes."""
    m = Tree(material)
    # fine along the axis, long around the circumference
    fine = m.noise(1.0, (13.0, 0.35, 0.35), 3)
    coarse = m.noise(1.0, (3.2, 0.2, 0.2), 2, 9.0)
    brush = (fine - 0.5) * 1.5 + (coarse - 0.5) * 0.6
    run = (m.x + 30.0) / 4.1
    segment = run.floor()
    sector = (m.angles * (3.0 / PI) + 0.01).floor()
    lot = m.rng(segment, sector, 2.0)
    tone = 1.0 + brush * 0.36 + (lot - 0.5) * 0.18
    colour = m.scale_colour(m.colour((0.50, 0.50, 0.485)), tone)
    seam_x = run.fract()
    seam_x = seam_x.min(1.0 - seam_x) * 4.1
    bead = seam_x.smoothstep(0.09, 0.02)
    halo = seam_x.smoothstep(0.3, 0.08)
    ao_near = m.ao(0.8)
    dirt = (1.0 - ao_near).smoothstep(0.15, 0.8)
    streaks = (m.noise(1.0, (0.08, 1.5, 1.5), 2, 17.0).smoothstep(0.56, 0.72)
                * m.noise(0.2, shift=23.0).smoothstep(0.45, 0.62))
    colour = m.mix(colour, (0.09, 0.07, 0.05), (dirt * 0.6 + streaks * 0.22).min(1.0))
    colour = m.mix(colour, (0.20, 0.17, 0.14), halo * 0.38)
    colour = m.mix(colour, (0.13, 0.12, 0.115), bead * 0.5)
    # marks on the shell: a along the circumference, b along the axis, per segment
    arc = m.angles * 6.0
    pa, pb = turned(m, lot)
    smear = smears(m, m.x, pa + pb, 83.0)
    matte = m.noise(0.45, detail=5, shift=67.0).smoothstep(0.54, 0.64)
    scratch = scratches(m, pa, pb, 89.0).max(scratches(m, arc, m.x, 97.0, 0.008))
    fresh = m.rng(segment, sector, 13.0).greater(0.88)
    matte, scratch = matte * (1.0 - fresh), scratch * (1.0 - fresh)
    colour = m.scale_colour(colour, 1.0 - matte * 0.20 + fresh * 0.14)
    colour = m.mix(colour, (0.62, 0.60, 0.57), scratch * 0.35)
    stern = stern_soot(m)
    colour = m.mix(colour, (0.12, 0.085, 0.050), m.x.smoothstep(-18.0, -30.0) * 0.22)
    colour = m.mix(colour, (0.038, 0.030, 0.024), stern * 0.72)
    roughness = 0.46 + brush * 0.20 + (m.rng(segment, sector, 7.0) - 0.5) * 0.3 + dirt * 0.2 + halo * 0.08
    roughness = roughness + smear * 0.24 + matte * 0.22 - scratch * 0.15 - fresh * 0.12 + stern * 0.22
    ripple = (m.noise(0.6, detail=1, shift=101.0) - 0.5) * 0.022 * abs(m.nx).less(0.3)
    height = bead * 0.007 + ripple
    return outputs(m, colour, roughness.max(0.18).min(0.92), 0.84 - dirt * 0.4 - stern * 0.4, height, None)


def nozzle(material):
    """Temper colours along the nozzle, fine cooling channels inside."""
    m = Tree(material)
    wobbly = m.x + (m.noise(0.55, (0.3, 1, 1), 3, 51.0) - 0.5) * 2.6
    detail = [(-50.0, (0.17, 0.125, 0.085)), (-48.6, (0.23, 0.165, 0.085)), (-47.4, (0.17, 0.095, 0.065)),
              (-46.3, (0.12, 0.075, 0.105)), (-45.2, (0.065, 0.085, 0.16)), (-44.0, (0.11, 0.135, 0.165)),
              (-42.8, (0.10, 0.09, 0.085)), (-41.5, (0.040, 0.032, 0.028))]
    colour = detail[0][1]
    for (a, _), (b, c) in zip(detail, detail[1:]):
        colour = m.mix(colour, c, wobbly.smoothstep(a, b))
    # thrusters (forward or far out): dark bronze
    leading = m.x.smoothstep(-36.0, -30.0).max(m.radius.smoothstep(8.0, 8.6))
    colour = m.mix(colour, (0.17, 0.125, 0.09), leading)
    # tempered at the exit, sooty inside
    mouth = exit_distance(m)
    colour = m.mix(colour, (0.085, 0.07, 0.085), mouth.smoothstep(0.72, 0.6) * leading * 0.7)
    hollow = (1.0 - m.ao(1.0)).smoothstep(0.05, 0.35) * mouth.smoothstep(1.3, 0.9) * leading
    colour = m.mix(colour, (0.010, 0.009, 0.008), hollow)
    colour = m.scale_colour(colour, 1.0 + (m.noise(1.7, (0.25, 1, 1), 3) - 0.5) * 0.35)
    inner = ((m.ny * m.y + m.nz * m.z) / m.radius.max(0.01)).smoothstep(-0.15, -0.45) * m.x.less(-40.0)
    k = (m.angles * (144.0 / (2 * PI))).fract()
    channel = abs(k - 0.5).smoothstep(0.30, 0.44) * inner
    spine = ((m.x + 50.0) / 2.15).fract()
    spine = (spine.min(1.0 - spine) * 2.15).smoothstep(0.06, 0.02) * inner
    colour = m.mix(colour, (0.025, 0.016, 0.012), (channel * 0.55 + spine * 0.45).min(1.0))
    soot = m.noise(1.0, (0.1, 0.9, 0.9), 3, 61.0).smoothstep(0.5, 0.75) * m.x.less(-40.0)
    colour = m.mix(colour, (0.02, 0.015, 0.012), soot * 0.4)
    rounded_path, _ = m.edge(0.05)
    roughness = 0.33 + (m.noise(2.0, detail=3, shift=3.0) - 0.5) * 0.2 + soot * 0.3
    height = channel * -0.028 + spine * 0.014
    return outputs(m, colour, roughness + hollow * 0.45, 0.9 - soot * 0.3 - hollow * 0.7, height, rounded_path,
                     ao=m.ao(1.5).max(0.25))


def radiator(material):
    """Warm, matte black-grey ceramic with fine grooves running outwards, and a
    narrow red-brown temper colour at the root."""
    m = Tree(material)
    groove = ((m.angles * m.radius) / 0.19).fract()
    slot = (abs(groove - 0.5) * 2.0).smoothstep(0.45, 0.95)
    cloud = m.noise(0.28, detail=3, shift=13.0)
    colour = m.scale_colour(m.colour((0.026, 0.022, 0.020)), 1.0 + (cloud - 0.5) * 0.3)
    colour = m.scale_colour(colour, 1.0 - slot * 0.45)
    ripple = m.radius + (m.noise(0.8, detail=3, shift=71.0) - 0.5) * 1.2
    colour = m.mix(colour, (0.075, 0.024, 0.012), ripple.smoothstep(6.0, 3.8) * 0.8)
    rounded_path, edge = m.edge(0.04)
    colour = m.mix(colour, (0.16, 0.15, 0.14), edge.smoothstep(0.08, 0.2) * 0.7)
    roughness = 0.82 + (cloud - 0.5) * 0.08
    height = slot * -0.012
    return outputs(m, colour, roughness, 0.1, height, rounded_path)


def radiator_pipe(material):
    """Heat pipes and header pipe: oxidised dark so that nothing shines silver."""
    m = Tree(material)
    tone = 1.0 + (m.attribute("shell_random") - 0.5) * 0.3
    colour = m.scale_colour(m.colour((0.060, 0.050, 0.043)), tone * (1.0 + (m.noise(1.3, detail=3) - 0.5) * 0.3))
    colour = m.mix(colour, (0.075, 0.030, 0.018), m.radius.smoothstep(8.5, 6.0) * 0.25)
    rounded_path, _ = m.edge(0.05)
    roughness = 0.68 + (m.noise(2.3, detail=2, shift=6.0) - 0.5) * 0.16
    return outputs(m, colour, roughness, 0.35, constant(m, 0.0), rounded_path)


def glow(material):
    """Orange-red glow; only faint at the root of the heat radiators."""
    m = Tree(material)
    radiator_root = m.radius.greater(3.6) * m.x.greater(-32.6) * m.x.less(-30.5)
    strength = (1.0 - radiator_root) * 0.5 + radiator_root * 0.26
    flicker = 0.82 + 0.36 * m.noise(1.4, detail=2)
    hot = strength * flicker
    light = m.scale_colour(m.mix((0.85, 0.035, 0.0), (1.0, 0.16, 0.004), hot.smoothstep(0.3, 0.65)), hot)
    colour = m.colour((0.018, 0.008, 0.006))
    return outputs(m, colour, constant(m, 0.55), 0.0, constant(m, 0.0), None, light, ao=constant(m, 1.0))


def window(material):
    """Warm white, each window a little differently bright, some dark."""
    m = Tree(material)
    z = m.attribute("shell_random")
    minor = m.attribute("shell_size").less(1.6)
    bright = m.rng(z * 53.0, 2.0).greater(0.2)
    level = (0.22 + 0.55 * m.rng(z * 31.0, 1.0)) * bright + 0.015
    long_ = 0.72
    strength = level * minor + (1.0 - minor) * long_
    tone = m.mix((1.0, 0.62, 0.30), (1.0, 0.80, 0.56), m.rng(z * 13.0, 5.0))
    tone = m.mix((1.0, 0.87, 0.68), tone, minor)  # long light strips uniform
    light = m.scale_colour(tone, strength)
    colour = m.colour((0.035, 0.038, 0.045))
    return outputs(m, colour, constant(m, 0.18), 0.0, constant(m, 0.0), None, light, ao=constant(m, 1.0))


CELL = (0.163, 0.108)  # size of one solar cell, m


def cells(material, origin=(0.0, 0.0, 0.0)):
    """Solar cells: dark blue-black with a fine grid, thin silvery conductors and
    a slightly different tone from cell to cell. `origin` is where the centre of
    the panel stands while baking."""
    m = Tree(material)
    u, w = m.x - origin[0], m.z - origin[2]
    cu, cw = u / CELL[0], w / CELL[1]
    du, dw = cu.fract(), cw.fract()
    du, dw = du.min(1.0 - du) * CELL[0], dw.min(1.0 - dw) * CELL[1]
    gap = du.min(dw).smoothstep(0.0065, 0.0035)
    # two thin fingers across every cell
    finger = (cu * 2.0).fract()
    finger = abs(finger - 0.5).smoothstep(0.035, 0.015) * (1.0 - gap)
    # conductors: every eighth column and along the middle of the panel
    lead = (u / (CELL[0] * 8.0)).fract()
    lead = (lead.min(1.0 - lead) * CELL[0] * 8.0).smoothstep(0.014, 0.008)
    lead = lead.max(abs(w - 0.0).smoothstep(0.012, 0.007))
    tone = m.rng(cu.floor(), cw.floor(), 3.0)
    block = m.rng((cu / 8.0).floor(), (w.greater(0.0)), 9.0)
    colour = m.scale_colour(m.colour((0.008, 0.016, 0.060)), 0.7 + tone * 0.5 + block * 0.35)
    colour = m.mix(colour, (0.020, 0.012, 0.055), m.rng(cu.floor(), cw.floor(), 7.0).greater(0.86) * 0.7)
    colour = m.mix(colour, (0.10, 0.12, 0.17), finger * 0.45)
    colour = m.mix(colour, (0.16, 0.17, 0.19), gap * 0.75)
    colour = m.mix(colour, (0.55, 0.56, 0.58), lead)
    roughness = 0.24 + tone * 0.08 + gap * 0.25 + lead * 0.1
    metalness = 0.55 + lead * 0.35 - gap * 0.3
    height = gap * -0.002 + lead * 0.002
    return outputs(m, colour, roughness, metalness, height, None, ao=constant(m, 1.0))


def backing(material, origin=(0.0, 0.0, 0.0)):
    """Back of the blanket: pale foil laid over a lattice of stiffening tapes."""
    m = Tree(material)
    u, w = m.x - origin[0], m.z - origin[2]
    du, dw = (u / 0.66).fract(), (w / 0.46).fract()
    du, dw = du.min(1.0 - du) * 0.66, dw.min(1.0 - dw) * 0.46
    tape = du.min(dw).smoothstep(0.022, 0.014)
    crease = m.noise_at(u * 2.2, w * 3.4, 5.0, detail=3)
    colour = m.scale_colour(m.colour((0.52, 0.47, 0.36)), 0.9 + (crease - 0.5) * 0.35)
    colour = m.mix(colour, (0.62, 0.62, 0.60), tape * 0.85)
    patch = m.rng((u / 0.66).floor(), (w / 0.46).floor(), 2.0).greater(0.85)
    colour = m.mix(colour, (0.40, 0.33, 0.20), patch * 0.5)
    roughness = 0.52 + (crease - 0.5) * 0.3 - tape * 0.08
    height = tape * 0.003 + (crease - 0.5) * 0.012
    return outputs(m, colour, roughness, 0.25, height, None, ao=constant(m, 1.0))


def constant(m, x):
    """A constant value node, as an output."""
    """A constant value node, as an output."""
    return W(m.b, value(m.b, x))


def materials():
    """Rebuild all node trees; returns {name: outputs}."""
    builders = {"Hull": lambda s: paint(s, "Hull"), "HullDark": lambda s: paint(s, "HullDark"),
                "Accent": lambda s: paint(s, "Accent"), "Metal": bare_metal, "Tank": tank, "Nozzle": nozzle,
                "Radiator": radiator, "RadiatorPipe": radiator_pipe, "Glow": glow, "Window": window}
    return {n: f(bpy.data.materials[n]) for n, f in builders.items()}


# ---------------------------------------------------------------- markings

_CHARS = dict(geo._STROKES)


def text_image(text, px=16):
    """Rasterise the stencil font of geo into a mask image; returns (image, width / height)."""
    widths = [5 if z in "KT" else 4 for z in text]
    w = int((sum(widths) + 1.3 * (len(text) - 1)) * px) + 2 * px
    image = np.zeros((9 * px, w), dtype=np.float32)
    yy, xx = np.mgrid[0:9 * px, 0:w]
    u = 1.0
    for z, width in zip(text, widths):
        shapes = [[(a, b), (c, b), (c, d), (a, d)] for a, b, c, d in
                  (tuple(float(v) for v in s.split(",")) for s in _CHARS.get(z, []))]
        shapes += geo._DIAGONALS.get(z, [])
        for shape in shapes:
            inner = np.ones_like(image, dtype=bool)
            mx, my = sum(p[0] for p in shape) / len(shape), sum(p[1] for p in shape) / len(shape)
            for (a, b), (c, d) in zip(shape, shape[1:] + shape[:1]):
                def side(x, y, a=a, b=b, c=c, d=d):
                    return (c - a) * (y - b) - (d - b) * (x - a)
                inner &= side((xx + 0.5) / px - u, (yy + 0.5) / px - 1.0) * side(mx, my) >= 0
            image[inner] = 1.0
        u += width + 1.3
    img = bpy.data.images.new("Marking " + text, w, 9 * px, alpha=True)
    rgba = np.zeros((9 * px, w, 4), dtype=np.float32)
    rgba[..., :3] = image[..., None]
    rgba[..., 3] = 1
    img.pixels.foreach_set(rgba.ravel())
    img.pack()
    return img, w / (9 * px)


# (text, ray origin, ray direction, letter height in m). Only on parts without
# rotated copies, or the lettering would appear upside down elsewhere.
MARKINGS = [
    ("L-2", (27.0, -30.0, 4.3), (0, 1, 0), 0.6),
    ("RT-1", (36.6, 30.0, 1.0), (0, -1, 0), 0.55),
    ("RT-3", (41.6, -26.0, -14.8), (0, 0.866, 0.5), 0.45),
    ("KS-07", (28.0, 0.6, -30.0), (0, 0, 1), 0.9),
    ("T-2", (41.5, -30.0, 0.8), (0, 1, 0), 0.5),
]


def free_spot(tree, origin, direction, height, width):
    """Search near the wanted place for a flat area that takes the whole lettering.

    Returns (position, normal), or (None, None)."""
    d = Vector(direction)
    across = d.cross(Vector((1, 0, 0))).normalized()
    tries = [(dx * 0.25, dq * 0.2) for dx in range(-20, 21) for dq in range(-10, 11)]
    for dx, dq in sorted(tries, key=lambda v: abs(v[0]) + 1.5 * abs(v[1])):
        o = Vector(origin) + Vector((dx, 0, 0)) + across * dq
        pos, normal, _, _ = tree.ray_cast(o, d)
        if pos is None:
            continue
        if normal.dot(d) > 0:
            normal = -normal
        if normal.dot(-d) < 0.6:
            continue
        right = (Vector((1, 0, 0)) - normal * normal.x).normalized()
        up_ = normal.cross(right)
        ok = True
        for a in (-0.55, -0.3, 0.0, 0.3, 0.55):
            for b in (-0.7, 0.0, 0.7):
                p = pos + right * (a * width) + up_ * (b * height)
                t, n, _, _ = tree.ray_cast(p + normal * 3.0, -normal)
                if t is None or abs((t - pos).dot(normal)) > 0.09 or abs(n.dot(normal)) < 0.97:
                    ok = False
                    break
            if not ok:
                break
        if ok:
            return pos, normal
    return None, None


def markings(trees, collection):
    """Project the markings as painted lettering onto the paint materials."""
    points, faces = [], []
    for o in collection.objects:
        n = len(points)
        points += [v.co.copy() for v in o.data.vertices]
        faces += [[n + i for i in p.vertices] for p in o.data.polygons]
    tree = BVHTree.FromPolygons(points, faces)
    spots = []
    for text, origin, direction, height in MARKINGS:
        img, aspect = text_image(text)
        pos, normal = free_spot(tree, origin, direction, height, height * 9 / 7 * aspect)
        if pos is None:
            print("marking without a free area:", text, origin)
            continue
        right = Vector((1, 0, 0)) - normal * normal.x
        upper = normal.cross(right).normalized()
        if abs(normal.z) < 0.9 and upper.z < 0:
            upper = -upper
        right = upper.cross(normal).normalized()
        spots.append((img, pos, normal, right, upper, height * 9 / 7, height * 9 / 7 * aspect))
    for name in ("Hull", "HullDark", "Accent"):
        d = trees[name]
        m = d["m"]
        colour = d["farbe"]
        bright = name in ("HullDark",)
        tone = (0.55, 0.53, 0.48) if bright else (0.025, 0.027, 0.032)
        for img, pos, n, right, upper, h, w in spots:
            rel = [m.x - pos.x, m.y - pos.y, m.z - pos.z]

            def project_on(a, rel=rel):
                return rel[0] * a.x + rel[1] * a.y + rel[2] * a.z

            u, v = project_on(right) / w + 0.5, project_on(upper) / h + 0.5
            k = m.node("ShaderNodeTexImage")
            k.image = img
            k.extension = "CLIP"
            set_input(m.b, k.inputs["Vector"], m.vector(u, v, 0.0))
            mask = W(m.b, k.outputs["Color"])
            depth_mask = abs(project_on(n)).less(0.7)
            direction = (m.nx * n.x + m.ny * n.y + m.nz * n.z).greater(0.55)
            wear_through = m.noise(2.6, detail=4, shift=91.0).smoothstep(0.66, 0.55)
            colour = m.mix(colour, tone, m.split(mask)[0] * depth_mask * direction * (0.35 + 0.6 * wear_through))
        d["farbe"] = colour


# ---------------------------------------------------------------- baking

PASSES = {  # name: (colour space, samples, format)
    "farbe": ("sRGB", 24, "JPEG"),
    "normal": ("Non-Color", 8, "PNG"),
    "orm": ("Non-Color", 48, "JPEG"),
    "leuchten": ("sRGB", 4, "PNG"),
}


def use_gpu(scene):
    """Render with Cycles on the Metal GPU."""
    scene.render.engine = "CYCLES"
    prefs = bpy.context.preferences.addons["cycles"].preferences
    prefs.compute_device_type = "METAL"
    prefs.get_devices()
    for g in prefs.devices:
        g.use = g.type == "METAL"
    scene.cycles.device = "GPU"


def bake(objects, trees, size, folder, only=None, formats=None):
    """Bake all passes; returns {atlas: {pass: file}}. `formats` overrides the file
    format of single passes."""
    scene = bpy.context.scene
    use_gpu(scene)
    b = scene.render.bake
    b.margin_type = "EXTEND"
    b.use_selected_to_active = False
    b.use_clear = True
    os.makedirs(folder, exist_ok=True)
    files = {}
    for name, obj in objects.items():
        files[name] = {}
        atlas.shift_copies(obj, 2.0)
        bpy.ops.object.select_all(action="DESELECT")
        obj.select_set(True)
        bpy.context.view_layer.objects.active = obj
        for pass_name, (colour_space, samples_, shape) in PASSES.items():
            shape = (formats or {}).get(pass_name, shape)
            if only and pass_name not in only:
                continue
            t0 = time.time()
            # emissive areas are smooth: half the edge length saves graphics memory
            edge = size // 2 if pass_name == "leuchten" else size
            b.margin = max(int(round(8 * edge / 4096)), 2)
            img = bpy.data.images.new(f"{name}_{pass_name}", edge, edge, alpha=False)
            img.colorspace_settings.name = colour_space
            for d in trees.values():
                tree = d["m"].b
                d["target"].image = img
                for k in tree.nodes:
                    k.select = False
                d["target"].select = True
                tree.nodes.active = d["target"]
                if pass_name == "normal":
                    tree.links.new(d["bsdf"].outputs[0], d["out"].inputs["Surface"])
                else:
                    source = d["farbe" if pass_name == "farbe" else pass_name]
                    tree.links.new(source.q, d["emission"].inputs["Color"])
                    tree.links.new(d["emission"].outputs[0], d["out"].inputs["Surface"])
            scene.cycles.samples = samples_
            bpy.ops.object.bake(type="NORMAL" if pass_name == "normal" else "EMIT")
            filename = os.path.join(folder, f"{name}_{pass_name}.{'jpg' if shape == 'JPEG' else 'png'}")
            save_image(img, filename, shape)
            files[name][pass_name] = filename
            print(f"BAKED {name} {pass_name} {time.time() - t0:.0f} s", flush=True)
        atlas.shift_copies(obj, -2.0)
    return files


def save_image(img, filename, shape):
    """RGB without alpha, written without colour management."""
    img.filepath_raw = filename
    img.file_format = shape
    s = bpy.context.scene.render.image_settings
    s.color_mode = "RGB"
    if shape == "JPEG":
        img.save(quality=93)
    else:
        img.save()
