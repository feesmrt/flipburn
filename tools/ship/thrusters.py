"""The attitude thrusters: the single source of their positions and jet directions.

Geometry (hull.py), soot (surface.py) and check (check.py) are derived from it.
The game keeps its own copy in mission::thrusters.

Blender coordinates in metres: nose +X, up +Z, starboard -Y. Eight blocks, four at
the bow and four at the stern, with four nozzles each: 32 thrusters.

Table as JSON: blender -b --factory-startup -P tools/ship/thrusters.py -- FILE
"""
import json
import sys

from mathutils import Vector

sys.dont_write_bytecode = True

# Distance of the block centres from the axis; bow and stern mirror each other about the centre of mass
X_BLOCK, R_BLOCK = 36.0, 10.0
ANGLES = (45, 135, 225, 315)
# half dimensions of the housing: lengthwise, radial, tangential
HALF = (1.6, 1.0, 1.0)
LENGTH = 1.2  # bell length beyond the housing face
INNER = 0.52  # inner radius at the exit


def block(sx, angles):
    """Frame of a block: local u = lengthwise towards the end of the ship, v = radially
    outwards, w = tangential. sx = +1 bow, -1 stern."""
    from geo import X, radial, frame_matrix
    u, e = X * sx, radial(angles)
    return frame_matrix(Vector((sx * X_BLOCK, 0, 0)) + e * R_BLOCK, u, e, u.cross(e))


def local_nozzles():
    """(direction in the block frame, position of the exit) of the four nozzles of a block."""
    for d in (Vector((0, 0, 1)), Vector((0, 0, -1)), Vector((0, 1, 0)), Vector((1, 0, 0))):
        half = sum(abs(a) * h for a, h in zip(d, HALF))
        yield d, d * (half + LENGTH)


def table():
    """All 32 thrusters in Blender coordinates (nose +X, Z up): block, kind, exit
    position and jet direction. The force on the ship acts against that direction."""
    from geo import radial
    entries = []
    for sx, end in ((1, "bow"), (-1, "stern")):
        for angles in ANGLES:
            m = block(sx, angles)
            for d, pos in local_nozzles():
                direction = m.to_3x3() @ d
                if abs(direction.x) > 0.5:
                    kind = "axial"
                elif abs(direction.dot(radial(angles))) > 0.5:
                    kind = "radial"
                else:
                    kind = "tplus" if direction.dot(radial(angles + 90)) > 0 else "tminus"
                entries.append({"block": f"{end}_{angles:03}", "kind": kind, "pos": m @ pos, "direction": direction})
    return entries


def gltf(v):
    """Blender (x, y, z) to glTF as with export_yup: (x, z, -y)."""
    return (v[0], v[2], -v[1])


def write_json(path):
    """Write the thruster table to `path`, in Blender and glTF coordinates."""
    def rounded(v):
        """List rounded to 5 decimals, without negative zeros."""
        return [round(float(a), 5) + 0.0 for a in v]

    data = {
        "conversion": "gltf = (blender.x, blender.z, -blender.y), for positions and directions",
        "direction": "direction of the jet; the force on the ship acts the opposite way",
        "thrusters": [{"block": d["block"], "kind": d["kind"], "blender_pos": rounded(d["pos"]),
                    "blender_direction": rounded(d["direction"]), "gltf_pos": rounded(gltf(d["pos"])),
                    "gltf_direction": rounded(gltf(d["direction"]))} for d in table()],
    }
    with open(path, "w") as f:
        json.dump(data, f, indent=1, ensure_ascii=False)


if __name__ == "__main__":
    import os
    sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
    write_json(sys.argv[sys.argv.index("--") + 1])
