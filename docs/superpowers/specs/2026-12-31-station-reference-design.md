# Prograde and retrograde relative to the station

Asked for by the user on 2026-12-31.
**Why:** near a station the big speed counts from the station, but prograde/retrograde (marks, disc, aids 5/6)
outside docking mode still mean the orbit around the planet. Burning retrograde therefore never ends at 0 m/s.

**Rule:** prograde and retrograde always belong to the speed shown on the left. "relative to Harbor 1" -> relative
to Harbor 1, otherwise orbit. Normal and radial stay orbital. Learning mode unchanged. Docking mode unchanged.

- sim `Assist`: for Prograde/Retrograde with a station and its range (100 km if destination or chosen next, else
  5 km): within range direction from ship velocity minus station velocity, beyond it the orbit as before. Pure
  function of the ship state, so never frame dependent. Stored in saves only if set; old saves keep orbit meaning.
- Marks in 3D and lens, aid buttons and speed use the same source. Label says what it refers to
  ("retrograd · Hafen 1" / "retrograde · Harbor 1").
- Aid 6 at a station ends at 0: the main engine is limited per control step so it never overshoots; below 0.5 m/s
  main is 0 and the attitude thrusters (RCS_MANUAL) take out the rest and hold 0 while aid 6 stays on and no
  thruster key is pressed; the nose then keeps still. Voyage puts the lever to 0 and says
  "Steht relativ zu Hafen 1" / "At rest relative to Harbor 1". Stateless in sim (no latch).
- No protection against hitting the station: braking distance is still the player's business.
- Tests: from 200 m/s at several directions/attitudes and time warps ends < 0.02 m/s and stays; same result for
  different frame rates; range switch; old saves; learning mode; help, book aiming.md + docking.md.

## Decision of the user (2026-12-31, overrides the rule above where they differ)
The reference is SWITCHABLE: orbit <-> station, "independent of the drive mode" (manual, drift, autopilots).
Docking mode is ALWAYS relative to the station (user's words), the switch does nothing there but say so.
- Key `,` (free flight; learning mode keeps it for the engine program) and click on the reference label under the
  left speed. The label shows the current reference and the key.
- One reference for everything: left speed, 3D marks, lens, aids 5/6. Aid 5/6 that is on follows the switch at once.
- Start value: automatic as today (station within 5 km / 100 km, else orbit). By hand the station can be chosen up
  to MARK_RANGE (100,000 km) if at the destination. The choice holds until no station is in range, then automatic.
- With reference station: aid 6 ends at 0 m/s and holds. With reference orbit: everything as before.
- Choice goes into the saved game (missing = automatic).
