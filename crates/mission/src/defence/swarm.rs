//! When swarms come and what they are made of. Real asteroid fields are almost empty: these are
//! invented.
//!
//! A leg of the autopilot gets its swarms from a seed, at whole ticks within boost and brake, so
//! neither frame rate nor time warp can move them.

use crate::fleet::design;
use lang::t;
use sim::{
    Quat, Vec3,
    debris::{Field, Rng, Size},
};

/// How often swarms come.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Frequency {
    /// Never.
    #[default]
    Off,
    /// One per leg.
    Rare,
    /// Three per leg.
    Often,
}

impl Frequency {
    /// All of them.
    pub const ALL: [Self; 3] = [Self::Off, Self::Rare, Self::Often];

    /// The word in the settings file and in saves.
    pub fn code(self) -> &'static str {
        match self {
            Self::Off => "none",
            Self::Rare => "rare",
            Self::Often => "often",
        }
    }

    /// The frequency of that word.
    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|f| f.code() == code)
    }

    /// The name in the current language.
    pub fn label(self) -> &'static str {
        match self {
            Self::Off => t!("aus", "off"),
            Self::Rare => t!("selten", "rare"),
            Self::Often => t!("oft", "often"),
        }
    }

    /// Swarms per leg.
    pub fn per_leg(self) -> u32 {
        match self {
            Self::Off => 0,
            Self::Rare => 1,
            Self::Often => 3,
        }
    }
}

/// A seed from several numbers, the same everywhere.
pub fn seed(parts: &[u64]) -> u64 {
    parts.iter().fold(0x666c_6970, |seed, &part| Rng(seed ^ part).bits())
}

/// The ticks at which the swarms of a leg are due, in order. `windows` are the stretches with
/// engine as (first tick, end): each swarm gets an equal share of their total.
pub(crate) fn due(seed: u64, frequency: Frequency, windows: [(u64, u64); 2]) -> Vec<u64> {
    let mut rng = Rng(seed);
    let length = |(from, to): (u64, u64)| to.saturating_sub(from);
    let total = length(windows[0]) + length(windows[1]);
    let count = frequency.per_leg();
    if total == 0 || count == 0 {
        return Vec::new();
    }
    (0..count)
        .map(|i| {
            let share = (f64::from(i) + rng.range(0.1, 0.9)) / f64::from(count);
            let into = (share * total as f64) as u64;
            if into < length(windows[0]) {
                windows[0].0 + into
            } else {
                windows[1].0 + into - length(windows[0])
            }
        })
        .collect()
}

/// Share of rocks aimed at the ship.
const AIMED: f64 = 0.6;

/// Puts a new swarm into the field: rocks 6 to 10 km away at 120 to 300 m/s. The aimed ones meet
/// the ship if `thrust` (m/s², ecliptic axes) and `attitude` stay as they are.
pub(crate) fn spawn(field: &mut Field, thrust: Vec3, attitude: Quat) {
    let mut rng = field.rng;
    let reach = design(field.ship).swarm_aim;
    let count = 5 + rng.bits() % 10;
    for i in 0..count {
        let size = match rng.unit() {
            x if x < 0.55 => Size::Small,
            x if x < 0.90 => Size::Medium,
            _ => Size::Large,
        };
        let from = rng.direction();
        let distance = rng.range(6e3, 10e3);
        let speed = rng.range(120.0, 300.0);
        let pos = from * distance;
        // The first one always comes our way.
        let goal = if rng.unit() < AIMED || i == 0 {
            attitude.rotate(Vec3::new(rng.range(-reach, reach), 0.0, 0.0))
        } else {
            let aside = rng.direction();
            let aside = (aside - from * aside.dot(from)).normalize();
            aside * rng.range(250.0, 1200.0)
        };
        let time = distance / speed;
        let vel = (goal - pos) * (1.0 / time) + thrust * (0.5 * time);
        field.add(size, pos, vel);
    }
    // Spin and breaking go on with the same chance.
    field.rng = Rng(rng.bits() ^ field.rng.0);
}

/// Acceleration that a practice swarm pretends the ship has, m/s². It makes the rocks cross, so
/// that a gun has to aim ahead.
pub(crate) const DRILL_THRUST: f64 = 2.0;
/// Rocks of a practice swarm that are on their way: their sizes.
const DRILL_AIMED: [Size; 6] =
    [Size::Medium, Size::Medium, Size::Medium, Size::Small, Size::Small, Size::Small];
/// Arrival of the first one and the time between them, s.
const DRILL_FIRST: f64 = 20.0;
const DRILL_STEP: f64 = 7.0;
/// Times at which the rocks that fly past are closest, s: earlier than the others, so that
/// whoever takes them for the most urgent ones is wrong.
const DRILL_PASSING: [f64; 3] = [14.0, 24.0, 33.0];

/// The thrust a practice swarm of this seed pretends, ecliptic axes.
pub(crate) fn drill_thrust(seed: u64) -> Vec3 {
    Rng(seed ^ 0x7468_7275_7374).direction() * DRILL_THRUST
}

/// A practice swarm: a few rocks that will strike, one after the other, and some that fly past,
/// in a random order. They cross the view as if the ship accelerated with `thrust`.
pub(crate) fn spawn_drill(field: &mut Field, thrust: Vec3) {
    let mut rng = field.rng;
    let across = thrust.normalize();
    let mut rocks: Vec<(Size, Vec3, Vec3)> = Vec::new();
    // Where a rock comes from: more from the side than along the pretended thrust.
    let from = |rng: &mut Rng| loop {
        let d = rng.direction();
        if d.dot(across).abs() < 0.6 {
            break d;
        }
    };
    let mut places: [usize; DRILL_AIMED.len()] = std::array::from_fn(|i| i);
    shuffle(&mut places, &mut rng);
    for (&place, &size) in places.iter().zip(&DRILL_AIMED) {
        let time = DRILL_FIRST + DRILL_STEP * place as f64 + rng.range(-1.5, 1.5);
        let pos = from(&mut rng) * (rng.range(90.0, 130.0) * time);
        let goal = rng.direction() * rng.range(0.0, 4.0);
        let vel = (goal - pos) * (1.0 / time) + thrust * (0.5 * time);
        rocks.push((size, pos, vel));
    }
    for (i, &time) in DRILL_PASSING.iter().enumerate() {
        let size = if i == 1 { Size::Medium } else { Size::Small };
        let (pos, vel) = loop {
            let side = from(&mut rng);
            let pos = side * (rng.range(90.0, 130.0) * time);
            let aside = rng.direction();
            let aside = (aside - side * aside.dot(side)).normalize();
            let goal = aside * rng.range(300.0, 900.0);
            let vel = (goal - pos) * (1.0 / time) + thrust * (0.5 * time);
            let (miss, _) = super::fire::closest(pos, vel, thrust);
            if miss.is_some_and(|m| m > 200.0) {
                break (pos, vel);
            }
        };
        rocks.push((size, pos, vel));
    }
    shuffle(&mut rocks, &mut rng);
    for (size, pos, vel) in rocks {
        field.add(size, pos, vel);
    }
    field.rng = Rng(rng.bits() ^ field.rng.0);
}

/// Fisher and Yates.
fn shuffle<T>(items: &mut [T], rng: &mut Rng) {
    for i in (1..items.len()).rev() {
        items.swap(i, (rng.bits() % (i as u64 + 1)) as usize);
    }
}
