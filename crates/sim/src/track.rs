//! Geflogene Bahn, zu jeder Zeit abtastbar.
//!
//! Zwischen zwei Stützstellen wird kubisch nach Hermite aus Position und
//! Geschwindigkeit interpoliert. Der Zustand hängt damit nur von der Zeit ab.

use crate::{State, autopilot::Plan};

/// Darunter linear: die Rundung der Positionen geteilt durch die Länge würde
/// die Geschwindigkeit verfälschen.
const MIN_SEGMENT: f64 = 1e-2;

#[derive(Clone, Debug)]
pub struct Track {
    /// Nie leer, Zeiten streng steigend.
    states: Vec<State>,
}

impl Track {
    /// Fliegt den Plan ab und merkt sich Start und alle Integrationsschritte.
    pub fn from_plan(plan: &Plan) -> Self {
        let mut states = vec![plan.start];
        plan.fly(|s| states.push(*s));
        Self { states }
    }

    /// Wie [`Track::from_plan`] für Pläne aus Dateien: `None`, wenn eine Phase
    /// mehr als `attempts` Schrittversuche braucht.
    pub fn from_plan_bounded(plan: &Plan, attempts: u64) -> Option<Self> {
        let mut states = vec![plan.start];
        plan.fly_bounded(attempts, |s| states.push(*s)).then_some(Self { states })
    }

    /// Zustand zur Zeit `t`, außerhalb der Bahn der erste bzw. letzte.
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

    pub fn states(&self) -> &[State] {
        &self.states
    }
    pub fn start(&self) -> &State {
        &self.states[0]
    }
    pub fn end(&self) -> &State {
        &self.states[self.states.len() - 1]
    }
    pub fn duration(&self) -> f64 {
        self.end().t - self.start().t
    }
}

pub(crate) fn hermite(a: State, b: State, t: f64) -> State {
    let h = b.t - a.t;
    let u = (t - a.t) / h;
    let d = b.pos - a.pos;
    if h < MIN_SEGMENT {
        return State { t, pos: a.pos + d * u, vel: a.vel + (b.vel - a.vel) * u };
    }
    let w = 1.0 - u;
    // Relativ zu `a.pos`, damit sich die großen Koordinaten nicht auslöschen.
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

    /// Größte Abweichung (Position, Geschwindigkeit, längster Schritt) von
    /// einer genaueren Integration ab dem Anfang jedes Segments.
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
                    "{g} g, {date}, Wende {flip}: {} Stützstellen, längster Schritt {h:.0} s, \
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
        // x = t³ wird von Hermite exakt getroffen.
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
