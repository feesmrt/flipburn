# English project language and documentation

Request from the user, 2026-12-29: switch the whole project language to English,
document the modules properly in the code, and provide readable documentation in
`docs/`. Order: after Harbor 1 and the new help page are merged.

## Scope
- English: comments, rustdoc, README, CLAUDE.md, PLAN.md, UEBERGABE.md (renamed
  to HANDOVER.md), specs and plans, assertion messages, developer output, and
  names and comments in `tools/ship` and `tools/station`. Commit messages from
  here on.
- Unchanged: game texts stay German and English (`t!`), including the learning
  mode and its lexicon. Tests that check German game texts keep them. Names that
  saved files, environment variables or model files rely on stay as they are
  unless old data keeps working.
- Quotes from the user stay in German with an English gloss.

## Approaches
- **A (chosen): mdBook** in `docs/`, Markdown sources readable on GitHub, HTML
  with search on demand. The usual tool for Rust projects.
- B: MkDocs. Comparable, but needs a Python environment.
- C: rustdoc only. Good for the API, weak as an introduction. Complements A.

## In-code documentation
- Every module starts with `//!`: purpose, how it works, units and axes, and
  what it deliberately leaves out. One to three short paragraphs.
- Every public item has `///`: meaning, unit, frame of reference, edge cases
  (`None`, NaN, empty tank). Never just the name in other words.
- Comments inside functions explain why, not what. Known traps are named at the
  place where they bite.
- `#![warn(missing_docs)]` in `lang`, `sim`, `mission`, `bord`; Clippy runs with
  `-D warnings`, so a missing description fails. `cargo doc` runs without
  warnings.
- The change does not alter behaviour: outside comments, only assertion and
  developer messages change. This is checked by comparing the token streams of
  the code before and after.

## Book (`docs/book.toml`, sources in `docs/src`)
1. Introduction and quick start
2. Player guide: flying, aiming, map, planning, pause menu and saves
3. Learning mode: story, chapters, terminal, ship computer
4. Architecture: crates, data flow of one frame, fixed time steps, coordinates
5. Physics: units, ephemerides, integrator, autopilot, attitude, impact, orbits
6. Rendering: cameras and layers, planets and air, sky, ship, station, blast
7. Learning mode internals and how to add a task or chapter
8. Models and textures: ship and station pipelines, Git LFS
9. Contributing: tests, screenshots, scripted runs, languages, known traps

The README stays short and links to the book. Every command and number in the
book is checked against the code. Generated HTML is not committed.
