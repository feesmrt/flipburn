# Docking step 1 (mode, braking, display): implementation plan

**Goal:** `Shift`+`4` near Harbor 1 gives fine thrusters, braking relative to the dock, an aid that
lines the ship up, and a docking display. No contact yet: the ship still passes through the station.

**Architecture:** `sim::docking` holds the geometry (port, hatch, relative state) and `sim::Vessel`
the control law, both pure functions of simulation time. `mission` holds the mode rules, saves,
display values and texts. `game` only reads keys and draws.

**Spec:** `docs/superpowers/specs/2026-12-30-docking-design.md`

## Global constraints
- SI and `f64`, no new dependencies. English code and docs, `missing_docs` is on. Every game text in
  German and English (`t!`, `lang::Text`).
- The result never depends on frame rate or time warp; the control law only sees `Core` and what
  `set_*` stored.
- Never loosen an existing test limit. Without docking mode every flight stays bit for bit the same.
- Old save files without the new fields still load.
- Do not commit or push. Do not touch `.mcp.json`, `programme/`, `spielstaende/`,
  `einstellungen.json`.

## Task 1: `sim` (Sonnet)
Files: create `crates/sim/src/docking.rs`, `crates/sim/tests/docking.rs`; change `lib.rs`,
`vessel.rs`, `attitude.rs`.

```rust
// sim::docking
pub struct Port { pub position: Vec3, pub axis: Vec3, pub nose: Vec3 }  // station frame
pub struct Hatch { pub position: Vec3, pub axis: Vec3 }                 // ship frame, axis outwards
pub const HATCH: Hatch;            // (27.0, -9.4, 0.2), axis -Y (tools/ship/hull.py, `airlock`)
pub struct Docking { pub station: Station, pub port: Port, pub align: bool }
impl Docking {
    pub fn attitude(&self, t: f64) -> Quat;       // docked ship: nose on port.nose, -Y against port.axis
    pub fn velocity(&self, t: f64) -> Vec3;       // heliocentric, of the station
    pub fn relative(&self, ship: State, attitude: Quat, rates: Vec3) -> Relative;
}
pub struct Relative {
    pub offset: Vec3,   // from hatch to port, ship frame, m
    pub along: f64,     // hatch in front of the port along port.axis, m; negative: behind it
    pub aside: Vec3,    // offset across port.axis, ship frame: thrust this way to correct, m
    pub closing: f64,   // speed of the hatch towards the port along port.axis, m/s
    pub drift: f64,     // speed of the hatch across port.axis, m/s
    pub turn: Vec3,     // rotation vector to the docked attitude, ship frame, rad, length <= pi
}
```
`relative` works from geocentric differences where it can: heliocentric `f64` metres resolve only
3e-5 m. The hatch velocity includes `rates x HATCH.position`. All types `Copy + Debug + PartialEq`.

`Vessel`: `set_docking(Option<Docking>)` (`Some` switches to `Mode::Manual` and clears the assist),
`docking() -> Option<Docking>`, field in `VesselSnapshot`. `set_mode` to anything but `Manual`,
`engage`, `enter_orbit` and an impact clear it. `set_assist(Some(_))` clears `align`. Turning by hand
clears `align`. New field `ManualInput::full: bool` (full thruster force; only read while docking).

Constants: `DOCK_ACCEL = 0.05` m/s², `DOCK_RATE = 1°/s`.

Control law in `manual` while docking:
- main engine 0 whatever `throttle` says;
- force `F = if full { RCS_MANUAL } else { DOCK_ACCEL }`; a body axis with a key gets
  `translate * F` (vector clamped to length 1 as before);
- with `hold`, body axes without a key get the thrust that makes the velocity at the end of the step
  equal to `docking.velocity(t + h)`: `(velocity(t+h) - vel) / h - gravity`, taken into the body
  frame, clamped to length `F` as a vector over the braked axes. Without `hold` they get nothing;
- rotation: stick, hold and align as today, but at most `DOCK_RATE`. A ship that already turns
  faster is braked with at most `limits.accel * h` per step, never cut off at once;
- `align`: a new `attitude::steer_to(attitude, rates, goal: Quat, limits, h) -> Vec3` turns about
  the single axis of the rotation vector to `goal` with the same rest-to-rest profile as `steer`
  (share the profile, do not copy it). At 180° any axis is fine, but it must not flutter.

Tests (`tests/docking.rs`), with a ship on a parking orbit (42 164 km) and a station ~1 km away:
- `fine_thrusters_push_with_a_tenth_of_the_force`: velocity after 10 s with one key, both forces,
  against `F * t` within 1 %; without `hold`.
- `without_a_key_it_comes_to_rest_at_the_dock`: from 1 m/s relative it stops within 10 m +5 % and
  then stays below 1e-3 m/s and 0.05 m for 600 s, although a coasting ship would drift.
- `keys_leave_the_other_axes_braked`: pushing along +X does not leave sideways speed.
- `without_hold_it_drifts`: speed unchanged by the control.
- `the_main_engine_stays_off`: `throttle: 1.0` uses no more propellant than 0.0.
- `align_reaches_the_docked_attitude`: from 24 attitudes including exactly 180°; below 0.05° in the
  end, rate never above 1°/s (+1e-9), no overshoot beyond 0.1°; entry with 10°/s is braked by at
  most `limits.accel`.
- `relative_state_matches_an_independent_calculation`: the hatch put at known metres and degrees
  from every port gives these back (own rotation matrices in the test, not `Quat`).
- `steps_do_not_depend_on_the_frame_rate`: bit equality of `advance_to` in 1, 7, 64 and 1000 ticks,
  and `render_state` changes nothing.
- `snapshot_continues_bit_for_bit` with docking and `align`.
- `other_modes_end_it`.

## Task 2: `mission` rules, saves (Sonnet, same agent)
Files: create `crates/mission/src/docking.rs`; change `station.rs` (`DOCKS` as `[Port; 4]`, `Dock`
goes away), `voyage.rs`, `save.rs`, `help.rs`, `lib.rs`, tests `save.rs`, `kestrel_glb.rs`
(hatch against the model), `hafen1_glb.rs`.

- `mission::docking`: `RANGE = 5e3` (hatch to station centre), `WARP = 10`,
  `nearest(&Station, State, Quat) -> usize` (smallest distance hatch to port, ports whose front side
  the hatch is on come first).
- `Voyage::toggle_docking()`: switches on from every mode within `RANGE`, otherwise the hint
  "Andocken erst unter 5 km" / "Docking only within 5 km". Takes the controls as `enter_manual` does
  (replanning cancelled, plan disturbed, throttle 0), warp down to 10. Off: stays in manual control.
  During a system outage or with attitude control down: the existing outage hint.
- `Voyage::next_dock(back: bool)`, `Voyage::docking() -> Option<(usize, Relative)>` for display
  (from `render_state`; `None` after a crash), `Voyage::dock_aligned() -> bool`.
- While docking: `aim(Target | AntiTarget)` toggles `align`; `set_throttle(> 0)` and V show
  "Haupttriebwerk im Andockmodus gesperrt" / "Main engine locked in docking mode"; `faster` stops
  at 10. `Controls` gets `full: bool` (Shift).
- Shift alone must not count as an input anywhere (`controls != Controls::default()` shows a hint
  outside of manual control).
- Restart, new flight, coast, autopilot, orbit and M end the mode.
- Saves: port index and `align`, `full` of the input; missing fields mean off. The station is taken
  from `origin`. An index beyond 3 is an error message, not a panic.

Tests: switching on inside, outside, from autopilot, during replanning and an outage; warp; locked
throttle; Tab goes round all four both ways; a save while docking continues bit for bit; an old save
without the fields loads; a frame-rate test through `Voyage::advance`; and
`every_dock_can_be_reached`: a small test pilot that only uses `Controls` flies from the start
position to 1 m in front of every port, below 0.1 m/s, 0.5 m aside and 5°.

## Task 3: display (second Sonnet agent, after review of 1 and 2)
Files: `mission/src/docking.rs`, `hud.rs`, `help.rs`; `game/src/input.rs`, `instruments.rs`,
`instruments.wgsl`, `ui.rs`; book pages in `docs/src`, `README.md`, `CLAUDE.md`, `PLAN.md`.

View of the disc: out of the hatch, along -Y, up is +Z, so the nose is on the **left**. The rim
carries the thruster keys: I left, K right, U top, O bottom. "Fly towards the cross" is the rule.
- Cross at `(-aside.x, aside.z)`, radius `(d / 500).powf(0.3)`, at most 1; tolerance circle at 0.5 m.
- Ring for the angle: shifted by the tilt of the hatch axis, radius as `lens::radius`; a notch on
  the ring shows the rest of the turn about the hatch axis. Tolerance 5°.
- Both teal when within tolerance, otherwise white.
- Left column: closing speed large, "ANNÄHERUNG" / "CLOSING"; amber when `v²/(2*0.05)` exceeds the
  remaining distance, red when `v²/(2*0.5)` does. Then sideways offset, angle.
- Right column: distance large, "ABSTAND · DOCK 2"; then sideways speed, propellant.
- Mode line "ANDOCKEN" / "DOCKING". Aid button 7 is labelled "DOCK", also with Shift held.
- Behind the port: warning "Hinter dem Dock: erst um die Station herum" / "Behind the dock: fly
  around the station first".
- Ship view: a mark "Dock 2" at the chosen port, with an arrow at the edge like the station mark.
- Keys: `Shift`+`4`, `Tab` / `Shift`+`Tab` in the ship view (map focus stays in the map), Shift.

Checked on pictures with `FLIPBURN_PLAY` in both languages, 640x360 to 4K, and in a scripted run.

## Review focus
1. Shift+4 while the autopilot burns at 1 g: the engine must be off in the next step.
2. Shift held for full force while pressing 7 or Tab: must not aim away from the target.
3. Mode on far behind the station or on the wrong side: display stays finite and says so.
4. Empty tank: no thrust, no `NaN`, display goes on.
5. Pause, menu and map view while docking: nothing moves, nothing sticks.
