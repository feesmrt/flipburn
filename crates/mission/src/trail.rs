//! The path actually flown, in bounded memory. Points are heliocentric positions in the ecliptic
//! frame, in metres. New points are appended; when the limit is reached the trail is thinned where
//! it is straightest, so the start and the shape of curves survive.

use sim::Vec3;

/// The trail including the current position never has more points than this.
pub const TRAIL_POINTS: usize = 4000;

/// The recorded path of the ship, see the [module docs](self).
#[derive(Clone, Debug)]
pub struct Trail {
    pub(crate) points: Vec<Vec3>,
}

impl Trail {
    /// A trail that consists of the start position only.
    pub fn new(start: Vec3) -> Self {
        Self { points: vec![start] }
    }

    /// The stored points without the current position, at most `TRAIL_POINTS - 1`. The first one is
    /// always the start.
    pub fn points(&self) -> &[Vec3] {
        &self.points
    }

    /// Appends a position and thins the trail if it is full.
    pub fn push(&mut self, p: Vec3) {
        self.points.push(p);
        if self.points.len() >= TRAIL_POINTS {
            self.thin();
        }
    }

    /// Removes the points that contribute least to the shape, never two neighbours. Straight
    /// stretches become coarse, curves stay fine.
    ///
    /// A point's score is its distance from the segment between its neighbours; points with a score
    /// up to the median are candidates.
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
        // A long straight line with a tight circle at the end.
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
        // Every point of the circle still lies close to the trail.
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
