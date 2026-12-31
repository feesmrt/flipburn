//! When swarms come and what they are made of. Real asteroid fields are almost empty: these are
//! invented.
//!
//! A leg of the autopilot gets its swarms from a seed, at whole ticks within boost and brake, so
//! neither frame rate nor time warp can move them.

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
            Self::Off => t!("keine", "none"),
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
/// the ship if `thrust` (m/s², ecliptic axes) and `attitude` stay as they are. `gentle`: the
/// practice swarms of the learning mode, fewer, slower and without large rocks.
pub(crate) fn spawn(field: &mut Field, thrust: Vec3, attitude: Quat, gentle: bool) {
    let mut rng = field.rng;
    let count = if gentle { 4 + rng.bits() % 3 } else { 5 + rng.bits() % 10 };
    for i in 0..count {
        let size = match rng.unit() {
            x if x < 0.55 => Size::Small,
            x if x < 0.90 || gentle => Size::Medium,
            _ => Size::Large,
        };
        let from = rng.direction();
        let distance = rng.range(6e3, 10e3);
        let speed = if gentle { rng.range(90.0, 150.0) } else { rng.range(120.0, 300.0) };
        let pos = from * distance;
        // The first one always comes our way.
        let goal = if rng.unit() < AIMED || i == 0 {
            attitude.rotate(Vec3::new(rng.range(-40.0, 40.0), 0.0, 0.0))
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
