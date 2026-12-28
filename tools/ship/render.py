"""Rendert Ansichten des Schiffs mit Cycles.

Aufruf: blender -b --factory-startup -P tools/ship/render.py -- --out DIR
        [--size 1920x1080] [--samples 64] [--views hero,side,...] [--prefix a1_]
        [--glb DATEI] [--spiel]   (--spiel: Licht und Tonwerte wie im Spiel, nur mit --glb)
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

import kestrel

# Auge, Blickziel, senkrechter Bildwinkel (Grad), Richtung zur Sonne
ANSICHTEN = {
    "hero": ((88, -92, 42), (1, 0, -1), 33, (0.45, -0.55, 0.7)),
    "side": ((0, -250, 0), (0, 0, 2), 17.5, (0.35, -0.75, 0.55)),
    "front": ((165, -62, 40), (6, 0, 1), 20, (0.75, -0.3, 0.6)),
    "rear": ((-112, -60, 34), (-12, 0, 0), 31, (-0.6, -0.35, 0.7)),
    "hull": ((62, -40, 22), (30.0, -1, 0), 29, (0.45, -0.55, 0.7)),
    "tanks": ((-48, -44, 25), (-12, 0, 0), 34, (-0.15, -0.65, 0.75)),
    "far": ((330, -470, 190), (0, 0, 0), 30, (0.45, -0.55, 0.7)),
    "bug": ((72, -22, 12), (43, 0, 0), 24, (0.55, -0.45, 0.7)),
    "unten": ((50, -36, -30), (27, -2, -2), 32, (0.3, -0.7, -0.6)),
    # wie im Spiel: 60 m vom Schiffsmittelpunkt, Blick auf die Mitte, 45 Grad
    "nah1": ((32.0, -46.0, 21.3), (0, 0, 0), 45, (0.4, -0.55, 0.72)),
    "nah2": ((-33.0, -42.0, 27.0), (0, 0, 0), 45, (-0.45, -0.5, 0.72)),
}


# --spiel: Auge, Blickziel, Bildwinkel, Richtung zur Sonne
SPIEL = {
    "ganz_sonne": ((24, -104, 36), (0, 0, -1), 40, (0.35, -0.55, 0.75)),
    "rumpf_nah": ((52, -34, 18), (29, -4, 0), 34, (0.55, -0.45, 0.7)),
    "heck_nah": ((-62, -40, 24), (-27, -2, 0), 36, (-0.35, -0.65, 0.65)),
    # Sonne gespiegelt zum Auge: der Glanz liegt auf der Flanke
    "streiflicht": ((50, -30, 12), (27, -4, 0), 32, (-0.62, -0.72, 0.32)),
    "schatten": ((30, -92, 26), (0, 0, -1), 40, (0.25, 0.9, 0.35)),
}
# Belichtung 1/(1,2 * 2^9,7); Sonne 7500 lx, wie in game/src/ship_view.rs
BELICHTUNG = 1.0 / (1.2 * 2 ** 9.7)


def spielmaterialien():
    """Ändert die eingelesenen Materialien so, wie das Spiel es beim Laden tut."""
    for m in bpy.data.materials:
        if not m.use_nodes or "Principled BSDF" not in m.node_tree.nodes:
            continue
        n, l = m.node_tree.nodes, m.node_tree.links
        p = n["Principled BSDF"]
        # reflectance 0,15: F0 = 0,16 * 0,15^2 = 0,0036 statt 0,04
        p.inputs["Specular IOR Level"].default_value = 0.5 * 0.0036 / 0.04
        p.inputs["Emission Strength"].default_value *= 1.5  # GLOW
        rauh, metall = p.inputs["Roughness"], p.inputs["Metallic"]
        if rauh.is_linked and metall.is_linked:  # polish_metal
            faktor = n.new("ShaderNodeMath")
            faktor.operation = "MULTIPLY_ADD"
            faktor.inputs[1].default_value, faktor.inputs[2].default_value = -0.35, 1.0
            l.new(metall.links[0].from_socket, faktor.inputs[0])
            mal = n.new("ShaderNodeMath")
            mal.operation = "MULTIPLY"
            l.new(rauh.links[0].from_socket, mal.inputs[0])
            l.new(faktor.outputs[0], mal.inputs[1])
            l.new(mal.outputs[0], rauh)


def spielwelt(szene):
    """Schwarzer Himmel mit Sternen; gespiegelt wird wie in mission::sky_map nur
    ein Grundlicht und der Schein um die Sonne. Liefert dessen Richtungsknoten."""
    welt(szene)
    n, l = szene.world.node_tree.nodes, szene.world.node_tree.links
    misch = next(k for k in n if k.type == "MIX_SHADER")
    koord = next(k for k in n if k.type == "TEX_COORD")
    richtung = n.new("ShaderNodeCombineXYZ")
    punkt = n.new("ShaderNodeVectorMath")
    punkt.operation = "DOT_PRODUCT"
    l.new(koord.outputs["Generated"], punkt.inputs[0])
    l.new(richtung.outputs[0], punkt.inputs[1])
    seite = n.new("ShaderNodeMath")
    seite.operation = "POWER"
    klemm = n.new("ShaderNodeMath")
    klemm.operation = "MAXIMUM"
    l.new(punkt.outputs["Value"], klemm.inputs[0])
    l.new(klemm.outputs[0], seite.inputs[0])
    seite.inputs[1].default_value = 12
    schein = n.new("ShaderNodeVectorMath")
    schein.operation = "MULTIPLY_ADD"
    schein.inputs[0].default_value = (0.45, 0.40, 0.33)
    l.new(seite.outputs[0], schein.inputs[1])
    schein.inputs[2].default_value = (0.006,) * 3
    umgebung = n.new("ShaderNodeBackground")
    l.new(schein.outputs[0], umgebung.inputs["Color"])
    umgebung.inputs["Strength"].default_value = 3200 * BELICHTUNG
    l.new(umgebung.outputs[0], misch.inputs[1])
    return richtung


def entwickle(exr, png):
    """ReinhardLuminance und sRGB auf dem linearen Bild."""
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
    aus = bpy.data.images.new("bild", b, h, alpha=True)
    aus.pixels.foreach_set(a.ravel())
    aus.filepath_raw, aus.file_format = png, "PNG"
    aus.save()
    bpy.data.images.remove(aus)
    bpy.data.images.remove(img)
    os.remove(exr)


def welt(szene):
    w = bpy.data.worlds.new("Himmel")
    szene.world = w
    w.use_nodes = True
    n, l = w.node_tree.nodes, w.node_tree.links
    n.clear()
    aus = n.new("ShaderNodeOutputWorld")
    koord = n.new("ShaderNodeTexCoord")
    zellen = n.new("ShaderNodeTexVoronoi")
    zellen.inputs["Scale"].default_value = 260
    l.new(koord.outputs["Generated"], zellen.inputs["Vector"])
    punkt = n.new("ShaderNodeMapRange")
    punkt.inputs["From Min"].default_value = 0.07
    punkt.inputs["From Max"].default_value = 0.03
    l.new(zellen.outputs["Distance"], punkt.inputs["Value"])
    hell = n.new("ShaderNodeMath")
    hell.operation = "POWER"
    trennen = n.new("ShaderNodeSeparateColor")
    l.new(zellen.outputs["Color"], trennen.inputs["Color"])
    l.new(trennen.outputs["Red"], hell.inputs[0])
    hell.inputs[1].default_value = 9
    staerke = n.new("ShaderNodeMath")
    staerke.operation = "MULTIPLY"
    l.new(punkt.outputs["Result"], staerke.inputs[0])
    l.new(hell.outputs[0], staerke.inputs[1])
    sterne = n.new("ShaderNodeBackground")
    sterne.inputs["Color"].default_value = (0.8, 0.86, 1.0, 1)
    l.new(staerke.outputs[0], sterne.inputs["Strength"])
    # Schwaches Umgebungslicht, für die Kamera unsichtbar
    umgebung = n.new("ShaderNodeBackground")
    # oben kühl, unten ein warmer Widerschein: Metall braucht etwas zum Spiegeln
    achsen = n.new("ShaderNodeSeparateXYZ")
    l.new(koord.outputs["Generated"], achsen.inputs[0])
    verlauf = n.new("ShaderNodeValToRGB")
    hoehe = n.new("ShaderNodeMapRange")
    hoehe.inputs["From Min"].default_value = -1
    l.new(achsen.outputs["Z"], hoehe.inputs["Value"])
    l.new(hoehe.outputs["Result"], verlauf.inputs["Fac"])
    stopps = verlauf.color_ramp.elements
    stopps[0].position, stopps[0].color = 0.1, (0.20, 0.13, 0.09, 1)
    stopps[1].position, stopps[1].color = 0.95, (0.42, 0.52, 0.72, 1)
    for ort, farbe in ((0.42, (0.05, 0.06, 0.09, 1)), (0.62, (0.34, 0.36, 0.42, 1))):
        stopps.new(ort).color = farbe
    l.new(verlauf.outputs["Color"], umgebung.inputs["Color"])
    umgebung.inputs["Strength"].default_value = 0.75
    pfad = n.new("ShaderNodeLightPath")
    misch = n.new("ShaderNodeMixShader")
    l.new(pfad.outputs["Is Camera Ray"], misch.inputs["Fac"])
    l.new(umgebung.outputs[0], misch.inputs[1])
    l.new(sterne.outputs[0], misch.inputs[2])
    l.new(misch.outputs[0], aus.inputs["Surface"])


def licht(szene, name, richtung, staerke, farbe, winkel):
    d = bpy.data.lights.new(name, "SUN")
    d.energy = staerke
    d.color = farbe
    d.angle = math.radians(winkel)
    o = bpy.data.objects.new(name, d)
    o.rotation_euler = Vector(richtung).to_track_quat("Z", "Y").to_euler()
    szene.collection.objects.link(o)
    return o


def richte(szene, args):
    szene.render.engine = "CYCLES"
    prefs = bpy.context.preferences.addons["cycles"].preferences
    prefs.compute_device_type = "METAL"
    prefs.get_devices()
    for g in prefs.devices:
        g.use = g.type == "METAL"
    szene.cycles.device = "GPU"
    szene.cycles.samples = args.samples
    szene.cycles.use_denoising = True
    b, h = (int(v) for v in args.size.split("x"))
    szene.render.resolution_x, szene.render.resolution_y = b, h
    szene.render.image_settings.file_format = "PNG"
    szene.view_settings.view_transform = "AgX"
    szene.view_settings.look = "AgX - Medium High Contrast"


def main():
    p = argparse.ArgumentParser()
    p.add_argument("--out", required=True)
    p.add_argument("--size", default="1920x1080")
    p.add_argument("--samples", type=int, default=96)
    p.add_argument("--views")
    p.add_argument("--spiel", action="store_true")
    p.add_argument("--prefix", default="")
    p.add_argument("--glb", help="statt der Quellszene eine exportierte .glb rendern")
    args = p.parse_args(sys.argv[sys.argv.index("--") + 1:])
    if args.spiel and not args.glb:
        p.error("--spiel braucht --glb")
    ansichten = SPIEL if args.spiel else ANSICHTEN
    for o in list(bpy.data.objects):  # Startwürfel der leeren Werkseinstellung
        bpy.data.objects.remove(o)
    szene = bpy.context.scene
    if args.glb:
        bpy.ops.import_scene.gltf(filepath=os.path.abspath(args.glb))
    else:
        kestrel.build()
    richte(szene, args)
    if args.spiel:
        spielmaterialien()
        schein = spielwelt(szene)
        szene.view_settings.view_transform = "Standard"
        szene.view_settings.look = "None"
        szene.render.image_settings.file_format = "OPEN_EXR"
        sonne = licht(szene, "Sonne", (0, -1, 0), 7500 * BELICHTUNG, (1.0, 1.0, 1.0), 0.5)
        fuell = None
    else:
        welt(szene)
        sonne = licht(szene, "Sonne", (0, -1, 0), 4.6, (1.0, 0.95, 0.88), 0.5)
        fuell = licht(szene, "Fuelllicht", (0, 1, 0), 0.5, (0.45, 0.6, 1.0), 20)
    kamera = bpy.data.objects.new("Kamera", bpy.data.cameras.new("Kamera"))
    szene.collection.objects.link(kamera)
    szene.camera = kamera
    kamera.data.sensor_fit = "VERTICAL"
    kamera.data.clip_end = 5000
    os.makedirs(args.out, exist_ok=True)
    for name in (args.views or ",".join(ansichten)).split(","):
        auge, ziel, winkel, s = ansichten[name]
        kamera.location = auge
        kamera.rotation_euler = (Vector(ziel) - Vector(auge)).to_track_quat("-Z", "Y").to_euler()
        # to_track_quat hält Y oben; hier ist Z oben
        vor = (Vector(ziel) - Vector(auge)).normalized()
        rechts = vor.cross(Vector((0, 0, 1))).normalized()
        from mathutils import Matrix
        kamera.rotation_euler = Matrix((rechts, rechts.cross(vor), -vor)).transposed().to_euler()
        kamera.data.angle_y = math.radians(winkel)
        s = Vector(s).normalized()
        sonne.rotation_euler = s.to_track_quat("Z", "Y").to_euler()
        datei = os.path.join(os.path.abspath(args.out), f"{args.prefix}{name}.png")
        if fuell:
            # Fülllicht von der Gegenseite, aber auf der Seite der Kamera
            f = (-s * 0.6 + Vector(auge).normalized() * 0.5 + Vector((0, 0, -0.5))).normalized()
            fuell.rotation_euler = f.to_track_quat("Z", "Y").to_euler()
            szene.render.filepath = datei
        else:
            for k in range(3):
                schein.inputs[k].default_value = s[k]
            szene.render.filepath = datei[:-4] + ".exr"
        bpy.ops.render.render(write_still=True)
        if not fuell:
            entwickle(szene.render.filepath, datei)
        print("BILD", datei)


if __name__ == "__main__":
    main()
