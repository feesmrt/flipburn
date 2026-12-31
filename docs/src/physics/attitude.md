# Attitude control

Attitude is a unit quaternion from body to world (`sim::attitude`). The nose is
the body +X axis. The ship has a uniform moment of inertia, so torque only
limits angular acceleration and gyroscopic effects are left out.

| Limit | Kestrel |
|---|---|
| angular acceleration | 2°/s² |
| angular rate | 10°/s |
| 180° turn | about 23 s |

The other ships have their own limits (`sim::fleet::Spec::limits`).

`steer` computes the new rates so that the nose reaches the target direction
without overshooting: it plans a braking ramp far out and settles exactly in two
steps close in.

## Pointing aids

`sim::Aim` defines the eight directions. The display and the control both use
`Aim::direction`, so they cannot disagree. While an aid is on, the controller
follows the direction as it moves, including a feed-forward of its rotation.

Where each direction appears in the course lens is computed by `mission::lens`.

## Player programs

In the story the built-in control has “failed” (also after the prologue). The vessel then asks a
`Pilot` (angle and rate in, force −1 to 1 out) for pointing, and a `Helm` for the
manual keys, holding and the throttle lever. An answer may depend only on the
values passed in, because steps are also computed on trial.

Thrusters are pure geometry: `mission::thrusters` decides which of the ship's 32
nozzles fire. The Kestrel's positions are also in `tools/ship/thrusters.py`; change both
together (`crates/mission/tests/kestrel_glb.rs` checks them against the model).
