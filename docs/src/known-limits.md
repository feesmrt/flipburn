# Known limits

## Flight and physics

- Planet orbits are valid from 1800 to the end of 2049. The clock stops at the
  end of that range. The Moon's orbit is only roughly approximated.
- There is no air drag and no landing. Touching a body's mean radius destroys
  the ship.
- The autopilot does not steer around anything. The game warns when a path
  passes close to the Sun (below 0.2 AU) or to another body (below 1.05 radii).
- With low thrust the planner fails more often. The default is 0.3 g. A scan of
  261 start dates (every third day, 2035 to 2037) found a path for all of them
  at 0.3 g and 0.15 g, and for 255 at 0.1 g. At 0.05 g planning fails more often
  and can take a few seconds.
- Some planned paths come as close as 0.034 AU to the Sun.
- Replanning (`P` after flying by hand) does not check whether the fuel is
  enough. The HUD warns once the tank is too small for the rest of the plan.

## Harbor 1

- [Docking](guide/docking.md) is the only contact with the station: it happens
  in docking mode and at the chosen dock. The rest of the station has **no
  collision** yet; you fly straight through it.
- A bump pushes the ship back without turning it and does no damage.
- Refuelling costs nothing, and it is the only action at the station.
- Docking mode is not available in the learning mode.
- It moves on a fixed circle around Earth, so a drifting ship slowly moves away
  from it (less than 10 m in 10 minutes when you start at exactly its position
  and speed).

## Learning mode

- Five chapters exist. A sixth (sequences and orbit) is designed but not built.
- The board computer is **not** a language model. It answers from a fixed
  lexicon and a set of rules.
- Player programs are locked in while they run, but not while they are compiled:
  load only programs and saves you trust.

## Other

- There is **no external interface** (no network or ROS 2 API) for controlling
  the ship from outside.
- Windows and Linux have not been tested.
- The 3D view has no ray tracing. The camera feel with a real mouse and some
  English texts still need more testing.
