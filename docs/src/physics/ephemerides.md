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
Neptune, and the four large asteroids Ceres, Vesta, Pallas and Hygiea.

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

## The large asteroids

Ceres, Vesta, Pallas and Hygiea move on fixed two-body ellipses around the Sun.
They are not spheres, see [their shapes](shapes.md).
Their elements are the osculating heliocentric elements of JPL Horizons
(<https://ssd.jpl.nasa.gov/horizons/>, ecliptic J2000) at **1 January 2038 TDB**,
fetched on 31 December 2026; radius and gravity come from the JPL Small-Body
Database. The pull of Jupiter on them is left out, so an ellipse drifts away from
the real orbit the further the date is from 2038. An epoch in the middle of the
game's years halves the largest error compared with the database's own elements
of 2026. Distance to Horizons, in million km:

| | 2030 | 2035 | 2040 | 2050 |
|---|---|---|---|---|
| Ceres | 2.6 | 0.9 | 0.4 | 1.9 |
| Vesta | 1.2 | 0.7 | 1.1 | 2.8 |
| Pallas | 0.9 | 0.3 | 0.3 | 1.8 |
| Hygiea | 5.1 | 9.8 | 0.9 | 11.4 |

1 million km is about 0.007 AU. What matters for the game is, as with the
planets, that orbits and gravity fit each other
(`crates/sim/tests/asteroids.rs`).

## Gravity

The ship feels the Sun, the planets and the Moon everywhere. Because the origin
(the Sun) is itself accelerated by the planets, an indirect term is added.

An asteroid is felt only near it: its pull fades smoothly to nothing between half
of and the whole distance at which it is 2.5e-10 m/s², and is below
`PULL_FLOOR` (1e-9 m/s²) there. That is 15.8 million km for Ceres, 8.3 for Vesta,
7.4 for Pallas and 5.3 for Hygiea. The rule depends on the ship's state alone, so
the result does not depend on frame rate or time warp, and far away the four cost
about 2 % of a flight's computing time. They do not pull the Sun.

## The belt

The dots of the asteroid belt on the map (`mission::belt`) are only a picture:
2,000 points from 2.1 to 3.3 AU on Kepler ellipses with the Kirkwood gaps, the
same every time. Nothing of them pulls or can be hit: the real belt is so empty
that one never meets a rock by chance.

## Rotation

`sim::rotation` gives each body's pole and rotation angle after the IAU working
group (values from Archinal et al. 2011 and 2018, compared with NAIF's
`pck00011.tpc`).

## Stations

`sim::station` puts a station on a fixed circular orbit around its body, a pure
function of the time since the flight started: Harbor 1 around Earth, Depot 2 around Mars, Ceres Port around Ceres (radius
1,500 km) and Vesta Post around Vesta (900 km), the last three with the same model
(`mission::station::Site`). The axis points to the ecliptic north and
the solar wings to the Sun; Harbor 1's ring turns twice a minute. A coasting
ship also feels Sun and Moon, so it slowly drifts relative to the station
(measured in `crates/sim/tests/station.rs`).
