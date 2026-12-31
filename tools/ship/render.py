"""Renders views of the ship with Cycles (Metal GPU).

Camera and light positions are in Blender metres (nose +X, up +Z, starboard -Y).
With --game the materials, the sky and the tone mapping imitate the game, which
needs an exported file (--glb).

Run: blender -b --factory-startup -P tools/ship/render.py -- --out DIR
        [--size 1920x1080] [--samples 64] [--views hero,side,...] [--prefix a1_]
        [--glb FILE] [--game] [--fold SHARE] [--turn DEGREES]

--fold poses the solar arrays (0 = stowed as in the file, 1 = out), --turn turns
them about their masts.
"""
import argparse
import math
import os
import sys

import bpy
import numpy as np
from mathutils import Vector

sys.dont_write_bytecode = True
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import fold
import kestrel

# eye, view target, vertical field of view (degrees), direction to the sun
VIEWS = {
    "hero": ((88, -92, 42), (1, 0, -1), 33, (0.45, -0.55, 0.7)),
    "side": ((0, -250, 0), (0, 0, 2), 17.5, (0.35, -0.75, 0.55)),
    "front": ((165, -62, 40), (6, 0, 1), 20, (0.75, -0.3, 0.6)),
    "rear": ((-112, -60, 34), (-12, 0, 0), 31, (-0.6, -0.35, 0.7)),
    "hull": ((62, -40, 22), (30.0, -1, 0), 29, (0.45, -0.55, 0.7)),
    "tanks": ((-48, -44, 25), (-12, 0, 0), 34, (-0.15, -0.65, 0.75)),
    "far": ((330, -470, 190), (0, 0, 0), 30, (0.45, -0.55, 0.7)),
    "nose": ((72, -22, 12), (43, 0, 0), 24, (0.55, -0.45, 0.7)),
    "below": ((50, -36, -30), (27, -2, -2), 32, (0.3, -0.7, -0.6)),
    # as in the game: 60 m from the ship centre, looking at the centre, 45 degrees
    "close1": ((32.0, -46.0, 21.3), (0, 0, 0), 45, (0.4, -0.55, 0.72)),
    "close2": ((-33.0, -42.0, 27.0), (0, 0, 0), 45, (-0.45, -0.5, 0.72)),
    # the solar arrays, out
    "wide": ((105, -118, 58), (1, 0, 4), 36, (0.4, -0.65, 0.65)),
    "wide_side": ((0, -300, 0), (0, 0, 7), 17, (0.25, -0.8, 0.5)),
    "wide_front": ((300, 0, 0), (0, 0, 6), 17, (0.7, -0.45, 0.55)),
    "wide_rear": ((-300, 0, 0), (0, 0, 6), 17, (-0.7, -0.45, 0.55)),
    "wide_top": ((30, -20, 190), (0, -3, 0), 28, (0.3, -0.5, 0.8)),
    "wide_back": ((-80, 120, 60), (0, 0, 3), 36, (-0.35, 0.75, 0.55)),
    # one box with its lids and mast foot, and the foot of the blanket
    "box": ((19, -20, 20), (1, 0, 7.5), 34, (0.35, -0.6, 0.7)),
    "blanket": ((13, -15, 24), (1, 0, 20), 36, (0.15, -0.9, 0.4)),
    "radiators": ((-44, -27, 15), (-31, 0, 0), 34, (-0.15, -0.75, 0.65)),
    "spine": ((24, -34, 20), (1, 0, 1), 34, (0.3, -0.6, 0.72)),
}


# --game: eye, view target, field of view, direction to the sun
GAME_VIEWS = {
    "full_sun": ((24, -104, 36), (0, 0, -1), 40, (0.35, -0.55, 0.75)),
    "hull_close": ((52, -34, 18), (29, -4, 0), 34, (0.55, -0.45, 0.7)),
    "stern_close": ((-62, -40, 24), (-27, -2, 0), 36, (-0.35, -0.65, 0.65)),
    # sun mirrored towards the eye: the highlight lies on the flank
    "grazing": ((50, -30, 12), (27, -4, 0), 32, (-0.62, -0.72, 0.32)),
    "shadow": ((30, -92, 26), (0, 0, -1), 40, (0.25, 0.9, 0.35)),
}
# exposure 1/(1.2 * 2^9.7); sun 7500 lx, as in game/src/ship_view.rs
EXPOSURE = 1.0 / (1.2 * 2 ** 9.7)


def game_materials():
    """Change the imported materials the way the game does when loading them."""
    for m in bpy.data.materials:
        if not m.use_nodes or "Principled BSDF" not in m.node_tree.nodes:
            continue
        n, l = m.node_tree.nodes, m.node_tree.links
        p = n["Principled BSDF"]
        # reflectance 0.15: F0 = 0.16 * 0.15^2 = 0.0036 instead of 0.04
        p.inputs["Specular IOR Level"].default_value = 0.5 * 0.0036 / 0.04
        p.inputs["Emission Strength"].default_value *= 1.5  # GLOW
        roughness, metalness = p.inputs["Roughness"], p.inputs["Metallic"]
        if roughness.is_linked and metalness.is_linked:  # polish_metal
            factor = n.new("ShaderNodeMath")
            factor.operation = "MULTIPLY_ADD"
            factor.inputs[1].default_value, factor.inputs[2].default_value = -0.35, 1.0
            l.new(metalness.links[0].from_socket, factor.inputs[0])
            times = n.new("ShaderNodeMath")
            times.operation = "MULTIPLY"
            l.new(roughness.links[0].from_socket, times.inputs[0])
            l.new(factor.outputs[0], times.inputs[1])
            l.new(times.outputs[0], roughness)


def game_world(scene):
    """Black sky with stars; as in mission::sky_map only a base light and the glow
    around the sun are reflected. Returns the node that holds the sun direction."""
    sky_world(scene)
    n, l = scene.world.node_tree.nodes, scene.world.node_tree.links
    mix = next(k for k in n if k.type == "MIX_SHADER")
    coord = next(k for k in n if k.type == "TEX_COORD")
    direction = n.new("ShaderNodeCombineXYZ")
    point = n.new("ShaderNodeVectorMath")
    point.operation = "DOT_PRODUCT"
    l.new(coord.outputs["Generated"], point.inputs[0])
    l.new(direction.outputs[0], point.inputs[1])
    lobe = n.new("ShaderNodeMath")
    lobe.operation = "POWER"
    clamp = n.new("ShaderNodeMath")
    clamp.operation = "MAXIMUM"
    l.new(point.outputs["Value"], clamp.inputs[0])
    l.new(clamp.outputs[0], lobe.inputs[0])
    lobe.inputs[1].default_value = 12
    glow_colour = n.new("ShaderNodeVectorMath")
    glow_colour.operation = "MULTIPLY_ADD"
    glow_colour.inputs[0].default_value = (0.45, 0.40, 0.33)
    l.new(lobe.outputs[0], glow_colour.inputs[1])
    glow_colour.inputs[2].default_value = (0.006,) * 3
    ambient = n.new("ShaderNodeBackground")
    l.new(glow_colour.outputs[0], ambient.inputs["Color"])
    ambient.inputs["Strength"].default_value = 3200 * EXPOSURE
    l.new(ambient.outputs[0], mix.inputs[1])
    return direction


def develop(exr, png):
    """ReinhardLuminance and sRGB on the linear image."""
    img = bpy.data.images.load(exr)
    b, h = img.size
    a = np.empty(b * h * 4, dtype=np.float32)
    img.pixels.foreach_get(a)
    a = a.reshape(-1, 4)
    c = a[:, :3]
    c /= 1.0 + (c @ np.array([0.2126, 0.7152, 0.0722], dtype=np.float32))[:, None]
    c.clip(0, 1, out=c)
    c[:] = np.where(c <= 0.0031308, c * 12.92, 1.055 * np.power(c, 1 / 2.4, where=c > 0, out=np.zeros_like(c)) - 0.055)
    a[:, 3] = 1
    out = bpy.data.images.new("image", b, h, alpha=True)
    out.pixels.foreach_set(a.ravel())
    out.filepath_raw, out.file_format = png, "PNG"
    out.save()
    bpy.data.images.remove(out)
    bpy.data.images.remove(img)
    os.remove(exr)


def sky_world(scene):
    """Studio world: stars for the camera, a soft coloured gradient for lighting and reflections."""
    w = bpy.data.worlds.new("Sky")
    scene.world = w
    w.use_nodes = True
    n, l = w.node_tree.nodes, w.node_tree.links
    n.clear()
    out = n.new("ShaderNodeOutputWorld")
    coord = n.new("ShaderNodeTexCoord")
    cells = n.new("ShaderNodeTexVoronoi")
    cells.inputs["Scale"].default_value = 260
    l.new(coord.outputs["Generated"], cells.inputs["Vector"])
    point = n.new("ShaderNodeMapRange")
    point.inputs["From Min"].default_value = 0.07
    point.inputs["From Max"].default_value = 0.03
    l.new(cells.outputs["Distance"], point.inputs["Value"])
    brightness = n.new("ShaderNodeMath")
    brightness.operation = "POWER"
    split_rgb = n.new("ShaderNodeSeparateColor")
    l.new(cells.outputs["Color"], split_rgb.inputs["Color"])
    l.new(split_rgb.outputs["Red"], brightness.inputs[0])
    brightness.inputs[1].default_value = 9
    strength = n.new("ShaderNodeMath")
    strength.operation = "MULTIPLY"
    l.new(point.outputs["Result"], strength.inputs[0])
    l.new(brightness.outputs[0], strength.inputs[1])
    stars = n.new("ShaderNodeBackground")
    stars.inputs["Color"].default_value = (0.8, 0.86, 1.0, 1)
    l.new(strength.outputs[0], stars.inputs["Strength"])
    # weak ambient light, invisible to the camera
    ambient = n.new("ShaderNodeBackground")
    # cool above, a warm bounce below: metal needs something to mirror
    axes = n.new("ShaderNodeSeparateXYZ")
    l.new(coord.outputs["Generated"], axes.inputs[0])
    ramp = n.new("ShaderNodeValToRGB")
    height = n.new("ShaderNodeMapRange")
    height.inputs["From Min"].default_value = -1
    l.new(axes.outputs["Z"], height.inputs["Value"])
    l.new(height.outputs["Result"], ramp.inputs["Fac"])
    stops = ramp.color_ramp.elements
    stops[0].position, stops[0].color = 0.1, (0.20, 0.13, 0.09, 1)
    stops[1].position, stops[1].color = 0.95, (0.42, 0.52, 0.72, 1)
    for pos, colour in ((0.42, (0.05, 0.06, 0.09, 1)), (0.62, (0.34, 0.36, 0.42, 1))):
        stops.new(pos).color = colour
    l.new(ramp.outputs["Color"], ambient.inputs["Color"])
    ambient.inputs["Strength"].default_value = 0.75
    light_path = n.new("ShaderNodeLightPath")
    mix = n.new("ShaderNodeMixShader")
    l.new(light_path.outputs["Is Camera Ray"], mix.inputs["Fac"])
    l.new(ambient.outputs[0], mix.inputs[1])
    l.new(stars.outputs[0], mix.inputs[2])
    l.new(mix.outputs[0], out.inputs["Surface"])


def add_sun(scene, name, direction, strength, colour, angle):
    """Sun lamp shining from `direction`; `angles` is its angular diameter in degrees."""
    d = bpy.data.lights.new(name, "SUN")
    d.energy = strength
    d.color = colour
    d.angle = math.radians(angle)
    o = bpy.data.objects.new(name, d)
    o.rotation_euler = Vector(direction).to_track_quat("Z", "Y").to_euler()
    scene.collection.objects.link(o)
    return o


def setup(scene, args):
    """Cycles settings from the arguments (`size`, `samples`), AgX tone mapping."""
    scene.render.engine = "CYCLES"
    prefs = bpy.context.preferences.addons["cycles"].preferences
    prefs.compute_device_type = "METAL"
    prefs.get_devices()
    for g in prefs.devices:
        g.use = g.type == "METAL"
    scene.cycles.device = "GPU"
    scene.cycles.samples = args.samples
    scene.cycles.use_denoising = True
    b, h = (int(v) for v in args.size.split("x"))
    scene.render.resolution_x, scene.render.resolution_y = b, h
    scene.render.image_settings.file_format = "PNG"
    scene.view_settings.view_transform = "AgX"
    scene.view_settings.look = "AgX - Medium High Contrast"


def main():
    """Command line entry point; see the module docstring."""
    p = argparse.ArgumentParser()
    p.add_argument("--out", required=True)
    p.add_argument("--size", default="1920x1080")
    p.add_argument("--samples", type=int, default=96)
    p.add_argument("--views")
    p.add_argument("--game", action="store_true")
    p.add_argument("--prefix", default="")
    p.add_argument("--glb", help="render an exported .glb instead of the source scene")
    p.add_argument("--fold", type=float, default=0.0)
    p.add_argument("--turn", type=float, default=0.0)
    args = p.parse_args(sys.argv[sys.argv.index("--") + 1:])
    if args.game and not args.glb:
        p.error("--game needs --glb")
    views = GAME_VIEWS if args.game else VIEWS
    for o in list(bpy.data.objects):  # default cube of the factory startup scene
        bpy.data.objects.remove(o)
    scene = bpy.context.scene
    if args.glb:
        bpy.ops.import_scene.gltf(filepath=os.path.abspath(args.glb))
    else:
        kestrel.build()
    fold.apply_blender(bpy.data.objects, args.fold, math.radians(args.turn))
    setup(scene, args)
    if args.game:
        game_materials()
        glow_colour = game_world(scene)
        scene.view_settings.view_transform = "Standard"
        scene.view_settings.look = "None"
        scene.render.image_settings.file_format = "OPEN_EXR"
        sun = add_sun(scene, "Sun", (0, -1, 0), 7500 * EXPOSURE, (1.0, 1.0, 1.0), 0.5)
        fill = None
    else:
        sky_world(scene)
        sun = add_sun(scene, "Sun", (0, -1, 0), 4.6, (1.0, 0.95, 0.88), 0.5)
        fill = add_sun(scene, "Fill", (0, 1, 0), 0.5, (0.45, 0.6, 1.0), 20)
    camera = bpy.data.objects.new("Camera", bpy.data.cameras.new("Camera"))
    scene.collection.objects.link(camera)
    scene.camera = camera
    camera.data.sensor_fit = "VERTICAL"
    camera.data.clip_end = 5000
    os.makedirs(args.out, exist_ok=True)
    for name in (args.views or ",".join(views)).split(","):
        eye, target, angle, s = views[name]
        camera.location = eye
        camera.rotation_euler = (Vector(target) - Vector(eye)).to_track_quat("-Z", "Y").to_euler()
        # to_track_quat keeps Y up; here Z is up
        forward = (Vector(target) - Vector(eye)).normalized()
        right = forward.cross(Vector((0, 0, 1))).normalized()
        from mathutils import Matrix
        camera.rotation_euler = Matrix((right, right.cross(forward), -forward)).transposed().to_euler()
        camera.data.angle_y = math.radians(angle)
        s = Vector(s).normalized()
        sun.rotation_euler = s.to_track_quat("Z", "Y").to_euler()
        filename = os.path.join(os.path.abspath(args.out), f"{args.prefix}{name}.png")
        if fill:
            # fill light from the opposite side, but on the camera's side
            f = (-s * 0.6 + Vector(eye).normalized() * 0.5 + Vector((0, 0, -0.5))).normalized()
            fill.rotation_euler = f.to_track_quat("Z", "Y").to_euler()
            scene.render.filepath = filename
        else:
            for k in range(3):
                glow_colour.inputs[k].default_value = s[k]
            scene.render.filepath = filename[:-4] + ".exr"
        bpy.ops.render.render(write_still=True)
        if not fill:
            develop(scene.render.filepath, filename)
        print("IMAGE", filename)


if __name__ == "__main__":
    main()
