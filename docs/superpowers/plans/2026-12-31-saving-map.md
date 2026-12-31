# Saving map: implementation plan

**Goal:** On the map the game draws far less, frees the models and textures, and still shows and
controls everything, defence and terminal included.

**Spec:** `docs/superpowers/specs/2026-12-31-saving-map-design.md`

**Architecture:** `mission::saving::Saver` decides when to save, when to slow down, when to free and
when the clock must stand. `game/src/saving.rs` carries that out: frame pacing through
`WinitSettings`, taking down and rebuilding ship, guns, stations, planet textures and sky. The
picture of the resting map is drawn with the lines the map already has.

## Constraints
- The flight is the same at any frame rate; nothing here touches the ticks.
- Rebuilding uses the way a change of ship already takes (`refit`).
- Pictures, measurements and scripted runs set their own pacing; it must stay theirs unless a
  run asks for the saving.

## Tasks
- [x] 1. `mission::saving`: `Saver::update(dt, Now { map, enabled, active, alarm })`, with
      `plain()`, `slow()` (1.5 s after the last input, never in an alarm), `freed()` (30 s of saving
      map), `waiting()` (ship view asked for, models not back yet). Tests for each rule.
- [x] 2. `mission::settings`: `saving_map`, on by default, an old file without it has it on.
- [x] 3. `mission::map::chart`: `Style::plain` draws discs behind the lines, far ones first.
- [x] 4. `mission::map::info::ship`: the state of the ship as a panel.
- [x] 5. `mission::defence::radar`: the close-range display from the marks: distance as radius,
      direction as seen on the map; a click finds the rock.
- [x] 6. `game::saving`: pacing, freeing, rebuilding, standing clock, notice.
- [x] 7. Defence panel, its keys and clicks, `Tab` for rocks, battery and engine display and the
      terminal on the map.
- [x] 8. Test: the same journey at 10 and 60 pictures per second.
- [x] 9. Book, help, README, CLAUDE.md; measurement; pictures.

## Review focus
- Back to the ship while still loading, then to the map again: the clock must run on the map.
- A saved game or another ship loaded while everything is freed: the new ship is built.
- An alarm starting on a resting map: full rate at once.
- A crash on the map with the ship freed: the explosion must not need the model.
- The setting switched off while everything is freed: it loads again.
