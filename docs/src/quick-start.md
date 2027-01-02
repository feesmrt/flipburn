# Quick start

## Requirements

| Need | Why |
|---|---|
| Rust 1.95 or newer (install with [rustup](https://rustup.rs)) | builds the game |
| Git LFS | the ship and station models and the music are stored with it |
| the `wasm32-unknown-unknown` target | for the story and the `bord` tests |

The game is developed on macOS (Apple silicon). On Windows 11 it builds and draws
correctly with Vulkan, which it chooses by itself; see
[Known limits](known-limits.md#other) for DirectX 12. Linux is an intended target
but has not been tested. There, Bevy usually
needs some system packages (sound needs the ALSA headers); see Bevy's own setup instructions.

## Get the code

```sh
git lfs install                 # once per machine
git clone https://github.com/feesmrt/flipburn.git
cd flipburn
git lfs pull                    # if the .glb and .ogg files are only small text stubs
```

## Play

```sh
cargo run --release -p game
```

The first build takes a while, because Bevy is large. Always play with
`--release`; without optimisation the game is slow. Developers who rebuild often
can use `cargo run -p game --features dev`, which links Bevy dynamically.

### Switch to English

The game starts in German. Choose one of these:

- In the game: press `Esc`, open **Einstellungen**, and change the first row,
  **Sprache / Language**, with `←` / `→`. The change applies at once and is
  saved.
- At start: `FLIPBURN_LANGUAGE=en cargo run --release -p game`

This book uses the English names of buttons and messages.

## Story or free flight

```sh
rustup target add wasm32-unknown-unknown     # once
cargo run --release -p game                  # the story
cargo run --release -p game -- free          # the free flight
```

Without an argument the game is the story “System Failure”: the ship is dead and
you bring it back by programming it, see [Story and chapters](learning/chapters.md).
`outage` (the older German word `systemausfall` still works) asks for it too.

### Free flight

`free` (or `frei`) starts with everything working and without programs. The
story and the free flight keep their own saves.

### Test game

To try things out without playing up to them:

```sh
cargo run --release -p game -- test          # docked at Harbor 1
cargo run --release -p game -- test ceres    # or: harbor, depot, ceres, vesta
```

It starts in the open part of the story, docked, with every program bought,
1,000,000 Cr and working model programs for all chapters, the docking program,
the captain and the autopilot. `FLIPBURN_SHIP=swift` (or `kestrel`, `heron`,
`albatross`) chooses the ship.

Its programs and saves are in `testspiel/`, so your real ones stay untouched;
only the settings are shared. Changes there are kept. Delete the folder to begin
again.

## Your first minute in the free flight

1. The autopilot is already flying to Mars. Drag with the mouse to look around;
   the wheel zooms.
2. Press `↑` a few times to speed up time, `Space` to pause.
3. Press `M` to see the [map](guide/map.md), `M` again to return to the ship.
4. Press `0` (or `F1`) for the in-game help. The flight rests while it is open.
5. Press `N` to take the controls, `P` to give them back to the autopilot (or
   click the switches at the right edge).

## Where your files go

The game writes into the folder you start it from:

| Path | Content |
|---|---|
| `programme/` | your programs and your progress (story) |
| `spielstaende/` | saved games |
| `einstellungen.json` | settings |

All three are ignored by git. The names are German and stay that way, so that
existing files keep working.

## Running a built binary elsewhere

The models, planet maps and music are not embedded in the program. Under `cargo` the
game finds them by itself. If you copy the binary somewhere else, put the
folder `crates/game/assets` next to it, or set `BEVY_ASSET_ROOT` to a folder
that contains `assets`. Without the ship model the game prints a message and
runs without a ship.

## Console demo

A small program without graphics plans a flight from Earth to Mars and prints a
table.

```sh
cargo run --release -p cli
cargo run --release -p cli -- --g 0.3 --date 2035-09-10 --csv track.csv
```

| Flag | Meaning | Default |
|---|---|---|
| `--g` | thrust in multiples of standard gravity | `0.3` |
| `--date` | start date, `YYYY-MM-DD` | `2035-09-10` |
| `--csv` | write the trajectory to a file | off |

The demo warns if the tank would not be enough for the plan, or if the path
comes very close to a body.
