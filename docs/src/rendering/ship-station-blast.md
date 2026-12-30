# Ship, station and blast

## Ship

The ship is `crates/game/assets/kestrel.glb` (see
[Models and textures](../models.md)). `glb.rs` loads it, builds mipmaps in the
background and only then shows it. The exhaust plume and the 32 thruster puffs
are meshes from `mission::model` and `mission::thrusters`.

## Stations

`station.rs` loads a model the first time the ship is within 5,000 km of its
station (`mission::station::wants_model`), so a flight never pays for one it does
not see. `hafen1.glb` and `depot2.glb` are placed by `station.rs` from `sim::station` (position, attitude,
ring angle) and `mission::station` (size, ring centre, docks). Its ring is the
node `hub.ring`. Sunlight has its own shadow cascades for a nearby station.

## Blast

`mission::blast` describes the explosion as a pure function of the time since
contact, with a fixed seed, so it looks the same on every machine and frame
rate. `blast.rs` draws it. The cloud is rendered into a smaller image and placed
with `blast_show.wgsl`; at full size it cost up to 39 ms per frame.
