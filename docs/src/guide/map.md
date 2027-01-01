# The map

Press `M` for the map and `M` again for the ship (`2` and `1` work too). The flight
keys work the same in both views.

Opened, the map always looks at your own ship, at once; the angle and the zoom
stay as you left them. Until you close it, a click or `Tab` can focus something
else, and an open panel stays open the next time. The destination line at the top
left opens the [list of destinations](planning.md#the-list-of-destinations) here
too.

![The map with the autopilot's route from Earth to Mars](../images/map.jpg)

The map is three-dimensional. It shows:

- a grid in the ecliptic with labelled distance rings,
- the Sun, planets, the Moon, Harbor 1 and Depot 2,
- while the autopilot flies, its route: thrust phase, flip and braking phase, with
  dates, and where the target will be when you arrive,
- while you fly by hand, the [preview](#the-preview-by-hand),
- your own orbit with its lowest and highest point,
- the point of impact if you are on a collision course.

By hand the autopilot's old plan is not shown: it no longer says anything about
where you go.

## The preview by hand

While you fly by hand or drift, the map looks ahead towards the destination chosen
with `Z` (of a station: towards its planet):

- one yellow line from the ship to beyond the **closest approach**, also while you
  are still leaving a planet;
- at the closest approach a mark with the distance from the centre, the speed
  relative to the planet and the time left;
- a mark **Brake in 6 h 12 min · 0.30 g** where to start braking, with the braking
  burn in amber behind it;
- the **orbit** this ends in, with its lowest and highest point, and a dashed
  outline of the planet where it will be then;
- in red the reason if it cannot work: *Too late to brake*, *Not enough
  propellant*, *Passes 4,000,000 km away* or *Hits Mars*.

The panel **PREVIEW** on the left gives the same figures and also the throttle
that matches the thrust, the burn time and the propellant left afterwards. The
thrust is the one chosen for the autopilot (`Shift`+`V` / `Shift`+`C`), at most
the ship's own.

Far from the planet the lines are drawn as the ship flies them around the Sun.
The map opens on the ship, so look at the planet (click it or `Tab`) and zoom in,
or come close: then the path
is drawn relative to the planet, so that you see the approach, the burn and the
orbit around it.

To fly it, see [braking by hand](flying.md#braking-by-hand). Turning and thrusting
change the preview at once. There is none in an orbit around a body, while
docking, with the autopilot, and in the prologue before the engine is
repaired (chapter 4).

## It saves your computer

The map is made for long flights and for programming: black sky, plain discs
for the planets, and as soon as you leave it alone for a moment only about ten
pictures per second. After 30 seconds the game also frees the memory of the ship
view (models, planet textures, sky). On a Mac this took a resting map from 1.4
processor cores to 0.1 and from 3.5 GB of memory to 1.4 GB. The flight stays
exactly the same.

On the way back the ship view loads again. That takes a few seconds; a line at
the bottom says so, and the clock stands until the ship is there.

The setting *Saving map* in the menu switches this off. The map then shows sky
and planets in 3D and keeps everything in memory.

## Everything about the ship

The panel **SHIP** on the left shows speed and what it refers to, thrust,
propellant, delta-v, battery, hull, rounds and rotation. In a very small window
its last lines give way. The board terminal (`.` in the story) opens
over the map; the panels on the left rest until you close it.

## Who is flying

The [three switches](flying.md#the-switches) for autopilot, manual and coasting
stand at the right edge of the map too.

## When rocks come

The defence panel and all its keys work on the map too: `F` fires, `Tab` chooses
the next rock, `Shift`+`P` switches the automatic defence. Below the panel the
display **CLOSE RANGE** shows the ship in the middle and the rocks around it:

- The distance from the middle is the real distance; the direction is the one
  seen from the map. A rock on its way to you therefore always runs to the middle.
- Red is the rock that hits first, orange the others on course, grey the ones
  that pass. The orange ring is the range of the guns, 3 km.
- Click a rock to choose it.

During an alarm the map draws at the full rate and the ship view loads in the
background, so that you can switch over at any time.

## Mouse and keys

| Input | Effect |
|---|---|
| drag (left button) | rotate and tilt the view |
| wheel | zoom |
| click a body, the ship or a station | focus it and open its panel |
| click empty space | close the panel |
| `.` | [other ships](traffic.md) on / off |
| `Tab` / `Shift`+`Tab` | focus the next / previous object |

`Tab` goes through: Sun, ship, Harbor 1, Earth, Depot 2, Mars, Mercury, Venus,
Moon, Jupiter, Saturn, Uranus, Neptune, Ceres Port, Ceres, Vesta Post, Vesta,
Pallas, Hygiea.

The four large asteroids have thinner, paler orbits, and their names give way to
those of the planets. The faint dots between Mars and Jupiter are the asteroid
belt: **only a picture**. You cannot click or hit them.

## Stations on the map

Near Earth the map shows Harbor 1, near Mars Depot 2, near Ceres and Vesta their
stations, each as a point with its
name and orbit. A click
shows its distance and relative speed (in the story only once the
scanner works).

## Other ships

The [other ships](traffic.md) under way are small pale arrows. Click one for its
name, its destination line and a panel; `.` hides them.

## Panels

The panel of a body shows its distance, its speed relative to you and the signal
delay (how long radio takes to get there). For a destination (Harbor 1, Earth,
Depot 2, Mars, Venus, Mercury, Jupiter and the asteroids) it also shows what the flight would take
with the chosen thrust, and a button **Fly there**, which does what `Enter` does
with that destination. The card of a station flies to the station, *Harbor 1
(Earth)* or *Depot 2 (Mars)*; the card of a planet flies to the planet's parking
orbit. Where you are already, the button says *You are there*.

In the prologue, the route and the measured values stay hidden until the
systems that provide them are repaired.
