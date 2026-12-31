# Map as a saving mode

Step 1 of the living system (`PLAN.md`). Status: approved by the user on 2026-12-31.

## Why
The user wants the map to really save system resources, with much simpler graphics, and to be
able to program there. Long flights and own programs should run on the side. Today the map saves
almost nothing (Mac, window 1600x900, vsync):

| | Ship view | Map |
|---|---|---|
| Processor | about 1.6 cores | about 1.4 cores |
| Memory | 3.7 GB | 3.5 GB |

## Decided by the user
- Draw less **and** free the memory (approach B).
- The map shows all state information.
- It must be clear what happens when rocks come or the ship has to evade.
- The terminal works on the map.

## Approaches
- **A, only draw less:** immediate way back, but the memory stays in use.
- **B, also free the memory (chosen):** a few seconds of loading on the way back.
- **C, text mode without 3D:** saves most, but is almost a second program. Fits the external
  interface in the backlog better.

## What the player sees
- Black sky, plain discs for the planets, lines and names as before.
- All state information: speed, thrust, propellant and delta-v, time to braking and arrival,
  battery and arrays, hull, rounds, mode, warnings. No course lens.
- `.` opens the terminal over the map.
- A setting "Saving map", on by default. Off: the map as it is today.

## When rocks come
Today the map falls to 1x at an alarm, but hides the defence panel and ignores its keys.
- The alarm, the time to the first hit, hull and rounds show on the map.
- A small close-range display shows the ship in the middle and the rocks around it; those on
  course are marked.
- Every defence key works as in the ship view (`F`, `Tab`, `Shift`+`P`), so do `P` and
  the thrust keys for evading.
- During an alarm the map draws at the full rate.
- Nobody has to change the view. Whoever does while models are still loading: the clock stands
  until the ship view is ready.
- The same holds for an impact warning.

## Saving
- **Drawing:** full rate while the player moves the map, types or an alarm runs; otherwise about
  10 pictures per second. Without vsync too.
- **Memory:** after 30 s on the map, ship and station models, planet textures, sky and reflection
  environment are freed. On the way back they load again, with a notice.
- The flight stays exactly the same: it counts whole ticks, whatever the frame rate. A test flies
  the same journey at 10 and 60 pictures per second and compares.

## Not part of it
Rocks and asteroids on the large map (step 3), evading as a tactic (step 1b), standby without a
window.

## Done when
- Processor load on a resting map is at most a quarter of today's, memory at most half. If the
  measurement shows that this is not reachable, the user hears it with the figures.
- Ten changes between the views do not let the memory grow.
- Tests green; map, alarm on the map and terminal on the map checked on pictures.

## Left to the builder
Places and sizes of the displays, the notice while loading, the order of loading. Logic (when to
save, when to free, what the close-range display shows) belongs in `mission`, tested.
