# Plan

## 1. Simulation core (done)
- [x] Sun, eight planets, Moon on analytic orbits
- [x] Leapfrog and adaptive Dormand-Prince method
- [x] Rocket equation and propellant
- [x] Autopilot “Flip and burn” under full gravity
- [x] Console demo with CSV output

## 2. Map in Bevy
Goal: watch an Earth–Mars flight on a map, with time warp.
- [x] `SimClock` with a fixed step of 1/64 s and time warp from 1x to 100,000x;
      the map flies the ship from `sim::Vessel`
- [x] Crate `crates/mission`: flights, projection, orbit lines, display texts
- [x] Crate `crates/game` with Bevy 0.19.1, built on the Mac
      (`big_space` only comes with the 3D view)
- [x] Planet orbits and ship path, zoom and focus
- [x] Choose target, start date and thrust by keyboard
- [x] Warning when an orbit leads too close to the Sun
- [x] Planning in the background, so the picture does not freeze

Done when: the arrival is at the same place at every time warp. Proven by
`crates/sim/tests/playback.rs`.

## 3. Steerable ship
- [x] Attitude and rotation rate (quaternion), RCS, main engine with fixed axis
- [x] Really fly turns, instead of calculating them as a pause
- [x] Control that corrects deviations from the plan during the flight
- [x] Manual control, autopilot and re-planning in the map: tested in `mission`,
      display checked on the Mac
- [x] Maneuverable with 2 °/s² and 10 °/s (180° in 23 s), manual thrust of the
      thrusters 0.5 m/s²
- [x] Attitude thrusters visible: eight blocks on the model, distribution in
      `mission::thrusters`; effect in motion still to be judged
- [x] Change frame of reference: near a station speed, prograde and retrograde refer to it or to
      the orbit, `,` switches (`docs/superpowers/specs/2026-12-31-station-reference-design.md`);
      real mouse and keyboard still to be judged

Done when: a disturbed flight still arrives in the target orbit.

- [x] 3D map with grid, route, orbit and clicking (`mission::map`);
      mouse handling still to be judged.
- [x] Asteroid belt and large asteroids
      (`docs/superpowers/specs/2026-12-31-belt-design.md`): Ceres, Vesta, Pallas and
      Hygiea as bodies and destinations, stations at Ceres and Vesta (each with a model
      of its own; looks in motion still to be judged), the belt on
      the map, the autopilot goes round planets; real mouse, keyboard and looks in
      motion still to be judged. The four have their real shapes (`sim::shape`,
      drawn and hit alike); looks in motion still to be judged.
- [x] Asteroid defence in the game: guns, rocks, tracers, marks, keys, setting,
      help and book (`docs/superpowers/specs/2026-12-31-defence-design.md`, stages
      A to C); real keyboard, mouse, feel and balance still to be judged
- [ ] Asteroid defence, later: swarms on the large map

## Solar arrays and fleet (`docs/superpowers/specs/2026-12-31-solar-and-fleet-design.md`)
- [x] Stage 1: folding arrays and short radiators in the Kestrel, sunlight and
      shadow, battery, `Shift`+`T`, display; keys, mouse, looks in motion still to be
      judged
- [x] Stage 2: one description per ship (`sim::fleet`, `mission::fleet`), the
      Kestrel unchanged, a test ship proves other counts and sizes
- [x] Stage 3: models of Swift, Albatross and Heron (`tools/fleet`)
- [x] Stage 4: the ships in the game, choice of ship, battery, toughness and
      rounds per ship (book `guide/ships.md`)
- [x] Stage 5: learning mode chapter 7 "Solar arrays" (`match` on an `enum`, a
      method, `&mut` in a loop, exercise with `Shift`+`T`); real keyboard, mouse,
      understandability and balance still to be judged

## 4. 3D view
The exterior view of the ship is the main view; the map is secondary.
`big_space` is currently unnecessary: the scene is centred on the ship, and
distant bodies are brought closer in an angle-preserving way (`mission::scene`).
- [x] Exterior view with ship, planets, stars and markers: tested in `mission`,
      display checked; turning and zoom feel still to be judged
- [x] Engine plume (in the state above)
- [x] Planet textures, atmosphere with single scattering, Saturn's rings
- [x] Sky with Milky Way and nebulae, also as a reflection (`mission::sky`);
      effect in motion still to be judged
- [x] Lighting: hard sunlight, planetshine, engine light (`mission::light`);
      effect in motion still to be judged
- [ ] Open after the visual comparison: own ray tracing for the ship
      (route 2 of the lighting spec); planets in the reflection environment, so
      that even bare metal shows their light
- [ ] Warp gates: proof of concept of look and feel (`--features warp -- warp`, book page `physics/warp.md`); to be
  judged before it becomes part of the game
- [ ] Later: view from the cockpit (`CameraMode::Cockpit`), then first person
      with a switch to the exterior view

## Orbit and crash
Orbits already follow from gravity.
- [x] Impact destroys the ship; warning with remaining time and slowed
      time warp; lowest and highest orbit point in the display
- [x] Autopilot “Swing into orbit” (key 4)
- [x] Explosion on impact (`mission::blast`)
- [x] HUD with course lens and alignment aids (keys 5 to 9, mouse)
- [ ] Air drag and heat, so that orbits that are too low decay

## Menu and saves
- [x] Pause menu (Esc), saves including player code, settings, complete restart;
      keyboard, mouse and full screen still to be judged by the user
- [x] Interface switchable between German and English; English texts still to be
      judged by the user

## Documentation
- [x] Project language English, every module documented, `missing_docs` checked
- [x] Book in `docs/src` (mdBook): players, learners, developers

## Help
- [x] Own page with tabs and drawn keys instead of a text block; still to be
      judged by the user whether newcomers cope with it

## Learning mode “System Failure”
The game teaches Rust: failed ship systems are restarted with your own code.
- [x] Board computer (`bord`): compile player code and run it safely
- [x] Board terminal in the game
- [x] Chapters 1 to 4: emergency power, manual control, attitude control, engine
- [ ] Playthrough by the user, then adjust texts, hints and difficulty
- [x] Board computer for questions, tips after each task
- [x] More variety: two bug hunts (chapters 3 and 4), chapter 5 scanner with lists
- [x] Chapter 6 "Defence": the player programs the fire control of the guns,
      with practice rocks; real keyboard, mouse and understandability still to
      be judged
- [x] Chapter 7 "Solar arrays", see above
- [x] Chapter 8 "Tractor beam", see mining below
- [ ] Then radio message (text) and a chapter on sequence and orbit (states)
- [x] Program code in English: names in player code (functions, fields, files)
      and in `bord`; existing player files converted, with a backup copy
- [ ] Board computer with an LLM: first locally (e.g. Gemma), then also
      DeepInfra or OpenRouter

## 5. Playable core
- [x] Harbor 1 (Hafen 1) in Earth orbit, in ship view and map (`sim::station`,
      `mission::station`); look in motion still to be judged
- [ ] Docking at a station and collision with it: draft in
      `docs/superpowers/specs/2026-12-30-docking-design.md`, steps 1 (mode,
      braking, display) and 2 (contact, docking, undocking, refuelling) done,
      of step 4 the hatch camera and the rings (the floodlights are missing);
      collision with the rest of the station is next
- [x] Everything refers to the dock while docking (mark, prograde and retrograde,
      top right), and near a station the speeds refer to it
      (`docs/superpowers/plans/2026-12-30-docking-view.md`); real mouse and
      keyboard and understandability still to be judged
- [x] Which way is which while docking: keys like arrow keys, camera on the ship,
      arrows at the ship (`docs/superpowers/specs/2026-12-31-docking-controls-design.md`);
      real mouse, keyboard and understandability still to be judged
- [x] Second station, Depot 2 in Mars orbit (`mission::station::Site`): the
      autopilot arrives and stays beside it, docking and refuelling as at Harbor 1;
      real mouse and keyboard still to be judged
- [x] Unlimited flights between planets and stations (`mission::leg`, design
      `docs/superpowers/specs/2026-12-30-endless-flights-design.md`): `Enter` flies on
      with the propellant on board; real mouse and keyboard and understandability
      still to be judged
- [x] A planet and its station are separate destinations (`mission::Destination`,
      design `docs/superpowers/specs/2026-12-31-destinations-design.md`): Earth and
      Mars have parking orbits of their own; real mouse and keyboard still to be
      judged
- [ ] Crew strain from high thrust, waste heat and radiators
- [ ] Sensors with light-travel time

## Living system (in `main`; order agreed with the user on 2026-12-31)
The system failure is only the prologue (chapters 1 to 4, in the Kestrel); after it
the same game goes on, with the player's programs still running. Each step gets its
own design, is built and then tried by the user.
- [x] 1. Map as a saving mode: far less graphics, the terminal works in it
      (`docs/superpowers/specs/2026-12-31-saving-map-design.md`), all state information and
      the defence on the map
- [x] 1b. Flight prediction by hand with a braking preview (variant B,
      `docs/superpowers/specs/2026-12-31-flight-preview-design.md`): one unbroken
      line, closest approach with distance, speed and time, path relative to the destination,
      where to start braking and how hard, the orbit that results, propellant left, red when it is
      impossible or too late; the autopilot's old plan disappears by hand. Built so that manoeuvre
      points (variant C, also set by programs) fit in later; book `guide/map.md`, `physics/preview.md`;
      feel and understandability still to be judged
- [x] 1c. Evading rocks as a real tactic (`docs/superpowers/specs/2026-12-31-evading-design.md`):
      a stream from one side in three waves, some rocks wait for whoever evades; the panel says how
      many strike either way. Feel still to be judged
- [x] 2. One game instead of two (`docs/superpowers/specs/2026-12-31-one-game-design.md`):
      prologue, then free play; scanner, defence and solar arrays are projects in
      any order; Harbor 1 gives an emergency autopilot with at most 0.1 g, docking
      stays by hand. Feel and understandability still to be judged. Buying
      programs comes with trade (step 4)
- [x] 3. Asteroid belt, the real large asteroids (Ceres, Vesta, Pallas, Hygiea), two stations;
      the autopilot flies around planets and asteroids. Comets are not built
- [x] 4. Goods and trade with profit, programs to buy, the story after the prologue
      (`docs/superpowers/specs/2026-12-31-trade-and-story-design.md`, book `guide/trade.md`): built;
      feel, balance and understandability still to be judged
- [x] 5. Mining (`docs/superpowers/specs/2026-12-31-mining-design.md`, book `guide/mining.md`):
      four fields, guns break rocks, the tractor beam hauls the pieces in, chapter 8 or 25,000 Cr
      for its program. Feel, motion, balance and understandability still to be judged
- [x] 6. Other ships on real routes between the stations
      (`docs/superpowers/specs/2026-12-31-traffic-design.md`, `mission::traffic`, book
      `guide/traffic.md`); real mouse, keyboard, looks in motion and balance still to be judged
- [x] 7. Larger programs that remember things
      (`docs/superpowers/specs/2026-12-31-large-programs-design.md`): the foundation and the
      docking program are built (book `learning/docking-program.md`), and the trade captain
      (`learning/trade-captain.md`) and the own autopilot (`learning/own-autopilot.md`); feel,
      balance and understandability still to be judged

After the steps, from playing:
- [x] Switches at the right edge, `P` autopilot and `N` manual or coasting
- [x] In a field, speed, marks and aids refer to the rock or piece chosen
- [x] Fine control with the thrusters alone everywhere (`G`)
- [x] List of destinations to click; the map opens on the own ship
- [x] New look of the tractor beam
- [x] A larger tank for the Swift (14 t)

## Sound and music (`docs/superpowers/specs/2027-01-01-sound-design.md`)
- [x] The own ship heard through its hull, silence outside (crate `sound`)
- [x] Four pieces composed in Strudel (`music/`), their layers follow the flight
- [ ] Balance after longer play; sound on Windows

## Backlog (user's ideas, for later)
- **Buying ships:** Swift, Heron and Albatross (and more) for money at stations. Money,
  cargo hold, programs and saves must be built so that the player can own several
  ships; nothing may assume the Kestrel.
- **Fights** with other ships, later.
- **Choosing the keys:** a page in the settings on which the player assigns the keys.
- **External interface:** Control the ship from outside, via ROS 2 or a general
  interface. The graphics can then go into a kind of standby.
- **Lock in the compiler:** `rustc` can read local files while it compiles player
  code (`include_str!`). Close this before programs or saves of other people are
  loaded, or before an external interface exists.
- **More languages:** German and English are done (crate `lang`); further
  languages are open.

## Open decisions
- **Epoch:** If the game is to play after 2050, it needs different orbit data,
  e.g. JPL ephemerides via the crate `anise`.
- **Drive:** `exhaust_velocity` in `Ship` is the most important balancing value.
- **Avoidance:** Autopilot with a waypoint when the Sun is in the way.
