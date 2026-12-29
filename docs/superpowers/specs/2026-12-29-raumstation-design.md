# Space stations from a kit

Request from the user of 2026-12-29: a station that orbits the Earth and is
suitable for docking; reusable parts, because several stations are to exist that
look different. This draft is the proposal for that.

## Approaches
- **A (chosen): kit as Blender scripts in the repo**, `tools/station`. Parts with
  standardised connectors; each station is a short build list.
- B: model each station individually. More individuality, but each one costs in full.
- C: assemble stations at runtime in the game. Possible later, because the game
  can read the same parts and build lists.

## Kit
- Standardised connector with position, direction and size (large: hull, small:
  devices). Parts attach only via connectors; the script reports penetrations.
- Parts, each adjustable with a few dimensions: node, tube, lattice girder,
  habitat ring with spokes and bearing, habitat cylinder, docking tower, docking
  arm, tank cluster, solar wing, radiator, cargo frame, antennas, control deck
  with windows, shipyard framework, lights.
- Recurring parts share mesh and textures. One identifying colour and lettering per station.

## Docking
- Counterpart to the octagonal docking module of the Kestrel (on the side, -Y
  side, `tools/ship/rumpf.py`, `schleuse` = airlock). Each docking port has a
  named point with position and approach direction, which is exported into the model.
- The 100 m long Kestrel must have at least 15 m of clearance at every port and be
  able to approach straight. The script checks this with the real ship model.
- Markers and lights show the approach axis.

## Three stations
1. **Earth, transport hub:** rotating habitat ring around a fixed axis, docking
   tower with at least four ports, large solar wings. About 400 m.
2. **Tank depot:** long lattice girder with tank clusters, radiators, two ports,
   hardly inhabited. Asymmetric.
3. **Shipyard / outpost:** compact core, open framework, cargo frames, control deck.

One should be able to tell them apart by silhouette immediately. Design language
of the Kestrel (faceted shells, anthracite, broken white, ochre), own design
without shapes, names or markings from templates.

## Requirements for later
- Metres, origin at the centre of mass, the ring's rotation axis on +X, ring as
  its own node so that it can rotate in the game. 2 rpm at 220 m radius is about
  1 g; a smaller ring correspondingly less, the figure stands in the build list.
- At most 300,000 triangles per station, `.glb`, no foreign models.

## Process
First render images for the user's approval. Orbit around the Earth, building it
into `game` and docking come afterwards, with their own drafts.

## Status 2026-12-29: kit built, approval of the images open
Implemented in `tools/station`. Additions and deviations:
- Docking arms are 32 m long. The radiators of the Kestrel reach 13.7 m past the
  ring surface toward the station; plus the 15 m clearance.
- Of the 15 m only the station's own arm is exempt: everything within 4.9 m of the
  docking axis behind the ring surface. It keeps 3.4 m to the ship.
- Transport hub: ring with 100 m mean radius (floor 104 m); at 2 rpm 0.47 g.
- The origin still lies in the first part of the build list, not in the centre of
  mass; to be moved during export.
- Each docking port is an empty object `<station>.dock_<n>`: X = approach axis
  (away from the station), Z = direction of the ship's nose. The ring hangs on the
  node `hub.ring`.
