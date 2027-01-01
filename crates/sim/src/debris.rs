//! Loose rock and the rounds fired at it, close to the ship.
//!
//! Positions and velocities are **relative to the ship** in ecliptic axes (m, m/s). Everything
//! moves once per tick of 1/64 s ([`Field::step`]). The ship's own thrust in that tick shifts all
//! of them the same way, so cutting the engine or thrusting sideways makes a rock miss.
//! Differences of gravity are left out: a swarm lasts about a minute and spans a few kilometres.
//!
//! All hits are swept, so nothing tunnels through: a round strikes a rock if their straight paths
//! through the tick come closer than the rock's radius, and a rock strikes the ship if its path in
//! the body frame touches the shapes of the ship's [`crate::hull::Hull`]. A rock that has taken enough rounds
//! breaks: a large one into three medium ones, a medium one into two small ones, a small one into
//! dust.
//!
//! The only chance is a small generator of its own ([`Rng`]), used in the order of the events, so
//! the result depends on the sequence of ticks alone.

use crate::{Quat, Vec3, clock::TICKS_PER_SECOND, fleet::ShipId};
use std::f64::consts::TAU;

/// Length of one tick, s.
pub const TICK: f64 = 1.0 / TICKS_PER_SECOND as f64;
/// Most rocks at once; what breaks beyond that is dust.
pub const MAX_ROCKS: usize = 96;
/// Most rounds in flight at once.
pub const MAX_ROUNDS: usize = 512;
/// A round is gone after this many ticks (2.25 s, about 3.4 km).
pub const ROUND_LIFE: u32 = 144;
/// Events kept for drawing until they are taken; older ones are dropped.
const MAX_EVENTS: usize = 256;
/// Fragments leave the broken rock with this much speed, m/s: least and most.
const SCATTER: (f64, f64) = (6.0, 22.0);

/// A small seeded generator (SplitMix64). Good enough for scattering rocks, the same everywhere.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rng(pub u64);

impl Rng {
    /// The next 64 bits.
    pub fn bits(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Evenly from 0 to 1, without 1.
    pub fn unit(&mut self) -> f64 {
        (self.bits() >> 11) as f64 / (1u64 << 53) as f64
    }

    /// Evenly from `low` to `high`.
    pub fn range(&mut self, low: f64, high: f64) -> f64 {
        low + (high - low) * self.unit()
    }

    /// A direction, evenly over the sphere.
    pub fn direction(&mut self) -> Vec3 {
        let z = self.range(-1.0, 1.0);
        let (s, c) = self.range(0.0, TAU).sin_cos();
        let r = (1.0 - z * z).max(0.0).sqrt();
        Vec3::new(r * c, r * s, z)
    }
}

/// The three sizes of rock.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Size {
    /// Breaks into dust.
    Small,
    /// Breaks into two small ones.
    Medium,
    /// Breaks into three medium ones.
    Large,
}

impl Size {
    /// All sizes, smallest first.
    pub const ALL: [Self; 3] = [Self::Small, Self::Medium, Self::Large];

    /// Radius in m.
    pub fn radius(self) -> f64 {
        match self {
            Self::Small => 0.6,
            Self::Medium => 2.0,
            Self::Large => 5.0,
        }
    }

    /// Rounds it takes to break it.
    pub fn hit_points(self) -> u32 {
        match self {
            Self::Small => 3,
            Self::Medium => 20,
            Self::Large => 90,
        }
    }

    /// What it breaks into, and how many of them.
    fn fragments(self) -> Option<(Self, u32)> {
        match self {
            Self::Small => None,
            Self::Medium => Some((Self::Small, 2)),
            Self::Large => Some((Self::Medium, 3)),
        }
    }
}

/// A piece of rock.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rock {
    /// Unique within a swarm, never 0.
    pub id: u32,
    /// How big.
    pub size: Size,
    /// Centre relative to the ship, m.
    pub pos: Vec3,
    /// Velocity relative to the ship, m/s.
    pub vel: Vec3,
    /// Rounds it can still take.
    pub hits: u32,
    /// Turn of the rock for drawing: axis times rate in rad/s.
    pub spin: Vec3,
}

/// A round in flight.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Round {
    /// Relative to the ship, m.
    pub pos: Vec3,
    /// Relative to the ship, m/s.
    pub vel: Vec3,
    /// Ticks since it left the muzzle.
    pub age: u32,
    /// Id of the rock it was fired at, 0 for none.
    pub target: u32,
    /// The gun that fired it.
    pub gun: u8,
}

/// Something to see (or hear) once.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    /// A round struck a rock here.
    Spark {
        /// Relative to the ship, m.
        pos: Vec3,
        /// Velocity of the rock, m/s.
        vel: Vec3,
    },
    /// A rock broke into pieces or, if it was small, into dust.
    Break {
        /// Where, relative to the ship.
        pos: Vec3,
        /// How it moved.
        vel: Vec3,
        /// What it was.
        size: Size,
    },
    /// A rock struck the ship.
    Strike(Strike),
}

/// A rock struck the ship.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Strike {
    /// Its size.
    pub size: Size,
    /// Where its centre was, body frame, m.
    pub at: Vec3,
    /// Its velocity relative to the ship, ecliptic axes, m/s.
    pub velocity: Vec3,
}

/// All rocks and rounds around the ship.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Field {
    /// Whose hull the rocks can strike.
    pub ship: ShipId,
    /// In the order of their appearance.
    pub rocks: Vec<Rock>,
    /// In the order in which they were fired.
    pub rounds: Vec<Round>,
    /// The chance used for breaking and scattering.
    pub rng: Rng,
    /// Id of the last rock made.
    pub last_id: u32,
    /// For drawing, see [`Field::take_events`].
    events: Vec<Event>,
}

impl Field {
    /// An empty field with the given seed.
    pub fn new(seed: u64) -> Self {
        Self { rng: Rng(seed), ..Self::default() }
    }

    /// Adds a rock and returns its id; `None` if the field is full.
    pub fn add(&mut self, size: Size, pos: Vec3, vel: Vec3) -> Option<u32> {
        if self.rocks.len() >= MAX_ROCKS {
            return None;
        }
        self.last_id += 1;
        let spin = self.rng.direction() * self.rng.range(0.2, 2.0);
        let id = self.last_id;
        self.rocks.push(Rock { id, size, pos, vel, hits: size.hit_points(), spin });
        Some(id)
    }

    /// Adds a round, unless there are too many already.
    pub fn fire(&mut self, round: Round) {
        if self.rounds.len() < MAX_ROUNDS {
            self.rounds.push(round);
        }
    }

    /// The events since the last call, oldest first.
    pub fn take_events(&mut self) -> Vec<Event> {
        std::mem::take(&mut self.events)
    }

    fn note(&mut self, event: Event) {
        if self.events.len() >= MAX_EVENTS {
            self.events.drain(..MAX_EVENTS / 2);
        }
        self.events.push(event);
    }

    /// One tick. `thrust` is the acceleration (m/s², ecliptic axes) that the ship's own engines
    /// give it during the tick, `from` and `to` its attitude at the start and the end. Returns
    /// the rocks that struck the ship; they are gone.
    pub fn step(&mut self, thrust: Vec3, from: Quat, to: Quat) -> Vec<Strike> {
        // The ship moving off shifts everything alike; between rock and round it cancels.
        let (shift, slower) = (thrust * (-0.5 * TICK * TICK), thrust * TICK);
        self.shoot();
        let strikes = self.strike(shift, from, to);
        for rock in &mut self.rocks {
            rock.pos += rock.vel * TICK + shift;
            rock.vel = rock.vel - slower;
        }
        for round in &mut self.rounds {
            round.pos += round.vel * TICK + shift;
            round.vel = round.vel - slower;
            round.age += 1;
        }
        self.rounds.retain(|r| r.age < ROUND_LIFE);
        strikes
    }

    /// Rounds against rocks in the coming tick, from the state at its start.
    fn shoot(&mut self) {
        let mut broken = Vec::new();
        let mut rounds = std::mem::take(&mut self.rounds);
        rounds.retain(|round| {
            let hit = self
                .rocks
                .iter()
                .enumerate()
                .filter(|(_, rock)| rock.hits > 0)
                .filter_map(|(i, rock)| {
                    let at = touch(round.pos - rock.pos, round.vel - rock.vel, rock.size.radius());
                    Some((i, at?))
                })
                .min_by(|a, b| a.1.total_cmp(&b.1));
            let Some((i, at)) = hit else { return true };
            let rock = &mut self.rocks[i];
            rock.hits -= 1;
            if rock.hits == 0 {
                broken.push(i);
            }
            let spark = Event::Spark { pos: round.pos + round.vel * at, vel: rock.vel };
            self.note(spark);
            false
        });
        self.rounds = rounds;
        if broken.is_empty() {
            return;
        }
        let gone: Vec<Rock> = broken.iter().map(|&i| self.rocks[i]).collect();
        self.rocks.retain(|r| r.hits > 0);
        for rock in gone {
            self.note(Event::Break { pos: rock.pos, vel: rock.vel, size: rock.size });
            let Some((size, count)) = rock.size.fragments() else { continue };
            for _ in 0..count {
                let out = self.rng.direction();
                let speed = self.rng.range(SCATTER.0, SCATTER.1);
                let pos = rock.pos + out * (0.6 * rock.size.radius());
                self.add(size, pos, rock.vel + out * speed);
            }
        }
    }

    /// Rocks against the ship in the coming tick.
    fn strike(&mut self, shift: Vec3, from: Quat, to: Quat) -> Vec<Strike> {
        let (back_from, back_to) = (from.inverse(), to.inverse());
        let mut strikes = Vec::new();
        let hull = self.ship.spec().hull;
        self.rocks.retain(|rock| {
            let after = rock.pos + rock.vel * TICK + shift;
            let (a, b) = (back_from.rotate(rock.pos), back_to.rotate(after));
            let Some(at) = hull.sweep(a, b, rock.size.radius()) else { return true };
            strikes.push(Strike { size: rock.size, at: a + (b - a) * at, velocity: rock.vel });
            false
        });
        for &strike in &strikes {
            self.note(Event::Strike(strike));
        }
        strikes
    }
}

/// When within the tick a point at `offset` moving with `speed` first comes within `radius` of the
/// origin, in s.
pub(crate) fn touch(offset: Vec3, speed: Vec3, radius: f64) -> Option<f64> {
    let c = offset.dot(offset) - radius * radius;
    if c <= 0.0 {
        return Some(0.0);
    }
    let (a, b) = (speed.dot(speed), offset.dot(speed));
    let under = b * b - a * c;
    if b >= 0.0 || under < 0.0 {
        return None;
    }
    let t = (-b - under.sqrt()) / a;
    (t <= TICK).then_some(t)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn still(field: &mut Field, ticks: u32, thrust: Vec3) -> Vec<Strike> {
        let q = Quat::identity();
        (0..ticks).flat_map(|_| field.step(thrust, q, q)).collect()
    }

    #[test]
    fn without_thrust_a_rock_keeps_its_straight_path() {
        let mut field = Field::new(1);
        let (pos, vel) = (Vec3::new(5000.0, 3000.0, -2000.0), Vec3::new(-10.0, 120.0, 30.0));
        field.add(Size::Large, pos, vel).unwrap();
        still(&mut field, 64 * 40, Vec3::ZERO);
        let rock = field.rocks[0];
        assert!((rock.pos - (pos + vel * 40.0)).length() < 1e-6, "{:?}", rock.pos);
        assert_eq!(rock.vel, vel);
    }

    #[test]
    fn thrust_shifts_rock_and_round_alike() {
        let a = Vec3::new(3.0, 0.0, 0.0);
        let mut field = Field::new(1);
        let pos = Vec3::new(0.0, 4000.0, 0.0);
        field.add(Size::Small, pos, Vec3::ZERO).unwrap();
        field.fire(Round { pos, vel: Vec3::new(0.0, 0.0, 100.0), age: 0, target: 0, gun: 0 });
        field.rocks[0].pos.x += 100.0;
        still(&mut field, 64, a);
        let (rock, round) = (field.rocks[0], field.rounds[0]);
        // One second at 3 m/s²: the ship is 1.5 m further, everything else 1.5 m back.
        assert!((rock.pos.x - (100.0 - 1.5)).abs() < 1e-9 && (rock.vel.x + 3.0).abs() < 1e-9);
        assert!((round.pos.x + 1.5).abs() < 1e-9 && (round.pos.z - 100.0).abs() < 1e-9);
    }

    #[test]
    fn a_fast_round_does_not_tunnel() {
        let mut field = Field::new(1);
        // 23 m per tick past a rock of 1.2 m.
        field.add(Size::Small, Vec3::new(1000.0, 0.0, 200.0), Vec3::ZERO).unwrap();
        let vel = Vec3::new(1500.0, 0.0, 0.0);
        let pos = Vec3::new(989.0, 0.0, 200.3);
        field.fire(Round { pos, vel, age: 0, target: 0, gun: 0 });
        still(&mut field, 1, Vec3::ZERO);
        assert!(field.rounds.is_empty());
        assert_eq!(field.rocks[0].hits, Size::Small.hit_points() - 1);
    }

    #[test]
    fn rocks_break_into_smaller_ones_and_dust() {
        let mut field = Field::new(7);
        field.add(Size::Large, Vec3::new(2000.0, 0.0, 0.0), Vec3::ZERO).unwrap();
        let kill = |field: &mut Field| {
            let rock = field.rocks[0];
            field.rocks[0].hits = 1;
            let vel = Vec3::new(1500.0, 0.0, 0.0);
            let pos = rock.pos - Vec3::new(rock.size.radius() + 1.0, 0.0, 0.0);
            field.fire(Round { pos, vel, age: 0, target: rock.id, gun: 0 });
            still(field, 1, Vec3::ZERO);
        };
        kill(&mut field);
        assert_eq!(field.rocks.len(), 3);
        assert!(field.rocks.iter().all(|r| r.size == Size::Medium));
        for _ in 0..3 {
            kill(&mut field);
        }
        assert_eq!(field.rocks.len(), 6);
        for _ in 0..6 {
            kill(&mut field);
        }
        assert!(field.rocks.is_empty());
        let breaks =
            field.take_events().iter().filter(|e| matches!(e, Event::Break { .. })).count();
        assert_eq!(breaks, 10);
    }

    #[test]
    fn a_rock_on_the_way_strikes_and_thrust_saves() {
        let rock = |thrust| {
            let mut field = Field::new(1);
            // Onto the tanks aft of the fins.
            field.add(Size::Medium, Vec3::new(-27.0, 0.0, 3000.0), Vec3::new(0.0, 0.0, -150.0));
            still(&mut field, 64 * 30, thrust)
        };
        let hit = rock(Vec3::ZERO);
        assert_eq!(hit.len(), 1);
        assert!((hit[0].at.z - (10.6 + 2.0)).abs() < 0.5, "{:?}", hit[0].at);
        // Sideways thrust for 20 s moves the ship 600 m out of the way.
        assert!(rock(Vec3::new(3.0, 0.0, 0.0)).is_empty());
    }

    #[test]
    fn numbers_stay_bounded() {
        let mut field = Field::new(1);
        for _ in 0..200 {
            field.add(Size::Large, Vec3::new(9000.0, 0.0, 0.0), Vec3::ZERO);
        }
        assert_eq!(field.rocks.len(), MAX_ROCKS);
        for _ in 0..600 {
            field.fire(Round { pos: Vec3::ZERO, vel: Vec3::Z, age: 0, target: 0, gun: 0 });
        }
        assert_eq!(field.rounds.len(), MAX_ROUNDS);
    }
}
