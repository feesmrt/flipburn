# Unlimited flights: implementation plan

**Goal:** From wherever the ship is, `Enter` flies on to any destination, with the propellant on board.
One ship, one clock, one tank, as many legs as the player likes.

**Spec:** `docs/superpowers/specs/2026-12-30-endless-flights-design.md`

## Global constraints
As in `2026-12-30-docking-step-2.md`. In particular: independent of frame rate and time warp, also at
the automatic steps of a departure; old saves load and continue bit for bit; no commit or push by
agents. The learning mode keeps its behaviour.

## Decisions
- `FlightConfig::destination` stays a `Body`; the Earth joins `DESTINATIONS`. At the Earth and Mars the
  flight ends beside the station (`Site::at`), so station and planet are one destination, shown as
  "Hafen 1 (Erde)" / "Harbor 1 (Earth)" and "Depot 2 (Mars)". Order: Harbor 1, Depot 2, Venus,
  Mercury, Jupiter.
- `Enter` plans the next leg from here and now. `Shift`+`Enter` starts a fresh journey at Earth on the
  chosen date with a full tank (what `Enter` did so far). `←` / `→` only concern the fresh journey.
- `R` starts the journey over, as before. Once a leg has been flown or the ship has docked, `R` and
  `Shift`+`Enter` ask first: the first press shows a hint, a second one within 3 s does it.
- After a crash `R` returns to the last dock, if there was one, otherwise to the start. For this the
  voyage keeps its state from the moment the clamps have pulled the ship in (in memory; a loaded save
  is a starting point as well).

## Task 1: `sim` and `mission` (Sonnet)
- **Estimate** `sim::autopilot::estimate(start, goal, accel, flip) -> (seconds, delta_v)`, cheap enough
  for four times a second; within 3 % of the solved plan for all destinations over a sample of dates,
  otherwise state and use the measured margin. `mission`: propellant from it by the rocket equation.
- **Next leg** `Voyage::depart()`: the thrust of the next leg becomes the ship's (`Vessel` gets a way
  to change `max_accel`, saved already). Planned like a replanning: the clock stands, the running plan
  ends, `Flight` holds the new configuration with the start of the plan as date. Beside a station:
  `replan_moving` and `keep_beside`; elsewhere the parking orbit of the body.
- **Refusals**, each with its text in both languages, and nothing changes then:
  - too little propellant (estimate, and again with the solved plan, keeping 2 %): name the highest
    thrust step that suffices, or say to refuel first when none does;
  - the way leads through a body: try the gentler margins first, then say which body;
  - arrival after 2049; already there (within `docking::RANGE` of that station and slower than 1 m/s).
- **From the dock:** `Enter` while docked checks the propellant, undocks and moves straight out along
  the port axis: 0.2 m/s up to 10 m, then with the full thrusters up to 10 m/s, at rest at 1000 m.
  Attitude is held. Then the leg is planned. The moment is a control step of the ship, not a frame:
  stop the clock at that tick (as `check_crash` does). Time warp up to 100x meanwhile. Any thruster,
  rotation, `M`, `N`, `Shift`+`4` ends the departure and leaves the ship to the player. Saves carry it.
  Refuelling in progress stops.
- **Display values:** the line about the next flight becomes "Enter: Depot 2 (Mars) · 0,30 g ·
  2 T 14 h · 118 t", in red words when the tank is too small, with the time counted from now; the
  fresh journey only while its date is being changed (5 s) and in the help. Mode "Abflug" /
  "Departure". Crash text "R: zurück zum letzten Dock" / "R: back to the last dock".
- Trail, predictions, warnings, map marks and `needs_replan` follow the new leg; memory does not grow
  with the number of legs.

Tests: all 20 ordered pairs of different destinations, at 0.3 g or the highest thrust that a full
tank allows, for at least 6 dates over 14 years: planned, and a sample really flown to the end; a
journey of 10 legs with the test pilot docking and refuelling at every station, with propellant and
time recomputed independently; the same journey at different frame rates and warps bit for bit; saves
in each phase, among them the departure; every refusal; the suggestion really suffices; docked
departure clears the station (distance hatch - station grows monotonically, nothing of the ship
comes closer than when docked); checkpoint after a crash; restart guard; learning mode unchanged.

## Task 2: `game`, help, book (Sonnet, after review of 1)
- Keys, HUD line, destination choice in the map (clicking a station or planet offers "Fliegen" /
  "Fly there"), docked panel with a row for the departure if it fits the `Service` list cleanly.
- Help pages, book (`planning.md`, `keys.md`, `docking.md`, `known-limits.md`), `README.md`, `PLAN.md`,
  state in `CLAUDE.md`, status of the design.
- Pictures in both languages and sizes; a scripted journey Harbor 1 - Mars - Harbor 1 through real keys.

## Added after the review of task 1
- Long flights at low thrust were often not found (8 of 24 from Jupiter): the trial changes of Newton's
  method moved the arrival by 1,700 km. The search for legs now limits that to 10 km
  (`autopilot::NEAR_REACH`), `P` uses it as a last resort.
- With the body it orbits in the way, the autopilot waits on its orbit until the way is clear, up to
  one period (`leg::WAITS`). The display has to say so.
- All 120 flights of the sweep are found and arrive.

## Review focus
1. The departure is automatic: its tick must not depend on frames, warp, pause or loading.
2. A tank that is just enough: the ship must arrive, not stop 1 % short.
3. Changing `max_accel` between legs: autopilot, orbit mode, engine display, plan margins.
4. Leaving a planet's deep gravity (Jupiter) and flights that begin inside the parking orbit.
5. `R` or `Enter` pressed by accident after hours of play.
