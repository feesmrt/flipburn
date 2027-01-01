# Programs that remember

The [docking program](../learning/docking-program.md) is the first of the larger programs of the
design `docs/superpowers/specs/2026-12-31-large-programs-design.md`. Unlike the
[chapters](learning-mode.md), whose calls all start from the same memory, its instance keeps its
memory: that memory is the state of the program.

## Where it lives

| part | place |
|---|---|
| view, order, run in the voyage, save | `mission::docking::program` |
| practice approaches | `mission::docking::trial` |
| interface of the player (`Ship`, `Order`) | `bord/src/docking/api.rs` |
| boundary in the module (`input`, `output`, `create`, `step`) | `bord/src/docking/glue.rs` |
| compiling, limits, state | `bord::docking::Machine` |
| files, watching, building, tasks | `bord::docking::Project` |
| terminal view | `game/src/terminal.rs`, `game/src/outage.rs` |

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

## Growing the interface

The captain of the trade runs and an own autopilot are to follow. Programs written today must go on
compiling:

- `Order` gets new cases (`FlyTo`, `Dock`, `Undock`, `Buy`, `Sell`, `Refuel`). Players only
  construct orders, they never match on them.
- `Ship` gets new values. Players never construct a `Ship`.
- Nothing is renamed or removed, and `DockingPilot` stays as it is. Another kind of program gets
  its own struct name, folder and glue.
- `INPUTS` and `OUTPUTS` in `glue.rs` and `machine.rs` change together.
