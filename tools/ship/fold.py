"""How the solar arrays of the Kestrel fold: the single source of their measures
and of every node's transform. Pure Python, no Blender.

Node tree of one array (n = 1, 2, 3 at azimuth 90, 210, 330 degrees, counted from
body +Y towards +Z):

    Array{n}           box, hinge latches and spindle; turns about its mast
    +- Array{n}DoorA   lid on the +Z side of the node frame
    +- Array{n}DoorB   lid on the -Z side
    +- Array{n}Mast    lattice mast with the two guide wires; scaled along the mast
    +- Array{n}Bar     ochre end bar; rides on the mast head
    +- Array{n}Panel01 .. Array{n}Panel16   one pair of panels each, root to tip

All transforms are in glTF node coordinates (+Y up). In the frame of `Array{n}`
+X runs along the ship (towards the nose), +Y along the mast (away from the
axis) and +Z is the normal of the cell side of the blanket.

With a fold share s (0 = stowed, 1 = out) and a turn t about the mast (radians):

    door = clamp(s / 0.15, 0, 1)            the lids open first
    u    = clamp((s - 0.15) / 0.85, 0, 1)   then the mast grows
    fold = acos(u * cos(16 deg))            angle of a panel to the mast
    rise = H * u * cos(16 deg)              = H * cos(fold), height of a panel
    p    = rise + D                         pitch of the panels

    Array{n}          T = (X0, R * sin(a), -R * cos(a)),  Q = Qx(a - 90 deg) * Qy(t)
    Array{n}DoorA     T = (0, DY, +DZ),  Q = Qx(+110 deg * door)
    Array{n}DoorB     T = (0, DY, -DZ),  Q = Qx(-110 deg * door)
    Array{n}Mast      T = (0, Y0, 0),    S = (1, p / p(u = 1), 1)
    Array{n}Bar       T = (0, Y0 + N * p, 0)
    Array{n}Panel k   T = (0, Y0 + (k - 1) * p + rise / 2, 0),  Q = Qx(+fold) for odd k,
                      Qx(-fold) for even k          (k = 1 .. N)

where a is the azimuth of the array, Qx and Qy are rotations about the node's own
X and Y axis, and the names of the constants are those below. The file holds the
pose s = 0, t = 0. `arrays.json` (written by this script) holds the constants and
sample poses for the game to be checked against.

Run: python3 tools/ship/fold.py   (rewrites tools/ship/arrays.json)
"""
import json
import math
import os

N = 16                  # panel pairs
H = 1.9                 # height of a panel along the blanket, m
D = 0.09                # gap between two panels: the hinge, m
FOLD_OUT = math.radians(16)   # angle left to the mast when out: the folds stay visible
DOOR_SHARE = 0.15       # part of the fold share in which the lids open
DOOR_OPEN = math.radians(110)
AZIMUTHS = (90.0, 210.0, 330.0)

X0 = 1.0                # station of the arrays along the ship axis, m
R = 5.15                # distance of the node `Array{n}` (underside of the box) from the axis, m
Y0 = 0.23               # first hinge above the underside of the box, m
DY, DZ = 1.96, 1.19     # hinge lines of the lids in the frame of `Array{n}`

# the blanket, measured along +X of the array frame from the mast
HALF_INNER, HALF_OUTER = 0.36, 4.36   # one half of a panel pair
WIRE_X = 4.46                         # guide wires


def clamp(v):
    """Limit to 0..1."""
    return min(max(v, 0.0), 1.0)


def stage(share):
    """(door, u, fold, rise, pitch) at a fold share."""
    door = clamp(share / DOOR_SHARE)
    u = clamp((share - DOOR_SHARE) / (1.0 - DOOR_SHARE))
    fold = math.acos(u * math.cos(FOLD_OUT))
    rise = H * u * math.cos(FOLD_OUT)
    return door, u, fold, rise, rise + D


def names(array):
    """Names of the nodes below `Array{array}`."""
    return ([f"Array{array}{part}" for part in ("DoorA", "DoorB", "Mast", "Bar")]
            + [f"Array{array}Panel{k:02}" for k in range(1, N + 1)])


def quat_x(angle):
    """Quaternion (x, y, z, w) of a turn about X."""
    return (math.sin(angle / 2), 0.0, 0.0, math.cos(angle / 2))


def quat_mul(a, b):
    """Product of two quaternions (x, y, z, w): first b, then a."""
    ax, ay, az, aw = a
    bx, by, bz, bw = b
    return (aw * bx + ax * bw + ay * bz - az * by, aw * by - ax * bz + ay * bw + az * bx,
            aw * bz + ax * by - ay * bx + az * bw, aw * bw - ax * bx - ay * by - az * bz)


def pose(share, turn=0.0):
    """{node: (translation, rotation (x, y, z, w), scale)} of all array nodes, glTF
    coordinates, relative to the parent node. `turn` in radians."""
    door, u, fold, rise, pitch = stage(share)
    full = stage(1.0)[4]
    one, identity = (1.0, 1.0, 1.0), (0.0, 0.0, 0.0, 1.0)
    result = {}
    for number, azimuth in enumerate(AZIMUTHS, 1):
        a = math.radians(azimuth)
        spin = (0.0, math.sin(turn / 2), 0.0, math.cos(turn / 2))
        root = f"Array{number}"
        result[root] = ((X0, R * math.sin(a), -R * math.cos(a)), quat_mul(quat_x(a - math.pi / 2), spin), one)
        result[root + "DoorA"] = ((0.0, DY, DZ), quat_x(DOOR_OPEN * door), one)
        result[root + "DoorB"] = ((0.0, DY, -DZ), quat_x(-DOOR_OPEN * door), one)
        result[root + "Mast"] = ((0.0, Y0, 0.0), identity, (1.0, pitch / full, 1.0))
        result[root + "Bar"] = ((0.0, Y0 + N * pitch, 0.0), identity, one)
        for k in range(1, N + 1):
            result[f"{root}Panel{k:02}"] = ((0.0, Y0 + (k - 1) * pitch + rise / 2, 0.0),
                                            quat_x(fold if k % 2 else -fold), one)
    return result


def apply_blender(objects, share, turn=0.0):
    """Pose the Blender objects (a name -> object mapping). Works for the source scene
    and for an imported .glb: glTF (x, y, z) is Blender (x, -z, y) in every node."""
    for name, (t, q, s) in pose(share, turn).items():
        o = objects[name]
        o.location = (t[0], -t[2], t[1])
        o.rotation_mode = "QUATERNION"
        o.rotation_quaternion = (q[3], q[0], -q[2], q[1])
        o.scale = (s[0], s[2], s[1])


def table():
    """The constants and sample poses as written to arrays.json."""
    def rounded(values):
        return [round(v, 6) + 0.0 for v in values]

    constants = {
        "panel_pairs": N, "panel_height": H, "gap": D, "fold_out_degrees": 16.0, "door_share": DOOR_SHARE,
        "door_open_degrees": 110.0, "azimuth_degrees": list(AZIMUTHS), "station_x": X0, "root_radius": R,
        "first_hinge": Y0, "door_hinge": [0.0, DY, DZ], "panel_half_x": [HALF_INNER, HALF_OUTER],
    }
    samples = []
    for share, turn in ((0.0, 0.0), (0.1, 0.0), (0.15, 0.0), (0.5, 45.0), (1.0, 0.0), (1.0, 90.0)):
        nodes = pose(share, math.radians(turn))
        picked = ["Array1", "Array2", "Array3"] + ["Array2" + n for n in ("DoorA", "DoorB", "Mast", "Bar", "Panel01",
                                                                         "Panel02", "Panel16")]
        samples.append({"share": share, "turn_degrees": turn, "nodes": {
            n: {"translation": rounded(nodes[n][0]), "rotation": rounded(nodes[n][1]), "scale": rounded(nodes[n][2])}
            for n in picked}})
    return {"frame": "glTF node coordinates relative to the parent; rotation as (x, y, z, w); "
                     "formula in tools/ship/fold.py", "constants": constants, "samples": samples}


if __name__ == "__main__":
    with open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "arrays.json"), "w") as f:
        json.dump(table(), f, indent=1)
        f.write("\n")
