# Your autopilot

The third [program that remembers](docking-program.md): it flies the ship from beside one station
to beside another. There the [docking program](docking-program.md) takes over. It is optional;
without it the built-in autopilot does the same work.

Open the terminal (`.`), press **Projects** and then **Autopilot >** (the button shows the next
project). The first time this creates `programme/autopilot/autopilot.rs` with a template that
compiles and does nothing.

## An order that holds for a while

```rust
use crate::*;

enum Task {
    Wait,
}

pub struct Autopilot {
    task: Task,
}

impl Autopilot {
    pub fn new() -> Self {
        Autopilot { task: Task::Wait }
    }

    pub fn step(&mut self, ship: &Ship) -> Order {
        match self.task {
            Task::Wait => Order::Coast { seconds: LONGEST },
        }
    }
}
```

Your answer says how long it holds: at least 1 s, at most 1 h (`SHORTEST`, `LONGEST`), on whole
seconds. Then you are asked again. Far from everything long orders are fine; close to the
destination they must be short. Choosing is part of the task.

| Order | what the ship does |
|---|---|
| `Order::Burn { along, g, seconds }` | turns the nose to `along` and pushes with `g` once it points there (within 5°) |
| `Order::Coast { seconds }` | engine off, rotation stopped |
| `Order::Arrived` | the ship is at rest at the destination; the built-in autopilot holds it there from now on |

Only the direction of `along` counts. `g` is cut to the ship's full thrust: the limit of the
emergency autopilot does not apply to your program. `Arrived` counts at most 2 km from the
destination and slower than 5 m/s (`ARRIVE_DISTANCE`, `ARRIVE_SPEED`); otherwise the program has
failed and the ship coasts.

## What you are told

All vectors are in axes fixed in the sky (x towards the March equinox, z north of the Earth's
orbit). Places are seen from the destination, the point 3 km behind the station, and velocities are
relative to it, although the station itself circles its planet at several km/s.

| value | meaning |
|---|---|
| `ship.pos`, `ship.velocity` | where the ship is and how it moves, m and m/s |
| `ship.distance`, `ship.speed` | their lengths |
| `ship.max_g` | the most thrust, g |
| `ship.fuel`, `ship.delta_v` | propellant in t and the speed it is still good for, m/s |
| `ship.turn_seconds` | time for a half turn; nothing pushes while the nose turns |
| `ship.gravity`, `ship.gravity_there` | gravity at the ship and at the destination, m/s² |
| `ship.obstacle` | the nearest body in the way: `pos`, `velocity` (both seen from the destination), `radius` |
| `ship.last` | the order that just ended |
| `ship.time` | seconds since the program started |

Gravity is weak compared with the engine (at most about 0.02 g near the stations), so a simple flip
and burn works: it does not have to know about orbits. Two stations move, though, and one of them
circles the Earth once a day, so keep looking at `ship.velocity`.

## Braking in time

Braking with the acceleration `a` from the speed `v` takes the way `v²/(2a)`: at the distance `d`
the ship may be at most `sqrt(2·a·d)` fast. Push along *wanted velocity minus velocity*, and the
ship turns round by itself when it reaches that curve. Use only half of your thrust for `a`, so
there is room to turn. A small tank (the Swift) allows less: the whole flight costs about
`2·sqrt(a·d)` of `ship.delta_v`. More thrust is faster and costs much more propellant.

## Planets in the way

`ship.obstacle` is a body that the straight line to the destination passes closer than 2 radii, or
that the ship itself is moving towards (it would pass that close within 3 hours). Near the Earth
sooner or later there is one: the station circles it and goes behind it while you are still on
your way, so a way that was free an hour ago is not any more.

Two things are needed:

1. **Flying at it?** Look at the ship from the body: `ship.pos - obstacle.pos`, moving with
   `ship.velocity - obstacle.velocity`. If on this course it comes closer than a few radii, first
   push sideways, away from the middle of the body, and as hard as it takes. This is the one
   place where more than your usual thrust is worth its propellant.
2. **Only the line blocked?** Aim a few radii beside the body instead of at the destination.

The earlier you look, the gentler the push. Long orders near a planet are a bad idea.

## The trial

Every time you save, the game flies your program three times in a copy of the world: Harbor 1 to
Depot 2, back, and Harbor 1 to Ceres Port. It costs nothing. The three milestones are:

1. **Set off**: come within half the first distance.
2. **Turn and brake in time**: come by the destination slowly.
3. **At rest beside the station**: a first flight ends with `Arrived`.

It passes when all three flights arrive. It fails with the reason: too fast at the destination,
missed it, out of propellant, hit a planet or moon, no end (40 days or 20,000 calls), the program
crashed, or too much computing. The trial dates are chosen so that a plain flip and burn does not
have to look for obstacles: on other days it will have to.

## Running it

After a passed trial the button **Flies: built-in** in the terminal switches to **Flies: own**.
Then `Enter` (and "Fly there" in the map) and the captain's `FlyTo` use your program, for
stations; planets and mining fields are still flown by the built-in one. Docked, the ship first
leaves the port by itself.

While it flies you see the distance and the time to the next call. The map shows where the ship
goes if the engine stays off, not a plan: your program has none. Time warp is as free as with the
built-in autopilot, and it changes nothing the program does; only very short orders hold it down.

Any steering key, the built-in autopilot (`P`), flying by hand (`N`), orbit or docking mode takes the ship
back at once. If the program fails, the ship coasts and says so. Its memory is saved with the
game; if you changed it meanwhile, it starts anew with `new()`.

Files, several modules and your own editor work as for the
[docking program](docking-program.md#several-files-and-your-own-editor).
