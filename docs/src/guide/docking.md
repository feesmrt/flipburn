# Docking at a station

Docking mode helps you fly the last kilometre to a dock of a station with the
attitude thrusters. Arrive slowly and straight and the clamps catch the ship;
docked, you can refuel, repair the hull and reload the guns.

There are four stations:

- **Harbor 1** circles Earth and has four docks.
- **Depot 2** is a fuel depot around Mars: a long truss with tanks and two docks,
  without a ring. A flight to Depot 2 [ends 3 km behind it](planning.md#arriving).
- **Ceres Port** and **Vesta Post** in the asteroid belt have two docks each and
  no ring ([what they look like](flying.md#ceres-port-and-vesta-post)).

Press `G` within 5 km of a station; the mode takes the nearest one. You
start about 1 km from Harbor 1, so this works right at the beginning of a flight. Press `G` again to leave;
the ship stays in manual control. The prologue of the story has no docking mode.
Farther from every station the same key switches
[fine control](flying.md#fine-control); from there, once a station is within
5 km, `G` goes straight on to docking.

## Speeds near a station

Near a station the display counts from the station, also outside docking mode:

- The big speed on the left is *relative to Harbor 1* (or Depot 2) within 5 km of
  it, and within 100 km if it is the destination of your flight or the one chosen
  with `Z`. Altitude and orbit on the right stay those around the
  planet.
- Prograde and retrograde follow that speed, so `6` with thrust stops you beside
  the station. `,` switches between station and orbit, see
  [orbit or station](aiming.md#orbit-or-station). In docking mode it is always
  the station.
- Within 100,000 km of the station at your flight's destination, the readout at
  the top right and the target mark mean the station, and so does
  [aid `7`](aiming.md).

The prologue shows the planet throughout.

## In docking mode

- the main engine is locked,
- the thrusters are fine (0.05 m/s²), and `Shift` held gives full force (0.5 m/s²);
  these and the turn rates below are the Kestrel's, a larger [ship](ships.md) is
  gentler and the Swift quicker,
- the ship turns more slowly close to the dock: as fast as ever beyond 50 m, 1° per
  second within 5 m. `Shift` held allows 3° per second there when you turn by hand,
- **without a thruster key the ship brakes by itself** and comes to rest next to
  the dock; `H` switches this off and on. The line below the distance on the right
  says which it is: *H: braking on* or *off* (off in amber),
- time runs at most 10 times faster,
- everything you see refers to the chosen dock.

![The rings lead to the dock, seen from outside](../images/docking.jpg)

## Which way is which

Everything agrees on the directions, as seen **out of the hatch** (the door on the
right-hand side of the ship): the nose is on the left, the top of the ship is up.

- **The outside camera** hangs on the ship while docking: behind it, raised and a
  little to the side, looking towards the dock. It swings there when you switch
  the mode on and back when you leave it. Drag and the mouse wheel work as usual;
  each time you enter the mode it starts from the same place.
- **Six arrows** at the ship show where each thruster key pushes. A bright arrow
  leads towards the dock, a teal one is the key you hold. An arrow that points
  almost straight at you or away is hidden. Docked there are none. `Shift`+`G` (or the
  button *ARROWS* beside *HATCH*) switches them off and on; the game remembers
  it.
- **The keys** act like arrow keys: `I` `J` `K` `L` for up, left, down and right,
  `O` closer to the dock and `U` back.

[Fine control](flying.md#fine-control) uses the same directions, arrows and
cameras. Otherwise the thruster keys keep their [usual directions](flying.md).

## Keys

| Key | Effect |
|---|---|
| `G` | docking mode on / off |
| `7` | turn the ship to fit the dock (again: stop) |
| `I` / `K` | move up / down |
| `J` / `L` | move left (towards the nose) / right |
| `O` / `U` | closer to the dock / back, once the ship is lined up |
| `Shift` (held) | full force, also for braking, and faster turns by hand |
| `1` | view out of the hatch on / off (ship view) |
| `Shift`+`G` | arrows at the ship on / off (outside view) |
| `Tab` / `Shift`+`Tab` | next / previous dock (ship view) |
| click on a dock's mark | choose that dock |
| `W` `S` `A` `D` `Q` `E` | turn by hand |
| `H` | braking and rotation damping off / on |
| `5` (docked) | start or stop refuelling |
| `G` (docked) | undock |

After the prologue you can also let [a program of your own](../learning/docking-program.md) do the
last metres (`8`).

## What you see

- **The dock:** coral brackets on the chosen port, with its distance. Out of
  sight, an arrow at the edge shows where to turn. The other ports of the station
  carry small numbers; click one to fly there instead.
- **Top right:** the dock, its distance from your hatch and your speed relative
  to the station.
- **Prograde and retrograde:** where you are drifting. They are points as far
  from your hatch as the dock is, so *prograde on the dock* means: carry on like
  this and you meet it. Below 0.02 m/s there are none.
- **Rings:** they stand in front of the port along its approach line, at 5, 10,
  20 … 320 m. Fly through them. They turn teal while your hatch is inside this
  funnel.

### The view out of the hatch

![Looking out of the hatch at Harbor 1](../images/hatch.jpg)

Press `1` (or the button *HATCH* beside *DOCK*) to look out of the hatch, with the
nose to the left, just like the disc below. Press `1` again to go back outside.
This also happens by itself when you dock. Dragging and the mouse wheel do nothing
in this view.

## The docking display

The course lens below turns into a view **out of the hatch**. The nose of the
ship is on the **left** of the disc.

- **Cross:** where the dock's approach line is. The letter at the rim next to it
  lights up: that is the key to press. Fly towards the cross until it sits in the
  small circle in the middle (less than 0.5 m aside). The dashed line shows the
  way. Far offsets are drawn closer in, so the last metres are easy to see.
- **Ring:** where the hatch has to look. When it is in the middle, the hatch
  faces the dock. The notch on the ring shows where the nose has to point; it
  belongs on the left. Both turn teal within 5°.
- **Prograde / retrograde:** where your hatch crosses the plane of the port if
  nothing changes. On the cross means you hit the port. Moving away you see
  retrograde: where the way back passes. Without any closing speed, prograde sits
  at the rim towards your drift.
- **Left:** speed towards the dock (closing), sideways offset and angle.
- **Right:** distance, sideways speed and propellant.

The closing speed changes colour:

| Colour | Meaning | What to do |
|---|---|---|
| white | the fine thrusters can stop you in time | carry on |
| amber | only full force still can, or in the last 10 m you are faster than 0.3 m/s | hold `Shift` without any other key |
| red | you will hit the dock even with full force | hold `Shift` and steer past it with `I` `J` `K` `L` |

Of the pointing aids only `7` works while docking. The thruster flames are drawn
stronger than the fine thrust is, so that you can see them.

![Depot 2 at Mars](../images/depot-2.jpg)

## Contact

The clamps only work in docking mode and only at the chosen dock. What happens
when the hatch reaches it depends on how you arrive. All values are those of the
hatch against the dock.

| Result | When | What happens |
|---|---|---|
| docked | towards the dock at most 0.3 m/s, at most 0.5 m beside it, at most 0.1 m/s sideways, at most 5° tilted | the clamps close and pull the ship in within 4 s |
| bump | anything else up to 2 m/s | the ship bounces off; no damage |
| crash | faster than 2 m/s | the ship explodes |

After a bump a message says what was wrong:

| Message | Do this |
|---|---|
| *Too fast: at most 0.3 m/s* | come in slower, with short taps on `O` |
| *Too far off: cross to the middle* | back off and centre the cross |
| *Sliding sideways: brake first* | let go of the keys until the ship is still |
| *Tilted: line up with 7* | press `7` and wait for the ring |

Beside the dock, more than about 6 m from its middle, the ship passes by. The
rest of the station has no collision yet. After a crash, `R` takes you back to
the last dock (or else to the start), and `Enter` starts a
[fresh journey](planning.md#a-fresh-journey).

## Docked

![The panel of a docked ship while it refuels](../images/docked.jpg)

The ship moves with the station and uses no propellant. Instead of the docking
display a panel shows the tank and what you can do. Press the key or click the
row:

| Action | Key | Notes |
|---|---|---|
| Refuel | `5` | 5 t per second, the Kestrel's whole tank takes 50 s; press again to stop |
| Repair hull | `6` | 2 % per second; only needed after [hits by rock](../physics/defence.md) |
| Reload guns | `7` | 256 rounds per second, a full magazine holds 3,000 to 9,000, [by ship](ships.md) |
| Trade and programs | `8` | [after the prologue](trade.md): the trade page |
| Fly on | `Enter` | the row shows destination, flight time and propellant; `Z` and `Shift`+`V` / `C` change them |
| Undock | `G` | the clamps open and push the ship off with 0.2 m/s |

After the prologue the services [cost money](trade.md#what-the-station-charges)
and the panel shows money and debt.

**Fly on** leaves the dock by itself: the clamps push the ship off, the
thrusters take it 1 km straight out, and then the
[flight to your destination](planning.md#flying-on) begins. Any thruster or turn
key, `N` or `G` cancels this.

While docked the engine, the thrusters, the pointing aids and the autopilot do
nothing. Time runs up to 100 times faster. Saving works as usual.

After undocking, docking mode stays on. The ship drifts out and comes to rest
about 10 m from the dock, or sooner when you press a thruster key. Press
`G` again to leave docking mode, then `P` for the autopilot to plan your
flight anew.

In docking mode `N` does not make the ship coast, since that would end the
approach: it says to leave docking mode with `G` first. While your docking program
flies, `N` takes the ship back and docking mode stays on.

## Docking for the first time

1. At the start of a flight press `G`. The top left now says *Docking*.
2. Press `7`. The ship turns until the ring is in the middle. With `↑` the time
   runs faster; `↓` slows it down again.
   Press `1` if you like to look out of the hatch.
3. Look at the cross and press the key whose letter is lit, at the rim of the
   disc or at its bright arrow. Hold `Shift` as well
   for the long way, and let go early: the ship brakes by itself.
4. When the cross is in the middle, hold `O` to come closer. Let go and the ship
   stops. From 1 m/s it needs 10 m to stop, from 2 m/s already 40 m.
5. In the last 10 m stay below 0.3 m/s: use short taps on `O`, and correct the
   cross now and then. The closing speed is white while it is safe.
6. The panel appears: you are docked. Press `5` to refuel.
7. Choose a destination with `Z` and press `Enter`: the ship leaves the dock and
   flies there. (`G` only undocks.)

The chosen dock is the nearest one you are on the right side of. If the display
says *Behind the dock*, fly around the station first, or choose another dock with
`Tab`.

If you would rather turn by hand, press the key for where the mark is. Turning by
hand stops `7`.

| Mark | Left | Right | Top | Bottom |
|---|---|---|---|---|
| ring | `A` | `D` | `Q` | `E` |
| notch | | | `S` | `W` |
