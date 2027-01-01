//! The tractor beam: what it can do to one piece at a time, and the program that says how.
//!
//! The beam pushes and pulls a piece along the line to the hatch with at most [`FORCE`] and at
//! most [`ACCEL`] (so light pieces are not torn around), and it takes the sideways motion out of it
//! by itself. The ship is pushed back with the same force (the caller kicks it). A program only
//! decides which piece to take and how hard to pull, from -1.0 (push) to 1.0 (pull).

use super::Kind;
use sim::Vec3;
use std::fmt::Debug;

/// Range of the beam from the hatch, m.
pub const RANGE: f64 = 400.0;
/// Largest force of the beam, N.
pub const FORCE: f64 = 5_000.0;
/// Largest acceleration it gives a piece, m/s².
pub const ACCEL: f64 = 2.5;
/// How fast it takes out the sideways motion, 1/s.
const DAMPING: f64 = 0.7;
/// A piece this near the hatch has arrived, m.
pub const CATCH: f64 = 5.0;
/// It is loaded if it arrives slower than this, m/s.
pub const CATCH_SPEED: f64 = 3.0;
/// A program is asked every this many ticks: eight times per second.
pub const PROGRAM_TICKS: u64 = 8;
/// Time between two calls of a program, s.
pub const STEP: f64 = PROGRAM_TICKS as f64 / 64.0;
/// A piece faster than this is not worth chasing, m/s.
pub const SLOW: f64 = 3.0;

/// A piece as a program sees it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PieceView {
    /// Stays the same as long as the piece lives.
    pub id: u32,
    /// From the hatch, m.
    pub distance: f64,
    /// How fast it moves, seen from the ship, in any direction, m/s.
    pub speed: f64,
    /// t.
    pub mass: f64,
    /// Usual price of its good, Cr/t.
    pub price: f64,
    /// What it is made of.
    pub kind: Kind,
}

/// Room and load of the hold, t.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HoldView {
    /// Free room.
    pub free: f64,
    /// On board.
    pub load: f64,
}

/// What a program keeps from one call to the next, for the piece it pulls: two numbers, both zero
/// when a new piece is taken.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Memory {
    /// The distance of the call before, by convention.
    pub distance: f64,
    /// Free for the program.
    pub note: f64,
}

/// The beam in the hands of a program. It is asked a fixed number of times per second of simulated
/// time ([`PROGRAM_TICKS`]), never per frame, and every answer may only depend on the values of the
/// call.
pub trait BeamProgram: Send + Sync + Debug {
    /// Which of the pieces in range to take, or none.
    fn choose(&self, pieces: &[PieceView], hold: HoldView) -> Option<usize>;
    /// How hard to pull, -1.0 to 1.0, and what to keep for the next call; `None`: no answer.
    fn pull(&self, piece: &PieceView, memory: Memory) -> Option<(f64, Memory)>;
}

/// The beam program the ship has: the nearest slow piece that is worth it, pulled in and braked in
/// time. It is what is bought, and what flies in the free flight.
#[derive(Clone, Copy, Debug, Default)]
pub struct Builtin;

/// With less room than this (t), only pieces of ore and platinum are worth taking,
const TIGHT: f64 = 10.0;
/// but never with more than this share of the whole hold free: the Swift's takes only 5 t.
const TIGHT_SHARE: f64 = 1.0 / 6.0;
/// Cr per t: ore and dearer.
const WORTH: f64 = 80.0;

/// Whether the hold is so full that [`Builtin`] leaves the cheap pieces.
fn tight(hold: HoldView) -> bool {
    hold.free < TIGHT.min(TIGHT_SHARE * (hold.free + hold.load))
}

impl BeamProgram for Builtin {
    fn choose(&self, pieces: &[PieceView], hold: HoldView) -> Option<usize> {
        pieces
            .iter()
            .enumerate()
            .filter(|(_, p)| {
                p.speed < SLOW && p.mass <= hold.free && (!tight(hold) || p.price >= WORTH)
            })
            .min_by(|a, b| a.1.distance.total_cmp(&b.1.distance))
            .map(|(i, _)| i)
    }

    fn pull(&self, piece: &PieceView, memory: Memory) -> Option<(f64, Memory)> {
        let towards =
            if memory.distance > 0.0 { (memory.distance - piece.distance) / STEP } else { 0.0 };
        // The speed from which an even braking of 1 m/s² ends at the hatch with 2 m/s.
        let wanted = (4.0 + 2.0 * (piece.distance - CATCH).max(0.0)).sqrt().min(12.0);
        let next = Memory { distance: piece.distance, ..memory };
        Some(((wanted - towards).clamp(-1.0, 1.0), next))
    }
}

/// The force in N on a piece of `mass` kg, `offset` from the hatch and moving with `velocity`
/// relative to it (ecliptic axes), when the program asks for `pull` (-1 to 1).
pub fn force(mass: f64, offset: Vec3, velocity: Vec3, pull: f64) -> Vec3 {
    let towards = -offset.normalize();
    let sideways = velocity - towards * velocity.dot(towards);
    let most = (mass * ACCEL).min(FORCE);
    let pull = if pull.is_finite() { pull.clamp(-1.0, 1.0) } else { 0.0 };
    let force = towards * (pull * most) - sideways * (mass * DAMPING);
    let size = force.length();
    if size > FORCE { force * (FORCE / size) } else { force }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view(distance: f64, price: f64, mass: f64) -> PieceView {
        PieceView { id: 1, distance, speed: 0.5, mass, price, kind: Kind::Iron }
    }

    #[test]
    fn the_beam_is_limited_and_damps_sideways() {
        let offset = Vec3::new(100.0, 0.0, 0.0);
        assert!((force(1000.0, offset, Vec3::ZERO, 1.0).x + 2500.0).abs() < 1e-9);
        assert!((force(4000.0, offset, Vec3::ZERO, 1.0).length() - FORCE).abs() < 1e-9);
        assert!((force(1000.0, offset, Vec3::ZERO, 7.0).length() - 2500.0).abs() < 1e-9);
        assert!(force(1000.0, offset, Vec3::new(0.0, 2.0, 0.0), 0.0).y < 0.0);
        assert_eq!(force(1000.0, offset, Vec3::ZERO, f64::NAN), Vec3::ZERO);
    }

    #[test]
    fn the_built_in_program_chooses_the_nearest_worth_taking() {
        let pieces = [view(300.0, 90.0, 1.0), view(100.0, 40.0, 1.0), view(200.0, 90.0, 5.0)];
        let roomy = HoldView { free: 40.0, load: 20.0 };
        assert_eq!(Builtin.choose(&pieces, roomy), Some(1));
        // Nearly full: ice is not worth it, and what does not fit is not taken.
        assert_eq!(Builtin.choose(&pieces, HoldView { free: 2.0, load: 58.0 }), Some(0));
        assert_eq!(Builtin.choose(&pieces, HoldView { free: 0.5, load: 59.5 }), None);
    }

    #[test]
    fn an_empty_small_hold_is_not_nearly_full() {
        let ice = [view(100.0, 40.0, 1.0)];
        assert_eq!(Builtin.choose(&ice, HoldView { free: 5.0, load: 0.0 }), Some(0));
        let half_a_tonne = [view(100.0, 40.0, 0.5)];
        assert_eq!(Builtin.choose(&half_a_tonne, HoldView { free: 0.7, load: 4.3 }), None);
    }

    #[test]
    fn the_built_in_pull_brakes_in_time() {
        // One dimension: from 300 m, at rest.
        let (mut d, mut v, mut memory, mut pull) = (300.0, 0.0_f64, Memory::default(), 0.0);
        for tick in 0..64 * 200 {
            if tick % PROGRAM_TICKS == 0 {
                (pull, memory) = Builtin.pull(&view(d, 90.0, 1.0), memory).unwrap();
            }
            v += pull * ACCEL / 64.0;
            d -= v / 64.0;
            if d <= CATCH {
                assert!(v < CATCH_SPEED, "{v}");
                return;
            }
        }
        panic!("never arrived: {d} {v}");
    }
}
