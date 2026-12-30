# Planning a flight

A flight uses *flip and burn*: accelerate towards the target, turn the ship
around, then brake with the same thrust until you arrive in an orbit there.

Your choice for the next flight is shown at the top left (“New flight”). It
counts only after you press `Enter`.

| Key | Choice |
|---|---|
| `Z` or `Y` | next destination: Mars, Venus, Mercury, Jupiter |
| `←` / `→` | start date one day earlier / later |
| `Shift`+`←` / `→` | 30 days earlier / later |
| `G` / `F` | more / less thrust, in steps of 0.05 g (from 0.05 g to 1 g) |
| `Enter` | plan and start |

The game starts with a flight on 10 September 2035 to Mars at 0.3 g.

While a new flight is being planned, the current one keeps running. If planning
fails (for example, too little thrust for that date), the old flight remains and
a message tells you why.

## During a flight

| Key | Effect |
|---|---|
| `R` | the same flight from the beginning, full tank |
| `P` | autopilot: resume the plan, or plan again from where you are |

While replanning with `P`, time stands still. If it fails, the ship keeps
drifting.

After arrival the ship holds its orbit at the target.

Before the autopilot arrives, the time warp falls step by step: each faster step
is watched for about five seconds, and the last five seconds run at 1x. Once
there you may speed up again. The flight itself does not depend on the warp.

## Arriving at Mars

A flight to Mars ends 3 km behind [Depot 2](docking.md), on the same orbit. The
autopilot then holds that place with the thrusters, for next to no fuel, so
docking mode (within 5 km) works however long you wait. After flying away by hand
press `P`: the autopilot returns, or plans anew if you are far off.

## Fuel

The ship has a tank of 250 t of fuel on a 500 t hull and a fictional fusion
drive. That gives about 1,820 km/s of delta-v. Long or very fast trips can need
more; the HUD warns you. A flight whose thrust needs more propellant than one
tank holds never arrives: the engine stops and the ship drifts on.
