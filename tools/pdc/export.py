"""Builds the gun, bakes one atlas with the surfaces of the ship and writes pdc.glb.

The paints, metal, glow and window materials are those of `tools/ship/surface.py`,
the unwrapping is `tools/ship/atlas.py`. Their patterns are computed from world
positions, so the gun is baked `SCALE` times larger: plates and scratches come out
half as big as on the ship. The parts are pulled apart while unwrapping and
baking, so that no moving part leaves its shadow on another one.

Run: blender -b --factory-startup -P tools/pdc/export.py --
        [--size 2048] [--out crates/game/assets/pdc.glb] [--work DIR]
"""
import argparse
import json
import os
import sys
import tempfile
import time

import bmesh
import bpy
from mathutils import Matrix, Vector

sys.dont_write_bytecode = True
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.path.insert(0, os.path.join(HERE, "..", "ship"))

import atlas
import model
import surface
import export as ship_export  # tools/ship/export.py, found before this file by name

TARGET = os.path.join(HERE, "..", "..", "crates", "game", "assets", "pdc.glb")
SCALE = 2.0
# where each part sits while baking (gun coordinates before scaling); barrels stay on the X axis
APART = {"Base": (8.0, 0, -1.5), "Turret": (8.0, 0, -1.5), "Cradle": (19.0, 0, -1.75), "Barrels": (27.0, 0, -1.75)}


def bake_matrix(name):
    """From gun coordinates of part `name` to the space it is baked in."""
    return Matrix.Scale(SCALE, 4) @ Matrix.Translation(APART[name])


def build_and_bake(size, folder):
    """Returns (part name -> object in gun coordinates, image files)."""
    for o in list(bpy.data.objects):
        bpy.data.objects.remove(o)
    collection = model.build()
    for o in collection.objects:
        o.data.transform(bake_matrix(o.name))
    atlas.SHELL_ORDER = model.PARTS
    atlas.ATLASES = {"PDC": model.PARTS}
    atlas.SYMMETRY = {"Barrels": (60.0, -2.0)}
    atlas.shell_attributes(collection)
    for name in ("Radiator", "RadiatorPipe"):  # unused, but `surface.materials` wants them all
        bpy.data.materials.new(name)
    trees = surface.materials()
    # a 2048 px normal map as PNG alone would be 4 MB; high quality JPEG keeps the file small
    surface.PASSES["normal"] = ("Non-Color", 8, "JPEG")
    values = atlas.unwrap(collection)
    print("ATLAS", json.dumps(values), flush=True)
    for number, name in enumerate(model.PARTS):
        mesh = collection.objects[name].data
        mesh.attributes.new("part", "INT", "FACE").data.foreach_set("value", [number] * len(mesh.polygons))
    joined = atlas.join_groups(collection)["PDC"]
    files = surface.bake({"PDC": joined}, trees, size, folder)
    parts = {}
    for number, name in enumerate(model.PARTS):
        mesh = joined.data.copy()
        bm = bmesh.new()
        bm.from_mesh(mesh)
        layer = bm.faces.layers.int["part"]
        bmesh.ops.delete(bm, geom=[f for f in bm.faces if f[layer] != number], context="FACES")
        bm.to_mesh(mesh)
        bm.free()
        mesh.transform(bake_matrix(name).inverted())
        obj = bpy.data.objects.new("part " + name, mesh)
        bpy.context.scene.collection.objects.link(obj)
        parts[name] = obj
    bpy.data.objects.remove(joined)
    return parts, files


def export_glb(parts, files, target):
    """One shared material, the node tree of the game, then write the file."""
    material = ship_export.final_material("PDC", files["PDC"])
    for obj in parts.values():
        mesh = obj.data
        mesh.materials.clear()
        mesh.materials.append(material)
        mesh.polygons.foreach_set("material_index", [0] * len(mesh.polygons))
        for a in ("shell_random", "shell_size", "shell_width", "uv_copy", "part"):
            mesh.attributes.remove(mesh.attributes[a])
    muzzle = model.assemble(parts)
    bpy.ops.object.select_all(action="DESELECT")
    for obj in [*parts.values(), muzzle]:
        obj.select_set(True)
    os.makedirs(os.path.dirname(os.path.abspath(target)), exist_ok=True)
    bpy.ops.export_scene.gltf(
        filepath=os.path.abspath(target), export_format="GLB", use_selection=True, export_yup=True,
        export_apply=True, export_texcoords=True, export_normals=True, export_tangents=True,
        export_materials="EXPORT", export_image_format="AUTO", export_cameras=False, export_lights=False,
        export_animations=False, export_extras=False, export_attributes=True, export_draco_mesh_compression_enable=False)


def main():
    """Command line entry point."""
    p = argparse.ArgumentParser()
    p.add_argument("--size", type=int, default=2048, choices=(1024, 2048))
    p.add_argument("--out", default=TARGET)
    p.add_argument("--work", default=os.path.join(tempfile.gettempdir(), "pdc_textures"))
    args = p.parse_args(sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else [])
    t0 = time.time()
    parts, files = build_and_bake(args.size, args.work)
    export_glb(parts, files, args.out)
    print(f"GLB {os.path.abspath(args.out)} {os.path.getsize(args.out) / 1e6:.1f} MB after {time.time() - t0:.0f} s")


if __name__ == "__main__":
    main()
