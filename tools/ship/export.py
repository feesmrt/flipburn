"""Builds the Kestrel, bakes the surfaces and writes the .glb.

The result has one mesh and one material per atlas, with baked colour, ORM, normal
and emission textures. Metres; Blender nose +X, up +Z, starboard -Y; exported with
+Y up: gltf = (blender.x, blender.z, -blender.y).

Run: blender -b --factory-startup -P tools/ship/export.py --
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
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

import atlas
import kestrel
import surface

TARGET = os.path.join(HERE, "..", "..", "crates", "game", "assets", "kestrel.glb")
EMISSION_STRENGTH = 2.0


def occlusion_group():
    """The node group through which the glTF exporter picks up ambient occlusion."""
    g = bpy.data.node_groups.get("glTF Material Output")
    if g is None:
        g = bpy.data.node_groups.new("glTF Material Output", "ShaderNodeTree")
        g.interface.new_socket("Occlusion", in_out="INPUT", socket_type="NodeSocketFloat")
        g.nodes.new("NodeGroupInput")
    return g


def final_material(name, files):
    """Standard PBR material from the baked images."""
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    n, l = m.node_tree.nodes, m.node_tree.links
    p = n["Principled BSDF"]

    def image_node(pass_name):
        """Image texture node for one baked pass."""
        k = n.new("ShaderNodeTexImage")
        k.image = bpy.data.images.load(files[pass_name])
        k.image.colorspace_settings.name = surface.PASSES[pass_name][0]
        return k

    l.new(image_node("farbe").outputs["Color"], p.inputs["Base Color"])
    orm = image_node("orm")
    split_rgb = n.new("ShaderNodeSeparateColor")
    l.new(orm.outputs["Color"], split_rgb.inputs["Color"])
    l.new(split_rgb.outputs["Green"], p.inputs["Roughness"])
    l.new(split_rgb.outputs["Blue"], p.inputs["Metallic"])
    occlusion = n.new("ShaderNodeGroup")
    occlusion.node_tree = occlusion_group()
    l.new(split_rgb.outputs["Red"], occlusion.inputs["Occlusion"])
    normal_map = n.new("ShaderNodeNormalMap")
    l.new(image_node("normal").outputs["Color"], normal_map.inputs["Color"])
    l.new(normal_map.outputs["Normal"], p.inputs["Normal"])
    l.new(image_node("leuchten").outputs["Color"], p.inputs["Emission Color"])
    p.inputs["Emission Strength"].default_value = EMISSION_STRENGTH
    return m


def bake_ship(size, folder, only=None):
    """Build, unwrap, bake at `size` pixels into `folder`; `only` restricts the passes.

    Returns (objects per atlas, statistics, image files)."""
    for o in list(bpy.data.objects):
        bpy.data.objects.remove(o)
    t0 = time.time()
    collection = kestrel.build()
    atlas.shell_attributes(collection)
    trees = surface.materials()
    surface.markings(trees, collection)
    values = atlas.unwrap(collection)
    print("ATLAS", json.dumps(values), f"{time.time() - t0:.0f} s", flush=True)
    objects = atlas.join_groups(collection)
    files = surface.bake(objects, trees, size, folder, only)
    return objects, values, files


def export_glb(objects, files, target):
    """Give each atlas object its baked material, drop the helper attributes and write the .glb."""
    for name, obj in objects.items():
        mesh = obj.data
        mesh.materials.clear()
        mesh.materials.append(final_material(name, files[name]))
        mesh.polygons.foreach_set("material_index", [0] * len(mesh.polygons))
        for a in ("shell_random", "shell_size", "shell_width", "uv_copy"):
            mesh.attributes.remove(mesh.attributes[a])
    bpy.ops.object.select_all(action="DESELECT")
    for obj in objects.values():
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
    p.add_argument("--size", type=int, default=4096)
    p.add_argument("--out", default=TARGET)
    p.add_argument("--work", default=os.path.join(tempfile.gettempdir(), "kestrel_textures"))
    args = p.parse_args(sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else [])
    t0 = time.time()
    objects, _, files = bake_ship(args.size, args.work)
    export_glb(objects, files, args.out)
    print(f"GLB {os.path.abspath(args.out)} {os.path.getsize(args.out) / 1e6:.1f} MB after {time.time() - t0:.0f} s")


if __name__ == "__main__":
    main()
