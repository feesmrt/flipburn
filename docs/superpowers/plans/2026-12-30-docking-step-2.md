# Docking step 2 (contact, docking, undocking, refuelling): implementation plan

**Goal:** Reaching a dock has a result: docked, bump or crash. Docked, the player picks from a list of
station actions (for now only refuelling) and undocks with `Shift`+`4`.

**Architecture:** Contact, the docked state, undocking and the flow of propellant are part of the
control step in `sim::Vessel`, so they do not depend on the frame rate. `mission` holds what is
allowed when, the action list, texts and saves. `game` reads keys and draws.

**Spec:** `docs/superpowers/specs/2026-12-30-docking-design.md`

## Global constraints
- SI and `f64`, no new dependencies. English code and docs, `missing_docs` is on. Every game text in
  German and English (`t!`, `lang::Text`).
- The result never depends on frame rate or time warp.
- Never loosen an existing test limit. A flight without contact stays bit for bit the same.
- Old saves still load; new fields are written only when set.
- Do not commit or push. Do not touch `.mcp.json`, `programme/`, `spielstaende/`,
  `einstellungen.json`.

## Decisions
- Contact is tested only in docking mode and only with the chosen port. The rest of the station
  stays without collision until step 3.
- A contact happens when the hatch passes the plane of the port from the front (`along` > 0 to
  <= 0 within one full step) within `CONTACT_RADIUS` = 6.3 m of its middle (flange 3.9 m, end of the
  hatch 2.4 m). Beside it the ship passes, as before.
- A bump acts on the centre of mass only and does not turn the ship.
- Refuelling costs nothing and takes simulation time: 5 t/s, so a whole tank takes 50 s.
- `Enter` plans a new flight and all letters are taken, so the actions use the digits `5` to `9`,
  whose pointing aids mean nothing while docked.

## Task 1: `sim` (Sonnet)
Files: `crates/sim/src/{docking,vessel,impact,ship,lib}.rs`, `crates/sim/tests/docking.rs`, and the
users of `Impact::body` in `mission`.

```rust
// sim::ship
pub const TANK: f64 = 250e3;            // kg; used by Ship::default
// sim::docking
pub const CONTACT_RADIUS: f64 = 6.3;    // m
pub const DOCK_CLOSING: f64 = 0.3;      // m/s
pub const DOCK_ASIDE: f64 = 0.5;        // m
pub const DOCK_DRIFT: f64 = 0.1;        // m/s
pub const DOCK_ANGLE: f64 = 5 degrees;  // mission::docking::GOOD_ASIDE / GOOD_ANGLE become these
pub const CRASH_SPEED: f64 = 2.0;       // m/s, length of the hatch velocity relative to the port
pub const PULL_IN: u64 = 4 s in ticks;
pub const UNDOCK_SPEED: f64 = 0.2;      // m/s
pub const UNDOCK_DISTANCE: f64 = 10.0;  // m
pub const REFUEL_RATE: f64 = 5e3;       // kg/s
pub enum Fault { Fast, Aside, Drift, Tilted }       // first one that applies, in this order
pub enum Touch { Docked, Bump(Fault), Crash }
pub fn judge(r: &Relative) -> Touch;                // the table of the spec
pub struct Docked { pub since: u64, pub offset: Vec3, pub turn: Vec3 }
```
`Docked`: `since` = tick of the capture; `offset` = hatch minus port in the station frame and `turn` =
rotation vector from the docked to the actual attitude, both at the capture.

- Judge with the relative state at the moment of the crossing: `aside` interpolated linearly between
  the two ends of the step, speeds and angle from the end of the step.
- **Docked:** from the capture on, place and attitude are a pure function of the tick:
  port + `offset * k`, docked attitude turned by `turn * k`, `k` from 1 to 0 as a smoothstep over
  `PULL_IN`, then exactly 0. Velocity is that of the station, rates are zero, no propellant is used,
  `Activity` is zero. No jump at the capture. Partial steps (`render_state`) use the same function.
  Bodies, gravity and the target orbit after the end of a plan are carried on as in any step.
- **Bump:** the velocity gets `axis * (1 + 0.4) * closing`, at least so much that the hatch leaves
  with 0.1 m/s; the ship is set back so that the hatch is 1 mm in front of the port. Afterwards
  `along` > 0 always holds, so it can never slip through by pushing on.
- **Crash:** the existing impact. `Impact` can no longer name only a body: introduce
  `enum Obstacle { Body(Body), Station { station: Station, at: Vec3 } }` (`at`: the ship's centre in
  the station frame). The wreck rests relative to the station. `normal` is zero there, which the
  explosion already reads as "free in space"; `velocity` is relative to the station.
- `Vessel::docked() -> Option<Docked>`, `secured() -> bool` (pull-in finished),
  `undock()` (only when secured: clamps open, velocity = station + axis * `UNDOCK_SPEED`, docking mode
  stays on), `refuelling() -> bool`, `set_refuelling(bool)` (only when secured and not full; ends by
  itself at `TANK`, exactly), `touch() -> Option<(u64, Touch)>` last contact with its tick, not saved.
- After undocking, the braking of `dock` aims at station + axis * `UNDOCK_SPEED` instead of the
  station until the hatch is `UNDOCK_DISTANCE` out or a thruster key is pressed. Otherwise `hold`
  would stop the ship 40 cm in front of the dock.
- Every call that ends docking mode or manual control also opens the clamps. While docked the port
  cannot change.
- `VesselSnapshot` gets `docked`, `leaving`, `refuelling`.

Tests: every row of the table with values just inside and just outside each limit, at every port;
capture is continuous (position step below 5 cm, attitude step below 0.2°) and ends exactly in the
docked attitude; docked for 10 days it stays within 1 mm of the port; a bump leaves with the
computed speed and never passes through, also when pushing on at full force for 60 s and while
turning; at 2.1, 20 and 2000 m/s nothing passes unnoticed; passing 7 m beside is no contact;
passing from behind is no contact; undocking comes to rest about 10 m out, and at once when a key is
pressed; refuelling adds rate * time and ends exactly full; bit equality for 1, 7, 64 and 1000 ticks
per call across capture, bump, crash, refuelling and undocking; a snapshot in each of these states
continues bit for bit; `render_state` changes nothing.

## Task 2: `mission` (Sonnet, same agent)
Files: `crates/mission/src/{docking,voyage,save,hud,help,lib}.rs`, `map/chart.rs`, tests.

- `docking::Service { Refuel }` with `ALL`, `name()`, and one place that says what a service does,
  so that a new one needs only a new variant and its `match` arms.
- `Voyage::docked() -> bool`, `Voyage::serve(index: usize)` starts or stops the service (ignored
  unless secured), `Voyage::toggle_docking()` undocks while docked; the mode stays on, the next press
  leaves it.
- While docked these only show `DOCKED_HINT` ("Angedockt: ablegen mit Umschalt+4" / "Docked: undock
  with Shift+4") and change nothing: `P`, `N`, `M`, `4`, `V`, `B`, turning and pushing. Aids, `Tab`
  do nothing. Time warp up to 100x while docked, back to 10x when undocking.
- Hints after a contact: docked "Angedockt" / "Docked"; bump, one text per fault:
  "Zu schnell: höchstens 0,3 m/s" / "Too fast: at most 0.3 m/s",
  "Zu weit daneben: Kreuz in die Mitte" / "Too far off: cross to the middle",
  "Seitlich zu schnell: erst abbremsen" / "Sliding sideways: brake first",
  "Schief: mit 7 ausrichten" / "Tilted: line up with 7". New hints go to the end of `HINTS`.
- `closing()`: within 10 m of the port more than `DOCK_CLOSING` counts as `Brake`, otherwise a white
  number would lead to a bump. The line `approach` says "höchstens 0,3 m/s" / "at most 0.3 m/s" there.
- `docking::panel(&Voyage) -> Option<Panel>` for the docked ship: title "Angedockt · Dock 2", tank text
  and share, and rows `{ key, name, status, state: Ready | Running | Done }`; the last row is
  undocking with key "⇧4" written with the glyphs the font has.
- Mode name "Angedockt" / "Docked". Crash text names the station and shows m/s.
- Saves: `docking.docked`, `docking.leaving`, `docking.refuelling`, checked when reading (finite,
  bounded, `since` not in the future; `docked` only with a ship that really is at that port).

Tests: the test pilot of step 1 now docks at every port, refuels from an almost empty tank to exactly
full, undocks and leaves; each fault gives its text; every input while docked; saves in every state
bit for bit, a tampered one is an error; frame-rate test through `Voyage::advance`; the autopilot
plans anew after undocking.

## Task 3: `game`, help, book (second Sonnet agent, after review of 1 and 2)
- Docked, a panel takes the place of the disc, the two columns and the aid buttons: title, tank bar,
  one clickable row per action with its digit. Digits `5` to `9` call `serve`.
- Crash on the station without ground glow and shock ring; the ship is gone, the station stays.
- Help page "Docking", `docs/src/guide/docking.md`, `keys.md`, `known-limits.md`, `README.md`,
  `PLAN.md`, `CLAUDE.md`, status in the design.
- Pictures in both languages from 640x360 to 4K, and a scripted run that docks, refuels and undocks.

## Review focus
1. Rounding: heliocentric metres resolve 3e-5 m; the crossing test must not fire twice or never.
2. Turning ship: the hatch sits 27 m ahead, so 1°/s already is 0.47 m/s at the port.
3. Saving in the middle of the pull-in, of refuelling and right after undocking.
4. Empty tank: docking and refuelling still work, undocking too.
5. Restart, new flight and loading while docked leave nothing behind.
