"""Ports, parts and assembly. The geometry helpers come from tools/ship.

A part consists of pieces (shared meshes with a placement) and of ports. Locally
the port "root" points towards -X and the part grows towards +X. Metres; in the
station the sun is +Z and the ring axis +X.
"""
import os
import random
import sys
import zlib
from dataclasses import dataclass

import bpy
from mathutils import Matrix, Vector

sys.dont_write_bytecode = True
HERE = os.path.dirname(os.path.abspath(__file__))
SHIP_DIR = os.path.normpath(os.path.join(HERE, "..", "ship"))
# append at the end: check.py and render.py exist in both folders
if SHIP_DIR not in sys.path:
    sys.path.append(SHIP_DIR)

import geo

# append extra materials at the end: the numbers of the ship's stay the same
for name in ("Paint", "Solar", "Radiator", "Lamp", "LampRed", "LampGreen"):
    if name not in geo.MATERIALS:
        geo.MATERIALS.append(name)

TAG = "flipburn_station"
AXES = {"+x": (1, 0, 0), "-x": (-1, 0, 0), "+y": (0, 1, 0), "-y": (0, -1, 0), "+z": (0, 0, 1), "-z": (0, 0, -1)}


def axis(a):
    """Unit vector from a name of `AXES` or from a vector."""
    return Vector(AXES[a]) if isinstance(a, str) else Vector(a).normalized()


def frame(pos, direction, up):
    """4x4 with X = direction and Z = up."""
    x = Vector(direction).normalized()
    z = Vector(up)
    z = (z - x * z.dot(x)).normalized()
    return geo.frame_matrix(Vector(pos), x, z.cross(x), z)


@dataclass
class Port:
    """Connection point of a part."""
    pos: Vector
    direction: Vector
    up: Vector
    size: str  # "L" hull, "S" equipment, "W" rotary bearing
    reach: float  # mesh of both parts must lie this close; within it they may touch

    def frame(self):
        """Matrix of the port: X = direction, Z = up."""
        return frame(self.pos, self.direction, self.up)


REACH = {"L": 4.2, "S": 1.8, "W": 10.0}


class Part:
    """A building block: pieces, ports and optional docking frame and role."""
    def __init__(self):
        self.pieces = []  # (key, builder, matrix)
        self.ports = {}
        self.dock = None  # matrix of the docking port: X = approach axis, Z = ship nose
        self.role = None  # "wheel", "wing" or "radiator"; for the latter two the local Z axis is the face normal
        self.panels = []  # sample points on solar areas for the shadow check

    def piece(self, key, builder, matrix=None):
        """Add a mesh; `builder(shells, rng)` makes it, `key` identifies identical meshes."""
        self.pieces.append((key, builder, matrix or Matrix()))

    def port(self, name, pos, direction, size="L", up=None):
        """Add a port; `up` defaults to +Z, or +X for ports along Z."""
        d = axis(direction)
        if up is None:
            up = (0, 0, 1) if abs(d.z) < 0.9 else (1, 0, 0)
        self.ports[name] = Port(Vector(pos), d, Vector(up), size, REACH[size])


_meshes = {}


def mesh_for(key, builder, materials):
    """Every mesh is made once; all equal pieces share it. The random seed is derived from the key."""
    mesh = _meshes.get(key)
    if mesh is None:
        t = geo.Shells(key)
        builder(t, random.Random(zlib.crc32(key.encode())))
        holder = bpy.data.collections.new("_tmp")
        obj = t.to_object(holder, materials)
        mesh = obj.data
        bpy.data.objects.remove(obj)
        bpy.data.collections.remove(holder)
        _meshes[key] = mesh
    return mesh


def reset():
    """Forget the cached meshes."""
    _meshes.clear()


class Station:
    """An assembled station: parts with their world matrices, joints and docking ports."""
    def __init__(self, name, collection):
        self.name = name
        self.collection = collection
        self.parts = {}  # name -> (Part, world matrix, objects)
        self.joints = []  # (parent part, port, child, port)
        self.docks = []  # (name, matrix, part name)
        self.ring = None

    def port(self, part, port):
        """Port of a placed part in station coordinates."""
        p, m, _ = self.parts[part]
        q = p.ports[port]
        r = m.to_3x3()
        return Port(m @ q.pos, r @ q.direction, r @ q.up, q.size, q.reach)

    def add(self, name, part, at=None, own="root", up=None, offset=None):
        """Attach a part with its port `own` to `at` = "part.port".
        `up` is the world direction of the up axis of the port. `offset` shifts it on
        purpose (only for the counter tests)."""
        matrix = Matrix()
        if at:
            parent, port_name = at.split(".", 1)
            target = self.port(parent, port_name)
            mine = part.ports[own]
            d = target.direction
            u = axis(up) if up else target.up
            matrix = frame(target.pos, -d, u) @ mine.frame().inverted()
            self.joints.append((parent, port_name, name, own))
        if offset:
            matrix = Matrix.Translation(offset) @ matrix
        self.parts[name] = (part, matrix, [])
        return matrix


def assemble(name, rows, materials, origin=None):
    """Build a station from its parts list: (name, part, {attachment})."""
    collection = bpy.data.collections.new(name)
    collection[TAG] = True
    bpy.context.scene.collection.children.link(collection)
    st = Station(name, collection)
    for part_name, part, attach in rows:
        st.add(part_name, part, **attach)

    root = bpy.data.objects.new(name, None)
    collection.objects.link(root)
    if origin is not None:
        root.location = origin
    paint = geo.MATERIALS.index("Paint")
    for part_name, (part, matrix, objects) in st.parts.items():
        parent = root
        if part.role == "wheel":
            st.ring = part_name
            parent = bpy.data.objects.new(f"{name}.ring", None)
            collection.objects.link(parent)
            parent.parent = root
            parent.matrix_parent_inverse = Matrix()
            parent.matrix_basis = matrix
        for i, (key, builder, local) in enumerate(part.pieces):
            obj = bpy.data.objects.new(f"{name}.{part_name}.{i}", mesh_for(key, builder, materials["base"]))
            collection.objects.link(obj)
            obj.parent = parent
            obj.matrix_basis = local if part.role == "wheel" else matrix @ local
            obj.material_slots[paint].link = "OBJECT"
            obj.material_slots[paint].material = materials["paint"][name]
            objects.append(obj)
        if part.dock is not None:
            dock = matrix @ part.dock
            st.docks.append((f"dock_{len(st.docks) + 1}", dock, part_name))
            empty = bpy.data.objects.new(f"{name}.dock_{len(st.docks)}", None)
            empty.empty_display_type = "ARROWS"
            empty.empty_display_size = 6
            collection.objects.link(empty)
            empty.parent = root
            empty.matrix_basis = dock
    bpy.context.view_layer.update()
    return st
