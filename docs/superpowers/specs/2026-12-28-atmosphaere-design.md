# Visible atmosphere of the planets

Requested by the user on 2026-12-28. Starts after the ship lighting.

## Starting point
The haze is a colour mix according to the viewing angle, plus a thin additive rim.
The air has no depth; the surface stays just as sharp up to the edge.

## Goal
The atmospheric envelope is visible at first glance and takes away the look of
plastic from the spheres.

## Approach
Compute the light scattering along the line of sight in the shader (Rayleigh and
haze, single scattering, few steps); the same calculation for disc and rim:
- The surface loses contrast toward the edge and takes on the colour of the air.
- A glowing rim that fades softly into black.
- Evening red at the day-night boundary arises from the long light path.
- Seen against the Sun, a bright ring.

Discarded: merely raising today's values (it looks like a glow rim); Bevy's own
atmosphere (designed for a camera close to the ground of a planet; it does not fit
several bodies brought closer).

## Per body
Earth blue and distinct; Venus dense and cream-white; Mars thin and dusty, with a
bluish twilight rim; gas giants softer, with a darker edge. Mercury and the Moon
without air, with a hard edge. Height slightly exaggerated so that it is visible.

## Limits
No edge between disc and rim, no colour steps; frame time at most about 1 ms more
with Earth filling the frame. The surface remains recognisable.
