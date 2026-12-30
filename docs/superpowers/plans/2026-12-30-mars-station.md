# Station at Mars (Depot 2): implementation plan

**Goal:** A second station, Depot 2, orbits Mars. The autopilot arrives about 3 km beside it, and the
player docks and refuels there as at Harbor 1.

**Spec:** `docs/superpowers/specs/2026-12-30-mars-station-design.md`; next comes
`2026-12-30-endless-flights-design.md`, so nothing here may assume that a journey ends at Mars.

## Global constraints
- As in `2026-12-30-docking-step-2.md`: SI and `f64`, English code, both languages in the game,
  `missing_docs`, no loosened limits, independent of frame rate and time warp, no commit or push by
  agents.
- Harbor 1 keeps its orbit bit for bit. Old saves load and continue bit for bit; new fields are
  written only when they differ from the old default.

## Task A: model (Sonnet)
Files: `tools/station/export.py` (and `check.py` if needed), `crates/game/assets/depot2.glb`.
- `export.py --station hub|depot`, default `hub`. A station without a ring gets no ring units and no
  ring node. Root node and docks are named after the station (`depot.dock_1`, `depot.dock_2`).
- The hub exported by the changed script must be byte for byte the present `hafen1.glb` (export it to
  the scratchpad and compare; if the present script already does not reproduce it, say so and compare
  the unchanged script with the changed one instead).
- Numbers 1 and 2 on the arms, if the kit supports it by a small change; `DEPOT 2` stays the sign.
- At most 300,000 triangles; size of the file at most that of `hafen1.glb`.
- Write the port data (position, axis, nose, bounding radius) with `--docks`. Check with `check.py`
  that the docked Kestrel has its 15 m of clearance and a straight way in at both ports.

## Task B: `sim` and `mission` (Sonnet)
- `sim::Station` gets the `body` it orbits. `Station::new` stays as it is (Earth); new
  `Station::circular(body, epoch, radius, radial, along)`. Everything that used `Body::Earth` for the
  station (`relative`, `state`, `mean_motion`, `Docking::hatch`, `Docking::relative`) uses the body.
- `mission::station::Site { Harbor1, Depot2 }` with `ALL` and for each: `name()`, `ports()`,
  `radius()`, `ring() -> Option<Vec3>`, model file name. The constants of Harbor 1 move there.
- `Voyage::station(site) -> Station`, a pure function of `origin`. Depot 2: circle of
  `parking_radius(Mars)` in the ecliptic, prograde. If the origin flight goes to Mars, its phase puts
  it `BESIDE` = 3 km ahead of the arrival point of that flight at the planned arrival; otherwise a
  fixed direction at the epoch.
- Arrival after replanning: the target is the place 3 km behind Depot 2 at the time of arrival,
  velocity of the circular orbit there. The arrival time depends on the plan, so solve the moving goal
  inside Newton's method (`replan_moving`; planning again and again does not settle close to Mars). `Flight` therefore keeps its `Target`; a save stores it only
  when it differs from the one that follows from the configuration.
- Docking mode picks the nearest site within `RANGE`; `Tab` goes round the ports of that site. The
  save names the site only when it is not Harbor 1; wrong combinations are errors, never a panic.
- Map: `Focus::Station` gets the site; point, orbit line, name, info panel and click for both; `Tab`
  order Sun, ship, Harbor 1, Earth, Depot 2, Mars, ... Depot 2 only shows close to Mars, as Harbor 1
  near Earth.
- Texts that say "Hafen 1" / "Harbor 1" name the station concerned.
- `tests/depot2_glb.rs` checks ports and radius against the model, like `hafen1_glb.rs`.
- Tests: distance ship - Depot 2 at arrival between 2 and 4 km and below 1 m/s relative speed for at
  least 12 start dates over 20 years and 0.2 / 0.3 / 0.5 g, planned and really flown for some; the
  same after a disturbed flight and replanning; the test pilot docks at both ports, refuels and
  leaves; saves on the way, at Mars, docked at Depot 2; an old save with a flight to Mars.

## Task B2: staying at the station (Sonnet, before C)
Found in review: after arrival the ship drifts 1 to 10 km from the station within three days, and at a
high time warp the arrival is over in a blink.
- After the end of a plan that ends beside a station, the autopilot holds the place 3 km behind the
  station (`Station::alongside`) instead of a free orbit. The thrusters are enough: the drift needs
  about 3e-7 m/s². `Route`, `VesselSnapshot` and saves carry this; an old save without it keeps its old
  behaviour bit for bit.
- Before the end of a plan on autopilot the time warp falls step by step, so that at least about 5 s
  of real time are left, and is 1x at the arrival. Once arrived the player may raise it again. The
  flight itself does not depend on it.
- Tests: held within 50 m and 0.05 m/s for 30 days at Mars, propellant used below 1 kg per day or the
  measured value explained; the same path at every warp; the warp at arrival from every level; old
  saves.

## Task C: `game`, help, book (Sonnet, after review of A and B)
- Load both models, place each by its site, ring only where there is one, marks and arrows for each
  station in range, shadows only near. Memory, load time and frame time against the state before.
- `FLIPBURN_HARBOR` for either station. Pictures of ship view and map in both languages.
- Help, book, `README.md`, `PLAN.md`, state in `CLAUDE.md`.

## Review focus
1. The ship arrives behind the station on the same orbit and must not drift into it.
2. Mars moves at 24 km/s: everything near the station is computed relative to Mars, not to the Sun.
3. Replanning close to Mars, when the arrival is only minutes away.
4. Flights to other destinations: Depot 2 exists but needs no time and draws nothing.
