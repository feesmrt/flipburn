//! Fire control: where to aim, whether a rock is coming our way, which gun takes which rock, and
//! the same decided by a program of the player ([`Gunner`]).

use super::{
    mounts::{MUZZLE, Mount},
    turret::Turret,
};
use sim::{
    Quat, Vec3,
    debris::{Field, Rock, Size},
    hull::Hull,
};
use std::fmt::Debug;

/// Speed of a round out of the muzzle, m/s.
pub const MUZZLE_SPEED: f64 = 1500.0;
/// Rounds per second and gun.
pub const ROUNDS_PER_SECOND: f64 = 40.0;
/// Scatter of the rounds: standard deviation of the angle in each of two directions, rad.
pub const SPREAD: f64 = 1.2e-3;
/// The guns open fire when the rounds have at most this far to fly, m.
pub const RANGE: f64 = 3000.0;
/// They already turn towards rocks this far away, m.
const WATCH: f64 = 4500.0;
/// A rock counts as coming our way if it would pass this close to the hull, m.
const NEAR_MISS: f64 = 3.0;
/// The course of a rock is followed this far ahead, s, in pieces of this length.
const AHEAD: f64 = 90.0;
const PIECE: f64 = 0.25;
/// A program of the player is asked every this many ticks: eight times per second.
pub const GUNNER_TICKS: u64 = 8;

/// The point to fire at so that a round meets a rock. `rock` and `velocity` are relative to the
/// trunnion of the gun; the result is relative to it too, together with the flight time in s.
/// The ship's own thrust shifts rock and round alike and drops out. `None` if no round can.
pub fn lead(rock: Vec3, velocity: Vec3) -> Option<(Vec3, f64)> {
    lead_from(MUZZLE, rock, velocity)
}

/// [`lead`] for a gun whose muzzle is `muzzle` m from the trunnion.
pub fn lead_from(muzzle: f64, rock: Vec3, velocity: Vec3) -> Option<(Vec3, f64)> {
    // |rock + velocity·t| = muzzle + speed·t, a quadratic in t.
    let a = velocity.dot(velocity) - MUZZLE_SPEED * MUZZLE_SPEED;
    let b = rock.dot(velocity) - MUZZLE_SPEED * muzzle;
    let c = rock.dot(rock) - muzzle * muzzle;
    if a >= 0.0 || c <= 0.0 {
        return None;
    }
    let t = (-b - (b * b - a * c).sqrt()) / a;
    Some((rock + velocity * t, t))
}

/// Time in s until a rock strikes the ship, or nearly does, if thrust (m/s², ecliptic axes) and
/// attitude stay as they are; `None` if it passes within the next 90 s.
pub fn time_to_hit(hull: &Hull, rock: &Rock, thrust: Vec3, attitude: Quat) -> Option<f64> {
    let back = attitude.inverse();
    let at = |t: f64| back.rotate(rock.pos + rock.vel * t - thrust * (0.5 * t * t));
    let radius = rock.size.radius() + NEAR_MISS;
    let mut from = at(0.0);
    (1..=(AHEAD / PIECE) as u32).find_map(|i| {
        let to = at(f64::from(i) * PIECE);
        let hit = hull.sweep(from, to, radius);
        from = to;
        hit.map(|f| (f64::from(i - 1) + f) * PIECE)
    })
}

/// A rock as a program of the player sees it. Vectors are relative to the ship, in ecliptic axes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RockView {
    /// Stays the same as long as the rock lives.
    pub id: u32,
    /// Its centre, m.
    pub position: Vec3,
    /// Its velocity, m/s.
    pub velocity: Vec3,
    /// m.
    pub radius: f64,
    /// s until it strikes, if it is on its way here.
    pub time_to_hit: Option<f64>,
    /// How close its centre will come to the middle of the ship, m; `None` if it never gets
    /// closer than it is now.
    pub miss: Option<f64>,
    /// s until it is closest.
    pub time: f64,
}

/// When a rock is closest to the middle of the ship within the next 90 s, and how close, if
/// thrust (m/s², ecliptic axes) stays as it is: `(miss, time)`; the miss is `None` if it is
/// closest now.
pub(crate) fn closest(position: Vec3, velocity: Vec3, thrust: Vec3) -> (Option<f64>, f64) {
    let at = |t: f64| position + velocity * t - thrust * (0.5 * t * t);
    let (mut best, mut time) = (position.length(), 0.0);
    let mut from = position;
    for i in 1..=(AHEAD / PIECE) as u32 {
        let to = at(f64::from(i) * PIECE);
        // Closest point of this straight piece.
        let way = to - from;
        let along = (-from.dot(way) / way.dot(way).max(f64::MIN_POSITIVE)).clamp(0.0, 1.0);
        let d = (from + way * along).length();
        if d < best {
            (best, time) = (d, (f64::from(i - 1) + along) * PIECE);
        }
        from = to;
    }
    ((time > 0.0).then_some(best), time)
}

/// The guns in the hands of a program. It is asked a fixed number of times per second of
/// simulated time ([`GUNNER_TICKS`]), never per frame, and every answer may only depend on the
/// values of the call. The guns do exactly what it says, within their limits.
pub trait Gunner: Send + Sync + Debug {
    /// Index of the rock to take, or none.
    fn choose(&self, rocks: &[RockView]) -> Option<usize>;
    /// The point to fire at, relative to the ship in ecliptic axes (m): every gun turns there.
    fn aim(&self, rock: &RockView) -> Option<Vec3>;
    /// Whether a gun may fire that is still `error` rad off the point.
    fn fire(&self, rock: &RockView, error: f64) -> bool;
}

/// What the program last said.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Order {
    pub rock: u32,
    /// The point at the tick of the call, and the tick.
    pub point: Vec3,
    pub tick: u64,
    /// One per gun.
    pub permit: Vec<bool>,
}

/// What a gun is to do in this tick.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Task {
    pub rock: u32,
    /// Where to look, body frame, unit.
    pub direction: Vec3,
    pub fire: bool,
}

/// How a gun would get at a rock.
#[derive(Clone, Copy)]
pub(crate) struct Solution {
    /// Body frame, unit.
    pub direction: Vec3,
    /// Flight of the rounds, m.
    pub range: f64,
}

/// The firing solution of one gun for a rock, if the gun can see that way.
pub(crate) fn solve(mount: &Mount, pos: Vec3, vel: Vec3, attitude: Quat) -> Option<Solution> {
    let from = pos - attitude.rotate(mount.pivot());
    let (point, t) = lead_from(mount.muzzle(), from, vel)?;
    let direction = attitude.inverse().rotate(point).normalize();
    let range = MUZZLE_SPEED * t;
    (range <= WATCH && mount.reaches(direction)).then_some(Solution { direction, range })
}

/// Guns that a rock of this size is worth.
fn guns_for(size: Size) -> usize {
    match size {
        Size::Small => 1,
        Size::Medium => 2,
        Size::Large => 3,
    }
}

/// Whether the rounds already on their way to a rock are unlikely to break it.
fn wants_more(field: &Field, rock: &Rock, range: f64) -> bool {
    let coming = field
        .rounds
        .iter()
        .filter(|r| r.target == rock.id && (r.pos - rock.pos).dot(r.vel - rock.vel) < 0.0)
        .count();
    // Share of the rounds that strike at this distance.
    let share = 1.0 - (-0.5 * (rock.size.radius() / (SPREAD * range)).powi(2)).exp();
    coming as f64 * share < f64::from(rock.hits) * 1.2 + 1.0
}

/// The automatic defence: the rocks on their way, most urgent first, each get as many guns as
/// they are worth, those that have the shortest way to turn. Guns left over help with the most
/// urgent rock they can see. `urgent` holds the ids in that order.
pub(crate) fn assign(
    field: &Field,
    urgent: &[u32],
    turrets: &[Turret],
    mounts: &[Mount],
    attitude: Quat,
) -> Vec<Option<Task>> {
    let mut tasks: Vec<Option<Task>> = vec![None; mounts.len()];
    let rocks: Vec<&Rock> =
        urgent.iter().filter_map(|&id| field.rocks.iter().find(|r| r.id == id)).collect();
    let solutions: Vec<Vec<Option<Solution>>> = rocks
        .iter()
        .map(|rock| mounts.iter().map(|mount| solve(mount, rock.pos, rock.vel, attitude)).collect())
        .collect();
    let task = |rock: &Rock, s: Solution| Task {
        rock: rock.id,
        direction: s.direction,
        fire: s.range <= RANGE && wants_more(field, rock, s.range),
    };
    for (rock, solutions) in rocks.iter().zip(&solutions) {
        for _ in 0..guns_for(rock.size) {
            let best = (0..mounts.len())
                .filter(|&g| tasks[g].is_none())
                .filter_map(|g| {
                    let s = solutions[g]?;
                    let turn =
                        sim::attitude::angle_between(turrets[g].direction(&mounts[g]), s.direction);
                    // A gun stays with its rock unless another is clearly better placed.
                    let held = if turrets[g].target == Some(rock.id) { 0.5 } else { 0.0 };
                    Some((g, s, turn - held))
                })
                .min_by(|a, b| a.2.total_cmp(&b.2));
            let Some((gun, solution, _)) = best else { break };
            tasks[gun] = Some(task(rock, solution));
        }
    }
    for (gun, slot) in tasks.iter_mut().enumerate() {
        if slot.is_none() {
            *slot = rocks.iter().zip(&solutions).find_map(|(rock, s)| Some(task(rock, s[gun]?)));
        }
    }
    tasks
}

/// All guns on one rock (id, place, velocity), as when the player chooses it.
pub(crate) fn all_on(
    rock: (u32, Vec3, Vec3),
    mounts: &[Mount],
    attitude: Quat,
    fire: bool,
) -> Vec<Option<Task>> {
    let (id, pos, vel) = rock;
    let task = |mount| {
        let s = solve(mount, pos, vel, attitude)?;
        Some(Task { rock: id, direction: s.direction, fire: fire && s.range <= RANGE })
    };
    mounts.iter().map(task).collect()
}

/// The guns turned to the point a program named, which moves on with the rock between its calls.
/// `rock` holds place and velocity of the rock of the order, if it is still there.
pub(crate) fn ordered(
    rock: Option<(Vec3, Vec3)>,
    order: &Order,
    tick: u64,
    mounts: &[Mount],
    attitude: Quat,
) -> Vec<Option<Task>> {
    let task = |(gun, mount): (usize, &Mount)| {
        let (_, vel) = rock?;
        let since = (tick - order.tick) as f64 * sim::debris::TICK;
        let point = order.point + vel * since - attitude.rotate(mount.pivot());
        let direction = attitude.inverse().rotate(point).normalize();
        // Beyond the range a round would only be wasted.
        let close = point.length() <= RANGE;
        mount.reaches(direction).then_some(Task {
            rock: order.rock,
            direction,
            fire: order.permit[gun] && close,
        })
    };
    mounts.iter().enumerate().map(task).collect()
}
