# Your trade captain

The second [program that remembers](docking-program.md): a captain that runs a trade route while
you do something else. It is optional, like the docking program, and nothing depends on it.

Open the terminal (`.`), press **Projects** and then **Captain >**. The first time this creates
`programme/captain/captain.rs` with a template that compiles and does nothing.

## Goals, not keys

```rust
use crate::*;

enum Task {
    Trade,
    Fly,
    Dock,
}

pub struct Captain {
    task: Task,
}

impl Captain {
    pub fn new() -> Self {
        Self { task: Task::Trade }
    }

    pub fn step(&mut self, ship: &Ship) -> Order {
        match self.task {
            Task::Trade => Order::Wait,
            Task::Fly => Order::Wait,
            Task::Dock => Order::Wait,
        }
    }
}
```

The captain does not press keys. It answers with a goal, and the ship carries it out with the same
means you have.

| Order | what the ship does |
|---|---|
| `Order::Wait` | nothing new; what is under way goes on |
| `Order::FlyTo(Place::Depot2)` | the autopilot flies there (emergency or bought one) and holds 3 km beside the station |
| `Order::Dock` | flies round the station to a port and docks; needs a docking program |
| `Order::Undock` | leaves the port |
| `Order::Buy(Good::Food, 5)` | buys up to 5 t, as far as money, hold and stock go |
| `Order::Sell(Good::Food, 5)` | sells up to 5 t, as far as the cargo and the station go |
| `Order::Refuel` | fills the tank, as far as the money goes |

The places are `Harbor1`, `Depot2`, `CeresPort` and `VestaPost`; the goods are `Ice`, `Food`,
`Ore`, `Platinum`, `Parts` and `Medicine`.

**Docking** takes the bought [docking program](../guide/trade.md#programs) or your own, once it
has passed its trial. The ship first goes round the station to a point in front of a free port.
Without either, `Dock` is refused with `Why::NoDockingProgram`: dock by hand, and the captain goes
on once you are docked. Steering does not stop it while it waits for that.

## What you are told

| value | meaning |
|---|---|
| `ship.docked`, `ship.near` | the station you are docked at, the one within 5 km |
| `ship.money`, `ship.debt` | money you can spend and debt, Cr |
| `ship.hold`, `ship.cargo(good)`, `ship.load()` | room and cargo, t |
| `ship.price(good)` | prices at this dock: `buy`, `sell`, `stock`, `wanted`; `None` if not docked |
| `ship.seen(place, good)` | prices seen there before: `buy`, `sell`, `days_ago` |
| `ship.distance(place)` | km |
| `ship.fuel`, `ship.tank`, `ship.hull` | propellant and a full tank in t, hull in % |
| `ship.day`, `ship.time` | date in days since 2000, seconds since the captain started |
| `ship.can_dock` | a docking program can take the ship in |
| `ship.last` | what became of your last order: `Nothing`, `Running`, `Done`, `Refused(why)` |

The captain knows what the trade page shows, and no more.

## When it is asked

When an order ends, and otherwise about every minute of flight time, or every ten minutes while
flying. That is why a captain must never wait in a loop: keep in `self` what you are doing and
answer at once. The same order given again changes nothing; another one replaces it. Time warp does
not change anything the captain does.

## Tasks and trial

Every time you save, the game runs one round trip with your captain in a copy of the world: docked
at Harbor 1, with the same money and a bought docking program. It costs nothing. Three milestones
are ticked:

1. **Buy** something at the dock.
2. **Fly there**: dock at another station.
3. **The round**: dock at Harbor 1 again.

The captain need not earn; the terminal tells you what the round made or lost. The round ends at
the dock, so the cargo you brought home counts with what Harbor 1 pays for it (cargo aboard
included). It fails if the program crashes, gets nowhere (ten refusals in a row, two flights for
which there is no way, three days without flying, more than six flights or 60 days) or runs out of
propellant. Only a captain that passes may run the real ship.

## Running it

`Shift`+`H` or the button **Start captain** gives it the ship, also in the map and while the map
saves power. The line *Captain: to Depot 2, 3 d 4 h* shows what it does, and below the code you
find what it has dealt.

You stay in charge. A steering key, `Enter`, a docking or pointing key or a deal of your own stops
it with a message; the same key starts it again. It stops by itself when the hull falls below half
or an order is refused ten times in a row. In a swarm the captain's clock goes on. It does not
switch the automatic defence on: without it (`Shift`+`P`) you have to shoot yourself, or the swarm
may take the ship.

Time warp stays yours. It falls near stations, and while the captain is in charge it goes back to
the step you chose. Choose it while flying: at a dock the highest is 100x.

The captain's memory and log are saved; after loading it goes on exactly where it was. If you
have changed the program in between, it starts anew with `new()`, and you are told. Returning to
the last dock after a crash leaves the captain off.

Files, several modules and your own editor work as for the
[docking program](docking-program.md#several-files-and-your-own-editor).
