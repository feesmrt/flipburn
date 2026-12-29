# HUD: course lens and alignment aids

**Why:** The user wants to set prograde, retrograde etc. correctly, as in Kerbal
Space Program, but clearly more modern and not as a copy.

## Approaches
- **A, course lens (chosen):** flat disc at the bottom centre, centre = nose.
- B, ring around the ship in space: more cinematic, but depends on the viewing angle.
- Sphere as in the model: discarded, it would be a copy.

## Course lens
- The distance from the centre shows the angle to the nose: `r = R·(angle/180°)^0.55`,
  edge = exactly behind the ship. Rings at 10°, 30° and 90°. The top of the disc
  is the top of the ship (+Z), the right is starboard (-Y): W/S/A/D move the
  markers the way the nose turns. Rolling turns the disc.
- Markers with their own symbols: prograde (diamond with a dot, turquoise),
  retrograde (diamond with a bar, amber), target (corner angle, coral),
  normal/antinormal (angle, blue), radial out/in (circle, blue; in dashed).
- Arcs: left thrust, right propellant/delta-v. Beside them numbers: speed
  relative to the reference body, thrust, delta-v, altitude, lowest/highest orbit
  point, angle to the chosen direction, rotation rate.
- Top left: date, time warp, mode; top right: the target. Warnings large above
  the disc. In the ship view it replaces the text block; the map stays as it is.
- Nothing lies over the ship in the centre of the picture.

## Alignment aids
- 5 prograde, 6 retrograde, 7 target, 8 normal, 9 radial outward; Shift with 7
  to 9 gives the opposite direction. Pressing the same key again switches it off.
- The ship turns there and holds the direction, even when it drifts. Thrust and
  sideways movement stay with the player. Turning by hand switches it off.
- From coasting flight, the key switches to manual control with thrust 0;
  autopilot and orbit are never left by accident (note).
- The reference body is remembered when switched on.
