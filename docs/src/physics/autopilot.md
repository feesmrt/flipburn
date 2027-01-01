# Autopilot

## Flip and burn

`sim::autopilot::flip_and_burn` looks for two delta-v vectors: one for the boost
phase and one for braking. With a fixed acceleration their lengths give the burn
times and their directions give the ship's attitude. Six unknowns match six
conditions (position and velocity relative to the target), solved with Newton's
method under full gravity, stopping at 10 m and 1 cm/s. A starting guess without
gravity is used first, a symmetric guess as a fallback.

Numbers used by the game (`mission::flight`):

| Item | Value |
|---|---|
| start | circular orbit around Earth, radius 42,164 km |
| flip time | 120 s without thrust |
| planned thrust | 95 % of the chosen g (the rest is reserve for control) |
| orbits of the stations (radius) | Harbor 1 42,164 km, Depot 2 20,428 km |
| parking orbits of the planets (radius) | Earth 20,000 km, Mars 12,000 km, Venus 40,000 km, Mercury 20,000 km, Jupiter 1,882,700 km |

If the usual guesses do not converge for a first flight, the search of
`replan_moving_near` is tried (`flip_and_burn_near`); close to a planet it finds
dates the others miss. The path is not checked for collisions while planning; the
game warns afterwards.

### The parking orbits of Earth and Mars

The radii were measured with the ignored test `parking_orbit_scan`
(`mission::leg`): legs to and from each candidate with the planner of the game,
120 dates at 0.3 g and a handful at 0.05, 0.15 and 1 g.

## Following the plan

Each control step adds feed-forward thrust from the plan and a critically damped
feedback on the deviation from the reference path (natural frequency 0.02 rad/s,
much slower than the attitude loop). The main engine fires only when the nose is
within 5° of the wanted direction; thrusters (at most 0.05 m/s²) correct the
rest.

## Staying beside a station

A plan that ends at a station (`Route::keep`) is not followed
by a free orbit: after its end the reference stays `Station::alongside`, 3 km
behind the station, and the feedback above holds the ship there. A free orbit
would drift 1 to 10 km in three days under the Sun's pull. Measured over 30 days
at Mars: at most 7 mm and 0.06 mm/s off, 15 g of propellant a day. Saves carry
this as `route.beside`; a save without it flies as before.

Before the end of a plan the time warp steps down (`Voyage::brake_warp`). That
changes only how long the player watches, never the path.

## Retrograde beside a reference

Aid 6 by hand relative to a station or to a place of a [mining field](../guide/mining.md#coming-alongside)
takes, in every control step of length h, the acceleration that brings the
velocity to that of the reference at the end of the step,
`(v_ref(t + h) − v) / h − g`. The main engine gives at most the lever and at most
the part of it along the nose, and only within 5° of the direction against the
relative motion. Below 0.5 m/s beside a station, and below 3 m/s in a field, it
stays off and the thrusters (`rcs_manual`) take out the rest. A field's rocks and
pieces are a function of time: an unbroken rock sways, a fragment or piece flies
straight from its state at the tick before. The voyage sets them again before
every tick, so the result depends on the ticks alone.

With a lever worth `a` and thrusters of `b` a stop from `v₀ > 3 m/s` takes
`(v₀ − 3)/a + 3/b` and covers `(v₀² − 9)/(2a) + 9/(2b)`.

## Replanning

`replan` plans from the current motion. The new plan starts only when the ship
can have turned into the new direction; until then it coasts. If no path is
found with 95 % thrust, it tries 80 % and 60 %.

## Further legs

`Voyage::depart` (`mission::leg`) plans the next leg from the current state. The
search tries, in this order, a quick solve (`replan_moving_near`) with several
shares of the thrust, then the thorough one (`replan_moving_at`), on each side of
the destination orbit. Between the orbits of one planet a plan that comes below
1.05 radii is dropped like one through the planet. The first trial runs alone; if it does not do, the others
run in parallel threads and their results are taken in the same order, so the
flight found is the same as one after another.

The quick solve starts from the guess of `sim::autopilot::estimate` and limits
its trial changes so that each moves the arrival by about 10 km at most
(`NEAR_REACH`). With the usual 1 m/s a trial after a long flight moved the
arrival by 1,700 km, and many long flights at low thrust were not found.

If the body the ship orbits is in the way, the start is moved on in eighths of an
orbit (`leg::WAITS`) until the way is clear. A wait whose coast ends in a body is
dropped before any plan is computed. If nothing at all is found from here, the
same places are tried with the quick solve only; some flights to and from Jupiter
and the low orbit of Mars are found only so.

A ship that falls towards a body with too little thrust to miss it is refused at
once: `leg::doomed` adds up how far the engine could push the ship sideways
during the fall, and if that is less than the depth of the impact, no search
runs. The bound takes the gravity gradient where the coasting ship is, so it is
close but not a proof.

With the [own autopilot](../learning/own-autopilot.md) switched on, a leg to a station is flown
by the player's program instead: no plan is searched for, and docked the ship departs first.

## Arriving beside an asteroid

Newton's method tries each unknown with a change that moves the arrival by about
10 km (`NEAR_REACH`). A few hundred kilometres from a small body the arrival
depends so bent on the burns that these slopes are a third off: the search crept
and ran out of steps, on up to half of the dates at 0.1 g. A flight that ends
beside an asteroid therefore tries 1 km (`FINE_REACH`); other flights are solved
as before.

## Going round

A path that leads through a planet or an asteroid, or closer to it than 1.05
radii, counts as blocked. A further leg first tries its other plans (shares of
the thrust, sides of the orbit) and waits on its orbit for another place to start
from. If that does not do, `mission::around` lets the thrust lean sideways during
the first half of the boost (`Plan::tilt`) and solves boost and braking again
(`sim::autopilot::sidestep`), so that the flight ends exactly as before. It tries
to either side, above and below, with leans of 0.02, 0.05, 0.12 and 0.3, in this
order, and takes the first path that keeps clear of everything. The tilt is part
of the plan and saved with it. Only if nothing keeps clear is the first path that
misses the body flown after all. Fresh journeys and replanning lean round too,
but do not wait. The Sun is not gone round: such a flight is still refused.

With this, none of 1,440 flights to and from the asteroids and their stations
(60 dates each, 0.3 g and 0.1 g) passes closer than 1.05 radii
(`belt_scan` in `mission::leg`); before, 6 did, one by 38 m.

## Orbit mode

`Mode::Orbit` removes the velocity error to a circular orbit (time constant
10 s), then holds the radius with the thrusters. The lowest orbit it creates is
2 % of the body radius, at least 30 km, above the surface (`orbit_floor`).

## The other ships' timetable

The ships of `mission::traffic` do not use the autopilot. Their place is a function
of seed and time: slots of 30 days, three groups of four ships, berths handed out so
that no port ever has two. A flight from port to port is a straight flip and burn
between the moving places, with a coast in the middle so that its duration is fixed:
with burns of length `tau` in a flight of length `T`, place and velocity at both ends
give `a1 = (D - dv tau/2) / (tau (T - tau))` and `a2 = dv/tau - a1`, where `dv` is
the difference of the velocities and `D` the way less `va T`. `tau` is searched so that
both lie between 0.05 and 0.3 g. Gravity is ignored. A way that would pass the Sun
closer than 0.15 AU or a planet closer than 1.5 radii is moved by some hours or
bent sideways by a smooth bump; where bent, the ship also trims while it coasts, with
less than 0.05 g.
