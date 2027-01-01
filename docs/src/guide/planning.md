# Planning a flight

A flight uses *flip and burn*: accelerate towards the target, turn the ship
around, then brake with the same thrust until you arrive beside a station or in an
orbit there.

The game is one long journey with one ship, one clock and one tank. From wherever
you are, `Enter` flies on: from Harbor 1 to Mars, from there back, then to Venus,
and so on, as often as you like.

## Flying on

The line at the top left says what `Enter` would do, for example
`Enter: Depot 2 (Mars) · 0.30 g · 3 d 6 h · 121 t`: destination, thrust, flight
time and propellant. It is counted from now and follows your ship.

| Key | Choice |
|---|---|
| `Z` or `Y` | next destination: Harbor 1 (Earth), Earth, Depot 2 (Mars), Mars, Venus, Mercury, Jupiter, Ceres Port, Ceres, Vesta Post, Vesta, Pallas, Hygiea, the four mining fields; or pick it from the [list](#the-list-of-destinations) |
| `Shift`+`V` / `C` | more / less thrust, from 0.05 g up to what the [ship](ships.md) can do (5 g for the Kestrel), in steps of 0.05 g, above 1 g of 0.25 g and above 3 g of 0.5 g. The autopilot never uses more than this; only by hand the throttle reaches the full thrust of the ship |
| `Enter` | fly on from here |

A station and its planet are two destinations. You can also choose on the
[map](map.md): click a station or a planet and press **Fly there**.

| Destination | The flight ends |
|---|---|
| Harbor 1 (Earth), Depot 2 (Mars) | 3 km beside the station, on its orbit |
| Earth, Mars | on an orbit of its own far below the station (radius 20,000 km and 12,000 km), where the planet fills much of the view |
| Venus, Mercury, Jupiter | on a parking orbit around the planet |
| Ceres Port, Vesta Post | 3 km beside the station, on its orbit |
| Ceres, Vesta, Pallas, Hygiea | on a parking orbit around the asteroid (radius 900, 500, 500 and 400 km) |

The belt is far: three astronomical units and more. A tank does not always reach
it with the thrust you have chosen; the line at the top left then suggests less.
Out there the [solar arrays](solar.md) yield little.

Between a planet's orbit and its station a flight takes one to three hours and a
few tonnes of propellant. You are *already there* at a planet while you are on
its parking orbit, within 5 % of its radius.

While the flight is planned, time stands still. Usually that takes well under a
second; the hardest cases take a few seconds. Then the ship gets the chosen
thrust and the autopilot flies. If the body you are orbiting is in the way, the
autopilot first waits on its orbit until it has come round, for up to one orbit
(at Harbor 1 up to a day, at Jupiter several weeks). The display says so:
*Waiting on the orbit: engine off, start in 5 h 20 min*. Speed up time with `↑`.

Docked, `Enter` first takes the ship away from the dock: the clamps push it off,
the thrusters take it 1 km straight out along the dock's line (about four minutes
of flight time, up to 100× time warp), then the flight begins. Any thruster or
turn key, `N` or `G` cancels this and leaves the ship to you.

### The list of destinations

The line at the top left is a button, with a small `▼` behind the destination.
Click it, in the ship view or on the map, and all destinations drop down in four
groups: stations, planets, asteroids and mining fields, each with its distance
from the ship now. The chosen one is lit; where the ship is already, the row says
*you are there*. The list gives no flight times: after choosing, the line shows
the one of your choice.

A click on a row chooses it, exactly as `Z` would, and closes the list. Nothing
flies before you press `Enter`. `Z` still works while the list is open, and the
list follows. A second click on the line, a click elsewhere (which does nothing
else), `Esc` or `Enter` close it, and so does opening the menu, the help, the
terminal or the trade page, a crash or a change of view. In the prologue it holds
only what `Z` reaches there.

### When a flight is refused

Nothing changes then, and a message says why:

| Message | What to do |
|---|---|
| *Not enough propellant: at most 0.15 g (Shift+C)* | press `Shift`+`C` until the line shows that thrust, then `Enter` |
| *Out of range for the …* | even a full tank is too small at any thrust: choose another destination or another [ship](ships.md) |
| *Not enough propellant: refuel first* | dock at Harbor 1 or Depot 2 and [refuel](docking.md#docked) |
| *The way leads through Earth* | wait a while, or choose another destination. The autopilot has already tried to [go round](../physics/autopilot.md#going-round) |
| *Already there: …* | choose another destination with `Z` or from the list |
| *Arrival outside 1800 to 2050* | the orbit data ends here |

The line at the top left turns red when the tank is too small. A flight needs 2 %
more than it uses, as a reserve.

### Who reaches the belt

With a full tank, to the stations at Ceres and Vesta. The first figure is the
highest thrust that did it on all of 24 dates from 2028 to 2045, the second the
highest on the best date. More thrust is faster and takes more propellant.

| Ship | Earth to Ceres | Mars to Ceres | Earth to Vesta | Mars to Vesta | Flight |
|---|---|---|---|---|---|
| Swift | 0.05 g (to 0.15) | 0.05 g (to 0.20) | 0.05 g (to 0.25) | 0.05 g (to 0.25) | 6 to 28 days |
| Kestrel | 0.10 g (to 0.30) | 0.10 g (to 0.40) | 0.15 g (to 0.45) | 0.10 g (to 0.45) | 5 to 20 days |
| Heron | 0.40 g (to 0.60) | 0.35 g (to 0.60) | 0.45 g (to 0.60) | 0.40 g (to 0.60) | 4 to 10 days |
| Albatross | 0.05 g (to 0.15) | 0.05 g (to 0.25) | 0.05 g (to 0.25) | 0.05 g (to 0.25) | 6 to 28 days |

The flight times are those at these thrusts, from the best to the worst date.

## A fresh journey

`Shift`+`Enter` starts over at Earth, on the date you choose, with a full tank.
While you change the date, the line at the top left shows it for a few seconds.

| Key | Choice |
|---|---|
| `←` / `→` | start date one day earlier / later |
| `Shift`+`←` / `→` | 30 days earlier / later |
| `Shift`+`Enter` | fresh journey from Earth (not to Harbor 1, where it starts, nor to Earth) |

The game starts with a flight on 10 September 2035 to Depot 2 at Mars at 0.3 g
(less for a [ship](ships.md#range) with a small tank). While a fresh journey is being planned, the current one keeps running.

## Starting over

| Key | Effect |
|---|---|
| menu (`Esc`), *Full Restart* | a new journey from the start, full tank, with a ship of your choice |
| `P` | flying by hand: back to the autopilot, which resumes the plan, or plans again from where you are |

Once you have flown a leg, docked or arrived, `Shift`+`Enter` asks first:
press the key a second time within three seconds. After a crash `R` takes you
back to the last dock, or else to the start.

While replanning with `P`, time stands still. If it fails, the ship keeps
drifting.

After arrival the ship holds its orbit at the target.

Before the autopilot arrives, the time warp falls step by step: each faster step
is watched for about five seconds, and the last five seconds run at 1x. Once
there you may speed up again. The flight itself does not depend on the warp.

## Arriving

A flight to [Depot 2](docking.md) or Harbor 1 ends 3 km behind the station, on
the same orbit. The autopilot then holds that place with the thrusters, for next
to no fuel, so docking mode (within 5 km) works however long you wait. After
flying away by hand press `P`: the autopilot returns, or plans anew if you are far
off.

A flight to a planet ends on its parking orbit, which the autopilot holds. A
station at that planet then counts only within 5 km of it, as everywhere else: the
speed, the target readout and aid `7` mean the planet.

## Fuel

The Kestrel has a tank of 250 t of fuel on a 500 t hull and a fictional fusion
drive, about 1,820 km/s of delta-v; the [other ships](ships.md) carry more or
less. A flight that needs more than the tank holds is refused, with the thrust
that suffices if there is one. This holds for a fresh journey too (in the
prologue of the story the first flight is not checked).
