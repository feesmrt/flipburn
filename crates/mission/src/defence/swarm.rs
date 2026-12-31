//! When swarms come and what they are made of. Real asteroid fields are almost empty: these are
//! invented.
//!
//! A leg of the autopilot gets its swarms from a seed, at whole ticks within boost and brake, so
//! neither frame rate nor time warp can move them.

use crate::fleet::design;
use lang::t;
use sim::{
    Quat, Vec3,
    attitude::NOSE,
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

/// Share of rocks that meet the ship if it goes on as it is.
const ON_PATH: f64 = 0.45;
/// Share of rocks that meet it if it switches its engine off (or on): whoever evades like that
/// flies into them instead.
const BESIDE: f64 = 0.25;
/// Half the opening angle of the stream, as the largest sideways part of a direction.
const WIDTH: f64 = 0.45;
/// Acceleration that evading by switching the engine on is judged with, m/s².
const EVASION: f64 = 3.0;

/// What the ship accelerates with (m/s², ecliptic axes) once it has switched its engine off, or on
/// if it is off.
pub(crate) fn switched(thrust: Vec3, attitude: Quat) -> Vec3 {
    if thrust.length() > 0.05 { Vec3::ZERO } else { attitude.rotate(NOSE) * EVASION }
}

/// Ticks after the alarm at which the waves of a stream come.
const WAVES: [u64; 3] = [0, 9 * 64, 18 * 64];

/// What is still to come of a swarm: a wide stream of rocks from one side. It arrives in waves, and
/// each wave meets the course the ship is on when the wave comes into sight. So evading helps
/// against the rocks that are there already, not against the whole stream.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Stream {
    /// Where the rocks come from, unit vector, ecliptic axes.
    pub source: Vec3,
    /// Ticks of the waves still to come, in order.
    pub waves: Vec<u64>,
    /// Its own chance: what the guns do meanwhile does not matter.
    pub rng: Rng,
}

impl Stream {
    /// A stream that begins at `tick`.
    pub fn new(seed: u64, tick: u64) -> Self {
        let mut rng = Rng(seed);
        let source = rng.direction();
        Self { source, waves: WAVES.map(|t| tick + t).to_vec(), rng }
    }

    /// Puts the waves due at `tick` into the field; `true` if one came. `thrust` (m/s²,
    /// ecliptic axes) and `attitude` are those of the ship now.
    pub fn advance(&mut self, field: &mut Field, tick: u64, thrust: Vec3, attitude: Quat) -> bool {
        let due = self.waves.iter().take_while(|&&t| t <= tick).count();
        for _ in self.waves.drain(..due) {
            wave(field, &mut self.rng, self.source, thrust, attitude);
        }
        due > 0
    }
}

/// One wave: rocks 6 to 10 km away at 150 to 300 m/s. Some meet the ship if `thrust` and
/// `attitude` stay as they are, some if the engine is switched, the others pass by.
fn wave(field: &mut Field, rng: &mut Rng, source: Vec3, thrust: Vec3, attitude: Quat) {
    let reach = design(field.ship).swarm_aim;
    let evading = switched(thrust, attitude);
    let count = 3 + rng.bits() % 2;
    for i in 0..count {
        let size = match rng.unit() {
            x if x < 0.55 => Size::Small,
            x if x < 0.90 => Size::Medium,
            _ => Size::Large,
        };
        let from = (source + rng.direction() * (WIDTH * rng.unit())).normalize();
        let distance = rng.range(6e3, 10e3);
        let speed = rng.range(150.0, 300.0);
        let pos = from * distance;
        // The first one always comes our way.
        let fate = if i == 0 { 0.0 } else { rng.unit() };
        let mut hull = || attitude.rotate(Vec3::new(rng.range(-reach, reach), 0.0, 0.0));
        let (goal, along) = if fate < ON_PATH {
            (hull(), thrust)
        } else if fate < ON_PATH + BESIDE {
            (hull(), evading)
        } else {
            let aside = rng.direction();
            let aside = (aside - from * aside.dot(from)).normalize();
            (aside * rng.range(250.0, 1200.0), thrust)
        };
        let time = distance / speed;
        let vel = (goal - pos) * (1.0 / time) + along * (0.5 * time);
        field.add(size, pos, vel);
    }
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
