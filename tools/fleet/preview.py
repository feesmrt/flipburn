"""Quick pictures of the source scene (procedural materials, no bake), to judge a
change before exporting.

Run: blender -b --factory-startup -P tools/fleet/preview.py -- SHIP DIR
        [views] [size] [samples]
"""
import os
import sys

sys.dont_write_bytecode = True
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import fleet
import pictures
import studio

fleet.clear()
args = fleet.arguments()
name, folder = args[0], args[1]
views = args[2].split(",") if len(args) > 2 else ["hero", "side", "other"]
module, ship = fleet.build(name)
pictures.add_guns(pictures.mount_records(ship))
lights = studio.studio(args[3] if len(args) > 3 else "960x540", int(args[4]) if len(args) > 4 else 16)
os.makedirs(folder, exist_ok=True)
for view in views:
    pictures.picture(lights, module, ship.fold, ship.world_points, view, os.path.join(folder, f"{name}_{view}.png"))
