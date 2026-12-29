//! A flown path that can be sampled at any time: the reference the autopilot
//! follows.
//!
//! Between two nodes (the integration steps) position and velocity are
//! interpolated by a cubic Hermite spline through both. The state therefore
//! depends on the time alone.

use crate::{State, autopilot::Plan};

/// Below this length in s the interpolation is linear: the rounding of the
/// positions divided by the length would distort the velocity.
const MIN_SEGMENT: f64 = 1e-2;

/// The path of a flight as nodes with position and velocity.
#[derive(Clone, Debug)]
pub struct Track {
    /// Never empty, times strictly increasing.
    states: Vec<State>,
}

impl Track {
    /// Flies the plan and keeps the start and all integration steps.
    pub fn from_plan(plan: &Plan) -> Self {
        let mut states = vec![plan.start];
        plan.fly(|s| states.push(*s));
        Self { states }
    }

    /// Like [`Track::from_plan`] for plans from files: `None` if a phase needs
    /// more than `attempts` step attempts.
    pub fn from_plan_bounded(plan: &Plan, attempts: u64) -> Option<Self> {
        let mut states = vec![plan.start];
        plan.fly_bounded(attempts, |s| states.push(*s)).then_some(Self { states })
    }

    /// State at time `t` (seconds since J2000); outside the path, and for NaN,
    /// the first or the last node.
    pub fn sample(&self, t: f64) -> State {
        if t.is_nan() || t <= self.start().t {
            return *self.start();
        }
        let i = self.states.partition_point(|s| s.t <= t);
        let a = self.states[i - 1];
        match self.states.get(i) {
            Some(&b) if t > a.t => hermite(a, b, t),
            _ => a,
        }
    }

    /// The nodes in time order.
    pub fn states(&self) -> &[State] {
        &self.states
    }
    /// The first node.
    pub fn start(&self) -> &State {
        &self.states[0]
    }
    /// The last node.
    pub fn end(&self) -> &State {
        &self.states[self.states.len() - 1]
    }
    /// Time from the first to the last node in s.
    pub fn duration(&self) -> f64 {
        self.end().t - self.start().t
    }
}

/// State at `t` between the nodes `a` and `b` from the cubic Hermite
/// polynomial.
pub(crate) fn hermite(a: State, b: State, t: f64) -> State {
    let h = b.t - a.t;
    let u = (t - a.t) / h;
    let d = b.pos - a.pos;
    if h < MIN_SEGMENT {
        return State { t, pos: a.pos + d * u, vel: a.vel + (b.vel - a.vel) * u };
    }
    let w = 1.0 - u;
    // Relative to `a.pos`, so that the large coordinates do not cancel.
    let pos =
        a.pos + d * (u * u * (3.0 - 2.0 * u)) + (a.vel * (w * w * u) - b.vel * (u * u * w)) * h;
    let vel = d * (6.0 * u * w / h) + a.vel * (w * (1.0 - 3.0 * u)) + b.vel * (u * (3.0 * u - 2.0));
    State { t, pos, vel }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Body, G0, Vec3,
        autopilot::{Target, flip_and_burn},
        ephemeris::gravity,
        integrator::{Tolerance, dopri5},
        time::{DAY, from_date},
    };

    fn plan(g: f64, date: f64, flip: f64) -> Option<Plan> {
        let side = (Body::Mars.position(date) - Body::Earth.position(date)).cross(Vec3::Z);
        let start = Target::circular_orbit(Body::Earth, 42_164e3, side, Vec3::Z).state(date);
        let target = Target::circular_orbit(Body::Mars, 20_428e3, side, Vec3::Z);
        flip_and_burn(start, &target, g * G0, flip).ok()
    }

    /// Largest deviation (position, velocity, longest step) from a more
    /// accurate integration started at the beginning of every segment.
    fn worst(plan: &Plan, track: &Track) -> (f64, f64, f64) {
        let tol = Tolerance { pos: 1e-4, vel: 1e-7 };
        let mut worst = (0.0_f64, 0.0_f64, 0.0_f64);
        for w in track.states().windows(2) {
            let h = w[1].t - w[0].t;
            let thrust = plan.thrust(w[0].t + 0.5 * h);
            let mut exact = w[0];
            for k in 1..8 {
                let t = w[0].t + h * f64::from(k) / 8.0;
                exact = dopri5(exact, t, tol, |t, p| gravity(t, p) + thrust, |_| {});
                let s = track.sample(t);
                worst.0 = worst.0.max((s.pos - exact.pos).length());
                worst.1 = worst.1.max((s.vel - exact.vel).length());
            }
            worst.2 = worst.2.max(h);
        }
        worst
    }

    #[test]
    fn interpolation_stays_within_1000_m() {
        for g in [0.1, 0.3, 1.0] {
            for (date, flip) in [
                (from_date(2035, 9, 10), 120.0),
                (from_date(2036, 1, 15), 120.0),
                (from_date(2036, 4, 1), 0.0),
            ] {
                let plan = plan(g, date, flip).unwrap();
                let track = Track::from_plan(&plan);
                let (pos, vel, h) = worst(&plan, &track);
                println!(
                    "{g} g, {date}, flip {flip}: {} nodes, longest step {h:.0} s, \
                     {pos:.3} m, {vel:.6} m/s",
                    track.states().len()
                );
                assert!(pos < 1000.0, "{pos} m");
                assert!(track.duration() > DAY);
            }
        }
    }

    #[test]
    fn nodes_are_exact_and_ends_clamp() {
        let plan = plan(0.3, from_date(2035, 9, 10), 120.0).unwrap();
        let track = Track::from_plan(&plan);
        assert_eq!(*track.end(), plan.fly(|_| {}));
        assert_eq!(*track.start(), plan.start);
        for s in track.states() {
            assert_eq!(track.sample(s.t), *s);
        }
        assert!(track.states().windows(2).all(|w| w[0].t < w[1].t));
        assert_eq!(track.sample(f64::NEG_INFINITY), plan.start);
        assert_eq!(track.sample(f64::NAN), plan.start);
        assert_eq!(track.sample(f64::INFINITY), *track.end());
    }

    #[test]
    fn tiny_and_cubic_segments() {
        // Hermite reproduces x = t³ exactly.
        let cubic = |t: f64| State {
            t,
            pos: Vec3::new(t * t * t, 0.0, 0.0),
            vel: Vec3::new(3.0 * t * t, 0.0, 0.0),
        };
        let track = Track { states: vec![cubic(0.0), cubic(2.0), cubic(2.0 + 1e-6)] };
        let (s, e) = (track.sample(0.5), cubic(0.5));
        assert!((s.pos - e.pos).length() < 1e-12 && (s.vel - e.vel).length() < 1e-12);
        let (s, e) = (track.sample(2.0 + 5e-7), cubic(2.0 + 5e-7));
        assert!((s.pos - e.pos).length() < 1e-9 && (s.vel - e.vel).length() < 1e-9);
    }
}
