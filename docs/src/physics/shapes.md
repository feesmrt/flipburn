# Shapes of the large asteroids

The planets, the Moon and the Sun are spheres. Ceres, Vesta, Pallas and Hygiea
have shapes of their own, from one source: `sim::shape`. The flight finds its
impacts on it, and the shader that draws them gets the same numbers
(`mission::rock`), so the ship crashes where the ground is seen.

## The formula

A body is a three-axial ellipsoid with a few large basins and peaks, fixed in
the body frame of `sim::rotation`. With lengths in mean radii, the semi-axes `a`
and a direction `n` from the centre:

- the ellipsoid direction is `u = unit(n / a)` (component by component),
- the ground lies `(1 + h(u)) / |n / a|` from the centre,
- `h` is the sum over the features, with `x = |u − centre| / reach` (nothing from
  `x = 2` on):
  `h = −depth·max(1 − x², 0)² + rim·exp(−((x − 1) / 0.28)²) + peak·exp(−(x / core)²)`.

The axes are scaled so that the mean over all directions is `Body::radius`.
Gravity stays that of a point of the same mass, and orbits and saved games do not
change.

## What is real and what is invented

| Body | Extent in km | Large features |
|---|---|---|
| Ceres | 964.4 × 964.2 × 891.8 | Occator, Kerwan, Yalode, the mountain Ahuna Mons, one invented basin |
| Vesta | 572.6 × 557.2 × 446.4 | Rheasilvia with its central peak, Veneneia |
| Pallas | 568 × 532 × 448 | a southern basin and ten large craters |
| Hygiea | 450 × 430 × 424 | three broad, shallow hollows |

- The extents are the measured ones: Dawn for Ceres and Vesta
  ([Ceres](https://en.wikipedia.org/wiki/Ceres_(dwarf_planet)),
  [Vesta](https://en.wikipedia.org/wiki/4_Vesta), Russell et al. 2012,
  *Science* 336), VLT/SPHERE for
  [Pallas](https://en.wikipedia.org/wiki/2_Pallas) (Marsset et al. 2020,
  *Nature Astronomy* 4) and Hygiea (Vernazza et al. 2020, *Nature Astronomy* 4).
  Only their ratios are used, as the size is set by `Body::radius`; Hygiea's
  radius here is 6 % below that of Vernazza et al.
- Place and size, rounded: Occator (19.8° N, 239.3° E, 92 km), Kerwan (10.8° S,
  122.6° E, 284 km), Ahuna Mons (10.5° S, 316.2° E, about 20 km wide and 4 km
  high) and [Rheasilvia](https://en.wikipedia.org/wiki/Rheasilvia) (71.95° S,
  86.3° E, about 500 km, a peak of about 20 km). Longitudes are those of the
  published maps; they were not checked against the prime meridian of
  `sim::rotation`.
- Estimated or invented: all depths and rim heights, the places of Yalode and
  Veneneia (roughly), the unnamed basin of Ceres, every crater of Pallas (its
  southern basin is only suspected) and of Hygiea.
- All small craters, colours, patches, bright spots and the troughs and ridges of
  Vesta are drawing only (`mission::rock`, `planet.wgsl`), chosen by eye. They
  tilt the light but do not move the ground.

## Impact

`sim::impact` first finds where a step of the path enters the sphere around the
highest ground, then walks along it in the turning body frame. Each move is the
height over the ground divided by the steepest the ground gets (`STEEPEST`), so
nothing is passed over; only dips of less than about 20 m can be. It depends on
the two states and their times alone, not on frame rate or time warp. The wreck
then lies on the ground and turns with the body.

## Altitude

The altitude in the readouts is the height over the ground straight below, so it
is zero at a crash and changes while the body turns under a circular orbit.
Lowest and highest point of an orbit stay heights over the mean radius, so that
they do not change with the rotation: over the flat poles of Vesta an orbit can
read a lowest point "below ground" and still clear it.

## What still takes a sphere

The preview of a flight by hand (`sim::preview`), the planner's estimates, the
shadow on the solar arrays and the hiding of map lines use the mean radius.
