# Ship, station and blast

## Ship

Each ship has its own model, for example `crates/game/assets/kestrel.glb` (see
[Models and textures](../models.md)); `refit.rs` swaps it when a new journey or a
save has another ship. `glb.rs` loads it, builds mipmaps in the
background and only then shows it. The 32 thruster puffs
are meshes from `mission::model`, placed by `mission::thrusters`.

## Other ships

`traffic.rs` shows the ships of `mission::traffic`: the models of the two nearest within 50 km
(freed again, and freed by the saving map), beyond that a light and a streak. Their meshes cast no
shadows: it is hardly seen, and with shadows two docked ships cost twice as much per frame.

## Engine jets

`plume.wgsl` adds up the light of the gas along the view ray inside a tube behind
each nozzle: a core with the diamonds of a supersonic jet, a blue sheath with
streaks that run aft, and a violet veil that fades out. `mission::model` gives
place and size (`plume_shape`): the jet of the Kestrel is 30 to 110 m long, that
of another ship in proportion to its nozzle. It follows `Voyage::jet`, the root of
the share of the ship's highest thrust. It is only looks, runs in real time and
stands still in pictures. `game/src/plume.rs` draws it.

## Tractor beam

`beam.wgsl` draws the beam on the far side of a tube from the hatch to the held
piece, narrow at the hatch and wide enough to enclose the piece. It does not
march through the volume: each part is solved along the view ray in closed form.

- a fine thread on the axis and a faint sheath, from the closest point of the ray
  to the axis
- three filaments that turn slowly round the axis and close in on the piece
- soft wave fronts where the ray crosses the surface of the cone; they run towards
  the hatch while the beam pulls and back while it brakes, and pulses of the same
  pattern run along the thread
- a few motes that drift with the fronts

Nothing is thinner than a pixel (it gets fainter instead), the light fades close
to the eye and sums up only to a limit, so that looking along the beam from the
hatch camera does not blind. `halo.wgsl` adds the shimmer that hugs the piece and
the small source at the hatch, on the near side of a ball, and two point lights
without shadows light piece and hull a little.

Fades (0.4 s to lock on, let go or change to another piece), flow speed and radii
are in `mission::mining::look`. The flow follows the pull, runs in real time like
the engine jets and stands while the clock is paused; pictures always show the
same moment (`FLIPBURN_JET` chooses another). It is only looks: the physics do not
know about it. The tube is depth tested, so the piece and the ship cover it.
`game/src/beam.rs` places everything.

## Solar arrays

`mission::arrays` gives the transform of every node of the arrays for a
fold share and a turn (the formula of `tools/ship/fold.py`, tested against
`arrays.json`). `arrays.rs` in `game` finds the nodes by name when the model is
ready and writes their transforms only when share or turns change. They cast
shadows with the rest of the ship in the same passes; opened they reach 37 m
from the Kestrel's axis, inside the ship's shadow range and the closest camera distance.

## Guns and swarms

`guns.rs` puts one instance of `pdc.glb` on every mount of the ship and drives their nodes
`Turret`, `Cradle` and `Barrels` from `Voyage::defence()`, one tick behind and
interpolated between ticks. The barrels are drawn turning more slowly than they
do, so that they do not seem to stand still or run backwards.

`rocks.rs` draws the rest of a swarm:

- rocks and splinters as a pool of entities with four meshes from
  `mission::defence::shapes` (icosphere with seeded noise, vertex colours), lit
  by the Sun, without casting shadows; far ones are drawn at least a couple of
  pixels large, and a rock the simulation drops shrinks away
- everything that glows (tracers, muzzle flashes, sparks, flashes) as one
  additive mesh and the dust as one blended mesh, both rebuilt every frame from
  `mission::defence::effects`
- one small point light per muzzle, without shadows

The effects are only looks: they never go back into the simulation. A hit shakes
the ship camera and tints the screen for a moment. `defence_hud.rs` draws panel
and marks; places come from `mission::layout`.

## Stations

`station.rs` loads a model the first time the ship is within 5,000 km of its
station (`mission::station::wants_model`), so a flight never pays for one it does
not see. Every station has its own file (`hafen1.glb`, `depot2.glb`,
`ceres.glb`, `vesta.glb`), placed by `station.rs` from
`sim::station` (position, attitude, ring angle) and `mission::station` (size, ring
centre, docks). The ring of Harbor 1 is the node `hub.ring`. For the Swift
`station.rs` puts `dock_adapter.glb` on the chosen port. Sunlight has its own shadow cascades for a nearby station.

## Blast

`mission::blast` describes the explosion as a pure function of the time since
contact, with a fixed seed, so it looks the same on every machine and frame
rate. `blast.rs` draws it. The cloud is rendered into a smaller image and placed
with `blast_show.wgsl`; at full size it cost up to 39 ms per frame.
