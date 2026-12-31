//! Impact: the contact that destroys the ship. With a body it is found here, in
//! flight and in the preview; with a port of the station in [`crate::vessel`].
//!
//! The computation is relative to the body. Between two states the piece of
//! path counts as a parabola made from their positions and velocities, so even
//! a fast or grazing ship does not tunnel through. Bodies are spheres of their
//! mean radius: no terrain, no atmosphere, no landing.

use crate::{
    Body, State, Station, Vec3,
    ephemeris::{FAR_AWAY, gravity_from, positions_near},
    integrator::{Tolerance, dopri5, leapfrog},
    track::hermite,
};

type Bodies = [Vec3; Body::ALL.len()];

/// Longest piece of a preview that counts as a parabola, in s.
const PIECE: f64 = 600.0;
/// Reserve of the coarse check of the preview in m.
const MARGIN: f64 = 5e3;

/// What the ship struck.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Obstacle {
    /// A body of the solar system.
    Body(Body),
    /// The station, at a port.
    Station {
        /// The station.
        station: Station,
        /// Centre of the ship in the station frame, m; the wreck stays there.
        at: Vec3,
    },
    /// Loose rock ([`crate::debris`]) that wore the hull down; the ship stays where it is.
    Rock,
}

impl Obstacle {
    /// The body, if it was one.
    pub fn body(self) -> Option<Body> {
        match self {
            Self::Body(body) => Some(body),
            Self::Station { .. } | Self::Rock => None,
        }
    }
}

/// A destructive contact.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Impact {
    /// Time of the first contact in s since J2000.
    pub t: f64,
    /// What was hit.
    pub obstacle: Obstacle,
    /// Unit vector from the centre of the body to the point of impact, world
    /// coordinates; zero at the station, which has no ground.
    pub normal: Vec3,
    /// Velocity relative to the obstacle in m/s; at the station that of the
    /// hatch.
    pub velocity: Vec3,
}

/// First contact between two states, each with the [`positions`] at its time.
pub fn contact(from: (State, &Bodies), to: (State, &Bodies)) -> Option<Impact> {
    let ((a, before), (b, after)) = (from, to);
    let h = b.t - a.t;
    // Sag of the parabola against the chord.
    let bend = (b.vel - a.vel) * (0.5 * h);
    let mut first: Option<(f64, Body, Vec3)> = None;
    for (i, body) in Body::ALL.into_iter().enumerate() {
        // Too far away to be computed at one end of the step, so also out of reach.
        if before[i] == FAR_AWAY || after[i] == FAR_AWAY {
            continue;
        }
        let (p, q) = (a.pos - before[i], b.pos - after[i]);
        let d = q - p;
        let radius = body.radius();
        // Quick reject: too far away for this step to reach.
        let reach = radius + d.length() + 0.25 * bend.length();
        if p.dot(p) > reach * reach {
            continue;
        }
        // Position relative to the body at the fraction `u` of the step.
        let at = |u: f64| p + d * u - bend * (u * (1.0 - u));
        if let Some(u) = entry(&at, radius)
            && first.is_none_or(|f| u < f.0)
        {
            first = Some((u, body, at(u)));
        }
    }
    first.map(|(u, body, offset)| {
        let t = a.t + h * u;
        Impact {
            t,
            obstacle: Obstacle::Body(body),
            normal: offset.normalize(),
            velocity: a.vel + (b.vel - a.vel) * u - body.state(t).vel,
        }
    })
}

/// Smallest `u` in `[0, 1]` at which `at(u)` is at most `radius` long. The
/// distance has at most one minimum on the piece.
fn entry(at: &impl Fn(f64) -> Vec3, radius: f64) -> Option<f64> {
    let square = |u: f64| at(u).dot(at(u));
    let limit = radius * radius;
    if square(0.0) <= limit {
        return Some(0.0);
    }
    // Minimum by ternary search, then the entry before it by bisection.
    let (mut low, mut high) = (0.0, 1.0);
    for _ in 0..80 {
        let third = (high - low) / 3.0;
        if square(low + third) < square(high - third) {
            high -= third;
        } else {
            low += third;
        }
    }
    let lowest = if square(1.0) < square(low) { 1.0 } else { low };
    if square(lowest) > limit {
        return None;
    }
    let (mut outside, mut inside) = (0.0, lowest);
    for _ in 0..60 {
        let mid = 0.5 * (outside + inside);
        if square(mid) > limit {
            outside = mid;
        } else {
            inside = mid;
        }
    }
    Some(inside)
}

/// Gravity for previews: damped deep inside a body (held at half its radius),
/// otherwise the adaptive integrator computes a path through the centre in tiny
/// steps.
pub(crate) fn coast_gravity(t: f64, pos: Vec3) -> Vec3 {
    let bodies = positions_near(t, pos);
    let mut moved = pos;
    for (body, center) in Body::ALL.into_iter().zip(bodies) {
        let d = pos - center;
        let core = 0.5 * body.radius();
        if d.dot(d) < core * core {
            moved = center + d.normalize() * core;
        }
    }
    gravity_from(&bodies, moved)
}

/// First contact on a path, for instance from [`crate::Vessel::predict_coast`],
/// accurate to about 1 s. `thrust` is the thrust acceleration (m/s²) at time
/// `t`, constant on every step of the path.
///
/// First it checks coarsely on interpolated pieces; whatever comes close is
/// flown again from the node in steps of 1 s.
pub fn find_impact(path: &[State], thrust: impl Fn(f64) -> Vec3) -> Option<Impact> {
    let first = path.first()?;
    let mut bodies = positions_near(first.t, first.pos);
    for w in path.windows(2) {
        let (a, b) = (w[0], w[1]);
        let n = ((b.t - a.t) / PIECE).ceil().max(1.0) as u32;
        let push = thrust(0.5 * (a.t + b.t));
        let acc = |t, p| coast_gravity(t, p) + push;
        let mut from = a;
        for k in 1..=n {
            let to = if k == n {
                b
            } else {
                hermite(a, b, a.t + (b.t - a.t) * f64::from(k) / f64::from(n))
            };
            let next = positions_near(to.t, to.pos);
            if near((from, &bodies), (to, &next))
                && let Some(hit) = refine(a, from.t, to.t, acc)
            {
                return Some(hit);
            }
            (from, bodies) = (to, next);
        }
    }
    None
}

/// Coarse check: whether the chord between the two states comes within the sag
/// plus [`MARGIN`] of a body.
fn near(from: (State, &Bodies), to: (State, &Bodies)) -> bool {
    let ((a, before), (b, after)) = (from, to);
    let sag = (b.vel - a.vel).length() * (b.t - a.t) / 8.0;
    Body::ALL.into_iter().enumerate().any(|(i, body)| {
        if before[i] == FAR_AWAY || after[i] == FAR_AWAY {
            return false;
        }
        let p = a.pos - before[i];
        let d = b.pos - after[i] - p;
        let k = (-p.dot(d) / d.dot(d).max(f64::MIN_POSITIVE)).clamp(0.0, 1.0);
        (p + d * k).length() < body.radius() + sag + MARGIN
    })
}

/// Flies from `node` to `begin` and searches from there in steps of one second
/// up to `end`.
fn refine(
    node: State,
    begin: f64,
    end: f64,
    acc: impl Fn(f64, Vec3) -> Vec3 + Copy,
) -> Option<Impact> {
    let mut s = dopri5(node, begin, Tolerance::default(), acc, |_| {});
    let mut bodies = positions_near(s.t, s.pos);
    while s.t < end {
        let next = leapfrog(s, (end - s.t).min(1.0), acc);
        if next.t <= s.t {
            break;
        }
        let after = positions_near(next.t, next.pos);
        if let Some(hit) = contact((s, &bodies), (next, &after)) {
            return Some(hit);
        }
        (s, bodies) = (next, after);
    }
    None
}
