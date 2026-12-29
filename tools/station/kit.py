"""Anschlüsse, Teile und Zusammenbau. Die Geometriehilfen kommen aus tools/ship.

Ein Teil besteht aus Stücken (gemeinsam genutzte Netze mit Lage) und aus
Anschlüssen. Lokal zeigt die Wurzel „root“ nach -X, das Teil wächst nach +X.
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
# Hinten anhängen: check.py und render.py gibt es in beiden Ordnern.
if SHIP_DIR not in sys.path:
    sys.path.append(SHIP_DIR)

import geo

# Zusätzliche Stoffe hinten anhängen: die Nummern des Schiffs bleiben gleich.
for name in ("Paint", "Solar", "Radiator", "Lamp", "LampRed", "LampGreen"):
    if name not in geo.MATERIALIEN:
        geo.MATERIALIEN.append(name)

TAG = "flipburn_station"
AXES = {"+x": (1, 0, 0), "-x": (-1, 0, 0), "+y": (0, 1, 0), "-y": (0, -1, 0), "+z": (0, 0, 1), "-z": (0, 0, -1)}


def axis(a):
    return Vector(AXES[a]) if isinstance(a, str) else Vector(a).normalized()


def frame(pos, direction, up):
    """4x4 mit X = Richtung und Z = Oben."""
    x = Vector(direction).normalized()
    z = Vector(up)
    z = (z - x * z.dot(x)).normalized()
    return geo.rahmen(Vector(pos), x, z.cross(x), z)


@dataclass
class Port:
    pos: Vector
    direction: Vector
    up: Vector
    size: str  # "L" Rumpf, "S" Geräte, "W" Drehlager
    reach: float  # so nah muss Netz beider Teile liegen; dort dürfen sie sich berühren

    def frame(self):
        return frame(self.pos, self.direction, self.up)


REACH = {"L": 4.2, "S": 1.8, "W": 10.0}


class Part:
    def __init__(self):
        self.pieces = []  # (Schlüssel, Bauer, Matrix)
        self.ports = {}
        self.dock = None  # Matrix des Andockplatzes: X = Anflugachse, Z = Schiffsnase
        self.role = None  # "wing" oder "radiator": lokale Z-Achse ist die Flächennormale
        self.panels = []  # Probepunkte auf Solarflächen für die Schattenprüfung

    def piece(self, key, builder, matrix=None):
        self.pieces.append((key, builder, matrix or Matrix()))

    def port(self, name, pos, direction, size="L", up=None):
        d = axis(direction)
        if up is None:
            up = (0, 0, 1) if abs(d.z) < 0.9 else (1, 0, 0)
        self.ports[name] = Port(Vector(pos), d, Vector(up), size, REACH[size])


_meshes = {}


def mesh_for(key, builder, materials):
    """Jedes Netz entsteht einmal; alle gleichen Stücke teilen es sich."""
    mesh = _meshes.get(key)
    if mesh is None:
        t = geo.Teil(key)
        builder(t, random.Random(zlib.crc32(key.encode())))
        holder = bpy.data.collections.new("_tmp")
        obj = t.objekt(holder, materials)
        mesh = obj.data
        bpy.data.objects.remove(obj)
        bpy.data.collections.remove(holder)
        _meshes[key] = mesh
    return mesh


def reset():
    _meshes.clear()


class Station:
    def __init__(self, name, collection):
        self.name = name
        self.collection = collection
        self.parts = {}  # Name -> (Part, Weltmatrix, Objekte)
        self.joints = []  # (Elternteil, Anschluss, Kind, Anschluss)
        self.docks = []  # (Name, Matrix, Teilname)
        self.ring = None

    def port(self, part, port):
        p, m, _ = self.parts[part]
        q = p.ports[port]
        r = m.to_3x3()
        return Port(m @ q.pos, r @ q.direction, r @ q.up, q.size, q.reach)

    def add(self, name, part, at=None, own="root", up=None, offset=None):
        """Hängt ein Teil mit seinem Anschluss `own` an `at` = "teil.anschluss".
        `up` ist die Weltrichtung der Oben-Achse des Anschlusses. `offset` verschiebt
        absichtlich (nur für die Gegenproben)."""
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
    """Baut eine Station aus ihrer Bauliste: (Name, Teil, {Anbau})."""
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
    paint = geo.MATERIALIEN.index("Paint")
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
