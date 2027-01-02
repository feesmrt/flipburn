# flipburn

*flipburn* (working title) is a space flight simulation in our solar system.
The orbital mechanics are realistic, and the ships have strong engines that can
burn for days: you accelerate, **flip** the ship halfway, and **burn** again to
brake.

![The ship under thrust near Earth, with Harbor 1 behind it](images/ship-view.jpg)

The game is written in Rust and drawn with [Bevy](https://bevy.org). It has two
ways to play:

- **The story** (“System Failure”). The ship's systems are dead, and you bring
  them back by writing small Rust programs inside the game; then the same ship
  flies on freely.
- **Free flight.** Watch the autopilot take you to Mars, Venus, Mercury, Jupiter
  or the large asteroids, or fly by hand.

The game speaks German and English. It starts in German; the
[quick start](quick-start.md) shows how to switch.

## Who this book is for

| You want to | Start here |
|---|---|
| play | [Quick start](quick-start.md), then the [player guide](guide/flying.md) |
| learn Rust by playing | [Story and chapters](learning/chapters.md) |
| work on the code | [Architecture](architecture.md) and [Contributing](contributing/index.md) |

## Status

This is a prototype under active development. Working are flying, the map, planning,
saves, the eight chapters of the story, four stations to dock at (Earth, Mars, Ceres,
Vesta), trade, mining, asteroid defence, other ships, programs of your own that dock,
trade and fly, sound and music. See [Known limits](known-limits.md).
