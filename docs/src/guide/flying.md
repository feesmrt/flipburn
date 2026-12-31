# Flying

## The view

The main view looks at your ship from outside. The ship stays in the middle, and
the camera circles it: drag with the left mouse button, zoom with the wheel. The
north of the ecliptic (the plane of Earth's orbit) is up.

Markers show **prograde** (the direction you move in) and **retrograde**,
relative to the body whose sphere of influence you are in or, near a station,
[relative to the station](aiming.md#orbit-or-station), and your **target**.
If a marker is outside the picture, it sits at the edge on the side you would
have to turn to.

Fine dust drifts past and shows how you move: nearly still beside a station,
short streaks at speed. Between the planets lie a few clouds of glowing gas that
you can fly through, one of them on the way of the first flight. These clouds are
invented, and they have no effect on the flight. Together with the lens flare of
the Sun and a cool tint they can be turned down or off under
[Settings](menu-and-saves.md#settings) → **Effects**.

## The display (HUD)

| Where | What |
|---|---|
| top left | date, time warp, mode, on autopilot the time to the braking burn and to the arrival, and the choice for the next flight |
| top right | target, distance and relative speed |
| bottom middle | the **course lens** with the numbers beside it |
| below the lens | the five [pointing aids](aiming.md) |
| above the lens | warnings and messages |

The course lens is a disc with the nose of the ship in the middle. The distance
of a symbol from the middle is its angle to the nose; the rim means “straight
behind”. The rings mark 10°, 30° and 90°. The left arc shows the engine
throttle (with a notch at the lever setting), the right arc the remaining
delta-v (how much you can still change your speed with the fuel on board).

Beside the lens you find speed, thrust, the angle to the active pointing aid and
the rotation on the left, and altitude, delta-v and your orbit (lowest point,
highest point, period) on the right.

The rotation line ends in *H: on* or *H: off* (off in amber): whether the ship
stops spinning by itself. The learning mode shows it once `H` works again.

## Time

| Key | Effect |
|---|---|
| `Space` | pause |
| `↑` / `↓` | time warp: 1×, 10×, 100×, 1,000×, 10,000×, 100,000× |

While you fly by hand, the warp is limited to 100×.

## Who is flying?

| Key | Mode |
|---|---|
| `P` | **Autopilot.** Follows the planned flight. If the plan no longer fits, it plans a new one first; time stands still while it does. |
| `M` | **Manual** on / off. Off means drifting. |
| `N` | **Drift.** All engines off. |
| `4` | **Orbit.** Settle into a circular orbit and hold it, see below. |
| `Enter` | [Fly on](planning.md#flying-on) from here to the chosen destination. |
| `R` | Start the journey over, with a full tank. |

## Flying by hand

The keys refer to the position on a US keyboard.

| Key | Effect |
|---|---|
| `W` / `S` | nose down / up |
| `A` / `D` | nose left / right |
| `Q` / `E` | roll left / right |
| `H` | stop spinning by itself, on / off (on by default) |
| `V` / `C` | more / less main engine thrust (0 to the full thrust of the [ship](ships.md) in 2 s) |
| `B` / `X` | full thrust / thrust off |
| `I` / `K` | thrusters forward / back |
| `J` / `L` | thrusters left / right |
| `U` / `O` | thrusters up / down |

While [docking](docking.md#which-way-is-which) these six keys push differently:
`I` `J` `K` `L` up, left, down and right as seen out of the hatch, `O` closer and
`U` back.

All directions are relative to the ship. So if the ship lies in the ecliptic
with its top to the north, `A` turns it counter-clockwise on the map.

The Kestrel turns with at most 2°/s² and 10°/s, so a half turn takes about 23
seconds, and its small thrusters push with 0.5 m/s² when you fly by hand; the
[other ships](ships.md) are quicker or slower. Turning
costs no fuel; the main engine and the thrusters do.

## Orbit autopilot

`4` settles into a circular orbit in your current orbital plane around the body
you are near, at least 2 % of its radius above the surface (and never lower than
30 km), and holds it. It does not work around the Sun. If your thrust is not
enough, the game says so right away. Press `P` afterwards to plan a flight to
your target again.

## Crashing

If your path leads into a body, the HUD warns you, and the time warp is slowed
so that at least 10 real seconds remain before impact. Touching the mean radius
destroys the ship: it glows and explodes. Press `R` to return to the last dock
(or to the start), or `Enter` for a
[fresh journey](planning.md#a-fresh-journey).

## Harbor 1

Harbor 1 is a space station with a rotating ring. It circles Earth at the height
where your flight starts, about a kilometre from you, to the side of your
course. Its marker shows the distance. In [docking mode](docking.md) you can
dock there and refuel.

![Harbor 1 seen from nearby](../images/harbor-1.jpg)

## Depot 2

Depot 2 is a fuel depot in the orbit around Mars where flights to Depot 2 end. It
shows as soon as you are there, and you [dock and refuel](docking.md) as at
Harbor 1. A station is marked only within 100,000 km.
