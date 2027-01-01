// What your autopilot is told and what it may order. The game compiles this file in front of your
// program, and writes it into the project folder for rust-analyzer.
//
// Growth rule: `Order` may get new cases and `Ship` new values; nothing is renamed or removed, so
// programs written today go on working.
//
// The axes of all vectors are fixed in the sky: x towards the March equinox, z towards the north
// of the Earth's orbit, y at right angles to both. They never turn with the ship or a station.

/// One g in m/s².
pub const G: f64 = 9.80665;
/// You have arrived at most this far from the destination, m ...
pub const ARRIVE_DISTANCE: f64 = 2000.0;
/// ... and slower than this relative to it, m/s.
pub const ARRIVE_SPEED: f64 = 5.0;
/// Shortest time an order holds, seconds of flight time.
pub const SHORTEST: f64 = 1.0;
/// Longest time an order holds, seconds of flight time.
pub const LONGEST: f64 = 3600.0;

/// A place, a speed or a direction in space: three numbers.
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

    /// The same direction with the length 1.0; the zero arrow stays as it is.
    pub fn normalized(self) -> Vector {
        let length = self.length();
        if length > 0.0 { self * (1.0 / length) } else { self }
    }

    /// How much two arrows point the same way: the sum of the products.
    pub fn dot(self, other: Vector) -> f64 {
        self.x * other.x + self.y * other.y + self.z * other.z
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

impl std::ops::Neg for Vector {
    type Output = Vector;
    fn neg(self) -> Vector {
        self * -1.0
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

/// A body in the way: the straight line to the destination passes it too closely, or the ship is
/// moving towards it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Obstacle {
    /// Its centre seen from the destination, m, like `Ship::pos`.
    pub pos: Vector,
    /// Its velocity relative to the destination, m/s, like `Ship::velocity`.
    pub velocity: Vector,
    /// Its radius, m.
    pub radius: f64,
}

/// What the ship knows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ship {
    /// Where the ship is, seen from the destination (the place beside the station), m.
    pub pos: Vector,
    /// Its velocity relative to the destination, m/s.
    pub velocity: Vector,
    /// The length of `pos`, m.
    pub distance: f64,
    /// The length of `velocity`, m/s.
    pub speed: f64,
    /// The most thrust of the ship, g.
    pub max_g: f64,
    /// Propellant, t.
    pub fuel: f64,
    /// Speed the propellant is still good for, m/s.
    pub delta_v: f64,
    /// Time the ship needs to turn round, s.
    pub turn_seconds: f64,
    /// Gravity at the ship, m/s².
    pub gravity: Vector,
    /// Gravity at the destination, m/s². The station falls with it.
    pub gravity_there: Vector,
    /// The nearest body in the way, if there is one.
    pub obstacle: Option<Obstacle>,
    /// The order that has just ended.
    pub last: Option<Order>,
    /// Seconds of flight time since the program started.
    pub time: f64,
}

/// What the program answers. It is asked again when the time of the order is over.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Order {
    /// Turn the nose to `along`, then thrust with `g` for the rest of `seconds`.
    Burn {
        /// A direction; only where it points counts, not how long it is.
        along: Vector,
        /// Thrust in g, at most `Ship::max_g`.
        g: f64,
        /// How long the order holds, from SHORTEST to LONGEST.
        seconds: f64,
    },
    /// Engine off.
    Coast {
        /// How long the order holds, from SHORTEST to LONGEST.
        seconds: f64,
    },
    /// The ship is at rest at the destination. If that is not so, the program has failed.
    Arrived,
}
