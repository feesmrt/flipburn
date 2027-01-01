// What the docking program is told and what it may order. The game compiles this file in front of
// the player's program, and writes it into the project folder for rust-analyzer.
//
// Growth rule: `Order` may get new cases and `Ship` new values; nothing is renamed or removed, so
// programs written today go on working.

/// Fastest closing speed with which the clamps catch, m/s.
pub const MAX_CLOSING: f64 = 0.3;
/// Largest distance from the middle of the port with which the clamps catch, m.
pub const MAX_ASIDE: f64 = 0.5;
/// Fastest sideways speed with which the clamps catch, m/s.
pub const MAX_DRIFT: f64 = 0.1;
/// Largest angle to the docked attitude with which the clamps catch, degrees.
pub const MAX_ANGLE: f64 = 5.0;
/// Seconds of flight time between two calls of `step`.
pub const STEP: f64 = 0.125;

/// A place or a direction in space: three numbers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vector {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl Vector {
    /// How long the arrow is.
    pub fn length(self) -> f64 {
        (self.x * self.x + self.y * self.y + self.z * self.z).sqrt()
    }
}

impl std::ops::Add for Vector {
    type Output = Vector;
    fn add(self, other: Vector) -> Vector {
        Vector { x: self.x + other.x, y: self.y + other.y, z: self.z + other.z }
    }
}

impl std::ops::Sub for Vector {
    type Output = Vector;
    fn sub(self, other: Vector) -> Vector {
        Vector { x: self.x - other.x, y: self.y - other.y, z: self.z - other.z }
    }
}

impl std::ops::Mul<f64> for Vector {
    type Output = Vector;
    fn mul(self, factor: f64) -> Vector {
        Vector { x: self.x * factor, y: self.y * factor, z: self.z * factor }
    }
}

impl std::ops::Mul<Vector> for f64 {
    type Output = Vector;
    fn mul(self, vector: Vector) -> Vector {
        vector * self
    }
}

/// Why the clamps did not catch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    /// Closing too fast.
    Fast,
    /// Too far beside the middle.
    Aside,
    /// Sliding sideways.
    Drift,
    /// Tilted.
    Tilted,
}

/// What the ship knows. Positions and speeds are in the port axes: x to where the nose points when
/// docked, y out of the port towards you, z up. Turning is in the ship axes: x nose, y away from
/// the hatch, z up. Lined up, both are the same.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ship {
    /// The hatch relative to the port, m. `pos.y` is the distance in front of it.
    pub pos: Vector,
    /// Velocity of the hatch relative to the port, m/s.
    pub velocity: Vector,
    /// How far the ship still has to turn about each axis, degrees.
    pub turn: Vector,
    /// How fast it turns about each axis, degrees per second.
    pub rates: Vector,
    /// How far it still has to turn altogether, degrees.
    pub angle: f64,
    /// Acceleration of a push of 1.0, m/s². Small ships push harder than large ones.
    pub push_accel: f64,
    /// How fast a stick of 1.0 changes a rotation rate, degrees per second².
    pub turn_accel: f64,
    /// Why the clamps did not catch the last time the hatch touched the port.
    pub bumped: Option<Fault>,
    /// Seconds since the program started.
    pub time: f64,
}

/// What the program answers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Order {
    /// Fire nothing.
    Nothing,
    /// Fire the thrusters.
    Steer {
        /// Turning about the ship axes x, y, z: each -1.0 to 1.0, like the keys Q/E, W/S, A/D.
        turn: [f64; 3],
        /// Fine thrusters in the port axes x, y, z: length at most 1.0.
        push: [f64; 3],
        /// Main engine. It is locked while docking; leave it at 0.0.
        thrust: f64,
    },
}
