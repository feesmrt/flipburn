# Planets with maps, atmosphere and rings

Proposal and map source accepted by the user on 2026-12-28. The sky (Milky Way,
nebulae) follows afterwards with its own draft.

## Goal
Celestial bodies should look real from the ship view and stand correctly.

## Parts
- **Rotation (`sim`):** pole orientation and rotation angle of each body
  according to the IAU values, as a function of time, in ecliptic J2000. The
  Moon thereby always shows the same side to Earth.
- **Light:** for each body its own direction to the Sun. A shared lamp would give
  wrong phases, because distant bodies are brought closer. Hence an own material
  with the Sun direction as a value.
- **Surface:** maps from `crates/game/assets/planets`, colours slightly toned
  down. Earth with clouds, night lights, water gloss.
- **Atmosphere:** fine rim, brighter towards the Sun. Venus, Earth, Mars and the
  gas planets very faint. Mercury and the Moon none.
- **Saturn's rings:** semi-transparent, the planet's shadow on the rings and the
  rings' shadow on the planet.
- **Attribution:** in the help (key 0) and in `README.md`.

## Approaches
- **Own material with WGSL (chosen):** correct phases, one pass.
- `StandardMaterial` with a lamp: wrong phases.
- Light still in vertex colours: incompatible with rotation and maps.

## Limits
Load maps only when the body is large enough to be seen. Small bodies remain
points in their colour. Map, control and physics stay unchanged.
