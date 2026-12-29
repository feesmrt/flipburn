# Sky with Milky Way and nebulae

Variant 2 („leicht überhöht“ [“slightly exaggerated”]) chosen by the user on 2026-12-28.

## Goal
The sky should have depth without distracting from the ship.

## Parts
- **Milky Way:** a band at the true position (galactic pole J2000), brighter and
  wider toward the centre in Sagittarius, with dark dust clouds.
- **Nebulae:** three to five, small, faint, far apart, self-generated. They are
  invented, not a replica of particular photographs.
- **Stars:** likewise invented, denser toward the Milky Way.
- **Reflection:** the ship reflects the same sky, plus, as before, the sunlit side.

## Approach
Calculation in `mission` (without engine, tested), generated at the start in the
background as a cube map. Chosen over a finished image (licence, size, stars
doubled) and over noise in the shader (which costs time in every frame).

## Limits
Black remains predominantly black; the display and markers remain legible; no
colour steps in the dark gradient. Map, control and physics unchanged.
