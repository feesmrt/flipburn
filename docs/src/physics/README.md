# Physics

All physics lives in `crates/sim`: no engine, no dependencies, only SI units and
`f64`. Rules for changing it:

- Heliocentric coordinates, ecliptic J2000.
- Never add up time with arbitrary small steps (see
  [Units, time and ephemerides](ephemerides.md)).
- A result must not depend on frame rate or time warp
  (`crates/sim/tests/playback.rs`, `vessel.rs`).
- Never loosen a test limit to make a test pass. Find the cause.

Pages:

- [Units, time and ephemerides](ephemerides.md)
- [Integrators and vessel steps](integrators.md)
- [Autopilot](autopilot.md)
- [Attitude control](attitude.md)
- [Orbits and impact](orbits.md)
- [Shapes of the asteroids](shapes.md)
- [Flight preview](preview.md)
- [Asteroid defence](defence.md)
- [Solar arrays and power](solar.md)
- [Warp gates (proof of concept)](warp.md)
