"""The formula of the Kestrel's arrays (`tools/ship/fold.py`) with one stage in
front: a box that is sunk into the hull first rises out of its recess along its
mast, then the lids open, then the mast grows.

With a fold share s (0 = stowed, 1 = out), the turn t about the mast, the lift L
and the share of the lift ls = LIFT_SHARE:

    lift  = L * clamp(s / ls)                    (0 if ls = 0)
    s'    = clamp((s - ls) / (1 - ls))           (s if ls = 0)
    root  = R + lift                             distance of `Array{n}` from the axis
    every other node, and door/u/fold/rise/p:    fold.pose(s', t)
    t     = 0 while s < ls                       a sunk box cannot turn

So `Array{n}` has T = (X0, root * sin(a), -root * cos(a)) and the Kestrel's Q.
With ls = 0 this is exactly `fold.pose(s, t)`.
"""
import math

import fold

LIFT, LIFT_SHARE = 0.0, 0.0


def stages(share):
    """(lift in m, share for `fold.pose`) of a fold share."""
    if LIFT_SHARE <= 0.0:
        return 0.0, share
    return LIFT * fold.clamp(share / LIFT_SHARE), fold.clamp((share - LIFT_SHARE) / (1.0 - LIFT_SHARE))


def pose(share, turn=0.0):
    """As `fold.pose`."""
    lift, inner = stages(share)
    if share < LIFT_SHARE:
        turn = 0.0
    result = fold.pose(inner, turn)
    if lift:
        for number, azimuth in enumerate(fold.AZIMUTHS, 1):
            a = math.radians(azimuth)
            _, q, s = result[f"Array{number}"]
            r = fold.R + lift
            result[f"Array{number}"] = ((fold.X0, r * math.sin(a), -r * math.cos(a)), q, s)
    return result


def apply_blender(objects, share, turn=0.0):
    """As `fold.apply_blender`."""
    for name, (t, q, s) in pose(share, turn).items():
        o = objects[name]
        o.location = (t[0], -t[2], t[1])
        o.rotation_mode = "QUATERNION"
        o.rotation_quaternion = (q[3], q[0], -q[2], q[1])
        o.scale = (s[0], s[2], s[1])
