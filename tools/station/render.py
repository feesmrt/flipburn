"""Acceptance renders of the build scene (Cycles on the GPU).

The stations with docked ships above an Earth, and a catalogue of all parts.
Metres, Blender axes (up +Z).

Run: blender -b --factory-startup -P tools/station/render.py -- --out DIR
        [--views hub,hub_dock,depot,depot_dock,yard,yard_dock,all,parts]
        [--size 1920x1080] [--samples 96] [--prefix a_]
"""
import argparse
import importlib.util
import math
import os
import sys

import bpy
from mathutils import Matrix, Vector

sys.dont_write_bytecode = True
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import build
import kit
import parts
import ship

_spec = importlib.util.spec_from_file_location("ship_render", os.path.join(kit.SHIP_DIR, "render.py"))
ship_render = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(ship_render)

SUN = Vector((0.38, -0.42, 0.82)).normalized()
EARTH_MAP = os.path.join(kit.SHIP_DIR, "..", "..", "crates", "game", "assets", "planets", "earth_day.jpg")
EARTH_R = 60000.0
ORBIT = EARTH_R * 420 / 6371  # altitude in the same proportion as 420 km

VIEWS = ("hub", "hub_dock", "depot", "depot_dock", "yard", "yard_dock", "all", "parts")


def earth(scene):
    """Textured globe with clouds, haze and a thin halo below the stations."""
    bpy.ops.mesh.primitive_uv_sphere_add(segments=384, ring_count=192, radius=EARTH_R)
    globe = bpy.context.object
    globe.name = "earth"
    bpy.ops.object.shade_smooth()
    m = bpy.data.materials.new("earth")
    m.use_nodes = True
    n, l = m.node_tree.nodes, m.node_tree.links
    p = n["Principled BSDF"]
    tex = n.new("ShaderNodeTexImage")
    tex.image = bpy.data.images.load(os.path.abspath(EARTH_MAP))
    tex.interpolation = "Cubic"
    clouds = n.new("ShaderNodeTexImage")
    clouds.image = bpy.data.images.load(os.path.abspath(EARTH_MAP.replace("day", "clouds")))
    clouds.image.colorspace_settings.name = "Non-Color"
    mix = n.new("ShaderNodeMix")
    mix.data_type = "RGBA"
    l.new(clouds.outputs["Color"], mix.inputs[0])
    l.new(tex.outputs["Color"], mix.inputs[6])
    mix.inputs[7].default_value = (0.7, 0.73, 0.78, 1)
    dim = n.new("ShaderNodeVectorMath")
    dim.operation = "SCALE"
    dim.inputs["Scale"].default_value = 0.27
    l.new(mix.outputs[2], dim.inputs[0])
    l.new(dim.outputs[0], p.inputs["Base Color"])
    p.inputs["Roughness"].default_value = 0.9
    p.inputs["Specular IOR Level"].default_value = 0.05
    # haze veil: bluish towards the horizon
    facing = n.new("ShaderNodeLayerWeight")
    facing.inputs["Blend"].default_value = 0.5
    power = n.new("ShaderNodeMath")
    power.operation = "POWER"
    power.inputs[1].default_value = 4.0
    l.new(facing.outputs["Facing"], power.inputs[0])
    scale = n.new("ShaderNodeMath")
    scale.operation = "MULTIPLY"
    scale.inputs[1].default_value = 0.3
    l.new(power.outputs[0], scale.inputs[0])
    p.inputs["Emission Color"].default_value = (0.18, 0.42, 0.95, 1)
    l.new(scale.outputs[0], p.inputs["Emission Strength"])
    globe.data.materials.append(m)
    globe.location = (0, 0, -(EARTH_R + ORBIT))
    globe.rotation_euler = (math.radians(62), math.radians(12), math.radians(200))
    # thin fringe above the horizon
    bpy.ops.mesh.primitive_uv_sphere_add(segments=384, ring_count=192, radius=EARTH_R * 1.012)
    halo = bpy.context.object
    halo.name = "halo"
    bpy.ops.object.shade_smooth()  # else the fringe shows stripes
    halo.location = globe.location
    h = bpy.data.materials.new("halo")
    h.use_nodes = True
    n, l = h.node_tree.nodes, h.node_tree.links
    n.clear()
    out = n.new("ShaderNodeOutputMaterial")
    geom = n.new("ShaderNodeNewGeometry")
    dot = n.new("ShaderNodeVectorMath")
    dot.operation = "DOT_PRODUCT"
    l.new(geom.outputs["Normal"], dot.inputs[0])
    l.new(geom.outputs["Incoming"], dot.inputs[1])
    def smooth(lo, hi):
        """Smoothstep of the view dot product between lo and hi."""
        k = n.new("ShaderNodeMapRange")
        k.interpolation_type = "SMOOTHSTEP"
        k.inputs["From Min"].default_value = lo
        k.inputs["From Max"].default_value = hi
        l.new(dot.outputs["Value"], k.inputs["Value"])
        return k.outputs["Result"]

    # bright at the rim of the globe (dot product 0.154), fading outwards and inwards
    out_, in_ = smooth(0.02, 0.154), smooth(0.154, 0.36)
    inverse = n.new("ShaderNodeMath")
    inverse.operation = "SUBTRACT"
    inverse.inputs[0].default_value = 1.0
    l.new(in_, inverse.inputs[1])
    square = n.new("ShaderNodeMath")
    square.operation = "MULTIPLY"
    l.new(out_, square.inputs[0])
    l.new(inverse.outputs[0], square.inputs[1])
    clear_ = n.new("ShaderNodeBsdfTransparent")
    glow = n.new("ShaderNodeEmission")
    glow.inputs["Color"].default_value = (0.2, 0.45, 1.0, 1)
    l.new(square.outputs[0], glow.inputs["Strength"])
    add = n.new("ShaderNodeAddShader")
    l.new(clear_.outputs[0], add.inputs[0])
    l.new(glow.outputs[0], add.inputs[1])
    l.new(add.outputs[0], out.inputs["Surface"])
    halo.data.materials.append(h)
    halo.visible_shadow = False
    halo.visible_diffuse = False
    halo.visible_glossy = False


def camera(scene):
    """New scene camera."""
    cam = bpy.data.objects.new("camera", bpy.data.cameras.new("camera"))
    scene.collection.objects.link(cam)
    scene.camera = cam
    cam.data.sensor_fit = "HORIZONTAL"
    cam.data.clip_start = 1.0
    cam.data.clip_end = 500000
    return cam


def aim(cam, eye, target):
    """Point the camera from `eye` to `target` with Z up."""
    fwd = (target - eye).normalized()
    right = fwd.cross(Vector((0, 0, 1))).normalized()
    cam.location = eye
    cam.rotation_euler = Matrix((right, right.cross(fwd), -fwd)).transposed().to_euler()


def fit(cam, points, toward, angle, aspect, margin=1.06):
    """Place the camera in direction `toward` such that all points are in the picture."""
    toward = Vector(toward).normalized()
    fwd = -toward
    right = fwd.cross(Vector((0, 0, 1))).normalized()
    up = right.cross(fwd)
    th = math.tan(math.radians(angle) / 2)
    tv = th / aspect
    cam.data.angle_x = math.radians(angle)
    mid = sum(points, Vector()) / len(points)
    for _ in range(6):
        rel = [(p - mid) for p in points]
        xs, ys, zs = [r.dot(right) for r in rel], [r.dot(up) for r in rel], [r.dot(fwd) for r in rel]
        dist = max(max(abs(x) * margin / th - z, abs(y) * margin / tv - z) for x, y, z in zip(xs, ys, zs))
        px = [x / (dist + z) for x, z in zip(xs, zs)]
        py = [y / (dist + z) for y, z in zip(ys, zs)]
        mid = mid + right * (max(px) + min(px)) / 2 * dist + up * (max(py) + min(py)) / 2 * dist
    aim(cam, mid + toward * dist, mid)


def corners(objects):
    """A sample of the world vertices of the meshes, for framing."""
    pts = []
    for o in objects:
        if o.type == "MESH":
            step = max(len(o.data.vertices) // 120, 1)
            pts += [o.matrix_world @ o.data.vertices[i].co for i in range(0, len(o.data.vertices), step)]
    return pts


def station_objects(st):
    """All mesh objects of a station."""
    return [o for _, _, objs in st.parts.values() for o in objs]


# station: (view direction of the overview, occupied ports)
OVERVIEW = {
    "hub": ((0.62, -0.66, 0.36), (1, 2)),
    "depot": ((0.45, -0.78, 0.40), (1,)),
    "yard": ((0.55, -0.72, 0.40), (1,)),
}
# station: (port in the close-up, occupied ports, eye and target relative to the port in
# (approach axis, nose, side), field of view)
CLOSE = {
    "hub": (4, (4, 2), (-18, 40, 52), (0, -8, 0), 62),
    "depot": (1, (1, 2), (2, 52, 34), (-3, -6, 0), 62),
    "yard": (2, (2,), (2, 52, 34), (-3, -6, 0), 62),
}


def render_parts(scene):
    """All parts of the kit singly in a grid, same scale per row."""
    mats = __import__("materials").all_materials()
    catalog = [
        [("Node", parts.node()), ("Module", parts.module(30, 6.0, 0.6)), ("Docking tower", parts.module(
            40, 8.5, 0.7, [(20.0, f, "L") for f in ("+y", "+z", "-y", "-z")])), ("Bearing", parts.bearing()),
         ("Control room", parts.command())],
        [("Truss", parts.truss(48, 8.0, [(24.0, "+z", "S")])), ("Docking arm", parts.dock_arm()),
         ("Tank cluster", parts.tank_cluster()), ("Cargo rack", parts.cargo_rack()), ("Antenna", parts.antenna()),
         ("Sign", parts.sign("HAFEN 1", 4.0))],
        [("Solar wing", parts.solar_wing(52, 20)), ("Radiator", parts.radiator(42, 16)),
         ("Crane", parts.crane(20, 18))],
        [("Shipyard frame", parts.shipyard_frame(52, 40, 32, 16)), ("Workpiece", parts.hull_frame(44, 8)),
         ("Habitat ring", parts.wheel(34, 12, 4, 6, 8, 6))],
    ]
    everything = []
    z = 0.0
    above = None
    for row in catalog:
        x = 0.0
        row_objs = []
        for label, part in row:
            st = kit.assemble(f"cat_{label}", [("p", part, {})], {"base": mats["base"], "paint": {
                f"cat_{label}": mats["paint"]["hub"]}})
            objs = st.parts["p"][2]
            root = st.collection.objects[f"cat_{label}"]
            # at an angle, so that shape and depth can be read
            turn = Matrix.Rotation(math.radians(-32), 4, "Z")
            if label in ("Habitat ring",):
                turn = Matrix.Rotation(math.radians(-62), 4, "Z")
            if label in ("Solar wing", "Radiator"):
                turn = Matrix.Rotation(math.radians(18), 4, "Z") @ Matrix.Rotation(math.radians(55), 4, "X")
            if label in ("Workpiece",):
                turn = Matrix.Rotation(math.radians(-90), 4, "Y") @ Matrix.Rotation(math.radians(35), 4, "Z")
            root.matrix_world = turn
            bpy.context.view_layer.update()
            pts = corners(objs)
            lo = [min(p[i] for p in pts) for i in range(3)]
            hi = [max(p[i] for p in pts) for i in range(3)]
            root.matrix_world = Matrix.Translation((x - lo[0], -(lo[1] + hi[1]) / 2, -(lo[2] + hi[2]) / 2)) @ turn
            row_objs.append((label, x + (hi[0] - lo[0]) / 2, hi[2] - lo[2], objs))
            x += hi[0] - lo[0] + 16
        width = x - 16
        height = max(h for _, _, h, _ in row_objs)
        if above is not None:
            z -= above / 2 + height / 2 + 24
        above = height
        for label, cx, h, objs in row_objs:
            root = objs[0].parent if objs[0].parent.parent is None else objs[0].parent.parent
            root.location.x -= width / 2
            root.location.z += z
            curve = bpy.data.curves.new(label, "FONT")
            curve.body = label
            curve.align_x = "CENTER"
            curve.size = 5.0
            text = bpy.data.objects.new(label, curve)
            scene.collection.objects.link(text)
            text.location = (cx - width / 2, -14, z - height / 2 - 7)
            text.rotation_euler = (math.radians(90), 0, 0)
            glow = bpy.data.materials.new("text")
            glow.use_nodes = True
            p = glow.node_tree.nodes["Principled BSDF"]
            p.inputs["Emission Color"].default_value = (0.8, 0.85, 0.9, 1)
            p.inputs["Emission Strength"].default_value = 1.0
            curve.materials.append(glow)
            everything += objs
    bpy.context.view_layer.update()
    return everything


def main():
    """Command line entry point."""
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", required=True)
    ap.add_argument("--views", default=",".join(VIEWS))
    ap.add_argument("--size", default="1920x1080")
    ap.add_argument("--samples", type=int, default=96)
    ap.add_argument("--prefix", default="")
    args = ap.parse_args(sys.argv[sys.argv.index("--") + 1:])
    os.makedirs(args.out, exist_ok=True)
    width, height = (int(v) for v in args.size.split("x"))
    stations = build.build()
    scene = bpy.context.scene
    ship_render.setup(scene, args)
    scene.render.use_persistent_data = True
    ship_render.sky_world(scene)
    sun = ship_render.add_sun(scene, "sun", SUN, 4.6, (1.0, 0.95, 0.88), 0.5)
    fill = ship_render.add_sun(scene, "earthshine", (-0.2, -0.3, -1), 0.9, (0.45, 0.6, 1.0), 40)
    earth(scene)
    cam = camera(scene)
    meshes = ship.load()
    for o in meshes:
        scene.collection.objects.unlink(o) if o.name in scene.collection.objects else None
        for c in list(o.users_collection):
            c.objects.unlink(o)
    base = {name: st.collection.objects[name] for name, st in stations.items()}

    def show(*names):
        """Render only the named stations."""
        for name, st in stations.items():
            for o in st.collection.objects:
                o.hide_render = name not in names

    extra = []

    def dock_ships(name, ports):
        """Place ships at these ports of a station."""
        st = stations[name]
        for k in ports:
            extra.extend(ship.place(meshes, ship.docked(base[name].matrix_world @ st.docks[k - 1][1]), f"{name}{k}"))

    for view in args.views.split(","):
        for o in extra:
            bpy.data.objects.remove(o)
        extra.clear()
        for name in stations:
            base[name].matrix_world = Matrix()
        bpy.context.view_layer.update()
        aspect = width / height
        scene.render.resolution_x, scene.render.resolution_y = width, height
        if view in OVERVIEW:
            toward, ports = OVERVIEW[view]
            show(view)
            dock_ships(view, ports)
            bpy.context.view_layer.update()
            fit(cam, corners(station_objects(stations[view])) + corners(extra), toward, 38, aspect)
        elif view.endswith("_dock"):
            name = view[:-5]
            port, ports, eye, target, angle = CLOSE[name]
            show(name)
            dock_ships(name, ports)
            m = stations[name].docks[port - 1][1]
            out, nose = m.to_3x3().col[0], m.to_3x3().col[2]
            side = out.cross(nose)
            if side.z < 0:
                side = -side
            world = lambda v: m.translation + out * v[0] + nose * v[1] + side * v[2]
            cam.data.angle_x = math.radians(angle)
            aim(cam, world(eye), world(target))
        elif view == "all":
            show(*stations)
            # side by side at the same scale, turned alike, with a long focal length
            yaw = Matrix.Rotation(math.radians(-38), 4, "Z")
            x = 0.0
            for name in ("hub", "depot", "yard"):
                base[name].matrix_world = yaw
                bpy.context.view_layer.update()
                dock_ships(name, OVERVIEW[name][1][:1])
                bpy.context.view_layer.update()
                pts = corners(station_objects(stations[name]))
                lo, hi = min(p.x for p in pts), max(p.x for p in pts)
                mid_y = (min(p.y for p in pts) + max(p.y for p in pts)) / 2
                shift = Matrix.Translation((x - lo, -mid_y, 0))
                base[name].matrix_world = shift @ yaw
                for o in extra:
                    if o.name.startswith(name):
                        o.matrix_world = shift @ o.matrix_world
                x += hi - lo + 28
            bpy.context.view_layer.update()
            pts = [p for st in stations.values() for p in corners(station_objects(st))] + corners(extra)
            fit(cam, pts, (0.0, -0.92, 0.39), 16, aspect, 1.03)
        elif view == "parts":
            show()
            catalog = render_parts(scene)
            bpy.data.objects["earth"].hide_render = bpy.data.objects["halo"].hide_render = True
            labels = [o.location for o in scene.collection.objects if o.type == "FONT"]
            fit(cam, corners(catalog) + [v.copy() for v in labels] + [v - Vector((0, 0, 3)) for v in labels],
                (0.0, -1.0, 0.10), 30, aspect, 1.05)
        scene.render.filepath = os.path.join(os.path.abspath(args.out), f"{args.prefix}{view}.png")
        bpy.ops.render.render(write_still=True)
        print("IMAGE", scene.render.filepath, flush=True)
        if view == "parts":  # clear the catalogue again
            for c in [c for c in scene.collection.children if c.name.startswith("cat_")]:
                for o in list(c.objects):
                    bpy.data.objects.remove(o)
                bpy.data.collections.remove(c)
            for o in [o for o in scene.collection.objects if o.type == "FONT"]:
                bpy.data.objects.remove(o)
            bpy.data.objects["earth"].hide_render = bpy.data.objects["halo"].hide_render = False


if __name__ == "__main__":
    main()
