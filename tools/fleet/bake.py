"""Builds the ships of the fleet, bakes their surfaces with the materials of
`tools/ship` and writes their `.glb` files, the way `tools/ship/export.py` does it
for the Kestrel: one mesh and one material per atlas with baked colour, ORM,
normal and emission textures, and the folding arrays as node trees of a few shared
meshes with an atlas of their own ("Segel"), folded. Repeated parts (the
Albatross's containers) share their meshes and the atlas "Fracht". Guns are not
part of the files.

Metres; Blender nose +X, up +Z, starboard -Y; exported with +Y up:
gltf = (blender.x, blender.z, -blender.y).

Run: blender -b --factory-startup -P tools/fleet/bake.py --
        swift|albatross|heron|dock_adapter [--work DIR] [--out FILE]
"""
import argparse
import json
import os
import sys
import tempfile
import time

sys.dont_write_bytecode = True
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

import bmesh
import bpy
import numpy as np
from mathutils import Matrix, Vector

import fleet
import adapter
import array_bake
import atlas
import common
import surface
import export as ship_export  # tools/ship/export.py

HELPERS = ("shell_random", "shell_size", "shell_width", "uv_copy")
# the Kestrel stores the normal maps of the ship as PNG; at these sizes JPEG keeps the files small
FORMATS = {"normal": "JPEG"}
SHARED = "Fracht"  # atlas of the repeated parts


def only_attribute(mesh, name):
    if name in mesh.attributes:
        mesh.attributes.remove(mesh.attributes[name])


def bake_shared(ship, size, folder, trees):
    """Unwrap and bake every repeated mesh once, standing alone far from the ship,
    and give the results to all its copies."""
    keys = sorted(ship.shared_meshes)
    standing, charts, dims = {}, [], []
    for number, key in enumerate(keys):
        mesh = ship.shared_meshes[key].copy()
        mesh.transform(Matrix.Translation((0.0, -300.0 - 30.0 * number, 0.0)))
        mesh.attributes.new("uv_copy", "FLOAT", "FACE")
        mesh.attributes.new("role", "INT", "FACE").data.foreach_set("value", [number] * len(mesh.polygons))
        mesh.uv_layers.new(name="UVMap")
        o = bpy.data.objects.new("Bake" + key, mesh)
        bpy.context.scene.collection.objects.link(o)
        standing[key] = o
        corners = [v.co for v in mesh.vertices]
        for n, chart, _ in atlas.islands(o, np.zeros(len(mesh.polygons), dtype=bool), {}):
            uv, extent = atlas.project(mesh, corners, n, chart)
            charts.append((o, chart, uv))
            dims.append(extent)
    dims = np.array(dims)
    lower, upper = 1.0, 2000.0
    for _ in range(26):
        middle = (lower + upper) / 2
        if atlas.pack(dims, middle, atlas.GAP) is None:
            upper = middle
        else:
            lower = middle
    for (o, chart, uv), p in zip(charts, atlas.pack(dims, lower, atlas.GAP)):
        loft = o.data.uv_layers["UVMap"].data
        k = 0
        for i in chart:
            for l in o.data.polygons[i].loop_indices:
                loft[l].uv = (p + uv[k] * lower + 0.5) / 4096
                k += 1
    print("ATLAS", SHARED, {"cm_per_pixel_at_4096": 100.0 / lower, "charts": len(charts)}, flush=True)
    bpy.ops.object.select_all(action="DESELECT")
    for o in standing.values():
        o.select_set(True)
    joined = standing[keys[0]]
    bpy.context.view_layer.objects.active = joined
    bpy.ops.object.join()
    bm = bmesh.new()
    bm.from_mesh(joined.data)
    bmesh.ops.triangulate(bm, faces=bm.faces)
    bm.to_mesh(joined.data)
    bm.free()
    joined.name = joined.data.name = SHARED
    files = surface.bake({SHARED: joined}, trees, size, folder, None, FORMATS)
    meshes = {}
    for number, key in enumerate(keys):
        mesh = joined.data.copy()
        bm = bmesh.new()
        bm.from_mesh(mesh)
        layer = bm.faces.layers.int["role"]
        bmesh.ops.delete(bm, geom=[f for f in bm.faces if f[layer] != number], context="FACES")
        bm.to_mesh(mesh)
        bm.free()
        mesh.transform(Matrix.Translation((0.0, 300.0 + 30.0 * number, 0.0)))
        mesh.attributes.remove(mesh.attributes["role"])
        mesh.name = key
        meshes[key] = mesh
    bpy.data.objects.remove(joined)
    old = {ship.shared_meshes[key]: meshes[key] for key in keys}
    for o in ship.shared.objects:
        o.data = old[o.data]
    return files


def bake_fixed(ship, layout, symmetry, sizes, folder, trees):
    """One atlas per group of fixed parts; returns ({atlas: object}, files)."""
    listed = {n for names in layout.values() for n in names}
    present = {o.name for o in ship.collection.objects}
    if present - listed:
        raise ValueError(f"parts without an atlas: {present - listed}")
    atlas.ATLASES = {k: tuple(n for n in names if n in present) for k, names in layout.items()}
    atlas.SYMMETRY = symmetry
    values = atlas.unwrap(ship.collection)
    print("ATLAS", json.dumps(values), flush=True)
    objects = atlas.join_groups(ship.collection)
    files = {}
    for name, obj in objects.items():
        files.update(surface.bake({name: obj}, trees, sizes[name], folder, None, FORMATS))
    return objects, files


def finish(mesh, material):
    mesh.materials.clear()
    mesh.materials.append(material)
    mesh.polygons.foreach_set("material_index", [0] * len(mesh.polygons))
    for a in HELPERS:
        only_attribute(mesh, a)


def write(objects, target):
    bpy.ops.object.select_all(action="DESELECT")
    for o in objects:
        o.select_set(True)
    os.makedirs(os.path.dirname(os.path.abspath(target)), exist_ok=True)
    bpy.ops.export_scene.gltf(
        filepath=os.path.abspath(target), export_format="GLB", use_selection=True, export_yup=True,
        export_apply=True, export_texcoords=True, export_normals=True, export_tangents=True,
        export_materials="EXPORT", export_image_format="AUTO", export_cameras=False, export_lights=False,
        export_animations=False, export_extras=False, export_attributes=True, export_draco_mesh_compression_enable=False)
    print(f"GLB {os.path.abspath(target)} {os.path.getsize(target) / 1e6:.1f} MB", flush=True)


def ship_file(name, folder, target):
    module, ship = fleet.build(name, bake=True)
    trees = ship.trees
    for o in ship.moving.objects:  # `array_bake` writes these itself
        for a in HELPERS:
            only_attribute(o.data, a)
    files = {}
    if ship.shared_meshes:
        files.update(bake_shared(ship, module.TEXTURES[SHARED], folder, trees))
    objects, fixed = bake_fixed(ship, module.ATLASES, module.SYMMETRY, module.TEXTURES, folder, trees)
    files.update(fixed)
    ship.use_fold()
    files.update(array_bake.bake(ship.moving, trees, module.TEXTURES["Segel"] * array_bake.SIZE_SHARE, folder))
    for atlas_name, o in objects.items():
        finish(o.data, ship_export.final_material(atlas_name, files[atlas_name]))
    if ship.shared_meshes:
        material = ship_export.final_material(SHARED, files[SHARED])
        for mesh in {o.data for o in ship.shared.objects}:
            finish(mesh, material)
    sail = ship_export.final_material(array_bake.NAME, files[array_bake.NAME])
    for mesh in {o.data for o in ship.moving.objects}:
        finish(mesh, sail)
    ship.fold(0.0)
    write(list(objects.values()) + list(ship.shared.objects) + list(ship.moving.objects), target)


def adapter_file(folder, target):
    """`dock_adapter.glb`: one node "Adapter"; its origin is the middle of the
    station's ring face, +X points out of the port."""
    s = common.Ship("dockadapter", hatch=(1000.0, 0.0, 0.0), stern=-100.0, nose=-50.0, drive_x=-100.0, unbroken=True)
    s.wear_at = Vector((1000.0, 0.0, 0.0))
    adapter.build(s.shells("Adapter"), Matrix())
    s.thrusters.append(dict(pos=Vector((1000.0, 0.0, 0.0))))
    s.finish(bake=True)
    objects, files = bake_fixed(s, {"Adapter": ("Adapter",)}, {}, {"Adapter": 1024}, folder, s.trees)
    for name, o in objects.items():
        finish(o.data, ship_export.final_material(name, files[name]))
    write(list(objects.values()), target)


def main():
    p = argparse.ArgumentParser()
    p.add_argument("name", choices=fleet.SHIPS + ("dock_adapter",))
    p.add_argument("--work", default=os.path.join(tempfile.gettempdir(), "fleet_textures"))
    p.add_argument("--out")
    args = p.parse_args(fleet.arguments())
    t0 = time.time()
    fleet.clear()
    folder = os.path.join(args.work, args.name)
    target = args.out or os.path.join(fleet.ASSETS, f"{args.name}.glb")
    if args.name == "dock_adapter":
        adapter_file(folder, target)
    else:
        ship_file(args.name, folder, target)
    print(f"DONE {args.name} after {time.time() - t0:.0f} s")


if __name__ == "__main__":
    main()
