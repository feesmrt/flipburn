# Known limits

## Flight and physics

- Planet orbits are valid from 1800 to the end of 2049. The clock stops at the
  end of that range. The Moon's orbit is only roughly approximated.
- There is no air drag and no landing. Touching a body's mean radius destroys
  the ship; on the four large asteroids it is their uneven ground that counts
  (some [estimates still take a sphere](physics/shapes.md#what-still-takes-a-sphere)).
- The autopilot [goes round](physics/autopilot.md#going-round) planets and
  asteroids, but not round the Sun. The game warns when a path passes close to the
  Sun (below 0.2 AU) or to another body (below 1.05 radii).
- A flight to the Earth itself (20,000 km) or Mars itself (12,000 km) from far
  away fails more often at 0.05 g than one to the station, as gravity there is
  stronger than the thrust can brake against; raise the thrust.
- With low thrust the planner fails more often. The default is 0.3 g. A scan of
  261 start dates (every third day, 2035 to 2037) found a path for all of them
  at 0.3 g and 0.15 g, and for 255 at 0.1 g. At 0.05 g planning fails more often
  and can take a few seconds.
- Some planned paths come as close as 0.034 AU to the Sun.
- Replanning (`P` after flying by hand) does not check whether the fuel is
  enough. The HUD warns once the tank is too small for the rest of the plan.
- A further leg is refused if no way round a body in its path is found. A first flight and a fresh journey are not checked for
  collisions; their propellant is checked, except in the prologue.
- Planning a leg usually takes well under a second and hard cases about 6 s,
  between Jupiter and Mars itself up to half a minute
  (measured on 18 cores; with fewer it takes longer). A ship that is about to
  hit a body close by can take up to half a minute. Time stands still meanwhile.
- A journey ends with the orbit data in 2050. Venus, Mercury, Jupiter, Pallas and
  Hygiea have no station, so their legs end without a place to refuel.

## Solar arrays

- Unfolded arrays are not hit by rocks, do not collide with anything and do not
  get in the way of the guns (they fold during an alarm).
- They have no mass or inertia in the flight and throw no shadow on one another
  in the power figures.
- An empty battery has no effect but a warning.
- The prologue keeps them folded.

## Stations

- [Docking](guide/docking.md) is the only contact with a station: it happens
  in docking mode and at the chosen dock. The rest of the station has **no
  collision** yet; you fly straight through it.
- The autopilot knows nothing of a station's body: on its way back to its place
  behind Depot 2 it may fly through it.
- A bump pushes the ship back without turning it and does no damage.
- Only the story after the prologue knows [money and trade](guide/trade.md). In the
  free flight refuelling, repair and ammunition cost nothing.
- Docking mode is not available in the prologue.
- Stations move on fixed circles around their body, so a drifting ship slowly
  moves away from them: at Depot 2 by 1 to 10 km in three days, at Harbor 1 by
  less than 10 m in 10 minutes (from exactly its position and speed).

## Story

- Eight chapters exist. One more (sequences and orbit) is designed but not built.
- The emergency autopilot's 0.1 g may find no way to some low orbits from far
  away.
- A project solved out of order may not show its introduction message; its tasks
  explain themselves.
- The board computer is **not** a language model. It answers from a fixed
  lexicon and a set of rules.
- Player programs are locked in while they run, but not while they are compiled:
  load only programs and saves you trust.

## Mining and other ships

- Within a field the asteroid pulls on everything
  [equally](guide/mining.md#what-is-left-out).
- Other ships follow a timetable. They do not react to you, and nobody fights.

## Sound

- The music comes from finished files; only its layers follow the flight.
- Sound has been checked on recorded files, hardly yet in long play, and not on
  Windows or Linux.

## Other

- There is **no external interface** (no network or ROS 2 API) for controlling
  the ship from outside.
- The story always flies the Kestrel.
- The map marks every [ship](guide/ships.md) alike.
- Windows is hardly tested, Linux not at all. On Windows the game uses Vulkan.
  With DirectX 12 (only if you force it with `WGPU_BACKEND=dx12`) ship, stars and
  station can be missing from the picture.
- The 3D view has no ray tracing. The camera feel with a real mouse and some
  English texts still need more testing.
