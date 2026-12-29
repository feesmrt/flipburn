# Harbor 1 (Hafen 1) in Earth orbit

Request from the user of 2026-12-29: „lege mit Hafen 1 los“ [“get started with
Harbor 1”], as the first step before the docking mode. Goal: the station stands
in the game, looks good up close, and lies at a predictable place to which one
can dock later.

## Not in this step
Docking mode, mooring, collision with the station (you fly through it), Depot 2
and Shipyard 3 in the game.

## Orbit (`sim::station`)
- Approaches: (A, chosen) fixed circular orbit around the Earth as a function of
  time; (B) integrate along like the ship. A is known at any time instantly, never
  depends on frame rate or time warp, and needs nothing in the save state. Cost:
  a coasting ship drifts slowly toward the station (tides from the Sun and Moon).
  This drift is measured and recorded here.
- Measured (`sim/tests/station.rs`, start with the same position and speed as the
  station), deviation after 10 min / 60 min: 2035-09-10: 0.34 m / 13.0 m;
  2035-09-17: 1.28 m / 47.5 m; 2036-03-01: 0.83 m / 28.8 m; 2044-06-21:
  1.60 m / 56.1 m. Relative speed meanwhile at most 0.006 m/s / 0.031 m/s.
- Radius `START_RADIUS`, like the ship's start. The phase follows from the flight
  start: at the beginning the station stands a good 1 km beside the ship, lit in
  the first picture and never in the direction of flight
  (`mission::station::start_offset`), at almost the same speed (difference under
  0.15 m/s). At first it was 800 m behind and 600 m south of the ship: outside the
  first picture. The ship's start state and plans stay unchanged. Every flight
  thus begins at Harbor 1.
- Orbit with a truly rotating radius vector. `Target::state` does not do this and
  is unusable here.
- After re-planning and after loading a save, the station stands at the same place
  as without. Old saves still load.
- Attitude: ring axis (model +X) toward the north of the ecliptic, solar wings
  (model +Z) toward the Sun. The ring rotates at 2 rpm; its angle is a function of
  time. At high time warp it must not flicker on screen.
- Docking ports: position, approach axis and direction of the ship's nose as
  constants in `mission`; a test compares them with the model (like `kestrel_glb.rs`).

## Model (`crates/game/assets/hafen1.glb`, Git LFS)
- `tools/station/export.py`: origin at the centre of mass, metres, axes as for the
  Kestrel (+Y up in glTF). Nodes `hub.ring` and `hub.dock_1..4` remain separate nodes.
- Surfaces: a few shared, tiling textures (panels, seams, bolts, wear marks;
  colour, normals, ORM) via cube projection instead of a baked atlas. This keeps
  surfaces sharp at 60 m, and all stations share the files. Ambient occlusion as
  vertex colour.
- Large, legible lettering and berth numbers at the docking ports, floodlights on
  the docking rings.
- At most 40 MB and 300,000 triangles.

## Game
- Ship view: station relative to the ship, everything in `f64` up to the graphics.
  Distant via `scene::apparent`, so that the Earth occludes it correctly. Hidden
  below one pixel. Shadows on the station itself while it is near.
- Marker with name and distance in the ship view; in the map a point, name and
  orbit when you are close enough to the Earth, and distance and relative speed
  in the info field after clicking. In the learning mode, values only with the
  scanner, as for the planets.
- If the model file is missing, the game runs on without the station model.
- All texts German and English.

## Checks
- Tests: position at the start, orbital period (Kepler), independent of frame rate
  and time warp, save state, re-planning, docking ports against the model.
- Drift of a coasting ship after 10 min and 1 h.
- Images: start, close to a docking port, ring, night side, map.
- Frame time and memory before and after, three times each, alternating.
