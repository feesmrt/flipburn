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
stops spinning by itself. The prologue shows it once `H` works again.

## Time

| Key | Effect |
|---|---|
| `Space` | pause |
| `↑` / `↓` | time warp: 1×, 10×, 100×, 1,000×, 10,000×, 100,000× |

While you fly by hand, the warp is limited to 100×. It falls to 1× by itself
90 seconds before the [preview](map.md) says that you have to brake, and shortly
before the end of that burn.

## Who is flying?

| Key | Mode |
|---|---|
| `P` | **Autopilot.** Follows the planned flight. If the plan no longer fits, it plans a new one first; time stands still while it does. While it flies or plans already, `P` does nothing. |
| `N` | **Manual / coasting.** Whatever flies the ship (the autopilot, the orbit autopilot, your own programs, the trade captain, a departure or a running planning), the first press puts it in your hands. After that every press switches between flying **by hand** and **coasting**: all engines off. As soon as you turn, push or give thrust you fly by hand again. |
| `4` | **Orbit.** Settle into a circular orbit and hold it, see below. |
| `Enter` | [Fly on](planning.md#flying-on) from here to the chosen destination. |
| `R` | After a crash: back to the last dock, or else to the start. |

### The switches

At the right edge of the screen, below the destination and the hull panel, three
switches show who flies the ship, in the ship view and on the map: **Autopilot**
(`P`), **Manual** (`N`) and **Coasting** (`N`). The lit one with the green border
is the present mode. A click leads into that mode and never away from it.

- The top switch reads **Orbit** in orbit, **Your autopilot** while your program
  flies and **Planning …** while a flight is planned. In orbit and under your
  program a click hands over to the built-in autopilot, as `P` does.
- A grey switch is not to be had now (the autopilot in the prologue, flying by
  hand before its chapter, coasting on the way into a dock); a click says why.
- While your docking program flies, none is lit. A click on **Manual**, or `N`,
  takes the ship back.

They are hidden while docked, after a crash and while the menu or the terminal is
open. In small windows they get smaller and move aside where needed.

## The emergency autopilot

In the story, after the prologue, the autopilot is an emergency one from Harbor 1:
it accelerates at most 0.1 g, in every plan, on every leg and into an orbit.
`Shift`+`V` stops at that value and a hint says why. Flying by hand you have the
full thrust of the ship.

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
| `G` | [fine control](#fine-control) (near a station: docking mode) |
| `I` / `K` | thrusters forward / back |
| `J` / `L` | thrusters left / right |
| `U` / `O` | thrusters up / down |

While [docking](docking.md#which-way-is-which) and in [fine control](#fine-control)
these six keys push differently:
`I` `J` `K` `L` up, left, down and right as seen out of the hatch, `O` closer and
`U` back.

All directions are relative to the ship. So if the ship lies in the ecliptic
with its top to the north, `A` turns it counter-clockwise on the map.

The Kestrel turns with at most 2°/s² and 10°/s, so a half turn takes about 23
seconds, and its small thrusters push with 0.5 m/s² when you fly by hand; the
[other ships](ships.md) are quicker or slower. Turning
costs no fuel; the main engine and the thrusters do.

## Fine control

Away from every station `G` switches **fine control** on: flying with the
attitude thrusters alone, as in [docking mode](docking.md), but with no dock.
It is meant for small moves, such as getting a rock in a
[field](mining.md#coming-alongside) in front of the hatch. The mode shows as
*Fine control* at the top left. The prologue of the story does not have it.

- The main engine is locked, whatever throttle you give.
- `I` `J` `K` `L` move up, left, down and right as seen out of the hatch, `O`
  forward out of the hatch and `U` back, with the
  [six arrows](docking.md#which-way-is-which) at the ship (`Shift`+`G`) and the
  outside camera that hangs on the ship. The thrusters are fine; `Shift` held
  gives full force.
- `1` shows the view out of the hatch, and back.
- Turning (`W` `S` `A` `D` `Q` `E`) and the [pointing aids](aiming.md) work as
  in manual control; `6` only turns the nose.
- **Without a thruster key the ship brakes by itself and holds.** `H` switches
  this off and on; the rotation line says *H: braking on* or *off*.
- Time runs at most 10 times faster.

What the ship comes to rest relative to:

| Where | Reference |
|---|---|
| in a [field](mining.md#coming-alongside) | the chosen rock or piece, otherwise the middle of the field |
| near a station (see [orbit or station](aiming.md#orbit-or-station)) | that station |
| elsewhere, or with `,` on *orbit* | the **hold point** |

The hold point starts where your ship is, with its motion, and then falls freely
like a ship with its engines off. So the ship goes on along its orbit, and you
can move about that point: the speed on the left is the speed relative to it, and
the line below says how far away you are. Braking does not fly you back to the
point, it only ends the motion relative to it. While a field or station is the
reference, the hold point goes with the ship, so leaving the field never sends
you back.

Fine control never starts a long burn by itself: if the field or station differs
by more than 50 m/s, it holds the hold point instead and says so.

A second `G` or `N` leaves you flying by hand; near a station (within 5 km) `G`
goes on to docking mode instead. `P`, `4`, `Enter`, your own programs, the trade
captain and the *Coasting* switch end it too.

## Braking by hand

To stop at a planet on your own, open the [map](map.md#the-preview-by-hand) with
`M` and choose the planet with `Z`:

1. Head for the planet. The preview shows how close you will pass. If it says
   *Passes ... away*, correct your course first: aid `7`, a little thrust.
2. Press `6` early. On the way to the destination retrograde means the planet, so
   the nose is ready.
3. When the mark says **Brake now**, press `Shift`+`X`: it sets exactly
   the throttle shown in the panel. The burn itself stays yours.
4. The preview now counts from the present: **Cut-off in ...** and the orbit you
   would get. Cut the engine with `X` when the time is up.

The shown start is the latest one that keeps the lowest point clear of the planet
by a quarter of its radius (less if your path passes closer anyway). Starting a
little earlier works. A little later the orbit dips lower, and soon it hits.
If you have missed the start by so much that the usual orbit is out of reach, the
preview offers a wider one as long as there is one.

## Orbit autopilot

`4` settles into a circular orbit in your current orbital plane around the body
you are near, at least 2 % of its radius above the surface (and never lower than
30 km), and holds it. It does not work around the Sun. If your thrust is not
enough, the game says so right away. Press `P` afterwards to plan a flight to
your target again.

## Crashing

If your path leads into a body, the HUD warns you, and the time warp is slowed
so that at least 10 real seconds remain before impact. Touching the mean radius
(on Ceres, Vesta, Pallas and Hygiea their uneven ground) destroys the ship: it glows and explodes. Press `R` to return to the last dock
(or to the start), or `Enter` for a
[fresh journey](planning.md#a-fresh-journey).

## Harbor 1

Harbor 1 is a space station with a rotating ring. It circles Earth at the height
where your flight starts, about a kilometre from you, to the side of your
course. Its marker shows the distance. In [docking mode](docking.md) you can
dock there and refuel.

![Harbor 1 seen from nearby](../images/harbor-1.jpg)

## Depot 2

Depot 2 is a fuel depot in the orbit around Mars where flights to Depot 2 end.
It shows as soon as you are there, and you [dock and refuel](docking.md) as at
Harbor 1. A station is marked only within 100,000 km.

## Ceres Port and Vesta Post

The two stations of the asteroid belt have two docks each and no ring.
**Ceres Port** is broad and orderly: a long quay in teal, a wall of round water
tanks behind it, a control tower and cargo at both ends. **Vesta Post** is a
small trading post that grew piece by piece: yellow patched modules, a leaning
cabin, a crane, a mast and a frame that was never finished.
