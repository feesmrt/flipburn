# Orbit and crash (stages 1 and 2)

**Why:** The user wants to orbit planets and to crash when the orbit is too slow.
Gravity already acts; what is missing is impact, a display and help with
swinging into orbit. Stage 3 (air drag, heat) comes later.

## Stage 1: orbit display and impact
- Within the sphere of influence of a body (not the Sun): altitude, orbital
  period, lowest and highest orbit point above the surface; for an escape
  trajectory without a highest point.
- If the orbit hits a body: „Kollisionskurs Erde, Aufschlag in 12:40 min“
  [“Collision course Earth, impact in 12:40 min”]. The time warp slows down by
  itself, finally to 1x, so that there is time to act.
- Any contact (mean radius) destroys the ship; there is no gentle landing. Place
  and time do not depend on frame rate or time warp.
- Afterwards the clock and the ship stand still. Display: „Zerstört: Aufschlag
  auf der Erde mit 11,2 km/s“ [“Destroyed: impact on Earth at 11.2 km/s”], R
  restarts, Enter plans a new flight.

## Stage 2: swing into orbit (key 4)
- Autopilot onto a circular orbit around the reference body, at the altitude
  where the speed fits; the orbital plane stays. Afterwards it holds the orbit.
- Not possible around the Sun (note). If thrust or propellant is not enough to
  swing into orbit before impact, it warns but still tries.
- M, N and P take over as before.

## Explosion
- After contact the ship glows for about 1 s, then a flash, fireball, pressure
  wave, debris with sparks, and long smouldering. The sequence is a pure
  function of time in `mission::blast`; `game` only draws it.
- The camera stays above the surface and moves back a little.
