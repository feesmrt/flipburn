# Integrators and vessel steps

`sim::integrator` has two methods:

| Method | Step | Used for |
|---|---|---|
| `leapfrog` | fixed, symplectic (no energy drift on free orbits) | the flying ship, holding orbits |
| `dopri5` | adaptive Dormand-Prince 5(4), tolerance 1 cm and 10 µm/s | planning, predictions |

The acceleration must be continuous within one `dopri5` interval, so thrust
changes always sit at interval boundaries.

## The vessel

`sim::Vessel` holds position, velocity, attitude, rotation rates, fuel and mode
(`Coast`, `Manual`, `Autopilot`, `Orbit`). It advances in control steps counted
in ticks:

| Constant | Length | When |
|---|---|---|
| `STEP_AUTO` | 64 ticks (1 s) | autopilot, orbit, drift |
| `STEP_MANUAL` | 8 ticks (1/8 s) | manual |

Only complete steps change the state, so the result does not depend on how calls
to `advance_to` split the time. For drawing, `render_state` computes the partial
step without keeping it.

A recorded or planned path is sampled with cubic Hermite interpolation
(`sim::Track`).

## Engine

`sim::Ship` follows the rocket equation. The Kestrel has 500 t dry mass and 250 t
fuel; the exhaust velocity is 1.5 % of the speed of light for every ship (about
1,820 km/s of delta-v for the Kestrel, the others are in
[The ships](../guide/ships.md)). The exhaust
velocity is the most important balancing value.
