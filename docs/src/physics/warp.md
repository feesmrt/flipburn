# Warp gates (proof of concept)

```sh
cargo run --release -p game --features warp -- warp
```

The ship starts at rest 600 m before a gate near Harbor 1. `Enter` within 3 km of a gate (and at
least 250 m away from its rings) starts the jump: the ship glides into the three rings, they spin
up, a black hole forms in the middle, the ship falls along it and arrives at a second gate near
Depot 2 at Mars. There it is flown as usual; `Enter` again jumps back. `Shift`+`Enter` keeps its
usual meaning. While a jump runs, other keys and the mouse do nothing. Nothing of this exists
without the feature and the argument `warp`, and the mode does not save the journey by itself.

This is a test of look and feel, not a game mechanic: no cost, no fuel, no menu, no help entry.

## What is real physics

The pictures of the hole are computed, not painted.

- **Light around the black hole** follows the null geodesics of the Schwarzschild metric, seen by an
  observer at rest at the distance `r` (`mission::warp::lens`). The rays are integrated in Rust with
  a fourth order Runge-Kutta step; the result is a table of outgoing angles, which the shader only
  looks up. The shadow, the thin photon ring at its edge, stars and planets drawn into arcs and the
  second image of the far part of the disc above and below the shadow all come from that.
- **The window to the destination** uses the rays of an Ellis wormhole, the simplest traversable
  one, with a throat of radius 1. Where the ray passes the throat, the sky and the planet of the
  other side are seen.
- **The disc** turns faster inside than outside, and the side coming towards the viewer is brighter
  (relativistic beaming with the orbit speed of a circular orbit).
- The sky behind the hole is the sky of the game, and the planets are where the ephemerides have
  them, with their rotation and the direction of the Sun.

Checks (tests in `mission::warp::lens`):

| Check | Result |
|---|---|
| Outgoing angle against the orbit equation `u'' + u = 3/2 u²`, `r` = 2, 3, 8, 30 | largest difference 9·10⁻⁷ rad (limit 4·10⁻³) |
| Critical impact parameter, in Schwarzschild radii, `3√3/2` = 2.59808 | 2.59809 to 2.59821 for `r` = 1.8 to 200 |
| Bending far out at `b` = 20, 40, 100 (first order `2/b`: 0.1, 0.05, 0.02) | 0.108104, 0.051928, 0.020299; with `15π/16b²`: 0.107363, 0.051841, 0.020295 |
| Wormhole far from the throat | straight within `π/(4b²)` |

## What is invention

- Nobody can build a black hole of 15 m radius and keep it in place, and a black hole is not a
  passage: falling into one ends inside. The wormhole that takes over halfway is a different
  solution of general relativity, which would need matter of negative energy. The change from one to
  the other is a blend.
- **The black hole has no gravity** on the ship, the gate or the planets. A real one of this size
  would have about ten times the mass of the Sun.
- The hole of the fall is staged: its distance and place in the picture are a script
  (`mission::warp`), independent of where the gate and the camera are.
- The walls of the throat, their threads of light and colours, the arcs from the rings, the rim of
  the window and the fading of the rings are drawn for the look. The same goes for the stronger
  stars and the colour shift during the fall, which are only loosely modelled on Doppler and
  beaming.
- The disc is an image of glowing streaks, not a simulation of gas, and its light on the ship is one
  directional lamp.
- The jump takes the 25 seconds it takes to watch; then the ship is at rest 520 m beside the other
  gate, on that gate's orbit, with the clock moved on by the same 25 seconds.

## Timeline

Everything that happens is a pure function of the seconds since `Enter` (`Jump::sample` in
`mission::warp`), independent of the frame rate. The times are constants at the top of the module.

| Seconds | What happens |
|---|---|
| 0 to 4.5 | glide into the gate |
| 4.5 to 9 | the rings start one after the other; arcs grow |
| 9 to 12.2 | the hole is born ahead of the ship and grows |
| 12.3 to 17 | fall along the hole; the gate behind flies apart |
| 17 to 20.5 | through the throat, the window opens on the destination |
| 20.5 to 25 | arrival: the hole closes behind the ship, the rings stop |

## How it is drawn

`game/src/warp/lens.wgsl` is a full screen pass between the scene and bloom. For every pixel it
bends the view ray with the table and takes the colour from the picture of the scene where the bent
ray still points into it, otherwise from its own cube map of the sky and the planets painted on it,
so no edge of the screen is smeared or mirrored. Things nearer than the hole stay as they are. The
tables (384 rays with 128 points along each) are computed again every frame on the CPU.

Developer switches: `FLIPBURN_WARP=<s>` holds the jump at that time (also with
`FLIPBURN_SCREENSHOT` and `FLIPBURN_MEASURE`), `FLIPBURN_WARP_RETURN=1` makes it the jump back,
`FLIPBURN_WARP_RECORD=<folder>` writes a picture for every thirtieth of a second (or for the times
in `FLIPBURN_WARP_TIMES=8,12.5`) at the size of `FLIPBURN_WINDOW` and exits;
`FLIPBURN_WARP_FPS` changes the thirty.

## Limits

- Only the two gates, only between Earth and Mars; the planets the lens paints are these two.
- Behind the hole, the lens knows only what is in the picture, plus sky and planets: a ring or the
  station outside the picture is missing from the bent view. Thin lensed lines can flicker.
- Where the hole is small, the lens has to tell near things from far ones by their depth, which
  leaves small errors at their edges.
- No sound, no motion blur beyond faint copies of the ring lights.
