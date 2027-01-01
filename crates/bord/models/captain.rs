// A model captain: Harbor 1 to Depot 2 and back, food out and platinum home.
use crate::*;

enum Task {
    Sell,
    Refuel,
    Buy,
    Fly,
    Dock,
}

pub struct Captain {
    task: Task,
    to: Place,
}

impl Captain {
    pub fn new() -> Self {
        Self { task: Task::Sell, to: Place::Depot2 }
    }

    pub fn step(&mut self, ship: &Ship) -> Order {
        // While something is under way, leave it.
        if ship.last == Last::Running {
            return Order::Wait;
        }
        match self.task {
            Task::Sell => {
                for good in Good::ALL {
                    let wanted = ship.price(good).map_or(0, |p| p.wanted);
                    if ship.cargo(good) > 0 && wanted > 0 {
                        return Order::Sell(good, ship.cargo(good));
                    }
                }
                self.task = Task::Refuel;
                Order::Wait
            }
            Task::Refuel => {
                self.task = Task::Buy;
                Order::Refuel
            }
            Task::Buy => {
                self.task = Task::Fly;
                let good = match ship.docked {
                    Some(Place::Harbor1) => Good::Food,
                    _ => Good::Platinum,
                };
                Order::Buy(good, ship.hold)
            }
            Task::Fly => {
                if ship.near == Some(self.to) {
                    self.task = Task::Dock;
                    Order::Dock
                } else {
                    Order::FlyTo(self.to)
                }
            }
            Task::Dock => {
                if ship.docked == Some(self.to) {
                    self.to = if self.to == Place::Depot2 { Place::Harbor1 } else { Place::Depot2 };
                    self.task = Task::Sell;
                    Order::Wait
                } else {
                    Order::Dock
                }
            }
        }
    }
}
