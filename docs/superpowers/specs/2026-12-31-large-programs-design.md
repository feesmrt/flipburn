# Programs that remember

Step 7 of the living system. From the user: write complex programs that fly alone, dock, load, fly
back; also an own docking program and an own autopilot; always optional. Details marked (call) were decided by the main session.

## Decided by the user (2027-01-01)
1. One call per step with a state of the player's own (`enum`, `match`), not an endless `main`.
2. Order: docking program first, then the trade captain, then the own autopilot.
3. Programs may buy, sell and refuel by themselves.
4. Written both inside the game (terminal with several files) and in the player's own editor: the
   files on disk are the truth, and a change from outside is noticed and loaded.

## What changes
Until now every call starts with the same memory. A larger program needs a state: what am I doing,
which station is next.

## Approaches
- **One endless `main` with waiting calls:** reads naturally (`ship.fly_to(...)`), but WebAssembly
  must be paused in the middle, saving a paused program is hard, and an endless loop hangs.
- **One call per step with a state of the player's own (chosen by the user):** the program is a struct with
  `fn step(&mut self, ship: &Ship) -> Order`, called eight times per second of flight time. State
  machines (`enum Task`) are at the heart of Rust, everything stays reproducible, and the state is
  the memory of the program and can be saved as it is.

## The interface
```rust
pub struct Captain { task: Task, /* whatever the player wants */ }

impl Captain {
    pub fn new() -> Self
    pub fn step(&mut self, ship: &Ship) -> Order
}

pub enum Order {
    Nothing,
    FlyTo(Place), Dock, Undock,             // built-in or bought helpers
    Buy(Good, u32), Sell(Good, u32), Refuel,
    Steer { turn: [f64; 3], push: [f64; 3], thrust: f64 }, // everything oneself
}
```
- `Ship` tells position, speed and attitude relative to the destination and the port, tank, hold,
  money, prices, date, and what the last order led to.
- Orders of the high kind need the matching helper (emergency autopilot, bought or own programs), so
  buying and writing fit together; `Steer` needs nothing.
- Several files become possible: the terminal gets a "Projects" tab with a new-file button.

## Way there
1. **Docking program** (`Steer` only, near a port): the first own program with a state.
2. **Trade captain** with high orders: a route that runs alone, also in the saving map.
3. **Own autopilot:** flip and burn with `Steer`; the limit of the emergency autopilot does not apply.
Each with a template, a trial that costs nothing, and tips; none is required.

## Saving
The memory of the WebAssembly module (its used part, compressed) goes into the save with a
fingerprint of the program; if the program has changed, it starts with `new()` and is told so.

## Done when
A template captain trades between two stations for a month of flight time in the saving map without
the player, with the same result at every frame rate and after saving and loading in between.

## The trade captain in detail (calls of the main session, 2027-01-02)
- **A project of its own** beside the docking program: `programme/captain/captain.rs`, same kind of
  struct with `new()` and `step`, same files, editor, limits, saving and fingerprint.
- **Orders are goals, not keys:** `FlyTo(Place)`, `Dock`, `Undock`, `Buy(Good, tonnes)`,
  `Sell(Good, tonnes)`, `Refuel`, `Wait`. Giving the same order again while it runs changes nothing.
  `ship.last` says how the last one ended (`Running`, `Done`, `Refused(Why)`), so a program never
  has to guess.
- **Helpers:** `FlyTo` uses the emergency or bought autopilot with its limit. `Dock` needs the own
  docking program that passed its trial, or a bought one: `Program::Docking`, 35,000 Cr, a new
  ready-made program. Without either, `Dock` is refused with that reason and the player docks by
  hand; the captain goes on once the ship is docked. So a captain is useful from the first day.
- **The approach** is the helper's matter: from wherever the autopilot leaves the ship it goes round
  the station to a point in front of the port before a docking program takes over.
- **Prices:** the program sees those of this dock and the ones last seen elsewhere with their date,
  exactly what the trade page shows, no more.
- **Money is real:** there is a trial in a copy of the world that costs nothing (one round trip, up
  to 60 days, quick), but it need not earn: a loss is shown, not forbidden. It fails only if the
  program crashes, gets stuck or runs out of propellant.
- **The player is the captain's superior:** any steering key, `Enter` or the trade page's own deals
  stop or pause it with a message; the same key starts it again. It never buys programs.
- **Time warp stays the player's.** It falls as always near stations; while a captain is in charge it
  goes back to the chosen step afterwards. The result must not depend on it.
- **Trouble:** in a swarm the automatic defence does its work and the captain's clock simply goes on;
  hull below 50 % or an order refused ten times in a row stops it with a message.
- **Seen from outside:** one line in the display and on the map, "Captain: to Depot 2, 3 d 4 h",
  and a short log of its deals in the terminal.
