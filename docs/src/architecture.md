# Architecture

flipburn is a Cargo workspace. Almost all logic lives in crates that do not know
about any game engine, so it can be tested quickly.

| Crate | Content | Depends on |
|---|---|---|
| `crates/lang` | chosen language and two-language texts (`t!`, `Text`) | nothing |
| `crates/sound` | the sounds of the own ship, made from numbers, and the mixing of the music ([sound](internals/sound.md)) | nothing |
| `crates/sim` | physics: ephemerides, gravity, integrators, engine, attitude, autopilot, impact, station orbit, loose rock and hull shapes | nothing |
| `crates/mission` | flights, the running journey, asteroid defence and its effects, mining, trade, story, other ships, docking, trade captain, own autopilot, map mathematics, HUD and help texts, layout, saves of the flight, what is to be heard, numbers for the rendering | `lang`, `sim`, `sound`, `serde_json` |
| `crates/bord` | the learning mode: compile and run player code, tasks and chapters, programs that remember, editor, board computer, saved games | `lang`, `mission`, `sim`, `wasmi`, `serde_json` |
| `crates/cli` | console demo Earth to Mars | `lang`, `mission`, `sim` |
| `crates/game` | the Bevy game: input and drawing | all of the above except `cli`, `bevy` 0.19 |

```text
              lang   sim   sound
                 \    |    /
                  \   |   /
                 mission ------- cli
                /       \
             bord        \
                \         \
                 +------- game (Bevy)
```

Two rules keep it that way:

- New logic belongs in `sim`, `mission` or `bord` (sounds in `sound`). `game` only
  reads input, calls them, draws and passes sound on.
- Everything is computed in `f64` (SI units). Only finished values are converted
  to `f32` for the graphics card.

## One frame

The game state is a `mission::Voyage`: ship, clock, flight plan and everything
that hangs on them. Systems in `game/src/main.rs` run in this order:

```text
input::keys      key presses       -> Voyage (autopilot, plan, mode ...)
input::steering  held keys         -> Voyage::control
input::mouse     camera
defence_hud::controls  fire, automatic, alarm, choosing a rock
input::advance   Voyage::advance(real frame time)
                   - collect finished planning
                   - update the predicted path
                   - slow time warp before an impact
                   - SimClock::advance -> whole ticks of 1/64 s
                   - Vessel::advance_to(ticks) in fixed control steps
                     (tick by tick while a swarm is around)
                   - solar arrays and battery, once per control step
rocks::feed      defence events    -> mission::defence::effects
drawing          camera, ship, planets, station, map, HUD, markers,
                 rocks and their marks (guns.rs and arrays.rs run on
                 their own in Update)
sound::listen    what is to be heard of the Voyage -> sound thread (PostUpdate)
```

While the pause menu or the help is open, the systems that fly or listen for
input do not run (`run_if(menu::closed)`).

## Ships

Nothing assumes one ship. A `sim::ShipId` (a small `Copy` enum: `Swift`,
`Kestrel`, `Heron`, `Albatross`) is carried by `sim::ship::Ship`, and leads to two descriptions:

| Description | Content |
|---|---|
| `sim::fleet::Spec` | what the physics needs: dry mass, tank, exhaust velocity, thrust range, turning limits, thruster accelerations, hatch, hull shapes, solar arrays (azimuth and area) |
| `mission::fleet::Design` | what the game needs: name, model file, sizes, explosion size, camera distances, thruster nozzles, main engine nozzles, gun mounts, how the arrays fold |

The numbers of engines, guns, arrays and nozzles differ per ship, so state that
exists once for each (turrets, turns of the arrays) is a `Vec`. The feature
`test-ship` adds another ship, `Probe`, for tests only; see
[Add a ship](internals/add-a-ship.md).

## Fixed time steps

The clock counts whole ticks of 1/64 s. The ship computes only complete control
steps (1 s on autopilot and drift, 1/8 s by hand). So the result of a flight
does not depend on frame rate or time warp. Loose rock and rounds move once per
tick ([Asteroid defence](physics/defence.md)). See
[Integrators and vessel steps](physics/integrators.md).

## Coordinates

| System | Axes | Used by |
|---|---|---|
| World | heliocentric, ecliptic J2000; metres; time in seconds since J2000 | `sim`, `mission` |
| Ship body | nose +X, up +Z, starboard −Y | `sim`, `mission::thrusters` |
| Scene | right-handed, +Y up, 1 unit = 1 m, the ship at the origin | 3D view |

`mission::scene::to_scene` maps world `(x, y, z)` to scene `(x, z, −y)`.

## Background work

Planning a flight runs in its own thread (`mission::planner`), as do compiling
player code (`bord`), decoding the music, rendering the sky and preparing model
textures. The
picture keeps running; only while replanning the current flight does simulation
time stand still.
