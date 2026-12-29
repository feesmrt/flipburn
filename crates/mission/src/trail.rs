//! Die wirklich geflogene Bahn mit begrenztem Speicher.

use sim::Vec3;

/// Mehr Punkte hat die Spur samt aktuellem Ort nie.
pub const TRAIL_POINTS: usize = 4000;

#[derive(Clone, Debug)]
pub struct Trail {
    pub(crate) points: Vec<Vec3>,
}

impl Trail {
    pub fn new(start: Vec3) -> Self {
        Self { points: vec![start] }
    }

    /// Gespeicherte Punkte ohne den aktuellen Ort, höchstens
    /// `TRAIL_POINTS - 1`. Der erste ist immer der Start.
    pub fn points(&self) -> &[Vec3] {
        &self.points
    }

    pub fn push(&mut self, p: Vec3) {
        self.points.push(p);
        if self.points.len() >= TRAIL_POINTS {
            self.thin();
        }
    }

    /// Entfernt die Punkte, die am wenigsten zur Form beitragen, nie zwei
    /// benachbarte. Gerade Stücke werden so grob, Kurven bleiben fein.
    fn thin(&mut self) {
        let p = &self.points;
        let scores: Vec<f64> =
            p.windows(3).map(|w| distance_to_segment(w[1], w[0], w[2])).collect();
        let mut sorted = scores.clone();
        sorted.sort_by(f64::total_cmp);
        let median = sorted[sorted.len() / 2];
        let mut kept = vec![p[0]];
        let mut removed = false;
        for (i, score) in scores.iter().enumerate() {
            removed = !removed && *score <= median;
            if !removed {
                kept.push(p[i + 1]);
            }
        }
        kept.push(p[p.len() - 1]);
        self.points = kept;
    }
}

fn distance_to_segment(p: Vec3, a: Vec3, b: Vec3) -> f64 {
    let d = b - a;
    let k = ((p - a).dot(d) / d.dot(d).max(f64::MIN_POSITIVE)).clamp(0.0, 1.0);
    (p - a - d * k).length()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stays_bounded_and_keeps_shape() {
        // Lange Gerade mit einem engen Kreis am Ende.
        let point = |i: u32| {
            if i < 100_000 {
                Vec3::new(f64::from(i) * 1e3, 0.0, 0.0)
            } else {
                let a = f64::from(i) * 0.02;
                Vec3::new(1e8 + 1e6 * a.cos(), 1e6 * a.sin(), 0.0)
            }
        };
        let mut trail = Trail::new(point(0));
        for i in 1..101_000 {
            trail.push(point(i));
            assert!(trail.points().len() < TRAIL_POINTS);
        }
        assert_eq!(trail.points()[0], point(0));
        assert_eq!(*trail.points().last().unwrap(), point(100_999));
        // Jeder Punkt des Kreises liegt noch dicht an der Spur.
        for i in (100_000..101_000).step_by(7) {
            let off = trail
                .points()
                .windows(2)
                .map(|w| distance_to_segment(point(i), w[0], w[1]))
                .fold(f64::INFINITY, f64::min);
            assert!(off < 2e3, "{i}: {off}");
        }
    }
}
