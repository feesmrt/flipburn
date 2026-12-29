# Handover: flipburn to Claude Code

As of 2026-12-28, commit `a9984f3` on `main`. Rules and pitfalls are in
`CLAUDE.md`, layout and keys in `README.md`, the steps in `PLAN.md`. This file
holds what is missing there: decisions, the test status and the next task.

## What the user wants

- A space simulation game for macOS, Windows and Linux, written in Rust.
- Realistic orbital mechanics in our solar system, futuristic ships with strong
  continuous thrust, mood like “The Expanse”. Our own world, our own names and
  our own ship designs; nothing copied from the original.
- The main view is the ship from outside. Possibly a first-person view later,
  which switches to the ship view. The map is the second view.
- The user develops embedded firmware and is at home in Rust, C and C++.

## Next task

1. **Assess the ship view.** It builds with Bevy 0.19.1, but there is no
   feedback yet on looks and controls. Start `game` and go through it with the
   user, ideally with screenshots:
   - Is the ship recognisable on the shadow side? (ambient light 400, `ship_view.rs`)
   - Are the beam, windows and sun too bright? (colour values in `mission/src/model.rs`)
   - Do the markers overlap? Their width is only estimated (`ui.rs`).
   - Are star size, rotation and zoom speed pleasant?
   - Does the display stay visible when switching with 1 and 2?
2. **Try manual control and the autopilot in the map.** There is no feedback on
   this yet either: M, A/D, B, then P. The clock must stand still while re-planning.
3. Then choose the next step from `PLAN.md` with the user.

Suggestions for afterwards, not yet decided with the user:
- Collisions with celestial bodies (so far you fly through them)
- Docking at a station, which needs a frame of reference relative to the target
- Crew strain, waste heat, sensors with light-travel time

## Decisions and reasons

| Decision | Reason |
|---|---|
| Bevy 0.19.1 instead of 0.20 | No matching `big_space` version was found for 0.20 (research 2026-12-28) |
| `big_space` not included | The scene is centred on the ship, `f64` is enough. 0.20 would also be possible with it; that is not decided |
| Planets on analytic orbits | Predictable at every time warp, no N-body drift |
| Fixed control steps, 1 s in autopilot, 1/8 s by hand | Result independent of frame rate and time warp |
| Manual control at most 100x | Small steps and still controllable |
| Plans with 95% of the thrust | Reserve for the control |
| Generated meshes in `mission` (`model`: beam, stars; `globe`: sphere, rings) | Testable without Bevy, winding order of the triangles checked; the ship is `kestrel.glb` |
| Help on key 0 | F1 is the brightness key on the Mac |

`sim` and `mission` deliberately have no external dependencies, because the
earlier environment could not load packages. Locally this no longer applies:
`glam` instead of our own `Vec3` would be possible, but would bring little.

## Test status

- 84 tests pass, `clippy -D warnings` is clean (without `game`; `game` only ran
  through Clippy against rebuilt interfaces, so catch up locally).
- Autopilot Earth–Mars: at 0.15 and 0.3 g, an orbit for 261 of 261 start dates
  (every 3 days from 2035 on), at 0.1 g for 255.
- Independent cross-check of the ship: 6 hours of manual flight against a second
  integrator, 4 mm deviation. 119 random interventions with a large tank, then
  re-planning: 119 times in the correct orbit. This test program is not in the repo.
- Compute time in release at 100,000x: just under 5 ms per frame in autopilot,
  7 ms without propulsion (measured on a Linux server, not on the Mac).

## Looking up Bevy

Source code and official examples of the exact version are local, under
`~/.cargo/registry/src/index.crates.io-*/bevy-0.19.1/examples` and in the
`bevy_*` folders next to it. Check there before new Bevy calls.

## Open in the repo

- All commits run under “Claude”. The user can rewrite them under their own name.
- There is no git remote. For GitHub, `.github/workflows/ci.yml` is missing:

```yaml
name: ci
on: [push, pull_request]
jobs:
  test:
    strategy:
      fail-fast: false
      matrix:
        os: [ubuntu-latest, windows-latest, macos-latest]
    runs-on: ${{ matrix.os }}
    steps:
      - uses: actions/checkout@v4
      - run: cargo clippy -p sim -p mission -p cli --all-targets -- -D warnings
      - run: cargo test -p sim -p mission -p cli
```

- The `flipburn-schiffsansicht` folder next to the repo is an outdated copy and can be deleted.
