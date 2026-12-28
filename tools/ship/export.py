"""Baut die Kestrel, backt die Oberflächen und schreibt die .glb.

Aufruf: blender -b --factory-startup -P tools/ship/export.py --
        [--size 4096] [--out crates/game/assets/kestrel.glb] [--work DIR]
"""
import argparse
import json
import os
import sys
import tempfile
import time

import bpy

sys.dont_write_bytecode = True
HIER = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HIER)

import atlas
import kestrel
import surface

ZIEL = os.path.join(HIER, "..", "..", "crates", "game", "assets", "kestrel.glb")
LEUCHTSTAERKE = 2.0


def occlusion_gruppe():
    g = bpy.data.node_groups.get("glTF Material Output")
    if g is None:
        g = bpy.data.node_groups.new("glTF Material Output", "ShaderNodeTree")
        g.interface.new_socket("Occlusion", in_out="INPUT", socket_type="NodeSocketFloat")
        g.nodes.new("NodeGroupInput")
    return g


def fertiges_material(name, dateien):
    """Standard-PBR aus den gebackenen Bildern."""
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    n, l = m.node_tree.nodes, m.node_tree.links
    p = n["Principled BSDF"]

    def bild(gang):
        k = n.new("ShaderNodeTexImage")
        k.image = bpy.data.images.load(dateien[gang])
        k.image.colorspace_settings.name = surface.DURCHGAENGE[gang][0]
        return k

    l.new(bild("farbe").outputs["Color"], p.inputs["Base Color"])
    orm = bild("orm")
    teile = n.new("ShaderNodeSeparateColor")
    l.new(orm.outputs["Color"], teile.inputs["Color"])
    l.new(teile.outputs["Green"], p.inputs["Roughness"])
    l.new(teile.outputs["Blue"], p.inputs["Metallic"])
    aus = n.new("ShaderNodeGroup")
    aus.node_tree = occlusion_gruppe()
    l.new(teile.outputs["Red"], aus.inputs["Occlusion"])
    normal = n.new("ShaderNodeNormalMap")
    l.new(bild("normal").outputs["Color"], normal.inputs["Color"])
    l.new(normal.outputs["Normal"], p.inputs["Normal"])
    l.new(bild("leuchten").outputs["Color"], p.inputs["Emission Color"])
    p.inputs["Emission Strength"].default_value = LEUCHTSTAERKE
    return m


def baue_fertig(groesse, ordner, nur=None):
    """Baut, entfaltet, backt. Liefert (Objekte je Atlas, Kennzahlen)."""
    for o in list(bpy.data.objects):
        bpy.data.objects.remove(o)
    t0 = time.time()
    sammlung = kestrel.build()
    atlas.merkmale(sammlung)
    netze = surface.materialien()
    surface.kennungen(netze, sammlung)
    werte = atlas.entfalte(sammlung)
    print("ATLAS", json.dumps(werte), f"{time.time() - t0:.0f} s", flush=True)
    objekte = atlas.vereine(sammlung)
    dateien = surface.backe(objekte, netze, groesse, ordner, nur)
    return objekte, werte, dateien


def exportiere(objekte, dateien, ziel):
    for name, obj in objekte.items():
        netz = obj.data
        netz.materials.clear()
        netz.materials.append(fertiges_material(name, dateien[name]))
        netz.polygons.foreach_set("material_index", [0] * len(netz.polygons))
        for a in ("zufall", "groesse", "breite", "kopie"):
            netz.attributes.remove(netz.attributes[a])
    bpy.ops.object.select_all(action="DESELECT")
    for obj in objekte.values():
        obj.select_set(True)
    os.makedirs(os.path.dirname(os.path.abspath(ziel)), exist_ok=True)
    bpy.ops.export_scene.gltf(
        filepath=os.path.abspath(ziel), export_format="GLB", use_selection=True, export_yup=True,
        export_apply=True, export_texcoords=True, export_normals=True, export_tangents=True,
        export_materials="EXPORT", export_image_format="AUTO", export_cameras=False, export_lights=False,
        export_animations=False, export_extras=False, export_attributes=True, export_draco_mesh_compression_enable=False)


def main():
    p = argparse.ArgumentParser()
    p.add_argument("--size", type=int, default=4096)
    p.add_argument("--out", default=ZIEL)
    p.add_argument("--work", default=os.path.join(tempfile.gettempdir(), "kestrel_texturen"))
    args = p.parse_args(sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else [])
    t0 = time.time()
    objekte, _, dateien = baue_fertig(args.size, args.work)
    exportiere(objekte, dateien, args.out)
    print(f"GLB {os.path.abspath(args.out)} {os.path.getsize(args.out) / 1e6:.1f} MB nach {time.time() - t0:.0f} s")


if __name__ == "__main__":
    main()
