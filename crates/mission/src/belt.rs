//! The asteroid belt as a picture for the map: points spread like the real belt, from 2.1 to
//! 3.3 AU with the Kirkwood gaps, each on its own Kepler orbit. Nothing of it pulls or can be
//! hit: the belt is so empty that one never meets a rock by chance. The same points every time
//! and everywhere, from a small generator with a fixed seed.

use sim::{AU, Body, Vec3, debris::Rng};
use std::{cell::RefCell, f64::consts::TAU, sync::OnceLock};

/// How many points stand for the belt.
pub const COUNT: usize = 2000;
/// Inner edge in m.
pub const INNER: f64 = 2.1 * AU;
/// Outer edge in m.
pub const OUTER: f64 = 3.3 * AU;
/// The places are computed again once the time has moved this far, in s: the fastest point moves
/// 0.01 AU meanwhile at most, less than a pixel with the whole belt on screen.
pub const STEP: f64 = 6.0 * 3600.0;

/// The gaps that resonances with Jupiter have cleared: middle and half width in AU (3:1, 5:2,
/// 7:3 and the 2:1 at the outer edge).
pub const GAPS: [(f64, f64); 4] = [(2.502, 0.028), (2.825, 0.022), (2.958, 0.018), (3.279, 0.03)];

/// The orbit of one point.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rock {
    /// Semi-major axis in m.
    pub a: f64,
    /// Eccentricity.
    pub e: f64,
    /// Mean anomaly at J2000, radians.
    pub mean: f64,
    /// Mean motion in rad/s.
    motion: f64,
    /// Axes of the ellipse in the ecliptic: towards the perihelion with length `a`, and across
    /// it with the length of the minor axis.
    major: Vec3,
    minor: Vec3,
}

impl Rock {
    /// Inclination to the ecliptic in radians.
    pub fn inclination(&self) -> f64 {
        let normal = self.major.cross(self.minor).normalize();
        normal.z.clamp(-1.0, 1.0).acos()
    }

    /// Heliocentric place in m at `t` s since J2000.
    pub fn position(&self, t: f64) -> Vec3 {
        let mean = (self.mean + self.motion * t).rem_euclid(TAU);
        // A few Newton steps are plenty for these round orbits.
        let mut ecc = mean + self.e * mean.sin();
        for _ in 0..4 {
            let (s, c) = ecc.sin_cos();
            ecc -= (ecc - self.e * s - mean) / (1.0 - self.e * c);
        }
        let (s, c) = ecc.sin_cos();
        self.major * (c - self.e) + self.minor * s
    }
}

/// How full the belt is at `au` astronomical units from the Sun, 0 to 1: thinner at the inner
/// and outer edge, thickest in the middle and outer parts, empty in the gaps.
fn density(au: f64) -> f64 {
    let in_gap = GAPS.iter().any(|&(middle, half)| (au - middle).abs() < half);
    if in_gap {
        return 0.0;
    }
    match au {
        a if a < 2.25 => 0.35,
        a if a < 2.5 => 0.75,
        a if a < 2.82 => 0.9,
        a if a < 2.96 => 0.6,
        _ => 1.0,
    }
}

/// A Rayleigh distributed number with the parameter `sigma`, at most `most`.
fn rayleigh(rng: &mut Rng, sigma: f64, most: f64) -> f64 {
    (sigma * (-2.0 * (1.0 - rng.unit()).ln()).sqrt()).min(most)
}

/// The orbits of the points, made once.
pub fn rocks() -> &'static [Rock] {
    static ROCKS: OnceLock<Vec<Rock>> = OnceLock::new();
    ROCKS.get_or_init(|| {
        let mut rng = Rng(0x0000_BE17);
        (0..COUNT)
            .map(|_| {
                let au = loop {
                    let au = rng.range(INNER / AU, OUTER / AU);
                    if rng.unit() < density(au) {
                        break au;
                    }
                };
                let a = au * AU;
                let e = rayleigh(&mut rng, 0.09, 0.3);
                let inclination = rayleigh(&mut rng, 0.12, 0.45);
                let (node, argument) = (rng.range(0.0, TAU), rng.range(0.0, TAU));
                let mean = rng.range(0.0, TAU);
                let (so, co) = node.sin_cos();
                let (sw, cw) = argument.sin_cos();
                let (si, ci) = inclination.sin_cos();
                let major = Vec3::new(cw * co - sw * so * ci, cw * so + sw * co * ci, sw * si);
                let minor = Vec3::new(-sw * co - cw * so * ci, -sw * so + cw * co * ci, cw * si);
                Rock {
                    a,
                    e,
                    mean,
                    motion: (Body::Sun.mu() / (a * a * a)).sqrt(),
                    major: major * a,
                    minor: minor * (a * (1.0 - e * e).sqrt()),
                }
            })
            .collect()
    })
}

/// Calls `with` with the places of all points at `t`, to within [`STEP`]. They are kept until
/// the time has moved on by that.
pub fn places<R>(t: f64, with: impl FnOnce(&[Vec3]) -> R) -> R {
    thread_local! {
        static PLACES: RefCell<(f64, Vec<Vec3>)> = const { RefCell::new((f64::NAN, Vec::new())) };
    }
    let step = (t / STEP).floor() * STEP;
    PLACES.with(|cache| {
        let mut cache = cache.borrow_mut();
        if cache.0 != step {
            *cache = (step, rocks().iter().map(|r| r.position(step)).collect());
        }
        with(&cache.1)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spread_like_the_belt_with_its_gaps() {
        let rocks = rocks();
        assert_eq!(rocks.len(), COUNT);
        let au = |r: &Rock| r.a / AU;
        assert!(rocks.iter().all(|r| (2.1..3.3).contains(&au(r))));
        assert!(rocks.iter().all(|r| r.e <= 0.3 && r.inclination() <= 0.46));
        for (middle, half) in GAPS {
            let inside = rocks.iter().filter(|r| (au(r) - middle).abs() < half).count();
            assert_eq!(inside, 0, "gap at {middle}");
        }
        // Beside each inner gap there is something.
        for (middle, half) in &GAPS[..3] {
            for edge in [middle - half - 0.03, middle + half] {
                let near = rocks.iter().filter(|r| (edge..edge + 0.03).contains(&au(r))).count();
                assert!(near > 5, "{near} at {edge}");
            }
        }
        let mean = |f: fn(&Rock) -> f64| rocks.iter().map(f).sum::<f64>() / COUNT as f64;
        assert!((2.6..2.8).contains(&mean(|r| r.a / AU)));
        assert!((0.08..0.14).contains(&mean(|r| r.e)));
        assert!((6.0..11.0).contains(&mean(Rock::inclination).to_degrees()));
    }

    #[test]
    fn the_same_points_every_time_and_they_move() {
        let t = sim::time::from_date(2035, 9, 10);
        let first = places(t, <[Vec3]>::to_vec);
        places(t + 1e8, |_| {});
        assert_eq!(places(t, <[Vec3]>::to_vec), first);
        // Whenever within a step, and computed afresh.
        let step = (t / STEP).floor() * STEP;
        assert_eq!(first[7], rocks()[7].position(step));
        assert_eq!(places(step, <[Vec3]>::to_vec), first);
        // Between 2 and 4 AU from the Sun, and each one Kepler period later back again.
        for (rock, &at) in rocks().iter().zip(&first).step_by(97) {
            assert!((1.4..4.4).contains(&(at.length() / AU)));
            let period = TAU / rock.motion;
            assert!((rock.position(step + period) - at).length() < 1.0);
        }
    }
}
