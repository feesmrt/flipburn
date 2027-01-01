// The model solution of the autopilot: flip and burn, steered by what is still missing.

use crate::*;

/// Thrust used, g: more is faster and costs far more propellant.
const CRUISE: f64 = 0.1;

pub struct Autopilot {
    /// How hard the ship brakes, m/s², chosen at the start of the flight.
    brake: Option<f64>,
}

impl Autopilot {
    pub fn new() -> Self {
        Autopilot { brake: None }
    }

    pub fn step(&mut self, ship: &Ship) -> Order {
        if ship.distance < ARRIVE_DISTANCE && ship.speed < ARRIVE_SPEED {
            return Order::Arrived;
        }
        // Brake with half the thrust: that leaves room to turn. A small tank takes less: the
        // whole flight may cost no more than it holds.
        let a = *self.brake.get_or_insert_with(|| {
            let affordable = (0.4 * ship.delta_v).powi(2) / ship.distance;
            (0.5 * CRUISE * G).min(affordable)
        });
        let most = (2.0 * a / G).min(ship.max_g);
        // Short orders close to the destination, long ones far away; never shorter than it
        // takes to turn the nose.
        let seconds = (ship.distance / ship.speed.max(50.0) / 20.0)
            .clamp(2.0 * ship.turn_seconds, 600.0);
        // The speed to have where the ship will be when the order ends.
        let ahead = ship.pos + ship.velocity * seconds;
        let fast = (2.0 * a * ahead.length()).sqrt().min(ahead.length() / 400.0 + 1.0);
        // Flying towards a body? Then first push sideways, away from it, as hard as needed.
        if let Some(escape) = ship.obstacle.and_then(|body| escape(ship, body)) {
            return escape;
        }
        // Where to: straight to the destination, or past what is in the way.
        let mut to = -ahead;
        if let Some(body) = ship.obstacle {
            let way = (-ship.pos).normalized();
            let centre = body.pos - ship.pos; // from the ship to the body
            let side = way * centre.dot(way) - centre; // from the body to the way
            to = centre + side.normalized() * (3.0 * body.radius);
        }
        let error = to.normalized() * fast - ship.velocity;
        let g = (error.length() / seconds / G).min(most);
        Order::Burn { along: error, g, seconds }
    }
}

/// A push away from a body the ship would hit if it went on like this.
fn escape(ship: &Ship, body: Obstacle) -> Option<Order> {
    // The ship seen from the body, and how it moves past it.
    let from = ship.pos - body.pos;
    let velocity = ship.velocity - body.velocity;
    let time = -from.dot(velocity) / velocity.dot(velocity).max(1.0);
    // Where it will be closest to the middle of the body.
    let miss = from + velocity * time;
    let wanted = 2.5 * body.radius;
    if time <= 0.0 || miss.length() >= wanted {
        return None;
    }
    // Straight at the middle there is no side yet: then away from it.
    let along = if miss.length() > 1.0 { miss } else { from };
    // Twice what would just do, since the nose has to turn first.
    let g = (4.0 * (wanted - miss.length()) / (time * time) / G).clamp(0.05, ship.max_g);
    let seconds = (time / 20.0).clamp(2.0 * ship.turn_seconds, 120.0);
    Some(Order::Burn { along, g, seconds })
}
