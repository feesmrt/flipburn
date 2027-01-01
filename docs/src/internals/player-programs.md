# Programs that remember

The three larger programs of the design `docs/superpowers/specs/2026-12-31-large-programs-design.md`
are the [docking program](../learning/docking-program.md), the
[trade captain](../learning/trade-captain.md) and the [autopilot](../learning/own-autopilot.md). Unlike the [chapters](learning-mode.md), whose calls
all start from the same memory, their instances keep their memory: that memory is the state of the
program.

## Where it lives

| part | docking program | trade captain | autopilot |
|---|---|---|---|
| view, order, run, save | `mission::docking::program` | `mission::captain` | `mission::autopilot` |
| trial | `mission::docking::trial` | `mission::captain::trial` | `mission::autopilot::trial` |
| built-in helper | `mission::docking::pilot` | none | `sim::autopilot` holds at the end |
| interface of the player | `bord/src/docking/api.rs` | `bord/src/captain/api.rs` | `bord/src/autopilot/api.rs` |
| boundary in the module | `bord/src/docking/glue.rs` | `bord/src/captain/glue.rs` | `bord/src/autopilot/glue.rs` |
| what is particular to it | `bord::docking::KIND` | `bord::captain::KIND` | `bord::autopilot::KIND` |

Shared: compiling, limits and state (`bord::project::machine::Machine`), files, watching, building
and tasks (`bord::project::Project`, one per `Kind`), the terminal view (`game/src/terminal.rs`,
`game/src/outage.rs`).

## Rules

- The program is asked once per control step of the ship (8 ticks, 1/8 s), at the step's boundary,
  inside `Voyage::advance_vessel` (`fly_program`). Never per frame: so neither the frame rate nor
  the time warp changes the flight (`bord/tests/docking_flight.rs`).
- The port is read from the voyage at every step, never kept by the run: it may change in flight.
- Its order becomes a `ManualInput`, the same as the keys of the pilot, with the fine thrusters.
- Fuel (200,000 instructions per call, 2,000,000 for `new()`; the trial makes up to 36,000 calls),
  memory at most 2 MiB (`memory.grow` beyond that traps),
  stack 64 KiB.
- The state is the linear memory. The only mutable global of such a module is its stack pointer,
  which is back at its start between calls. The memory is compressed with zlib and stored as base64
  in the save under `program`, with the fingerprint (FNV-1a of the module), the tick it started,
  the last bump and the last inputs. The key is written only while a program flies; saves without
  it load as before. A typical state is about 2 KB.
- While a loaded run waits for its program to be built, the clock stands.
- A save is foreign input: length and value limits are checked; a state that does not fit the
  module (wrong size, broken zlib) starts the program anew and says so.
- A checkpoint to return to after a crash never contains a running program.

## The docking helper

`mission::docking::pilot` flies round the station: it keeps the centre of the ship outside a sphere
that holds the station and the reach of the ship, except on the straight corridor of a port. The
bought program then flies the last metres. The player's program is given the ship in front of the
port; from elsewhere the helper brings it there first. `mission/tests/approach_clearance.rs` flies
every ship to every port of all four stations and checks the hull against the station models.

## The captain

- It looks at its order on a grid of clock ticks saved with the run: every 64 s while flying,
  every second while docking or refuelling, 1/8 s after an order that ended at once, otherwise
  every 60 s. The program is asked when an order ends, and else every 10 minutes of a flight or
  every minute. `fly_defended` flies the ship to exactly that tick and the clock stands there while
  the order is carried out, so neither frame rate nor time warp changes anything
  (`bord/tests/captain_flight.rs`).
- Orders go through the methods of the keys: `depart`, `toggle_docking`, `toggle_program`, `buy`,
  `sell`, `serve`. A flight is planned with the clock standing, as for the player.
- The pilot's own use of those methods stops it (`interrupt_captain`, `interrupt_by_steering`).
- The save key `captain` holds the run (state as for the docking program, order, ticks, refusals,
  time warp) and the log of deals; it is written only once there is one of them.
- The trial is a world of its own. It ends at the latest after 60 days, 3 days not under way,
  6 flights, 2 flights without a way, 3 refusals for want of propellant, 20,000 calls or 300
  million instructions; the worst measured case takes about 4 s. Goods aboard at the end count in
  the profit (sold in a copy of the trade).
  The docking trial has a limit of 1,000 million instructions over all calls.

## The autopilot

- An order becomes `Vessel::burn_along` (`sim::Mode::Program`): the nose turns by the attitude
  control and the main engine pushes along it once it is within the 5° cone of the autopilot. The
  ship flies in control steps of 1 s, the same as the built-in autopilot, so high warp costs the
  same and changes nothing.
- The program is asked at the tick its order is over, inside `Voyage::advance_vessel`
  (`fly_own`). The seconds are rounded to whole steps. Very short orders lower the warp so that
  at most 2,000 calls per second of real time are made.
- The view (`mission::autopilot::view`) is a function of the ship, the clock and the station, so
  a save in the middle goes on identically (`bord/tests/autopilot_flight.rs`). Its vectors are in
  the fixed axes of the ecliptic.
- `Arrived` within 2 km and 5 m/s hands the ship to the built-in autopilot, which holds it beside
  the station with a plan that is over at once.
- A leg with the own program needs no planning (`Leg::own`); docked, the ship departs first.
  Swarms come by a guess of the flight time made at the start, as it has no plan.
- The save key `autopilot` holds whether it is switched on and, in flight, the run (state,
  fingerprint, station, ticks, order, guess, warp). It is written only when on or flying. A
  checkpoint never holds a run.
- The trial flies the bare vessel, without the voyage, and stops at the first failed flight. A
  model solution takes about 2.5 s.

## Growing the interface

Programs written today must go on compiling:

- `Order`, `Why`, `Last` get new cases; players match on `Last` and `Why`, so a new case needs a
  `_` arm in programs that name them all, and should be the exception.
- `Ship` gets new values. Players never construct a `Ship`.
- Nothing is renamed or removed. Another kind of program gets its own struct name, folder and glue.
- The counts of numbers in `glue.rs` and in the `Kind` change together.
