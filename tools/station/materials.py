"""Materials for rendering the build scene: those of the ship with some variation in colour and gloss."""
import bpy

import geo
from stations import STATIONS

EXTRA = {
    # base colour, metal, roughness, emission colour, strength
    "Paint": ((0.5, 0.25, 0.03), 0.1, 0.5, None, 0),
    "Solar": ((0.008, 0.02, 0.085), 0.75, 0.22, None, 0),
    "Radiator": ((0.62, 0.64, 0.66), 0.35, 0.38, None, 0),
    "Lamp": ((0.8, 0.85, 0.9), 0.0, 0.3, (0.85, 0.92, 1.0), 9.0),
    "LampRed": ((0.5, 0.02, 0.01), 0.0, 0.3, (1.0, 0.05, 0.02), 12.0),
    "LampGreen": ((0.02, 0.5, 0.1), 0.0, 0.3, (0.05, 1.0, 0.25), 10.0),
}


def vary(mat, amount=0.22, scale=0.22):
    """Patches in brightness and roughness from the world position."""
    n, l = mat.node_tree.nodes, mat.node_tree.links
    p = n["Principled BSDF"]
    pos = n.new("ShaderNodeNewGeometry")

    def noise(s):
        k = n.new("ShaderNodeTexNoise")
        k.inputs["Scale"].default_value = s
        k.inputs["Detail"].default_value = 5
        l.new(pos.outputs["Position"], k.inputs["Vector"])
        return k.outputs["Fac"]

    def scaled(source, lo, hi):
        k = n.new("ShaderNodeMapRange")
        k.inputs["From Min"].default_value = 0.3
        k.inputs["From Max"].default_value = 0.7
        k.inputs["To Min"].default_value = lo
        k.inputs["To Max"].default_value = hi
        l.new(source, k.inputs["Value"])
        return k.outputs["Result"]

    mix = n.new("ShaderNodeVectorMath")
    mix.operation = "SCALE"
    mix.inputs[0].default_value = p.inputs["Base Color"].default_value[:3]
    l.new(scaled(noise(scale), 1 - amount, 1 + amount * 0.5), mix.inputs["Scale"])
    l.new(mix.outputs[0], p.inputs["Base Color"])
    r = p.inputs["Roughness"].default_value
    l.new(scaled(noise(scale * 4), r * 0.75, min(r * 1.35, 1)), p.inputs["Roughness"])


def make(name):
    """Blender material `name`; structural ones get `vary`."""
    if name not in EXTRA:
        m = geo.material(name)
    else:
        color, metal, rough, glow, strength = EXTRA[name]
        m = bpy.data.materials.new(name)
        m.use_nodes = True
        p = m.node_tree.nodes["Principled BSDF"]
        p.inputs["Base Color"].default_value = (*color, 1)
        p.inputs["Metallic"].default_value = metal
        p.inputs["Roughness"].default_value = rough
        if glow:
            p.inputs["Emission Color"].default_value = (*glow, 1)
            p.inputs["Emission Strength"].default_value = strength
    if name in ("Hull", "HullDark", "Accent", "Metal", "Tank", "Paint", "Radiator"):
        vary(m)
    return m


def all_materials():
    """{"base": list in MATERIALS order, "paint": {station: material in its colour}}."""
    base = [make(n) for n in geo.MATERIALS]
    paint = {}
    for name, (_, color) in STATIONS.items():
        m = make("Paint")
        m.name = f"Paint_{name}"
        for node in m.node_tree.nodes:
            if node.type == "VECT_MATH":
                node.inputs[0].default_value = color
        paint[name] = m
    return {"base": base, "paint": paint}
