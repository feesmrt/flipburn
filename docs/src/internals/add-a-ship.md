# Add a ship

A ship is one value of `sim::ShipId` and two fixed descriptions. The test ship
`Probe` (feature `test-ship`, in `sim/src/fleet.rs` and `mission/src/fleet.rs`)
is a complete small example with other counts than the Kestrel:
`cargo test -p mission --test fleet`.

Lengths are in m in the body frame (nose +X, up +Z, starboard −Y). The origin is
the middle of the ship: the ship turns about it.

## Steps

1. **Model.** A `.glb` in `crates/game/assets`, nose +X. The arrays are nodes
   `Array1`, `Array2`, ... with the parts that `tools/ship/fold.py` writes
   (`DoorA`, `DoorB`, `Mast`, `Bar`, `Panel1` ...), stowed.
2. **Id.** A variant in `ShipId`, in `ALL`, `code` (the word in saves, never to be
   changed afterwards) and `spec`. The compiler then points to the other
   `match`es.
3. **`sim::fleet::Spec`.** Masses, drive, turning, thruster accelerations, hatch,
   arrays (azimuth and area) and a `Hull`: slices along the nose axis with the
   extent in eight directions, and a `reach` that no point of them exceeds. The
   hatch faces −Y on every ship (`docking::HATCH_AXIS`); only its place differs.
4. **`mission::fleet::Design`.**
   - `nose_x`, `tail_x`, `half_width`, `radius` (nothing further out, arrays
     open), `blast_size`
   - `cameras`: closest and first distance, distance of the docking view, seat.
     The near plane grows with the closest distance.
   - `thrusters`: the 32 nozzles in the order the game expects, or
     `thrusters::blocks(station, radius, scale)`; `puff_size`
   - `nozzles`: mouth and radius of every main engine; plume and engine light
     follow
   - `mounts`: place and outward normal of every gun, `forward_limit` for a gun
     that only fires ahead; `line_of_fire` at least the length of the ship
   - `arrays`: one `ArrayLayout` per array, in the order of the `Spec`; `lift`
     and `lift_share` for a box sunk into the hull (formula in
     `tools/fleet/lift.py`)
   - `sentence` (shown when choosing), `battery`, `ammunition`, `toughness`
     (strikes are divided by it), `adapter` (a model put on the station's port
     while this ship docks)
   - `swarm_aim`: half length at which rocks of a swarm are aimed
5. **Choice of ship.** Add the ship to `mission::shipyard::SHIPS` and take its
   picture ([Screenshots](../contributing/screenshots.md#the-pictures-of-the-ships)).
6. **Tests** that compare the description with the model, like
   `mission/tests/fleet_models.rs`, `kestrel_glb.rs`, `defence_hull.rs` (hull and
   gun coverage) and `arrays_fold.rs`, and a journey in
   `mission/tests/fleet_flights.rs`.
7. Fly it: dock at every port of both stations and run the balance of the guns.

## Still the same for every ship

These are not part of the description:

- the efficiency of the cells (`mission::power`), the guns themselves apart from
  their scale (`mission::defence`)
- the time allowed for turning round in a plan (`sim`)
- the rings and tolerances of the docking display
