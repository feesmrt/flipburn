//! Impact: the contact that destroys the ship. With a body it is found here, in
//! flight and in the preview; with a port of the station in [`crate::vessel`].
//!
//! The computation is relative to the body. Between two states the piece of
//! path counts as a parabola made from their positions and velocities, so even
//! a fast or grazing ship does not tunnel through. The four large asteroids
//! have the ground of [`crate::shape`], turning with them; all other bodies are
//! spheres of their mean radius. No finer terrain, no atmosphere, no landing.

use crate::{
    Body, State, Station, Vec3,
    ephemeris::{FAR_AWAY, gravity_from, positions_near},
    integrator::{Tolerance, dopri5, leapfrog},
    shape::{STEEPEST, Shape},
    track::hermite,
};

type Bodies = [Vec3; Body::ALL.len()];

/// Longest piece of a preview that counts as a parabola, in s.
const PIECE: f64 = 600.0;
/// No ground of an asteroid moves faster than this around its centre, in m/s.
const TURNING: f64 = 150.0;
/// Shortest move of the search on uneven ground, in m.
const FINEST: f64 = 20.0;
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
        let radius = body.max_radius();
        // Quick reject: too far away for this step to reach.
        let reach = radius + d.length() + 0.25 * bend.length();
        if p.dot(p) > reach * reach {
            continue;
        }
        // Position relative to the body at the fraction `u` of the step.
        let at = |u: f64| p + d * u - bend * (u * (1.0 - u));
        let found = match Shape::of(body) {
            None => entry(&at, radius),
            // Only from where the path reaches the sphere around all of the ground.
            Some(_) => entry(&at, radius).and_then(|from| {
                let height = |u: f64| {
                    let offset = at(u);
                    offset.length() - body.surface_radius(a.t + h * u, offset)
                };
                let length = d.length() + bend.length() + TURNING * h.abs();
                ground(&height, from, length)
            }),
        };
        if let Some(u) = found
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

/// Smallest `u` in `[from, 1]` at which the height over uneven ground is no more than zero.
/// `length`: how far the ship moves against the ground in the whole piece, m. Each move is the
/// height divided by the steepest the ground gets, so nothing is passed over; only dips of less
/// than about [`FINEST`] are.
fn ground(height: &impl Fn(f64) -> f64, from: f64, length: f64) -> Option<f64> {
    let length = length.max(FINEST);
    let (mut above, mut u) = (from, from);
    loop {
        let h = height(u);
        if h <= 0.0 {
            let mut inside = u;
            for _ in 0..50 {
                let mid = 0.5 * (above + inside);
                if height(mid) > 0.0 {
                    above = mid;
                } else {
                    inside = mid;
                }
            }
            return Some(inside);
        }
        if u >= 1.0 {
            return None;
        }
        above = u;
        u = (u + (h / STEEPEST).max(FINEST) / length).min(1.0);
    }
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
        (p + d * k).length() < body.max_radius() + sag + MARGIN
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shape::Shape;
    use std::f64::consts::{PI, TAU};

    const T: f64 = 1.2e9;

    /// A state at `offset` from the centre of `body`, moving with `vel` against it.
    fn beside(body: Body, t: f64, offset: Vec3, vel: Vec3) -> State {
        let center = body.state(t);
        State { t, pos: center.pos + offset, vel: center.vel + vel }
    }

    /// The first contact of a straight flight from `offset` with `vel` against the body, flown in
    /// pieces of `step` seconds.
    fn fly(body: Body, offset: Vec3, vel: Vec3, step: f64, span: f64) -> Option<Impact> {
        let at = |t: f64| beside(body, t, offset + vel * (t - T), vel);
        let mut from = at(T);
        let mut bodies = positions_near(from.t, from.pos);
        while from.t < T + span {
            let to = at(from.t + step);
            let next = positions_near(to.t, to.pos);
            if let Some(hit) = contact((from, &bodies), (to, &next)) {
                return Some(hit);
            }
            (from, bodies) = (to, next);
        }
        None
    }

    fn directions() -> impl Iterator<Item = Vec3> {
        (0..40).map(|i| {
            let z = 1.0 - (f64::from(i) + 0.5) / 20.0;
            let (s, c) = (TAU * f64::from(i) * 0.618).sin_cos();
            Vec3::new(c, s, z * PI / 3.2).normalize()
        })
    }

    /// Falling straight down, the ship strikes where the ground of the turning body is.
    #[test]
    fn a_fall_ends_on_the_ground_as_it_is_turned() {
        for body in Body::SMALL {
            for up in directions() {
                let start = up * (1.3 * body.radius());
                let hit = fly(body, start, -up * 200.0, 1.0, 1_000.0).unwrap();
                let at = start - up * (200.0 * (hit.t - T));
                let ground = body.surface_radius(hit.t, at);
                assert_eq!(hit.obstacle, Obstacle::Body(body));
                assert!((at.length() - ground).abs() < 1.0, "{body:?}: {}", at.length() - ground);
                assert!((hit.normal - up).length() < 1e-6);
            }
        }
    }

    /// A pass that clears the ground strikes nothing, also where it dips inside the mean radius.
    #[test]
    fn low_places_can_be_flown_through() {
        let body = Body::Vesta;
        let shape = Shape::of(body).unwrap();
        // Straight down over the north pole, which lies well inside the mean radius.
        let north = body.orientation(T).rotate(Vec3::Z);
        let ground = body.surface_radius(T, north);
        assert!(ground < 0.95 * body.radius() && ground > shape.lowest * body.radius());
        let side = north.cross(Vec3::new(1.0, 0.0, 0.0)).normalize();
        let start = north * (ground + 3e3) - side * 5e3;
        assert_eq!(fly(body, start, side * 1e3, 1.0, 10.0), None);
        let low = north * (ground - 1e3) - side * 40e3;
        assert!(fly(body, low, side * 1e3, 1.0, 80.0).is_some());
    }

    /// Where and when does not depend on how the path is divided.
    #[test]
    fn the_impact_does_not_depend_on_the_steps() {
        for body in Body::SMALL {
            for up in directions().step_by(7) {
                let side = up.cross(Vec3::Z).normalize();
                let start = up * (1.4 * body.radius()) + side * (0.6 * body.radius());
                let vel = -up * 700.0;
                let fine = fly(body, start, vel, 0.125, 1_500.0).unwrap();
                for step in [1.0, 7.0, 60.0] {
                    let coarse = fly(body, start, vel, step, 1_500.0).unwrap();
                    assert!((coarse.t - fine.t).abs() < 0.05, "{body:?} {step}: {coarse:?}");
                }
            }
        }
    }
}
