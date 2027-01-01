# Learning mode internals

How far the story is, the voyage knows (`mission::Stage`): `Free`, `Outage` (the
prologue) and `Open`. `Voyage::learning()` means the prologue,
`Voyage::story()` the prologue and the free game after it.
`Voyage::open_up` goes from one to the other once chapter 4 is solved, and
`Voyage::autopilot_limit` keeps the emergency autopilot at 0.1 g. Saves mark the
free game with `open`.

Everything except drawing is in `crates/bord`; `game/src/outage.rs` connects it
with the ship, `game/src/terminal.rs` draws the terminal.

| File | Job |
|---|---|
| `systems.rs` | one `Chapter` per `System`: names, file, template, frame, functions, tasks, messages |
| `tasks.rs` | tasks, hints, test cases, flight checks |
| `template/`, `template/en/` | the files a player starts with (same code, comments per language) |
| `frame.rs`, `frame/` | the wrapper compiled around the player's file |
| `compile.rs` | runs `rustc` |
| `program.rs` | runs the WebAssembly with `wasmi` |
| `computer.rs` | watches a file and compiles it in the background |
| `board.rs` | the session: progress, unlocking, the text of the board |
| `problem.rs`, `rules.rs` | turn compiler and runtime errors into beginner explanations |
| `lexicon.rs`, `conversation.rs`, `tricks.rs` | the board computer |
| `editor.rs`, `file.rs`, `colors.rs` | the text editor, the file behind it, highlighting |
| `progress.rs`, `saves.rs`, `migration.rs` | progress, saved games, old German file names |

## From file to flying ship

```text
programme/<file>.rs
   | BoardComputer reads it every 250 ms (or at once on save)
   v
temporary folder: frame.rs + your file
   | rustc --target wasm32-unknown-unknown   (no Cargo, 30 s limit)
   v
program.wasm
   | wasmi: 2,000,000 fuel per call, 8 MiB memory
   v
Program  --implements-->  sim::Pilot, sim::Helm, mission::burn::Program,
                          mission::defence::Gunner,
                          mission::array_control::ArrayProgram
   v
Voyage asks it in every control step
```

`rustc` is taken from the environment variable `RUSTC`, else from `PATH`, else
from `$CARGO_HOME/bin` or `~/.cargo/bin`.

## Determinism

The [programs that remember](player-programs.md) are the exception to what follows.

Player code is asked once per control step, never once per frame, and every call
starts with the same memory (the memory is restored after each call). So a flight
does not depend on the frame rate. A small cache answers repeated questions.

## Sandbox

The frame marks the player module `#[forbid(unsafe_code)]`. The WebAssembly can
call exactly one host function, the one behind `report!` (and panics). There is
no file or network access while it runs.

These limits hold only at run time. `rustc` itself is not sandboxed, only stopped
after 30 s, so a program can still read local files while it is compiled, for
example with `include_str!`. That is harmless with your own code, but it must be
closed before programs or saves of other people are loaded, or before an external
interface exists.

## Calling convention

Every exported function takes three `f64` and returns one `f64`; `bool` is 0.0
or 1.0. The scanner's list and the rocks of the defence are written into a
buffer in the program's memory before each call; `aim` is called three times,
once for each number of its point. The arrays of chapter 7 use the same buffer;
`steer` is called once per array. Its readings are rounded to a tenth of a
degree, so a ship at rest asks the same question again and the answer comes from
the cache. The tractor beam of chapter 8 also uses the buffer (count, free room
and load of the hold, then the pieces); `pull` is called three times: for the
force and for the two numbers of `Memory`, which the host keeps and saves. A result that is not finite stops the program.
