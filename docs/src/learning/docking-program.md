# Your docking program

After the prologue the ship takes a program of your own for the last metres: you write what the
thrusters do, and with one key it flies the ship into the port. It is an optional project: nothing
depends on it, and you can always dock [by hand](../guide/docking.md).

Open the terminal (`.`) and press **Projects**. The first time this creates
`programme/docking/docking.rs` with a template.

## How it differs from the chapters

The programs of the chapters answer a question and forget everything. This one **remembers**: it is
a struct of your own, and what you keep in it is still there at the next call.

```rust
use crate::*;

enum Task {
    Align,
    Hold,
    Push,
}

pub struct DockingPilot {
    task: Task,
}

impl DockingPilot {
    pub fn new() -> Self {
        Self { task: Task::Align }
    }

    pub fn step(&mut self, ship: &Ship) -> Order {
        match self.task {
            Task::Align => Order::Nothing,
            Task::Hold => Order::Nothing,
            Task::Push => Order::Nothing,
        }
    }
}
```

The ship calls `step` eight times per second of flight time. `enum` says which things the program
can be doing, `match` does what belongs to each, and `self.task = Task::Hold;` moves on. Such a
program is called a state machine.

## What you are told

| value | meaning |
|---|---|
| `ship.pos` | the hatch seen from the port, in m; `pos.y` is the distance in front of it |
| `ship.velocity` | how fast the hatch moves, in m/s |
| `ship.turn` | how far the ship still has to turn about each axis, in degrees |
| `ship.rates` | how fast it turns, in degrees per second |
| `ship.angle` | how far it still has to turn altogether, in degrees |
| `ship.push_accel` | acceleration of a push of 1.0, in m/s²; differs from ship to ship |
| `ship.turn_accel` | how fast a stick of 1.0 changes a rotation rate, in degrees per second² |
| `ship.bumped` | `Some(Fault::Fast)`, `Aside`, `Drift` or `Tilted` after bouncing off |
| `ship.time` | seconds since the program started |

Positions and speeds are in the axes of the port: `x` to where the nose points when docked, `y`
out of the port towards you, `z` up. Turning is in the axes of the ship: `x` nose, `y` away from
the hatch, `z` up. Once the ship is lined up both are the same.

`MAX_CLOSING` (0.3 m/s), `MAX_ASIDE` (0.5 m), `MAX_DRIFT` (0.1 m/s), `MAX_ANGLE` (5°) are the
limits of the clamps, `STEP` (0.125 s) is the time between two calls.

## What you answer

- `Order::Nothing`: fire nothing.
- `Order::Steer { turn, push, thrust }`: `turn` are the sticks about the ship's `x`, `y`, `z`
  (as `Q`/`E`, `W`/`S`, `A`/`D`), each from -1.0 to 1.0. `push` are the fine thrusters in the port
  axes, together at most 1.0 long. `thrust` is the main engine: it is locked at a port and ignored,
  so leave it at 0.0.

Nothing brakes by itself: a push or a turn goes on until you push the other way.

## Tasks and trial

Every time you save, the game flies your program in five practice approaches, to docks of Harbor 1
and Depot 2, from different places and attitudes. It costs nothing. Three milestones are ticked:

1. **Line up**: the ship faces the port and does not turn.
2. **Holding point**: it stops in front of the port, in the middle (5 to 30 m away).
3. **Dock**: it docks in all five approaches.

If an approach fails, the terminal says why: too fast, off the axis, sliding sideways, tilted,
flew into the station, out of time (15 minutes) or crashed. Only a program that docks in all five
may fly the real ship. There are three hints per milestone; `report!("…", x)` works as in the
chapters.

The trial starts at most 200 m in front of a port, and so does your program in flight: from
further away, or from beside or behind the port, the ship first goes round the station to a point
in front of it and then hands it the controls.

## Flying with it

In [docking mode](../guide/docking.md) press `8` (or the button **PROGRAM**). If the
[bought docking program](../guide/trade.md#programs) is chosen, it flies instead of yours. Any steering key, `H`,
`7` or `8` again gives you the controls back at once. If another dock is chosen, the program heads
for that one: `ship` always describes the dock chosen now, so `ship.pos` then jumps. The program uses the
same thrusters as your keys. Time warp does not change what it does.

A save made while it flies holds what it remembers; after loading it goes on exactly where it was.
If you have changed the program in between, it starts anew with `new()`, and you are told.

## Several files, and your own editor

**+ New file** adds a file beside `docking.rs`, for example `helpers.rs`. Write `mod helpers;` in
`docking.rs` to use it; what is used from outside needs `pub`, and the file starts with
`use crate::*;`. Names are small letters, digits and `_`; up to eight files.

The files on disk are what counts. You may edit them with any editor (**Open externally**); the game
notices within a quarter of a second, and never overwrites text you have not saved in the terminal
without asking. The folder also holds a `Cargo.toml`: open the folder `programme/docking` in an
editor with rust-analyzer and it knows `Ship` and `Order`. The game itself does not use it.

A full restart (menu, or starting the game with `new`) does not delete your files: they move to
`programme/alt-<number>/docking`. Saves do not contain them.
