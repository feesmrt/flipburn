//! The shapes of the four large asteroids: a three-axial ellipsoid with a few large basins and
//! peaks, given as the distance of the ground from the centre over the direction in the body frame
//! ([`crate::rotation`]: +X prime meridian, +Y 90° east, +Z north). It is the only source of the
//! shape: [`crate::impact`] finds where the ship strikes it, and the shader that draws the bodies
//! gets the same numbers (`mission::globe::rock`). All other bodies are spheres.
//!
//! The formula, with lengths in mean radii ([`Body::radius`]) and `a` the semi-axes: a direction
//! `n` has the ellipsoid direction `u = unit(n / a)` (component by component), and the ground lies
//! `(1 + h(u)) / |n / a|` from the centre. `h` is the sum of the features: with
//! `x = |u − centre| / reach`, and 0 from `x = 2` on,
//!
//! `h = −depth·max(1 − x², 0)² + rim·exp(−((x − 1) / RIM_WIDTH)²) + peak·exp(−(x / core)²)`.
//!
//! Sizes after Dawn for Ceres (964.4 × 964.2 × 891.8 km) and Vesta (572.6 × 557.2 × 446.4 km) and
//! after VLT/SPHERE for Pallas (568 × 532 × 448 km, Marsset et al. 2020) and Hygiea (450 × 430 ×
//! 424 km, Vernazza et al. 2020). Only the ratios of the axes are used: all are scaled so that the
//! mean over all directions is [`Body::radius`]. The places and sizes of Occator, Ahuna Mons,
//! Kerwan and Rheasilvia are the real ones (rounded); their depths and heights are estimates.
//! Veneneia's place, all craters of Pallas but the southern basin, and all of Hygiea's are
//! invented. The book (`physics/shapes.md`) lists sources.

use crate::{Body, Vec3};
use std::sync::OnceLock;

/// Width of the raised rim of a basin, as a share of its reach.
pub const RIM_WIDTH: f64 = 0.28;

/// The height above the ground changes by less than this per length moved, in any direction.
pub const STEEPEST: f64 = 1.6;

/// A basin or a peak, in mean radii.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Feature {
    /// Ellipsoid direction of the middle (unit vector `u`, body frame).
    pub centre: Vec3,
    /// Radius of the basin as a chord of the unit sphere.
    pub reach: f64,
    /// Depth of the middle below the ellipsoid.
    pub depth: f64,
    /// Height of the raised rim.
    pub rim: f64,
    /// Height of the central peak (or of a lone mountain).
    pub peak: f64,
    /// Width of the peak as a share of the reach.
    pub core: f64,
}

impl Feature {
    /// What it adds to `h` in the ellipsoid direction `u`.
    pub fn height(&self, u: Vec3) -> f64 {
        let x = (u - self.centre).length() / self.reach;
        if x >= 2.0 {
            return 0.0;
        }
        let bowl = (1.0 - x * x).max(0.0);
        let rim = (x - 1.0) / RIM_WIDTH;
        let core = x / self.core;
        -self.depth * bowl * bowl + self.rim * (-rim * rim).exp() + self.peak * (-core * core).exp()
    }
}

/// The shape of one asteroid.
#[derive(Clone, Debug, PartialEq)]
pub struct Shape {
    /// Semi-axes along X, Y and Z in mean radii.
    pub axes: Vec3,
    /// The large basins and peaks.
    pub features: Vec<Feature>,
    /// No part of the ground is closer to the centre than this, in mean radii.
    pub lowest: f64,
    /// No part of the ground is farther from the centre than this, in mean radii.
    pub highest: f64,
    /// Bounds of `h`, for the ray march of the shader.
    pub dip: f64,
    /// See [`Shape::dip`].
    pub rise: f64,
}

/// A feature as it is written down: latitude and east longitude of its middle in degrees, its
/// radius in km along the ground, and depth, rim, peak and core of [`Feature`].
struct Spec(f64, f64, f64, f64, f64, f64, f64);

/// Directions spread evenly over the sphere (Fibonacci lattice).
fn spread(n: u32) -> impl Iterator<Item = Vec3> {
    let golden = std::f64::consts::PI * (3.0 - 5f64.sqrt());
    (0..n).map(move |i| {
        let z = 1.0 - (2.0 * f64::from(i) + 1.0) / f64::from(n);
        let (s, c) = (golden * f64::from(i)).sin_cos();
        let r = (1.0 - z * z).sqrt();
        Vec3::new(r * c, r * s, z)
    })
}

fn divide(n: Vec3, axes: Vec3) -> Vec3 {
    Vec3::new(n.x / axes.x, n.y / axes.y, n.z / axes.z)
}

impl Shape {
    /// `km`: measured semi-axes in km; `size`: the mean radius in km for the feature radii.
    fn new(km: [f64; 3], size: f64, specs: &[Spec]) -> Self {
        let axes = Vec3::new(km[0], km[1], km[2]) * (1.0 / size);
        let features = specs
            .iter()
            .map(|&Spec(lat, lon, radius, depth, rim, peak, core)| {
                let (lat, lon) = (lat.to_radians(), lon.to_radians());
                let n = Vec3::new(lat.cos() * lon.cos(), lat.cos() * lon.sin(), lat.sin());
                let reach = 2.0 * (0.5 * radius / size).sin();
                Feature { centre: divide(n, axes).normalize(), reach, depth, rim, peak, core }
            })
            .collect();
        let mut shape = Self { axes, features, lowest: 0.0, highest: 0.0, dip: 0.0, rise: 0.0 };
        // Scale the axes so that the mean distance of the ground is the mean radius.
        const N: u32 = 40_000;
        let mean = spread(N).map(|n| shape.radius(n)).sum::<f64>() / f64::from(N);
        shape.axes = shape.axes * (1.0 / mean);
        // Bounds from many directions and the middles, with a margin for what lies between.
        const MARGIN: f64 = 0.004;
        let middles = shape.features.iter().map(|f| f.centre);
        let (mut low, mut high, mut dip, mut rise) = (f64::MAX, 0f64, 0f64, 0f64);
        for u in spread(N).chain(middles) {
            let h = shape.height(u);
            let r = Vec3::new(u.x * shape.axes.x, u.y * shape.axes.y, u.z * shape.axes.z).length()
                * (1.0 + h);
            (low, high) = (low.min(r), high.max(r));
            (dip, rise) = (dip.min(h), rise.max(h));
        }
        (shape.lowest, shape.highest) = (low - MARGIN, high + MARGIN);
        (shape.dip, shape.rise) = (dip - MARGIN, rise + MARGIN);
        shape
    }

    /// `h` in the ellipsoid direction `u`.
    pub fn height(&self, u: Vec3) -> f64 {
        self.features.iter().map(|f| f.height(u)).sum()
    }

    /// Distance of the ground from the centre in the direction `n` (unit vector, body frame), in
    /// mean radii.
    pub fn radius(&self, n: Vec3) -> f64 {
        let q = divide(n, self.axes);
        let length = q.length();
        (1.0 + self.height(q * (1.0 / length))) / length
    }

    /// Outward normal of the ground in the direction `n` (body frame).
    pub fn normal(&self, n: Vec3) -> Vec3 {
        const STEP: f64 = 1e-4;
        let off = |p: Vec3| p.length() - self.radius(p.normalize());
        let p = n * self.radius(n);
        let along = |axis: Vec3| off(p + axis * STEP) - off(p - axis * STEP);
        Vec3::new(along(Vec3::new(1.0, 0.0, 0.0)), along(Vec3::new(0.0, 1.0, 0.0)), along(Vec3::Z))
            .normalize()
    }

    /// The shape of `body`; `None` for the bodies that are spheres.
    pub fn of(body: Body) -> Option<&'static Self> {
        static SHAPES: [OnceLock<Shape>; 4] = [const { OnceLock::new() }; 4];
        let i = Body::SMALL.iter().position(|&b| b == body)?;
        Some(SHAPES[i].get_or_init(|| build(body)))
    }
}

fn build(body: Body) -> Shape {
    let size = body.radius() / 1e3;
    match body {
        // Nearly round and flattened: Occator, Kerwan, Yalode and the lone Ahuna Mons.
        Body::Ceres => Shape::new(
            [482.2, 482.1, 445.9],
            size,
            &[
                Spec(19.8, 239.3, 46.0, 0.009, 0.0025, 0.0, 0.3),
                Spec(-10.8, 122.6, 142.0, 0.012, 0.003, 0.0, 0.3),
                Spec(-42.6, 292.5, 130.0, 0.010, 0.003, 0.0, 0.3),
                Spec(-10.5, 316.2, 19.0, 0.0, 0.0, 0.010, 0.6),
                Spec(45.0, 40.0, 120.0, 0.008, 0.002, 0.0, 0.3),
            ],
        ),
        // Lopsided: Rheasilvia with its peak at the south pole and the older Veneneia under it.
        Body::Vesta => Shape::new(
            [286.3, 278.6, 230.5],
            size,
            &[
                Spec(-71.95, 86.3, 250.0, 0.150, 0.050, 0.130, 0.27),
                Spec(-48.0, 180.0, 195.0, 0.050, 0.014, 0.0, 0.3),
            ],
        ),
        // A golf ball: a large southern basin and many large craters.
        Body::Pallas => Shape::new(
            [284.0, 266.0, 239.0],
            size,
            &[
                Spec(-80.0, 40.0, 190.0, 0.125, 0.015, 0.015, 0.25),
                Spec(8.0, 10.0, 125.0, 0.085, 0.011, 0.0, 0.3),
                Spec(35.0, 85.0, 90.0, 0.070, 0.009, 0.0, 0.3),
                Spec(-18.0, 95.0, 75.0, 0.060, 0.008, 0.0, 0.3),
                Spec(12.0, 160.0, 105.0, 0.075, 0.010, 0.0, 0.3),
                Spec(55.0, 210.0, 100.0, 0.065, 0.009, 0.0, 0.3),
                Spec(-30.0, 205.0, 85.0, 0.065, 0.009, 0.0, 0.3),
                Spec(0.0, 255.0, 95.0, 0.080, 0.010, 0.0, 0.3),
                Spec(28.0, 315.0, 115.0, 0.080, 0.011, 0.0, 0.3),
                Spec(-42.0, 320.0, 70.0, 0.055, 0.007, 0.0, 0.3),
                Spec(68.0, 20.0, 70.0, 0.050, 0.007, 0.0, 0.3),
            ],
        ),
        // Almost round, no large basin; a few broad and shallow hollows.
        _ => Shape::new(
            [225.0, 215.0, 212.0],
            size,
            &[
                Spec(20.0, 30.0, 90.0, 0.018, 0.005, 0.0, 0.3),
                Spec(-35.0, 150.0, 75.0, 0.015, 0.004, 0.0, 0.3),
                Spec(45.0, 260.0, 60.0, 0.014, 0.004, 0.0, 0.3),
            ],
        ),
    }
}

impl Body {
    /// Distance of the ground from the centre in m below the place `offset` (from the centre,
    /// world axes) at time `t`. The mean radius for the spheres.
    pub fn surface_radius(self, t: f64, offset: Vec3) -> f64 {
        match Shape::of(self) {
            Some(shape) => {
                let n = self.orientation(t).inverse().rotate(offset.normalize());
                self.radius() * shape.radius(n)
            }
            None => self.radius(),
        }
    }

    /// Outward normal of the ground (world axes) below `offset` at time `t`.
    pub fn surface_normal(self, t: f64, offset: Vec3) -> Vec3 {
        let up = offset.normalize();
        match Shape::of(self) {
            Some(shape) => {
                let turn = self.orientation(t);
                turn.rotate(shape.normal(turn.inverse().rotate(up)))
            }
            None => up,
        }
    }

    /// No part of the ground is farther from the centre than this, in m.
    pub fn max_radius(self) -> f64 {
        self.radius() * Shape::of(self).map_or(1.0, |s| s.highest)
    }

    /// No part of the ground is closer to the centre than this, in m.
    pub fn min_radius(self) -> f64 {
        self.radius() * Shape::of(self).map_or(1.0, |s| s.lowest)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(body: Body, lat: f64, lon: f64) -> f64 {
        let (lat, lon) = (lat.to_radians(), lon.to_radians());
        let n = Vec3::new(lat.cos() * lon.cos(), lat.cos() * lon.sin(), lat.sin());
        Shape::of(body).unwrap().radius(n) * body.radius() / 1e3
    }

    #[test]
    fn mean_radius_is_the_bodys_and_the_bounds_hold() {
        for body in Body::SMALL {
            let shape = Shape::of(body).unwrap();
            let mean = spread(100_000).map(|n| shape.radius(n)).sum::<f64>() / 1e5;
            assert!((mean - 1.0).abs() < 1e-3, "{body:?}: {mean}");
            for n in spread(77_777) {
                let r = shape.radius(n);
                assert!(r > shape.lowest && r < shape.highest, "{body:?}: {r}");
            }
            println!("{body:?}: {} to {}", shape.lowest, shape.highest);
        }
        for body in Body::ALL.into_iter().filter(|b| !b.is_small()) {
            assert!(Shape::of(body).is_none() && body.max_radius() == body.radius());
        }
    }

    /// The largest extents along the three axes against the measured ones, 5 % at most off (the basins take part).
    #[test]
    fn sizes_are_the_measured_ones() {
        for (body, km) in [
            (Body::Ceres, [964.4, 964.2, 891.8]),
            (Body::Vesta, [572.6, 557.2, 446.4]),
            (Body::Pallas, [568.0, 532.0, 448.0]),
            (Body::Hygiea, [450.0, 430.0, 424.0]),
        ] {
            let got = [
                at(body, 0.0, 0.0) + at(body, 0.0, 180.0),
                at(body, 0.0, 90.0) + at(body, 0.0, 270.0),
                at(body, 90.0, 0.0) + at(body, -90.0, 0.0),
            ];
            // Only the ratios count: the mean radius is the body's.
            let scale = f64::cbrt(km[0] * km[1] * km[2]) / (2.0 * body.radius() / 1e3);
            let shape = Shape::of(body).unwrap();
            for i in 0..3 {
                let want = km[i] / scale;
                println!("{body:?} axis {i}: {} of {want}, {:?}", got[i], shape.axes);
                assert!((got[i] / want - 1.0).abs() < 0.05, "{body:?} {i}: {} {want}", got[i]);
            }
        }
    }

    #[test]
    fn rheasilvia_has_a_floor_below_its_rim_and_its_peak() {
        let shape = Shape::of(Body::Vesta).unwrap();
        let basin = shape.features[0];
        let side = basin.centre.cross(Vec3::Z).normalize();
        // Height over the ellipsoid in km at a share of the reach from the middle.
        let km = |x: f64| {
            let angle = 2.0 * (0.5 * x * basin.reach).asin();
            let u = basin.centre * angle.cos() + side * angle.sin();
            basin.height(u) * Body::Vesta.radius() / 1e3
        };
        assert!(km(0.0) > km(0.55) + 12.0, "peak {} floor {}", km(0.0), km(0.55));
        assert!(km(1.0) > 5.0 && km(0.55) < -15.0, "rim {} floor {}", km(1.0), km(0.55));
    }

    /// The ray march of the shader and the search for the impact divide the height above the
    /// ground by this steepness to get a safe step.
    #[test]
    fn the_ground_is_not_steeper_than_the_march_assumes() {
        for body in Body::SMALL {
            let shape = Shape::of(body).unwrap();
            let mut steepest = 1.0f64;
            for n in spread(100_000) {
                let normal = shape.normal(n);
                // Change of `|p| − radius` per length: 1 over the cosine to the vertical.
                steepest = steepest.max(1.0 / normal.dot(n));
            }
            println!("{body:?}: {steepest}");
            assert!(steepest < crate::shape::STEEPEST, "{body:?}: {steepest}");
        }
    }
}
