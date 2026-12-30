"""Materials of the exported station.

Textured sets from `textures` with tile sizes in metres, emissive colours for
windows and lamps, plain factors for the rest.
"""
import geo
import textures

# set -> (generator, metal value around which the ORM map lies)
SETS = {"plates": (textures.plates, 0.5), "metal": (textures.metal, 0.9), "solar": (textures.solar, 0.9)}
# material -> (set, edge length of a tile in metres)
MAPPING = {
    "Hull": ("plates", 16.0), "HullDark": ("plates", 16.0), "Accent": ("plates", 12.0), "Paint": ("plates", 16.0),
    "Tank": ("plates", 11.0), "Metal": ("metal", 4.0), "Radiator": ("metal", 5.0), "Solar": ("solar", 2.0),
}

# emission colour and strength, same order of magnitude as EMISSION_STRENGTH of the Kestrel (2.0)
GLOWING = {
    "Window": ((1.0, 0.72, 0.38), 1.3),
    "Lamp": ((0.85, 0.92, 1.0), 3.0),
    "LampRed": ((1.0, 0.05, 0.02), 3.5),
    "LampGreen": ((0.05, 1.0, 0.25), 3.0),
}
# base colour (linear), metal, roughness; in addition to the values of geo.material
EXTRA = {
    "Paint": ((0.52, 0.25, 0.025), 0.1, 0.5),
    "Solar": ((0.008, 0.02, 0.085), 0.75, 0.22),
    "Radiator": ((0.62, 0.64, 0.66), 0.35, 0.38),
}


def base(name, paint):
    """(colour, metalness, roughness) of a material; `paint` is the colour of the station."""
    if name == "Paint":
        return (paint, *EXTRA[name][1:])
    if name in EXTRA:
        return EXTRA[name]
    if name in GLOWING:
        return ((0.6, 0.6, 0.6), 0.0, 0.3)
    p = geo.material(name).node_tree.nodes["Principled BSDF"]
    return (tuple(p.inputs["Base Color"].default_value)[:3], p.inputs["Metallic"].default_value,
            p.inputs["Roughness"].default_value)


def materials(out, names, draft, paint):
    """Create the materials in the .glb, `paint` in the station's colour; returns name -> (index, tile in m or None)."""
    result, sets = {}, {}
    for name in names:
        color, metal, rough = base(name, paint)
        key, tile = (None, None) if draft else MAPPING.get(name, (None, None))
        if key:
            build, metal_mean = SETS[key]
            if key not in sets:
                albedo, normal, orm = build()
                sets[key] = [out.texture(f"{key}_{kind}", image)
                             for kind, image in (("color", albedo), ("normal", normal), ("orm", orm))]
            color = [c / textures.MEAN for c in color]
            rough, metal = rough / textures.ROUGH, metal / metal_mean
        pbr = {"baseColorFactor": [*(round(min(float(c), 1.0), 4) for c in color), 1.0],
               "metallicFactor": round(min(float(metal), 1.0), 4), "roughnessFactor": round(min(float(rough), 1.0), 4)}
        m = {"name": name, "pbrMetallicRoughness": pbr}
        if key:
            albedo, normal, orm = sets[key]
            pbr["baseColorTexture"] = {"index": albedo}
            pbr["metallicRoughnessTexture"] = {"index": orm}
            m["normalTexture"] = {"index": normal}
            m["occlusionTexture"] = {"index": orm}
        if name in GLOWING:
            glow, strength = GLOWING[name]
            m["emissiveFactor"] = list(glow)
            m["extensions"] = {"KHR_materials_emissive_strength": {"emissiveStrength": strength}}
        result[name] = (out.material(m), tile)
    return result
