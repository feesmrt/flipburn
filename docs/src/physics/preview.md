# Flight preview

`sim::preview` answers "what would happen": it flies a list of burns ahead, finds
the closest approach to a body and searches for the braking burn that ends in an
orbit around it. It never touches the ship. `mission::preview` decides when it is
shown, with what thrust, and writes the texts; `game` only draws.

## Burns

A `Burn` has a start, an end, an acceleration, a body and a rule. The only rule so
far is *against the velocity relative to the body*. `fly` takes a list of them, so
that manoeuvre points set by hand or by a program can later fill the same list.
The acceleration is constant over a burn, as in the vessel; the mass only decides
how much propellant it costs, after the rocket equation.

## The model of the sky

The search flies many trial burns and must stay cheap. Places and velocities of
the bodies are sampled every 1 to 16 days and interpolated (good to about 100 m).
Gravity is that of the Sun, the destination, the Earth, the Moon, Jupiter and of
any other body the path comes within 0.1 AU of. Steps are those of classical
Runge-Kutta, shorter the faster things change.

## The coast

The coast is the path the game predicts anyway. `extend_coast` follows it further,
more coarsely, until it has passed the destination and moves clearly away, at most
400 days. `closest_approach` looks for the nearest point between the nodes, not
only at them.

## The braking burn

A trial burn starts somewhere on the coast and ends as soon as the ship is bound
with its highest point inside the limit: a quarter of the sphere of influence.
That is under a fifth of the Hill radius, where the Sun cannot pull the orbit
apart, and for the Earth inside the orbit of the Moon. The moment within the last
step is bisected, so that the result does not depend on where the steps fell.

The lowest point must be clear of the body: at least as far as the orbit autopilot
allows, and, where the coast passes far enough, a quarter of the radius above the
surface (or 70 % of the closest approach, if that is less). This margin is what
a pilot who starts late has: each second of delay at tens of km/s lowers the
orbit by some kilometres.

The wanted start is the **latest** that ends in such an orbit. Starting later
moves the place where the ship would stop further along its path, so whether a
trial *overshoots* (ends moving away without a good orbit) switches only once
with the start time. That switch is bisected. The latest good start is there or
shortly before; the search looks in short steps back from it, then over the whole
range, and refines to about one second.

Refusals:

| Refusal | When |
|---|---|
| too late | a burn from now already overshoots, or the braking distance exceeds the distance left; says whether the full thrust would still do |
| not enough propellant | the burn needs more delta-v than the tank holds |
| passes too far away | the coast passes further than twice the limit, or further than the limit with no good start |
| hits | the coast strikes a body, or every orbit in reach would |

Once the latest start has just passed, or while the player is braking
(`burn_now`), the burn counts from the present state: to the same limit, or, if
that is out of reach, to the whole sphere of influence.

## Which thrust, and which direction

The preview uses the thrust chosen for the autopilot, at most the ship's full
thrust, and shows the throttle that gives it by hand. While the player thrusts
within 20° of retrograde, the actual acceleration counts. If that is more than
planned but too early to end in an orbit from now, and the planned thrust is no
longer enough, the burn still to come is shown with the actual thrust. Aid `6` refers to the
destination outside every sphere of influence while the ship heads for it.

## Checks

`crates/sim/tests/preview.rs` flies the real `Vessel` by hand exactly as shown
(Mars, the Earth, past the Moon, at 0.1 and 0.3 g): the lowest point agrees within
a fraction of a percent. It also checks that no later start reaches an orbit as
good, every refusal, and the closest approach against a straight line and a
Kepler hyperbola. The cost of one update is measured by

```sh
cargo test --release -p sim --test preview -- --ignored --nocapture
```

Under 1 ms on an Apple Silicon Mac.

## Limits

- Only braking against the velocity; no swing-bys, no course corrections. A path
  that passes too far away has to be corrected by hand.
- The search assumes that "overshoots" switches once with the start time. For very
  slow approaches gravity can bend this; the search then still tries the whole
  range in 24 places, but could miss a narrow window.
- The orbit is the one at cut-off, around the planet alone.
