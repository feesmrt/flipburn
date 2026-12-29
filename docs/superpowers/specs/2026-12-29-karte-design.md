# Map in 3D

Approved by the user on 2026-12-29 („die ist noch zu basic“ [“it's still too basic”], option B).

## Intent
The map should show where you are, where you are flying and what happens next,
and look as good as the ship view. Today: circles on black, a text block over the
orbits, nothing clickable.

## Approaches
- A: polish the 2D map. Quick, but it stays flat.
- **B (chosen): a real 3D map.** Rotate, tilt and zoom steplessly, from the whole
  system down to the orbit around a planet.
- C: hologram table. Technically like B; only with the cockpit.

## Content
- **Camera:** focus on the Sun, a body or the ship; dragging rotates and tilts, the
  mouse wheel zooms, Tab switches the focus as before, with smooth motion. On
  opening, obliquely from above. North of the ecliptic stays up.
- **Orbits:** bright behind the body, then fading. A fine grid in the ecliptic with
  labelled distance rings, whose step follows the zoom.
- **Bodies:** textures, lighting and Saturn's rings from the ship view; small as a
  point with a ring in their colour. Star field subdued behind them.
- **Route:** thrust, turn and braking in their own colours; markers for turn and
  arrival with date; the target's position at arrival as an outline. The preview
  without autopilot and the flown trail remain distinguishable.
- **Orbit:** near a body, the lowest and highest points are marked on the orbit; on
  a crash course also the impact point.
- **Clicking:** a click on a body or its name sets the focus and opens a field:
  distance, relative speed, radio delay. In free play additionally „Als Ziel wählen“
  [“Choose as target”]: sets only the target of the next flight (like key Z); Enter
  plans as before.
- **Displays:** compact fields in the HUD style instead of a text block, German and
  English, fitting from 640x360 up to large, and following the size setting.

## Limits
- Flight physics, keys and existing saves stay. Old saves with a map section
  remain loadable.
- Learning mode: the map shows nothing that is still locked there.
- Computation in `f64` relative to the focus; only finished values become `f32`:
  no jitter close to a planet. Logic (projection, zoom, hits, orbit points, grid,
  labels without overlap) is engine-free and tested in `mission`.
- Not included: planning courses by hand, asteroids, stations (the list of
  displayable things should be able to take them later).
- Map frame time no worse than that of the ship view.
