//! Aufschlag: die erste Berührung eines Körpers, im Flug und in der Vorschau.
//!
//! Gerechnet wird relativ zum Körper. Zwischen zwei Zuständen gilt das Stück
//! als Parabel aus Orten und Geschwindigkeiten, so tunnelt auch ein schnelles
//! oder streifendes Schiff nicht hindurch.

use crate::{
    Body, State, Vec3,
    ephemeris::{gravity_from, positions},
    integrator::{Tolerance, dopri5, leapfrog},
    track::hermite,
};

type Bodies = [Vec3; Body::ALL.len()];

/// Längstes Stück der Vorschau, das als Parabel gilt, in s.
const PIECE: f64 = 600.0;
/// Reserve der Grobprüfung der Vorschau in m.
const MARGIN: f64 = 5e3;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Impact {
    /// Zeitpunkt der ersten Berührung.
    pub t: f64,
    pub body: Body,
    /// Vom Körpermittelpunkt zum Aufschlagpunkt, Einheitsvektor (Welt).
    pub normal: Vec3,
    /// Geschwindigkeit relativ zum Körper.
    pub velocity: Vec3,
}

/// Erste Berührung zwischen zwei Zuständen, jeweils mit den [`positions`] zu
/// ihrer Zeit.
pub fn contact(from: (State, &Bodies), to: (State, &Bodies)) -> Option<Impact> {
    let ((a, before), (b, after)) = (from, to);
    let h = b.t - a.t;
    // Durchhang der Parabel gegenüber der Sehne.
    let bend = (b.vel - a.vel) * (0.5 * h);
    let mut first: Option<(f64, Body, Vec3)> = None;
    for (i, body) in Body::ALL.into_iter().enumerate() {
        let (p, q) = (a.pos - before[i], b.pos - after[i]);
        let d = q - p;
        let radius = body.radius();
        let reach = radius + d.length() + 0.25 * bend.length();
        if p.dot(p) > reach * reach {
            continue;
        }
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
            body,
            normal: offset.normalize(),
            velocity: a.vel + (b.vel - a.vel) * u - body.state(t).vel,
        }
    })
}

/// Kleinstes `u` in `[0, 1]`, bei dem `at(u)` höchstens `radius` lang ist. Der
/// Abstand hat auf dem Stück höchstens ein Minimum.
fn entry(at: &impl Fn(f64) -> Vec3, radius: f64) -> Option<f64> {
    let square = |u: f64| at(u).dot(at(u));
    let limit = radius * radius;
    if square(0.0) <= limit {
        return Some(0.0);
    }
    // Minimum durch Dreiteilung, dann der Eintritt davor durch Halbierung.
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

/// Schwere für Vorschauen: tief im Körper gedämpft, sonst rechnet der adaptive
/// Integrator eine Bahn durch den Mittelpunkt in winzigen Schritten.
pub(crate) fn coast_gravity(t: f64, pos: Vec3) -> Vec3 {
    let bodies = positions(t);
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

/// Erste Berührung auf einer Bahn, z. B. aus
/// [`crate::Vessel::predict_coast`], auf etwa 1 s genau. `thrust` ist der
/// Schub zur Zeit `t`, auf jedem Schritt der Bahn konstant.
///
/// Erst wird grob auf interpolierten Stücken geprüft; was nahe kommt, wird ab
/// der Stützstelle in Schritten von 1 s nachgeflogen.
pub fn find_impact(path: &[State], thrust: impl Fn(f64) -> Vec3) -> Option<Impact> {
    let mut bodies = positions(path.first()?.t);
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
            let next = positions(to.t);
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

fn near(from: (State, &Bodies), to: (State, &Bodies)) -> bool {
    let ((a, before), (b, after)) = (from, to);
    let sag = (b.vel - a.vel).length() * (b.t - a.t) / 8.0;
    Body::ALL.into_iter().enumerate().any(|(i, body)| {
        let p = a.pos - before[i];
        let d = b.pos - after[i] - p;
        let k = (-p.dot(d) / d.dot(d).max(f64::MIN_POSITIVE)).clamp(0.0, 1.0);
        (p + d * k).length() < body.radius() + sag + MARGIN
    })
}

/// Fliegt ab `node` bis `begin` und sucht von dort in Sekundenschritten bis
/// `end`.
fn refine(
    node: State,
    begin: f64,
    end: f64,
    acc: impl Fn(f64, Vec3) -> Vec3 + Copy,
) -> Option<Impact> {
    let mut s = dopri5(node, begin, Tolerance::default(), acc, |_| {});
    let mut bodies = positions(s.t);
    while s.t < end {
        let next = leapfrog(s, (end - s.t).min(1.0), acc);
        if next.t <= s.t {
            break;
        }
        let after = positions(next.t);
        if let Some(hit) = contact((s, &bodies), (next, &after)) {
            return Some(hit);
        }
        (s, bodies) = (next, after);
    }
    None
}
