# Known traps

Each of these has cost time before.

## Language

- Create text only when it is shown, see [Languages](languages.md).
- `lang::with` applies per thread; `lang::Text` clashes with Bevy's `Text`.

## Time and determinism

- Never add up time in arbitrary small steps; `f64` seconds since J2000 resolve
  only 0.24 µs. Clock and ship count whole ticks of 1/64 s.
- A result must never depend on frame rate or time warp.
- While replanning, the clock stands, otherwise the plan is already stale.
- `Target::state(t)` has a fixed offset and is not an orbit after arrival. The
  ship then keeps its own target orbit.
- Player code is asked per control step, never per frame, and every call starts
  with the same memory.

## Bevy and the UI

- UI without `UiTargetCamera` goes to the camera with the highest `order`, even
  if it is inactive.
- Bevy's built-in font has no umlauts.
- Overlapping UI needs an explicit layer (`ui::BELOW_HUD`); otherwise entity
  order decides, and a new resource can flip it.
- The open terminal empties `ButtonInput` after reading. New keys must go through
  `ButtonInput`, or they fire while typing.
- `Cmd`+`Q` on the Mac runs no further frame; `menu::LastState` writes while the
  world is torn down.
- Systems that fly or listen for input need `run_if(menu::closed)`.

## Rendering and performance

- Planets have their own material with their own Sun direction.
- `Tonemapping::ReinhardLuminance` divides by the luminance: pure black becomes NaN.
  Metal hides that; on Windows text and lines get holes at those pixels. Every 3D
  camera with it needs `ship_view::grading`.
- `ContactShadows` needs TAA; with MSAA it makes a dot pattern.
- Point-light shadows cost six passes (three lamps +8 ms per frame; three
  spotlights +1.5 ms).
- The ground is intersected analytically in `planet.wgsl`.
- The explosion cloud is rendered smaller.
- Cloud and water maps are stored as R8, normals as RG8: if `planet.wgsl` reads
  more channels, change `planets::narrow` too.
- Without presenting in a window nothing slows the CPU; measuring needs
  `screenshot::PacePlugin`, else 6 GB of memory and wrong frame times.
- Bevy refilters the reflection environment every frame unless prevented
  (`environment::FilterPlugin`, `Surroundings::revision`).
- `footprint` counts freed buffers for 20 to 30 s after loading.
- `RenderDiagnosticsPlugin` crashes the game on Metal;
  `SystemInformationDiagnosticsPlugin` reports zeros on the Mac.
- `scene::apparent` holds only for the current eye position.
- `REFLECTANCE` of the ship material is very small.
- The pointing aids' display and control both use `sim::Aim::direction`.
- Picture runs load the autosave too: for comparable pictures and measurements,
  point `FLIPBURN_SAVES` at an empty folder each time.

## Sound

- Runs without a window leave out Bevy's `AudioPlugin`; only that keeps the sound
  device closed. `FLIPBURN_SOUND_FILE` records instead.
- Whatever puts another voyage in place must call `sound::Ears::forget`, or old
  events ring again.
- Nothing on the sound thread may wait, allocate or decode, see [Sound](../internals/sound.md).

## Repository

- Models and music are in Git LFS: even `git push --dry-run` uploads files through
  the hook.
- Do not share a `target` directory between working copies; the main one then
  built with stale parts.
- Thruster positions exist in `tools/ship/thrusters.py` and `mission::thrusters`.
