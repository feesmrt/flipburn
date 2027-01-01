// Your own autopilot. It flies the ship from beside one station to beside another.
//
// The ship calls step, and your answer says how long it holds: from one second to one hour. Then
// you are asked again. What you can know is in `ship`:
//
//   ship.pos          where the ship is, seen from the destination (m)
//   ship.velocity     how it moves relative to the destination (m/s)
//   ship.distance     distance to the destination (m)
//   ship.speed        speed relative to the destination (m/s)
//   ship.max_g        the strongest thrust of the ship (g)
//   ship.turn_seconds how long a turn takes (s)
//   ship.obstacle     a planet or moon in the way, if there is one
//
// You can order:
//
//   Order::Burn { along: direction, g: 0.3, seconds: 60.0 }   turn the nose and push
//   Order::Coast { seconds: 60.0 }                            let it coast
//   Order::Arrived                                            at rest beside the station
//
// Everything else is in api.rs and in the book under "Your autopilot".

use crate::*;

/// What your autopilot is doing.
enum Task {
    /// Nothing: the ship coasts.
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
            Task::Wait => {
                let km = ship.distance / 1000.0;
                report!("{km:.0} km to the destination.");
                Order::Coast { seconds: LONGEST }
            }
        }
    }
}
