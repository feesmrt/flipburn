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

/// One rock as the sensors see it, from the ship.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rock {
    /// Where it is, in m.
    pub position: Vector,
    /// How it flies, in m/s.
    pub velocity: Vector,
    /// How far away it is, in m.
    pub distance: f64,
    /// How close it will pass the ship, in m; `None` if it never gets closer.
    pub miss: Option<f64>,
    /// In how many seconds it is closest.
    pub time: f64,
}

/// Speed of a round, in m/s.
pub const SHOT_SPEED: f64 = 1500.0;

/// As in `program.rs`: the count, then nine numbers per rock.
const MAX_ROCKS: usize = 96;
const RECORD: usize = 9;
const BUFFER: usize = 1 + MAX_ROCKS * RECORD;

/// The game writes the rocks into this buffer before every call.
static mut LIST: [f64; BUFFER] = [0.0; BUFFER];

#[unsafe(no_mangle)]
pub extern "C" fn list() -> *mut u8 {
    (&raw mut LIST).cast()
}

fn read_all() -> Vec<Rock> {
    let start = (&raw const LIST).cast::<f64>();
    // Volatile: written from outside, the compiler cannot see that.
    let at = |i: usize| unsafe { std::ptr::read_volatile(start.add(i)) };
    let count = (at(0) as usize).min(MAX_ROCKS);
    (0..count)
        .map(|i| {
            let v = |k: usize| at(1 + i * RECORD + k);
            Rock {
                position: Vector { x: v(0), y: v(1), z: v(2) },
                velocity: Vector { x: v(3), y: v(4), z: v(5) },
                distance: v(6),
                miss: (!v(7).is_nan()).then_some(v(7)),
                time: v(8),
            }
        })
        .collect()
}

#[path = "defence.rs"]
#[forbid(unsafe_code)]
mod program;

#[unsafe(export_name = "on_course")]
pub extern "C" fn e_on_course(_: f64, _: f64, _: f64) -> f64 {
    let f: fn(&Rock) -> bool = program::on_course;
    number_of(f(&read_all()[0]))
}

/// The index in the list, -1 for `None`.
#[unsafe(export_name = "most_urgent")]
pub extern "C" fn e_most_urgent(_: f64, _: f64, _: f64) -> f64 {
    let f: fn(&[Rock]) -> Option<usize> = program::most_urgent;
    f(&read_all()).map_or(-1.0, |i| i as f64)
}

/// One of the three numbers of the point aimed at: 0, 1 or 2.
#[unsafe(export_name = "aim")]
pub extern "C" fn e_aim(part: f64, _: f64, _: f64) -> f64 {
    let f: fn(&Rock) -> Vector = program::aim;
    let point = f(&read_all()[0]);
    [point.x, point.y, point.z][part as usize]
}

#[unsafe(export_name = "fire")]
pub extern "C" fn e_fire(error: f64, _: f64, _: f64) -> f64 {
    let f: fn(&Rock, f64) -> bool = program::fire;
    number_of(f(&read_all()[0], error))
}
