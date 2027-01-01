// Project: your trade captain (optional).
//
// Your captain runs a trade route: dock, sell, buy,
// fly there, dock, come back. It does not press keys
// but gives goals: you answer with an Order and the
// ship carries it out. Shift+H gives it the ship once
// it passes its trial (save: Cmd+S).
//
// Like the docking program it keeps what is in
// Captain from one call to the next.
//
// ship.docked     Some(Place::Harbor1) or None
// ship.money      your money in Cr
// ship.hold       tonnes that fit in the hold
// ship.cargo(g)   tonnes of g on board
// ship.price(g)   prices here: buy, sell, stock, wanted
// ship.last       what became of your last order:
//                 Running, Done, Refused(why)
//
// Order::Wait, FlyTo(place), Dock, Undock, Refuel,
// Order::Buy(Good::Food, 5), Order::Sell(good, 5)
//
// Tasks:
//   1. Buy something at the dock.
//   2. Fly to another station and dock.
//   3. Sell, fly back and dock again.

use crate::*;

// What are you doing?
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
