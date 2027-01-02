# flipburn

Space flight simulation in the solar system: realistic orbital mechanics, ships
with strong continuous thrust.

Language: the project is in English (code, all names including in player code,
comments, documentation, commit messages). Conversation with the user stays in
German. The game itself is in German and English: every new game text in both.
Every module and every public item is documented (`missing_docs` is on in `lang`,
`sound`, `sim`, `mission` and `bord`; clippy fails on it).

Structure and keys are in `README.md` and the book `docs/src` (mdBook, keep it up
to date with every change), the next steps in `PLAN.md`.

## Commands

- `cargo test -p lang -p sound -p sim -p mission -p cli -p bord` (about 1 minute, no Bevy;
  `bord` needs `rustup target add wasm32-unknown-unknown`)
- `cargo test -p game`
- `cargo clippy --workspace --all-targets -- -D warnings`
- `cargo fmt`
- `cargo run --release -p game` (the story), free flight with `-- free`,
  everything unlocked with `-- test [harbor|depot|ceres|vesta]` (own folder `testspiel/`)
- `mdbook build docs`

## Way of working

- The main session (Opus) manages, sets interfaces and checks everything.
- Subagent with Haiku: simple, uncritical tasks (docs, renames, research).
- Subagent with Sonnet: normal and more critical tasks (physics, Bevy, logic).
- Check physics and numerics independently once more after the review.
- Make changes of a few lines directly, without a subagent.
- Commit only when the user says so. Separate commits per topic.
- Never loosen test limits to pass a test. Find the cause first.

## Architecture

- `lang`: chosen language and two-language texts (`t!`, `Text`), no
  dependencies. Only `menu::options::speak` calls `lang::set`.
- `sim`: physics, SI and `f64` only, heliocentric, ecliptic J2000, no
  dependencies. `mission`: logic and the 3D map (`map`: camera, lines, names,
  panels) without an engine, tested. `bord`: board computer of the learning mode
  without an engine (player code with rustc to WebAssembly, editor, chapters and
  tasks). `game`: thin Bevy layer (0.19.1), only input and drawing.
- `sound`: synthesizer of the ship's sounds and mixer of the music, no dependencies.
  `mission::sound` decides what is heard (music levels in one table in
  `mission::sound::music`); `game` decodes (`music.rs`) and passes it on (`sound.rs`).
- New logic belongs in `sim`, `mission` or `bord`, so it is testable without Bevy.
- Everything stays `f64` up to the graphics; only finished values become `f32`.

## Traps that have already cost time

- Create text only when it is shown: whoever stores it (state, saved game) keeps
  the old language. Store it as a kind or a `lang::Text`.
- `lang::with` applies per thread only (tests); Bevy systems also run on others.
- `lang::Text` has the same name as Bevy's `Text`: import it under another name
  there.
- Never add up time in arbitrary small steps: `f64` seconds since J2000 resolve
  only 0.24 µs. Clock and ship count whole ticks of 1/64 s.
- The result must never depend on frame rate or time warp
  (`crates/sim/tests/playback.rs`, `vessel.rs`).
- While replanning the clock stands, otherwise the plan is already stale.
- `Target::state(t)` has a fixed offset and is not an orbit after arrival. The
  ship then keeps its own target orbit.
- UI without `UiTargetCamera` hangs on the camera with the highest `order`, even
  if it is inactive. So it is set again on every view change.
- Bevy's built-in font has no umlauts; `main.rs` replaces it with Fira Mono from
  `crates/game/fonts`.
- Map: 3D camera (sky, planets) and above it a 2D camera (lines, displays) with
  its own image, blended premultiplied.
- Render layers: 1 belongs to the explosion cloud (`blast`), 2 and 3 to the map.
  A layer used twice showed the explosion in the map.
- Planets have their own material (`game/src/planet.wgsl`) with a Sun direction
  per body; a shared lamp would give wrong phases.
- `Tonemapping::ReinhardLuminance` turns pure black into NaN. Metal hides it, on
  Windows text and lines get holes at those pixels: every 3D camera with it
  needs `ship_view::grading`. DirectX 12 (only when forced) draws wrongly anyway.
- Arrays and battery advance per control step of the ship (`tend_power`);
  anything that advances the vessel must call it. Stowed they are at turn 0,
  which `sim::hull` and the gun arcs assume.
- A material of our own with `AlphaMode::Add` must return alpha 0, otherwise it
  darkens what is behind it (`plume.wgsl`).
- By hand the throttle reaches the ship's full thrust, elsewhere the thrust chosen
  for the flight (`Voyage::fit_thrust`, needed at every mode change; not in the learning
  mode). So 100 % means different accelerations.
- `ContactShadows` needs TAA: with MSAA a dot pattern appears.
- Shadows of point lights cost six passes: three lamps with shadows were +8 ms
  per frame, three spotlights +1.5 ms.
- Compare pictures only with `FLIPBURN_THROTTLE` (otherwise the autopilot turns
  the ship between runs).
- `REFLECTANCE` in the ship material is very small: paint glints only through the
  partial metalness in the ORM map (`tools/ship/surface.py`).
- Thruster positions exist twice: `tools/ship/thrusters.py` and
  `mission::thrusters`. Change them only together; `kestrel_glb.rs` checks them
  against the model.
- `RenderDiagnosticsPlugin` crashes the game on Metal;
  `SystemInformationDiagnosticsPlugin` reports only zeros on the Mac.
- The planet ground is intersected analytically in `planet.wgsl`, the mesh is
  only the hull. The facets lay more than 1 km below the radius, and close to the
  ground a strip gaped.
- Display and control of the pointing aids both use `sim::Aim::direction`.
- The explosion cloud is computed in a smaller image (`blast_show.wgsl` places
  it), otherwise up close it costs up to 39 ms.
- Not the same `target` for several working copies: the main directory then built
  with stale parts.
- Models and music are in Git LFS: even `git push --dry-run` uploads real files
  through the hook.
- `crates/mission/tests/data/saves-before-legs.json` holds saves of the version
  before further legs: never regenerate it, it shows that old saves still load.
- A further leg (`mission::leg`) searches in parallel threads but takes the
  results in order; keep every trial a function of its inputs alone. The moment a
  departure ends is a control step of the ship, not a frame.
- Player code is asked per control step, never per frame, and every call starts
  with the same memory. Otherwise the flight depends on the frame rate. The one
  exception is the docking program (`bord::docking`): its memory is its state,
  goes into the save, and `Voyage::fly_program` asks it only at step boundaries.
- The open terminal empties `ButtonInput` after reading. New keys must go through
  `ButtonInput`, otherwise they fire while typing.
- `scene::apparent` brings distant bodies closer and holds only for the current
  eye.
- With equal `GlobalZIndex`, which node is on top depends on the random entity
  and archetype order: a new resource alone can flip it. Overlapping UI needs an
  explicit layer (`ui::BELOW_HUD`).
- Cmd+Q on the Mac runs without another frame: no system sees the end. So
  `menu::LastState` writes while the world is torn down.
- While the menu is open, systems rest through `run_if(menu::closed)`; new systems
  that fly or listen for input belong there.
- Without presenting in a window nothing slows the CPU: measurement mode needs
  `screenshot::PacePlugin`, otherwise 6 GB of memory and wrong frame times.
- Bevy otherwise refilters the reflection environment every frame.
  `environment::FilterPlugin` allows it only when `Surroundings::revision`
  increases: whoever changes the environment counts it up.
- Clouds and water are on the map as R8, normals as RG8: if `planet.wgsl` reads
  more channels, `planets::narrow` must follow.
- Screenshot runs also load the automatic save: for comparable pictures and
  measurements, empty `FLIPBURN_SAVES` every time.
- The saving map (`game/src/saving.rs`) removes `ShipModel`, `GunModel` and `StationModels` and
  despawns the ship: a system that takes them as `Res` needs `run_if(resource_exists)`, and new
  large images or models of the ship view must be freed and rebuilt in `saving::memory`.
- `footprint` counts freed buffers for 20 to 30 s after loading.
- Runs without a window (`FLIPBURN_SCREENSHOT`, `FLIPBURN_MEASURE`, `FLIPBURN_PLAY`) leave out
  `AudioPlugin`, which alone keeps the sound device closed; `FLIPBURN_SOUND_FILE` records instead.
- Whatever swaps the voyage must call `sound::Ears::forget`, otherwise old events ring again.
- Nothing on the sound thread may wait, allocate or decode.
- Hints are saved by their index in `HINTS` (`mission/src/save.rs`), stations by the order of
  `Site::ALL`: add new ones only at the end.
- `stale_jobs.rs` works around a Bevy error (#25595); a test reminds of it at a Bevy update.

## State

- Controllable ship with autopilot: done, tests green.
- 3D map (design `docs/superpowers/specs/2026-12-29-karte-design.md`): tests
  green, checked on screenshots, frame time not above the ship view. Feel of
  rotating, zooming and clicking with a real mouse still to be judged.
- 3D ship view: checked on screenshots on the Mac, markers avoid each other.
  Feel of rotating and zooming with the mouse still to be judged.
- Sky: Milky Way and four coloured nebulae from `mission::sky`, computed as a
  cube map at start (release just under 2 s), checked on screenshots.
- Planet surfaces, rotation, atmosphere and Saturn's rings: checked on
  screenshots, IAU numbers in `sim::rotation` compared with NAIF `pck00011.tpc`.
- Atmosphere: single scattering, `mission::air` is the reference for
  `planet.wgsl`; change both only together. Checked on still images, in motion
  still to be judged.
- Lighting: almost no fill light, planet shine and engine light from
  `mission::light`, checked on screenshots. SSAO (no visible effect) and Bevy's
  `ContactShadows` (dot pattern) were tried and are deliberately left out.
- Start camera on the sunlit side (`OrbitCamera::sunlit`), paint with wear from
  `tools/ship/surface.py`: checked on screenshots.
- Orbit and crash (impact in `sim::impact`, key 4, explosion) and HUD with course
  lens: recomputed against Kepler, tested successfully by the user on the Mac.
- Learning mode "System Failure": board terminal and
  chapters 1 to 4 (emergency power, manual control, attitude control, engine),
  tests green, checked on screenshots. Real keyboard, mouse and how
  understandable the tasks are still to be judged. Design of all six chapters:
  `docs/superpowers/specs/2026-12-29-kaltstart-design.md`.
- Board computer to ask (`bord::conversation`, `lexicon`, `rules`): fixed lexicon
  without an LLM, tests green, checked on screenshots, keyboard and mouse still
  to be judged. An LLM is to hook in at `answer` later.
- Bug hunts (chapter 3 `shortest_way`, chapter 4 `mean`) and chapter 5 scanner
  (lists): tests green, checked on screenshots. Keyboard, mouse and
  understandability still to be judged. `frame/attitude.rs` and `board.rs`
  compute the compass the same way; change only together.
- Pause menu (Esc) with saves (`bord::saves`, `mission::save`), settings and full
  restart: tests green, pages checked on screenshots, Cmd+Q checked on the Mac.
  Real keyboard, mouse, fullscreen and closing the window still to be judged.
  Menu texts are in `mission::menu::text`.
- Languages German / English: tests green, English checked on screenshots.
  Switching with a real mouse and keyboard and the English texts still to be
  judged. At 640×360 the pointing aid buttons collide with their digit.
- Help (0 / F1) as its own page with tabs (`mission::help`): tests green, German
  and English checked on pictures from 640×360 to 4K. Real keyboard and mouse
  and understandability for beginners still to be judged. New keys belong in the
  help, otherwise a test fails.
- `bord::migration` converts player files with the former German names at start
  (the old one stays as `.vorher`).
- Harbor 1 (`sim::station`, `mission::station`, `game/src/station.rs`): in ship
  view and map, checked on screenshots, tests green. Ring rotation, fly-by in
  motion and clicking with a real mouse still to be judged. The station hangs on
  the flight start (`voyage.origin`); `hafen1_glb.rs` checks the docks against the
  model.
- Docking steps 1 and 2 (`sim::docking`, `mission::docking`, `G`): mode,
  braking, display, contact (docked, bump, crash), refuelling, undocking, saves;
  tests green, checked on screenshots and scripted runs. Real keyboard, mouse,
  feel of the approach and understandability still to be judged. Contact only in
  docking mode at the chosen port; no collision with the rest of the station. All
  values of the disc come from `mission::docking::display`, those of the docked
  panel (`game/src/dock_panel.rs`) from `mission::docking::panel`.
  `instruments.rs` `Params` and `instruments.wgsl` change together. A new station
  action needs only a variant of `mission::docking::Service`.
- Depot 2 around Mars (`mission::station::Site`): second station, two docks, no
  ring, `depot2.glb` checked by `depot2_glb.rs`; models load within 5,000 km. A
  flight to Mars ends 3 km behind it and the autopilot holds that place
  (`sim::Keeping`); the time warp falls to 1x before every planned arrival. Tests
  green, checked on screenshots and scripted runs; real mouse and keyboard still
  to be judged.
- Unlimited flights (`mission::leg`): `Enter` flies on from here with the
  propellant on board, `Shift`+`Enter` starts a fresh journey, map button "Fly
  there", row in the docked panel; tests green, checked on screenshots and a
  scripted journey. Real mouse, keyboard and understandability still to be judged.
  The learning mode keeps its former `Enter`.
- Docking view (`mission::docking::view`, `game/src/corridor.rs`): while docking,
  target mark, prograde/retrograde (3D points and disc), rings and the hatch
  camera (`1`) refer to the chosen dock, and a click on a port chooses it. Near a
  station the left speed, the target readout and aid 7 refer to it
  (`Voyage::speed_station`, `target_station`). Tests green, checked on screenshots
  and a scripted run; real mouse, keyboard and understandability still to be judged.
- Docking controls (`mission::docking::keys`, `scene::DockCamera`,
  `game/src/arrows.rs`): in docking mode I K J L are up, down, left, right and O/U
  closer/back, the outside camera hangs on the ship (nose left, +Z up) and six
  arrows show the keys (`Shift`+`G` or the button beside HATCH switches them, saved as
  `arrows` in the settings). `docking::keys` is the only source of what a key
  does; input, rim letters, arrows and texts use it. Tests green, checked on
  screenshots and a scripted run; real mouse, keyboard and understandability
  still to be judged.
- Orbit or station (`sim::Anchor`, `Voyage::speed_reference`): left speed,
  prograde/retrograde (marks, lens, aids 5/6) share one reference, `,` switches,
  docking mode always means the station; the range limits are decided in `sim`
  from the ship state. Aid 6 beside a station ends at rest and holds. Tests green,
  checked on screenshots and scripted runs; real mouse, keyboard and
  understandability still to be judged.
- Planets and stations as separate destinations (`mission::Destination`, `Z`
  goes through seven): parking orbit of Earth 20,000 km and Mars 12,000 km
  (measured by `parking_orbit_scan` in `mission::leg`), saves mark the planet
  with `planet` (without it the station). Tests green, checked on screenshots and
  scripted runs; real mouse, keyboard and understandability still to be judged.
  At 0.05 g flights to the low orbits from far away often find no way.
- Looks of space (`mission::space`, `game/src/space.rs`, `space.wgsl`): lens flare, dust,
  invented nebulae, bloom, cool tint; setting `effects`. Checked on screenshots on the Mac; motion
  and Windows still to be judged. `saving::memory` frees the haze.
- Asteroid defence, logic (`sim::debris`, `sim::hull`, `mission::defence`, book
  page `physics/defence.md`): saves, station repair and reload, balance test;
  tests green. `sim::hull` and `kestrel.glb` change together
  (`defence_hull.rs`), `mounts` and `tools/pdc/mounts.json` too.
- Asteroid defence (spec `docs/superpowers/specs/2026-12-31-defence-design.md`):
  `sim::debris`, `mission::defence`, shown by `game/src/{guns,rocks,defence_hud}.rs`;
  keys held `F` fire, `Tab` rocks, `Shift`+`P` automatic, `Shift`+`B` practice
  alarm, setting off / rare / often. Looks only live in `mission::defence::effects`.
  A swarm comes in three waves (`swarm::Stream`), each aimed at the thrust of its moment, part of it
  at a switched engine, so evading helps but does not win alone (`defence_balance.rs`).
  Tests green, checked on screenshots and scripted runs; real keyboard, mouse,
  feel, motion of tracers and balance still to be judged. No rocks on the map yet.
- Chapter 6 "Defence" of the learning mode (`bord` `frame/defence.rs`,
  `mission::defence::drill`, `Shift`+`B` practice): tests with real compilation,
  balance over 200 practices, checked on screenshots and scripted runs; real
  keyboard, mouse and understandability still to be judged. `frame/defence.rs`
  and `pack_rocks` in `program.rs` change together. A practice pretends an
  acceleration (`DRILL_THRUST`), otherwise rocks on course need no lead. Orbit
  is chapter 8.
- Solar arrays (`sim::solar`, `mission::power`, `mission::arrays`,
  `game/src/arrays.rs`, `T`): power, shadow, battery, folding by itself at
  docking, thrust and alarm; tests green, checked on screenshots and scripted
  runs. Real keyboard, looks in motion and understandability still to be judged.
  The learning mode keeps them folded until chapter 7.
- Chapter 7 "Solar arrays" of the learning mode (`bord` `frame/solar.rs`,
  `mission::array_control`, `T` exercise): tests green; understandability
  still to be judged.
- Four ships (`sim::fleet`, `mission::fleet`, `mission::shipyard`,
  `game/src/{refit,menu/ships}.rs`): Swift, Kestrel, Heron, Albatross, chosen at a
  full restart; the learning mode always flies the Kestrel. Nothing may assume one
  ship; feature `test-ship` adds `Probe` for tests. How to add one:
  `docs/src/internals/add-a-ship.md`. Tests green, checked on screenshots; feel
  and balance still to be judged. The Swift does not reach Mars on every date.
- Saving map (`mission::saving`, `game/src/saving.rs`, spec
  `docs/superpowers/specs/2026-12-31-saving-map-design.md`): plain discs, about 10 pictures per
  second at rest, models and textures freed after 30 s, clock stands while they load; ship panel,
  defence with close-range display (`mission::defence::radar`) and terminal on the map; setting
  `saving_map`. Measured at rest: 0.1 cores and 1.4 GB. Checked on screenshots and scripted runs;
  real mouse, keyboard and understandability still to be judged.
- Flight preview by hand (`sim::preview`, `mission::preview`, book `physics/preview.md`): unbroken
  coast, closest approach, latest braking burn for the `Z` destination and the orbit it ends in,
  red refusals; aids 5/6 and the speed mean the destination on the way there in open space; the old
  autopilot plan is no longer shown by hand. Tests green, checked on screenshots; real mouse,
  keyboard, feel and understandability still to be judged. Learning mode: from chapter 4 solved
  (`Systems::repaired`).
- Asteroid belt (spec `docs/superpowers/specs/2026-12-31-belt-design.md`): Ceres, Vesta, Pallas,
  Hygiea are bodies (two-body ellipses, epoch 2038; errors in book `physics/ephemerides.md`); their
  pull ends where it is tiny (`sim::ephemeris::reach`, by state alone). Stations Ceres Port and
  Vesta Post have models of their own (`ceres.glb`, `vesta.glb`); all six are destinations. The four
  have real shapes (`sim::shape`), drawn and hit alike. The belt on the map (`mission::belt`) is
  only a picture. `mission::around` leads a plan round planets and asteroids (`Plan::tilt`); the Sun
  stays a refusal. Tests green; real mouse, keyboard, looks in motion still to be judged.
- Mining (`sim::mining`, `mission::mining`, `game/src/mining.rs`, chapter 8 `bord`
  `frame/tractor.rs`, which changes together with `pack_pieces` in `program.rs`): four fields as
  destinations, guns of the defence, tractor beam, hold, `Shift`+`T`; tests green, checked on
  screenshots. Real keyboard, mouse, motion, balance and understandability still to be judged.
  No differential gravity within a field (at most about 5e-5 m/s² across it).
- Warp gates: proof of concept only (`mission::warp`, `game/src/warp`), needs the
  feature `warp` and the argument `warp`; not part of the game.
- One game (`mission::Stage` Free, Outage, Open; spec `2026-12-31-one-game-design.md`): the story
  is the default, `free` starts the free flight; after chapter 4 `Voyage::open_up` goes on with the
  programs and an emergency autopilot (`autopilot_limit`, 0.1 g). `learning()` means the prologue,
  `story()` prologue and after. Tests green, checked on screenshots and scripted runs; real
  keyboard, mouse, feel and understandability still to be judged.
- Trade, buying programs, story (`mission::trade`, `mission::story`, `game/src/menu/trade.rs`,
  book `guide/trade.md`): money, cargo with mass (`sim::Ship::cargo`), trade page (`8` docked),
  paid services with credit, four programs, messages; only in `Stage::Open`. Ceres Port and Vesta
  Post need one arm each in `trade::market::market_of` and `story::first_docking`. Tests green,
  checked on screenshots and scripted runs; real mouse, keyboard, feel, balance and
  understandability still to be judged.
- Other ships (`mission::traffic`, `game/src/traffic.rs`, book `guide/traffic.md`): 12 ships on a
  timetable that is a pure function of seed and time; ports held by the player are left to him
  (`Hold`, saved), `.` filters the map, radio greetings, arrivals shift prices a little. Tests green,
  checked on screenshots; real mouse, keyboard, looks in motion and balance still to be judged.
- Programs that remember, first part (`mission::docking::{program,trial}`, `bord::docking`, book
  `internals/player-programs.md`): the player's docking program (`8` while docking, Projects view
  with several files in `programme/docking`), state in the save; tests green, checked on
  screenshots and scripted runs; real keyboard, mouse, understandability still to be judged.
- Trade captain (`mission::captain`, `bord::captain`, `bord::project` shared with the docking
  program, `mission::docking::pilot`, book `learning/trade-captain.md`): the player's program runs a
  route with goals (`Shift`+`H`), built-in approach round the station, bought docking program; tests
  green, checked on screenshots and scripted runs; real keyboard, mouse, balance and
  understandability still to be judged. It is asked on a tick grid; `captain/api.rs`, `glue.rs` and
  `encode` change together.
- Own autopilot (`mission::autopilot`, book `learning/own-autopilot.md`): the player's program flies
  from station to station; tests green; real keyboard, mouse and understandability still to be judged.
- Modes (`mission::modes`, `game/src/switches.rs`): `P` is always the autopilot, `N` manual or
  coasting, switches at the right edge. The line with the projects goes after 12 s.
- Aids in a field (`sim::aim`, `mission::mining::mark`): a click or `Tab` chooses a rock or piece,
  then speed, marks and aids refer to it. Fine control (`Voyage::fine`, `G` beyond 5 km from a
  station): thrusters alone, everywhere. List of destinations (`mission::picker`,
  `game/src/picker.rs`); the map opens on the own ship. Tractor beam with its own look
  (`game/src/beam.rs`, `mission::mining::look`). Tests green, checked on screenshots; feel still to
  be judged.
- Sound and music (spec `docs/superpowers/specs/2027-01-01-sound-design.md`, book
  `internals/sound.md`): the own ship muffled through the hull, silence outside; four pieces with
  layers that follow the flight, composed in Strudel (`music/`, built-in synthesizers only; Strudel
  is AGPL and stays out of the repository); settings under Settings > Sound. Tests green, demos
  approved by the user's ear; balance in play and Windows still to be judged.
- Documentation: book in `docs/src`, English throughout.
- Later: first-person view in the cockpit that switches to the ship view
  (`CameraMode::Cockpit` is prepared).
- Known gaps: no air drag, no landing, no collision with the rest of a
  station, the autopilot does not avoid the Sun,
  replanning does not check fuel, orbit data only to 2050.
