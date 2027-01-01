//! Slow rocks of an asteroid field, the rounds that break them and the pieces that are left over.
//!
//! Unlike the swarm of [`crate::debris`], everything here is kept in the **frame of the field**:
//! ecliptic axes, moving with the middle of the field. The ship moves through it; the caller takes
//! its place away to get what the ship sees. The differences of gravity across the field are left
//! out: at 2,000 km from Ceres they are at most 5e-5 m/s² over 3 km, which moves a rock by
//! about 9 m in ten minutes.
//!
//! A rock that has not been hit sways slowly about its home, a function of the time alone
//! ([`Sway`]). A broken one flies on straight. A rock larger than [`SPLIT_RADIUS`] breaks into
//! three of a good half of its size, a smaller one into [`PIECES`] pieces of [`PIECE_MASS`],
//! which can be caught. Everything moves once per tick of 1/64 s; chance comes from one seeded
//! generator used in the order of the events, so the result depends on the sequence of ticks alone.

use crate::{
    Vec3,
    debris::{ROUND_LIFE, Rng, Round, TICK, touch},
};

/// A rock of a larger radius than this breaks into smaller rocks, m.
pub const SPLIT_RADIUS: f64 = 10.0;
/// Radius of each of the three rocks a large one breaks into, as a share of its radius.
pub const SPLIT_SHARE: f64 = 0.55;
/// Fewest and most pieces a small rock breaks into.
pub const PIECES: (u32, u32) = (2, 6);
/// Least and most mass of a piece, kg.
pub const PIECE_MASS: (f64, f64) = (200.0, 2000.0);
/// Density of the pieces for their size, kg/m³.
const DENSITY: f64 = 2000.0;
/// The pieces leave the rock with this much speed, m/s: least and most.
const SCATTER: (f64, f64) = (0.2, 0.9);
/// Most rocks and most pieces at once; what comes beyond that is dust.
pub const MAX_BOULDERS: usize = 160;
/// Most pieces at once.
pub const MAX_PIECES: usize = 128;
/// Most rounds in flight at once.
pub const MAX_ROUNDS: usize = 512;

/// What a rock is made of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Water ice.
    Ice,
    /// Iron and nickel.
    Iron,
    /// Platinum metals.
    Platinum,
}

impl Kind {
    /// All of them.
    pub const ALL: [Self; 3] = [Self::Ice, Self::Iron, Self::Platinum];

    /// Its place in [`Kind::ALL`].
    pub fn index(self) -> usize {
        self as usize
    }
}

/// The slow motion of a rock that has not been hit: `home + reach * sin(rate * t + phase)`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sway {
    /// Place about which it sways, m.
    pub home: Vec3,
    /// Direction and size of the swing, m.
    pub reach: Vec3,
    /// rad/s.
    pub rate: f64,
    /// rad.
    pub phase: f64,
}

impl Sway {
    /// Place and velocity at the time `t` (s since J2000).
    pub fn at(&self, t: f64) -> (Vec3, Vec3) {
        let (s, c) = (self.rate * t + self.phase).rem_euclid(std::f64::consts::TAU).sin_cos();
        (self.home + self.reach * s, self.reach * (self.rate * c))
    }
}

/// A rock of the field.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Boulder {
    /// Unique within the field, never 0.
    pub id: u32,
    /// m.
    pub radius: f64,
    /// What it is made of.
    pub kind: Kind,
    /// Centre in the field, m.
    pub pos: Vec3,
    /// m/s in the field.
    pub vel: Vec3,
    /// Rounds it can still take.
    pub hits: u32,
    /// Turn of the rock for drawing: axis times rate in rad/s.
    pub spin: Vec3,
    /// A rock not yet broken: how it moves. A fragment has none and flies straight.
    pub sway: Option<Sway>,
}

/// Rounds a rock of this radius takes.
pub fn hit_points(radius: f64) -> u32 {
    (3.0 * radius).round().max(1.0) as u32
}

/// A piece of a broken rock, small enough to be caught.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Piece {
    /// Unique within the field, never 0.
    pub id: u32,
    /// kg.
    pub mass: f64,
    /// What it is made of.
    pub kind: Kind,
    /// Centre in the field, m.
    pub pos: Vec3,
    /// m/s in the field.
    pub vel: Vec3,
}

impl Piece {
    /// Radius in m.
    pub fn radius(&self) -> f64 {
        (self.mass / DENSITY * 3.0 / (4.0 * std::f64::consts::PI)).cbrt()
    }
}

/// Something to see once.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    /// A round struck a rock here.
    Spark {
        /// In the field, m.
        pos: Vec3,
    },
    /// A rock broke.
    Break {
        /// Where, in the field.
        pos: Vec3,
        /// Its radius, m.
        radius: f64,
        /// Its id.
        id: u32,
    },
}

/// The rocks, pieces and rounds of a field.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Cloud {
    /// In the order of their appearance.
    pub boulders: Vec<Boulder>,
    /// In the order of their appearance.
    pub pieces: Vec<Piece>,
    /// In the order in which they were fired.
    pub rounds: Vec<Round>,
    /// The chance used for breaking.
    pub rng: Rng,
    /// Id of the last rock or piece made.
    pub last_id: u32,
    events: Vec<Event>,
}

impl Cloud {
    /// An empty field: chance from `rng`, new ids after `last_id`.
    pub fn new(rng: Rng, last_id: u32) -> Self {
        Self { rng, last_id, ..Self::default() }
    }

    /// Adds a round, unless there are too many already.
    pub fn fire(&mut self, round: Round) {
        if self.rounds.len() < MAX_ROUNDS {
            self.rounds.push(round);
        }
    }

    /// The events since the last call.
    pub fn take_events(&mut self) -> Vec<Event> {
        std::mem::take(&mut self.events)
    }

    fn note(&mut self, event: Event) {
        if self.events.len() >= 256 {
            self.events.drain(..128);
        }
        self.events.push(event);
    }

    /// One tick, which ends at the time `t`. Returns the ids of the rocks that broke.
    pub fn step(&mut self, t: f64) -> Vec<u32> {
        let broken = self.shoot();
        for rock in &mut self.boulders {
            match &rock.sway {
                Some(sway) => (rock.pos, rock.vel) = sway.at(t),
                None => rock.pos += rock.vel * TICK,
            }
        }
        for piece in &mut self.pieces {
            piece.pos += piece.vel * TICK;
        }
        for round in &mut self.rounds {
            round.pos += round.vel * TICK;
            round.age += 1;
        }
        self.rounds.retain(|r| r.age < ROUND_LIFE);
        broken
    }

    /// Rounds against rocks in the coming tick, from the state at its start.
    fn shoot(&mut self) -> Vec<u32> {
        let mut broken = Vec::new();
        let mut rounds = std::mem::take(&mut self.rounds);
        rounds.retain(|round| {
            let hit = self
                .boulders
                .iter()
                .enumerate()
                .filter(|(_, rock)| rock.hits > 0)
                .filter_map(|(i, rock)| {
                    let at = touch(round.pos - rock.pos, round.vel - rock.vel, rock.radius);
                    Some((i, at?))
                })
                .min_by(|a, b| a.1.total_cmp(&b.1));
            let Some((i, at)) = hit else { return true };
            let rock = &mut self.boulders[i];
            rock.hits -= 1;
            if rock.hits == 0 {
                broken.push(i);
            }
            self.note(Event::Spark { pos: round.pos + round.vel * at });
            false
        });
        self.rounds = rounds;
        if broken.is_empty() {
            return Vec::new();
        }
        let gone: Vec<Boulder> = broken.iter().map(|&i| self.boulders[i]).collect();
        self.boulders.retain(|r| r.hits > 0);
        for rock in &gone {
            self.break_up(rock);
        }
        gone.iter().map(|r| r.id).collect()
    }

    /// What is left of a rock that has broken.
    fn break_up(&mut self, rock: &Boulder) {
        self.note(Event::Break { pos: rock.pos, radius: rock.radius, id: rock.id });
        let large = rock.radius > SPLIT_RADIUS;
        let count = if large {
            3
        } else {
            let span = f64::from(PIECES.1 - PIECES.0 + 1);
            PIECES.0 + (self.rng.unit() * span) as u32
        };
        for _ in 0..count {
            let out = self.rng.direction();
            let speed = self.rng.range(SCATTER.0, SCATTER.1);
            let pos = rock.pos + out * (0.6 * rock.radius);
            let vel = rock.vel + out * speed;
            if large {
                if self.boulders.len() < MAX_BOULDERS {
                    let radius = rock.radius * SPLIT_SHARE;
                    let spin = self.rng.direction() * self.rng.range(0.05, 0.4);
                    self.last_id += 1;
                    self.boulders.push(Boulder {
                        id: self.last_id,
                        radius,
                        kind: rock.kind,
                        pos,
                        vel,
                        hits: hit_points(radius),
                        spin,
                        sway: None,
                    });
                }
            } else if self.pieces.len() < MAX_PIECES {
                // Platinum comes in small lumps.
                let most = if rock.kind == Kind::Platinum { 500.0 } else { PIECE_MASS.1 };
                let mass = self.rng.range(PIECE_MASS.0, most).round();
                self.last_id += 1;
                self.pieces.push(Piece { id: self.last_id, mass, kind: rock.kind, pos, vel });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rock(id: u32, radius: f64) -> Boulder {
        Boulder {
            id,
            radius,
            kind: Kind::Iron,
            pos: Vec3::new(500.0, 0.0, 0.0),
            vel: Vec3::ZERO,
            hits: hit_points(radius),
            spin: Vec3::ZERO,
            sway: None,
        }
    }

    fn kill(cloud: &mut Cloud) {
        let r = cloud.boulders[0];
        cloud.boulders[0].hits = 1;
        let vel = Vec3::new(1500.0, 0.0, 0.0);
        let pos = r.pos - Vec3::new(r.radius + 1.0, 0.0, 0.0);
        cloud.fire(Round { pos, vel, age: 0, target: r.id, gun: 0 });
        cloud.step(0.0);
    }

    #[test]
    fn large_rocks_split_and_small_ones_leave_pieces() {
        let mut cloud = Cloud { rng: Rng(3), last_id: 1, ..Cloud::default() };
        cloud.boulders.push(rock(1, 16.0));
        kill(&mut cloud);
        assert_eq!(cloud.boulders.len(), 3);
        assert!(cloud.boulders.iter().all(|b| (b.radius - 8.8).abs() < 1e-9));
        for _ in 0..3 {
            kill(&mut cloud);
        }
        assert!(cloud.boulders.is_empty());
        assert!((6..=18).contains(&cloud.pieces.len()), "{}", cloud.pieces.len());
        for p in &cloud.pieces {
            assert!((PIECE_MASS.0..=PIECE_MASS.1).contains(&p.mass));
            // Two breaks, each adds at most one scatter.
            assert!(p.vel.length() <= 2.0 * SCATTER.1);
        }
    }

    #[test]
    fn a_swaying_rock_stays_slow_and_near_home() {
        let sway = Sway {
            home: Vec3::new(1000.0, 0.0, 0.0),
            reach: Vec3::new(0.0, 100.0, 0.0),
            rate: 0.007,
            phase: 1.0,
        };
        for k in 0..2000 {
            let (pos, vel) = sway.at(1.2e9 + f64::from(k) * 5.0);
            assert!((pos - sway.home).length() <= 100.0 + 1e-9);
            assert!(vel.length() <= 0.7 + 1e-9);
        }
    }
}
