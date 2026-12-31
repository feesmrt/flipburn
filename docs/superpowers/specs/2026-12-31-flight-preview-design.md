# Flight preview by hand

Step 1b of the living system (`PLAN.md`). Status: variant B chosen by the user on 2026-12-31; this
write-up is a draft, waiting for the user's approval.

## Why
The user finds the map useless when flying by hand: the path is not shown properly, and nothing
tells how a flight would end at Mars. Kerbal Space Program answers that with the path past the
target and the orbit that results; the same is wanted here, for ships that thrust for days.

Today:
- Near a planet the map draws the orbit around it, but on an escape path the line stops there: the
  path around the Sun is missing exactly when one leaves Earth.
- No closest approach, no path relative to the destination, no hint when to brake.
- The autopilot's old plan stays on the map and looks valid.

## Approaches
- **A, only repair the line:** quick, but does not answer "when do I brake?".
- **B, line and braking preview (chosen):** the game works out the braking burn for the chosen
  destination and shows the result.
- **C, manoeuvre points the player sets:** the most powerful, but a planning tool of its own. B is
  built so that C can be added, also from player programs.

## What the player sees
By hand, while coasting and with the pointing aids, for the destination chosen with `Z`:
- One unbroken line from the ship to beyond the closest approach, also when leaving a planet.
- The closest approach as a mark: distance, relative speed, time left.
- Close to the destination the path relative to it, not to the Sun.
- **Brake from here:** a mark on the line, "Brake in 6 h 12 min · 0.30 g", at the thrust chosen for
  the autopilot (`Shift`+`V` / `Shift`+`C`), with the arc of the braking burn behind it.
- The orbit after it with lowest and highest point, and the propellant left.
- Red with the reason if it cannot work: "too late to brake", "not enough propellant",
  "passes 4 million km away", "hits Mars".
- A panel **PREVIEW** with the same figures. The autopilot's old plan is gone by hand.
- Turning and thrusting changes everything at once (four times per second, as today).

## How it is computed
- The coast is the exact path the game already computes, longer if the closest approach needs it.
- Braking: thrust against the speed relative to the destination, with the falling mass, from a point
  on the coast until the ship is captured. The latest start that still ends in an orbit is
  searched for; the orbit is the one the ship really has at the end.
- Nothing is steered: the player flies it, aid `6` (retrograde) with the destination as reference
  does the pointing.
- `sim` holds the calculation (a list of burns: start, direction rule, thrust, end), `mission` the
  texts and marks, `game` only draws. Variant C later fills the same list by hand.

## Not part of it
Setting manoeuvre points, flying the burn automatically, swing-bys, the learning mode before the
engine is repaired.

## Done when
- Flown by a test exactly as shown, the ship ends in the shown orbit: closest point within 5 %,
  for Mars, Earth and the Moon's neighbourhood, at 0.1 and 0.3 g.
- Every reason for red has a test.
- The preview costs less than 2 ms per update on the Mac.
- Checked on pictures; feel and understandability judged by the user.

## Left to the builder
Length of the coast, tolerance of the search, places and colours of the marks, wording.
