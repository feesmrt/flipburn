"""Does a ship of the fleet (arrays folded) fit at every dock of each station?

Uses the distance field of `tools/station/check.py` and its limits (15 m free
space around the docked ship and along 120 m of approach, the arm exempt) on the
committed `.glb` files of the stations. The ring of Harbor 1 turns, so it counts
as a solid of revolution. `--ship kestrel` gives the values of the present ship.

Run: blender -b --factory-startup -P tools/fleet/dock.py -- --ship swift|albatross|heron|kestrel
"""
import argparse
import importlib.util
import os
import sys

sys.dont_write_bytecode = True
HERE = os.path.dirname(os.path.abspath(__file__))
STATION = os.path.normpath(os.path.join(HERE, "..", "station"))
ASSETS = os.path.normpath(os.path.join(HERE, "..", "..", "crates", "game", "assets"))
sys.path.insert(0, HERE)

import bpy
import numpy as np
from mathutils import Matrix, Vector

import fleet  # brings in the ship kit before the station kit
import geo

sys.path.insert(0, STATION)
_spec = importlib.util.spec_from_file_location("station_check", os.path.join(STATION, "check.py"))
sc = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(sc)

STATIONS = (("Harbor 1", "hafen1.glb", "hub", 4), ("Depot 2", "depot2.glb", "depot", 2),
            ("Ceres Port", "ceres.glb", "ceres", 2), ("Vesta Post", "vesta.glb", "vesta", 2))
FAR = 40.0


def pose(dock, hatch):
    out = dock.to_3x3().col[0].normalized()
    nose = dock.to_3x3().col[2].normalized()
    return geo.frame_matrix(dock.translation, nose, out, nose.cross(out)) @ Matrix.Translation(-hatch)


def load_station(path, name, count):
    for o in list(bpy.data.objects):
        bpy.data.objects.remove(o)
    bpy.ops.import_scene.gltf(filepath=path)
    bpy.context.view_layer.update()
    ring = bpy.data.objects.get(f"{name}.ring")
    docks = [bpy.data.objects[f"{name}.dock_{k}"].matrix_world.copy() for k in range(1, count + 1)]
    meshes = [o for o in bpy.data.objects if o.type == "MESH"]
    rest = [o for o in meshes if not ring or o.parent != ring]
    turning = [o for o in meshes if ring and o.parent == ring]
    points = sc.samples(*sc.triangles_of(rest))
    wheel = sc.samples(*sc.triangles_of(turning), 0.5) if turning else None
    axis = tuple(ring.matrix_world.translation.yz) if ring else None
    return docks, points, wheel, axis


def ship_meshes(name):
    """(objects whose world matrix is the ship frame, hatch)."""
    for o in list(bpy.data.objects):
        bpy.data.objects.remove(o)
    if name == "kestrel":
        import ship as station_ship  # tools/station/ship.py
        return station_ship.load(), station_ship.PORT
    fleet.clear()
    _, s = fleet.build(name)
    s.fold(0.0)
    bpy.context.view_layer.update()
    return s.all_objects(), s.hatch.copy()


def measure(craft, local):
    """Clearance docked and along the approach, with the distance on the axis where it is smallest."""
    docked, _ = craft.distance(local, FAR)
    best, at = docked, 0.0
    for s in np.arange(2.0, sc.APPROACH + 1, 2.0):
        d, _ = craft.distance(local - np.array((0.0, s, 0.0)), best)
        if d < best:
            best, at = d, float(s)
    return docked, best, at


def main():
    p = argparse.ArgumentParser()
    p.add_argument("--ship", required=True)
    args = p.parse_args(sys.argv[sys.argv.index("--") + 1:])
    kestrel_meshes, kestrel_hatch = ship_meshes("kestrel")
    kestrel = sc.Ship(kestrel_meshes)
    meshes, hatch = ship_meshes(args.ship)
    craft = sc.Ship(meshes)
    lo, hi = craft.points.min(axis=0), craft.points.max(axis=0)
    print(f"DOCK {args.ship}: hatch {tuple(round(v, 2) for v in hatch)}, aft of hatch {hatch.x - lo[0]:.1f} m, "
          f"ahead {hi[0] - hatch.x:.1f} m, away from station {hi[1] - hatch.y:.1f} m")
    for title, file, name, count in STATIONS:
        docks, points, wheel, axis = load_station(os.path.join(ASSETS, file), name, count)
        poses = [pose(d, hatch) for d in docks]
        for k, (dock, place) in enumerate(zip(docks, poses)):
            origin = np.array(dock.translation)
            out = np.array(dock.to_3x3().col[0].normalized())
            rel = points - origin
            axial = rel @ out
            radial = np.linalg.norm(rel - np.outer(axial, out), axis=1)
            zone = (axial <= 0.02) & (radial <= sc.ARM_ZONE)
            local = sc.in_ship(place, points)
            docked, approach, at = measure(craft, local[~zone])
            arm, _ = craft.distance(local[zone & (axial < -4.0)], 20.0)
            line = f"DOCK {title} dock_{k + 1}: docked {docked:.1f} m, approach {approach:.1f} m at {at:.0f} m, arm {arm:.1f} m"
            if wheel is not None:
                def xr(q):
                    return np.column_stack([q[:, 0], np.hypot(q[:, 1] - axis[0], q[:, 2] - axis[1])])

                ring_cells = np.unique(np.round(xr(wheel)), axis=0)
                m = np.array(place)
                world = craft.samples[::2] @ m[:3, :3].T + m[:3, 3]
                nearest = [FAR, FAR]
                for s in np.arange(0.0, sc.APPROACH + 1, 3.0):
                    q = xr(world + out * s)
                    q = q[(q[:, 0] > ring_cells[:, 0].min() - FAR) & (q[:, 0] < ring_cells[:, 0].max() + FAR)
                          & (q[:, 1] < ring_cells[:, 1].max() + FAR)]
                    if len(q):
                        q = np.unique(np.round(q), axis=0)
                        d = min(np.linalg.norm(part[:, None] - ring_cells[None], axis=2).min()
                                for part in np.array_split(q, len(q) // 400 + 1))
                        nearest[1] = min(nearest[1], d)
                        if s == 0:
                            nearest[0] = d
                line += f", ring docked {nearest[0]:.0f} m / approach {nearest[1]:.0f} m"
                approach = min(approach, nearest[1])
            ok = approach >= sc.CLEARANCE - 0.05 and arm >= sc.ARM_GAP
            print(line + (" -> fits" if ok else " -> FAILS"), flush=True)
        # neighbours: this ship approaching while another one lies at another dock
        for label, other, other_hatch in ((args.ship, craft, hatch), ("kestrel", kestrel, kestrel_hatch)):
            worst = (FAR, None)
            for i in range(count):
                for j in range(count):
                    if i == j:
                        continue
                    m = np.array(pose(docks[j], other_hatch))
                    world = other.samples @ m[:3, :3].T + m[:3, 3]
                    d = measure(craft, sc.in_ship(poses[i], world))[1]
                    if d < worst[0]:
                        worst = (d, (i + 1, j + 1))
            pair = f" (at dock_{worst[1][0]}, other at dock_{worst[1][1]})" if worst[1] else ""
            print(f"DOCK {title} with a {label} at another dock: {worst[0]:.1f} m{pair}"
                  + (" -> fits" if worst[0] >= sc.CLEARANCE - 0.05 else " -> FAILS"), flush=True)


main()
