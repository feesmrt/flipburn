# Units, time and ephemerides

## Units and time

Metres, seconds, kilograms. Constants in `sim`: `AU`, `G0` (standard gravity,
9.80665 m/s²), `C` (speed of light).

Time is seconds since J2000 (1 January 2000, 12:00). The difference between UTC
and TDB (about a minute) is ignored.

An `f64` with such a value resolves only 0.24 µs around 2035. Adding up many
small steps drifts, and at 400 km/s that becomes kilometres within days.
Therefore the clock (`sim::SimClock`) counts **whole ticks of 1/64 s**, a value
that is exact in binary, and the integrators round their step so that `t + h` is
representable.

## Bodies

`sim::Body`: Sun, Mercury, Venus, Earth, Moon, Mars, Jupiter, Saturn, Uranus,
Neptune.

- Planets move on analytic Kepler orbits with JPL's approximate elements, valid
  1800 to 2050
  (<https://ssd.jpl.nasa.gov/planets/approx_pos.html>). The error for the inner
  planets is of the order of 10,000 km. What matters for the game is that orbits
  and gravity fit each other.
- The Moon uses mean elements without perturbation terms, so it is much rougher.
- A body's velocity is the central difference of its position (±60 s), which
  matches the given orbit exactly.

Because positions are a function of time, any time warp is predictable and there
is no N-body drift.

## Gravity

The ship feels all ten bodies. Because the origin (the Sun) is itself
accelerated by the planets, an indirect term is added.

## Rotation

`sim::rotation` gives each body's pole and rotation angle after the IAU working
group (values from Archinal et al. 2011 and 2018, compared with NAIF's
`pck00011.tpc`).

## Stations

`sim::station` puts a station on a fixed circular orbit around its body, a pure
function of the time since the flight started: Harbor 1 around Earth and Depot 2
around Mars (`mission::station::Site`). The axis points to the ecliptic north and
the solar wings to the Sun; Harbor 1's ring turns twice a minute. A coasting
ship also feels Sun and Moon, so it slowly drifts relative to the station
(measured in `crates/sim/tests/station.rs`).
