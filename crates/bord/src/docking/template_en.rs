// Project: your own docking program (optional).
//
// Eight times a second the ship asks your program:
// "What shall I do?" You answer with an Order.
// In docking mode the key 8 gives it the controls,
// once it passes its trial (save: Cmd+S).
//
// Unlike in the chapters, your program keeps what is
// in DockingPilot from one call to the next.
//
// ship.pos       where the hatch is, seen from the
//                port, in m. pos.y is the distance
//                in front of it.
// ship.velocity  how fast it moves, in m/s
// ship.turn      how far the ship still has to turn,
//                degrees; ship.rates: how fast it
//                turns, degrees per second
// Order::Steer { turn, push, thrust }
//                turn: rotating, push: thrusters,
//                each -1.0 to 1.0; thrust stays 0.0.
//
// Tasks:
//   1. Line up: turn the ship until it fits.
//   2. Holding point: stop 20 m in front of the port.
//   3. Dock: slowly in, at most 0.3 m/s.

use crate::*;

// What are you doing right now?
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
