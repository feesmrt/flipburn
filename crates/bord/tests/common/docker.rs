use crate::*;

enum Task {
    Align,
    Hold,
    Push,
}

pub struct DockingPilot {
    task: Task,
}

/// A stick that changes the rate by half of what is missing in one step.
fn stick(ship: &Ship, turn: f64, rate: f64) -> f64 {
    let want = (turn * 0.3).clamp(-0.8, 0.8);
    (0.5 * (want - rate) / (ship.turn_accel * STEP)).clamp(-1.0, 1.0)
}

/// The same for a thruster.
fn thrust(ship: &Ship, want: f64, speed: f64) -> f64 {
    (0.5 * (want - speed) / (ship.push_accel * STEP)).clamp(-1.0, 1.0)
}

fn push(ship: &Ship, offset: f64, speed: f64) -> f64 {
    thrust(ship, (-0.05 * offset).clamp(-1.0, 1.0), speed)
}

impl DockingPilot {
    pub fn new() -> Self {
        Self { task: Task::Align }
    }

    pub fn step(&mut self, ship: &Ship) -> Order {
        let turn = [
            stick(ship, ship.turn.x, ship.rates.x),
            stick(ship, ship.turn.y, ship.rates.y),
            stick(ship, ship.turn.z, ship.rates.z),
        ];
        let lined = ship.angle < 2.0 && ship.rates.length() < 0.2;
        let middle = ship.pos.x.abs() < 0.2 && ship.pos.z.abs() < 0.2;
        let x = push(ship, ship.pos.x, ship.velocity.x);
        let z = push(ship, ship.pos.z, ship.velocity.z);
        let y = match self.task {
            Task::Align => {
                if lined {
                    self.task = Task::Hold;
                }
                push(ship, 0.0, ship.velocity.y)
            }
            Task::Hold => {
                let slow = ship.velocity.length() < 0.1;
                if lined && middle && (ship.pos.y - 20.0).abs() < 1.0 && slow {
                    self.task = Task::Push;
                }
                push(ship, ship.pos.y - 20.0, ship.velocity.y)
            }
            Task::Push => {
                if ship.bumped.is_some() || (ship.pos.y < 3.0 && !middle) {
                    self.task = Task::Hold;
                }
                let want = -(0.05 * ship.pos.y).clamp(0.1, 0.2);
                thrust(ship, want, ship.velocity.y)
            }
        };
        Order::Steer { turn, push: [x, y, z], thrust: 0.0 }
    }
}
