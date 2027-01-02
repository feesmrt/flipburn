# flipburn (working title)

A space flight simulation in the solar system, written in Rust: realistic orbital
mechanics and ships whose engines burn for days. Accelerate, flip, burn, arrive.

![The ship under thrust near Earth, with Harbor 1 behind it](docs/src/images/ship-view.jpg)

The full documentation is a book: [read it online](https://feesmrt.github.io/flipburn/)
or in [`docs/src`](docs/src/introduction.md).

## Status

A prototype under development. It runs: flight with autopilot or by hand, 3D
ship view and 3D map, one unbroken journey between Earth, Mars, Venus, Mercury,
Jupiter and the large asteroids Ceres, Vesta, Pallas and Hygiea, with stations
at the Earth, Mars, Ceres and Vesta, with the propellant on board, saves, German and English,
and a learning mode with eight chapters in which you write the ship's systems in
Rust. You can dock by hand and refuel at all four stations, with prograde marks, rings along
the way in and a camera at the hatch. After the prologue you
[trade](docs/src/guide/trade.md), [mine](docs/src/guide/mining.md) asteroid fields with
guns and a tractor beam, meet [other ships](docs/src/guide/traffic.md), and write larger
programs that [dock](docs/src/learning/docking-program.md),
[trade](docs/src/learning/trade-captain.md) and [fly](docs/src/learning/own-autopilot.md)
for you. On long flights swarms of (invented)
asteroids cross your way: its guns defend the ship, on their own or by your
hand ([Asteroid defence](docs/src/guide/defence.md)). A new journey from the menu
starts with the choice of [four ships](docs/src/guide/ships.md), from the 30 m
Swift to the 180 m Albatross. While the engine is off, folding
[solar arrays](docs/src/guide/solar.md) supply the ship. You hear your own ship, muffled
through its hull, and [music](docs/src/guide/sound.md) that follows the flight.
Not there yet: collision with the rest of the station, an external interface, air
drag and landing. See [Known limits](docs/src/known-limits.md).

## Requirements

- Rust 1.95 or newer ([rustup](https://rustup.rs))
- [Git LFS](https://git-lfs.com) for the ship and station models and the music
- for the learning mode: `rustup target add wasm32-unknown-unknown`

Developed on macOS. On Windows 11 it builds and draws correctly with Vulkan (the
default); playing there is hardly tested, Linux not at all.

## Quick start

```sh
git lfs install
git clone https://github.com/feesmrt/flipburn.git
cd flipburn
cargo run --release -p game
```

The game starts in German. Press `Esc`, choose **Einstellungen** and change
**Sprache / Language**, or start it with `FLIPBURN_LANGUAGE=en`.

Console demo without graphics:

```sh
cargo run --release -p cli -- --g 0.3 --csv track.csv
```

## Controls

| Key | Effect |
|---|---|
| `0` or `F1` | **help** (all keys, by topic) |
| `Esc` | menu: save, load, settings |
| `M` | map open / closed |
| `.` (map) | [other ships](docs/src/guide/traffic.md) on / off |
| `T` | [solar arrays](docs/src/guide/solar.md) open / folded |
| `Space`, `↑` / `↓` | pause, time warp |
| mouse drag, wheel | rotate, zoom |
| `P` | autopilot |
| `N` | fly by hand / coasting |
| `W` `S` `A` `D` `Q` `E` | turn the ship |
| `V` `C` `B` `X` | thrust more, less, full, off |
| `Shift`+`X` | thrust that the flight preview asks for |
| `5` to `9` | point the nose (prograde, retrograde, target ...) |
| `,` | near a station: prograde and retrograde against the orbit or the station |
| `G` | [docking mode](docs/src/guide/docking.md) near a station, [fine control](docs/src/guide/flying.md#fine-control) elsewhere |
| `1` (while docking or in fine control) | view out of the hatch on / off |
| `8` (docking, after the prologue) | [your own docking program](docs/src/learning/docking-program.md) flies |
| `8` (docked, after the prologue) | [trade goods and buy programs](docs/src/guide/trade.md) |
| `F` (hold), `Tab`, `Shift`+`P` | during a swarm or in a [field](docs/src/guide/mining.md): fire, next rock (in a field also your [target](docs/src/guide/mining.md#coming-alongside)), automatic on / off |
| `Shift`+`T` | tractor beam off / on |
| `Z` or a click on the destination, `Shift`+`V` `C`, `Enter` | choose destination and thrust of the autopilot, fly on from here |
| (terminal, Projects) | [your own autopilot](docs/src/learning/own-autopilot.md) can fly these flights |
| `←` `→`, `Shift`+`Enter` | a fresh journey from Earth on another date |

The complete list is in [All keys](docs/src/guide/keys.md).

## Story and free flight

```sh
rustup target add wasm32-unknown-unknown   # once
cargo run --release -p game                # the story
cargo run --release -p game -- free        # free flight, no programs
```

In the story the ship's systems have failed. You restore them with small Rust
functions, written in a terminal inside the game, with a board computer that
explains but does not solve. No Rust knowledge needed. After the four chapters of
the prologue the same ship flies on freely, your programs keep running, and
scanner, defence, solar arrays and tractor beam are projects in any order.
[More](docs/src/learning/chapters.md).

## The book

- [Quick start](docs/src/quick-start.md)
- Player guide: [flying](docs/src/guide/flying.md),
  [pointing](docs/src/guide/aiming.md), [map](docs/src/guide/map.md),
  [planning](docs/src/guide/planning.md), [docking](docs/src/guide/docking.md),
  [the ships](docs/src/guide/ships.md),
  [asteroid defence](docs/src/guide/defence.md),
  [solar arrays](docs/src/guide/solar.md),
  [mining](docs/src/guide/mining.md),
  [trade and story](docs/src/guide/trade.md),
  [other ships](docs/src/guide/traffic.md),
  [sound](docs/src/guide/sound.md),
  [menu and saves](docs/src/guide/menu-and-saves.md),
  [all keys](docs/src/guide/keys.md)
- Learning mode: [chapters](docs/src/learning/chapters.md),
  [terminal](docs/src/learning/terminal.md),
  [board computer](docs/src/learning/board-computer.md),
  your [docking program](docs/src/learning/docking-program.md),
  [trade captain](docs/src/learning/trade-captain.md) and
  [autopilot](docs/src/learning/own-autopilot.md)
- Developers: [architecture](docs/src/architecture.md),
  [physics](docs/src/physics/README.md), [rendering](docs/src/rendering/README.md),
  [learning mode internals](docs/src/internals/learning-mode.md),
  [models](docs/src/models.md), [contributing](docs/src/contributing/index.md)

To read it as a website, install [mdBook](https://rust-lang.github.io/mdBook/)
(`cargo install mdbook`) and run `mdbook serve docs --open`.

## Development

```sh
cargo test -p lang -p sim -p mission -p cli -p bord -p sound   # without Bevy
cargo test -p game
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt
```

Code, comments and documentation are in English; game texts are always German
and English. Next steps are in [`PLAN.md`](PLAN.md).

## Licences and attributions

- Planet maps: [Solar System Scope](https://www.solarsystemscope.com/textures/),
  [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/), edited; details in
  [`crates/game/assets/planets/LIZENZ.md`](crates/game/assets/planets/LIZENZ.md)
- Music: own compositions, written in Strudel (sources in `music/`)
- Font: Fira Mono, SIL Open Font License 1.1
  ([`crates/game/fonts/OFL.txt`](crates/game/fonts/OFL.txt))
- Planet orbits: JPL approximate elements; body rotation: IAU working group
