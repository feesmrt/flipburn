//! The practice of the learning mode: what the player's program did, and from that why it did not
//! get through, so that the board computer can say it.

use super::{HULL, RockView, fire};
use sim::Vec3;

/// A practice is passed with at least this much hull left.
pub const PASS_HULL: u32 = 76;
/// Rocks with a miss below this count as coming our way, as in the task, m.
const ON_COURSE: f64 = 50.0;
/// One flying past further out than this is certainly not a threat, m.
const PASSING: f64 = 100.0;
/// This much later than the most urgent one is another choice, s.
const LATE: f64 = 2.0;
/// An aim this much off the right point, beyond the rock's radius, misses, m.
const OFF: f64 = 6.0;

/// What went wrong most, in a practice that was not passed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flaw {
    /// No rock was chosen although some were coming.
    NoTarget,
    /// Rocks that fly past were chosen.
    Passing,
    /// Not the most urgent rock was chosen.
    Order,
    /// The guns were aimed at where the rock is, not at where it will be.
    NoLead,
    /// The aim ahead was wrong.
    BadLead,
    /// The guns never fired.
    NoFire,
    /// None of these: just too many hits.
    Hits,
}

/// How a practice went.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DrillReport {
    /// Hull at the end, percent.
    pub hull: u32,
    /// Rocks that struck.
    pub hits: u32,
    /// Enough hull was left.
    pub passed: bool,
    /// Why not, if not passed.
    pub flaw: Option<Flaw>,
}

/// Counts of what the program answered, one per call.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Record {
    /// Calls while something was coming.
    threatened: u32,
    nothing: u32,
    passing: u32,
    late: u32,
    /// Aims at rocks in range, where aiming ahead matters.
    aims: u32,
    unled: u32,
    off: u32,
    hits: u32,
}

fn coming(r: &RockView) -> bool {
    r.miss.is_some_and(|m| m < ON_COURSE)
}

impl Record {
    pub(crate) fn choice(&mut self, rocks: &[RockView], chosen: Option<usize>) {
        let soonest =
            rocks.iter().filter(|r| coming(r)).map(|r| r.time).min_by(|a, b| a.total_cmp(b));
        let Some(soonest) = soonest else { return };
        self.threatened += 1;
        match chosen.and_then(|i| rocks.get(i)) {
            None => self.nothing += 1,
            Some(r) if r.miss.is_none_or(|m| m > PASSING) => self.passing += 1,
            Some(r) if r.time > soonest + LATE => self.late += 1,
            Some(_) => {}
        }
    }

    pub(crate) fn aim(&mut self, rock: &RockView, point: Vec3) {
        let Some((ideal, _)) = fire::lead(rock.position, rock.velocity) else { return };
        // Only where it makes a difference.
        if rock.position.length() > fire::RANGE || (ideal - rock.position).length() < 2.0 * OFF {
            return;
        }
        self.aims += 1;
        if (point - rock.position).length() < 1.0 {
            self.unled += 1;
        } else if (point - ideal).length() > rock.radius + OFF * 3.0 {
            self.off += 1;
        }
    }

    pub(crate) fn hit(&mut self) {
        self.hits += 1;
    }

    /// The report for a practice that ends with this much hull, after `fired` rounds.
    pub(crate) fn report(&self, hull: u32, fired: u32) -> DrillReport {
        let hull = hull.min(HULL);
        let passed = hull >= PASS_HULL;
        let often = |count: u32, of: u32| of > 0 && count * 4 > of;
        let flaw = if passed {
            None
        } else if often(self.nothing, self.threatened) {
            Some(Flaw::NoTarget)
        } else if often(self.passing, self.threatened) {
            Some(Flaw::Passing)
        } else if fired == 0 {
            Some(Flaw::NoFire)
        } else if often(self.unled, self.aims) {
            Some(Flaw::NoLead)
        } else if often(self.off, self.aims) {
            Some(Flaw::BadLead)
        } else if often(self.late, self.threatened) {
            Some(Flaw::Order)
        } else {
            Some(Flaw::Hits)
        };
        DrillReport { hull, hits: self.hits, passed, flaw }
    }
}
