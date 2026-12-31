"""Reads an exported ship back: the meshes of the file, posed by its data file."""
import json
import math
import os

import bpy
import numpy as np
from mathutils import Matrix, Vector

import fleet
import fold
import lift


def data(name):
    with open(os.path.join(fleet.HERE, f"{name}.json")) as f:
        return json.load(f)


class Ship:
    """An imported ship: `objects` as the file places them."""

    def __init__(self, name, objects):
        self.name, self.objects = name, objects
        self.data = data(name)
        self.hatch = Vector(self.data["hatch"]["point"])
        self.by_name = {o.name.split(".")[0]: o for o in objects}
        self.roots = [(o, None) for o in objects if o.parent is None]

    def use_fold(self):
        a = self.data["arrays"]
        fold.N, fold.H, fold.D = a["panel_pairs"], a["panel_height"], a["gap"]
        fold.AZIMUTHS, fold.X0, fold.R = tuple(a["azimuth_degrees"]), a["station_x"], a["root_radius"]
        fold.DY, fold.DZ = a["door_hinge"][1], a["door_hinge"][2]
        fold.HALF_INNER, fold.HALF_OUTER = a["panel_half_x"]
        lift.LIFT, lift.LIFT_SHARE = a["lift"], a["lift_share"]

    def fold(self, share, turn=0.0):
        """Pose the arrays; `turn` in radians. Call `place` afterwards if the ship
        does not stand at the origin."""
        self.use_fold()
        moving = {n: o for n, o in self.by_name.items() if n.startswith("Array")}
        lift.apply_blender(moving, share, turn)
        for o, _ in self.roots:
            if o.name.startswith("Array"):
                self.rest[o.name] = o.matrix_basis.copy()

    def place(self, matrix):
        """Put the whole ship at `matrix`, arrays as posed."""
        for o, _ in self.roots:
            o.matrix_basis = matrix @ self.rest[o.name]
        bpy.context.view_layer.update()

    def points(self):
        bpy.context.view_layer.update()
        return np.array([o.matrix_world @ v.co for o in self.objects for v in o.data.vertices])


def load(name):
    before = set(bpy.data.objects)
    bpy.ops.import_scene.gltf(filepath=os.path.join(fleet.ASSETS, f"{name}.glb"))
    ship = Ship(name, [o for o in bpy.data.objects if o not in before])
    bpy.context.view_layer.update()
    ship.rest = {o.name: o.matrix_basis.copy() for o, _ in ship.roots}
    return ship


def load_adapter(matrix):
    before = set(bpy.data.objects)
    bpy.ops.import_scene.gltf(filepath=os.path.join(fleet.ASSETS, "dock_adapter.glb"))
    added = [o for o in bpy.data.objects if o not in before]
    bpy.context.view_layer.update()
    for o in added:
        if o.parent is None:
            o.matrix_world = matrix @ o.matrix_world
    return added
