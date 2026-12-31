//! The ship as a few convex shapes in the body frame (nose +X, up +Z, starboard -Y; metres): what
//! a rock can strike and what a gun must not fire through.
//!
//! The hull is a row of slices along the nose axis, each an octagon across it, and three flat
//! radiator fins. The numbers enclose the mesh of the game's ship model `kestrel.glb`; a test in
//! `mission` checks that. Where a shape is grown by a radius its faces are moved out, so corners
//! are a little generous.

use crate::Vec3;
use std::f64::consts::{FRAC_1_SQRT_2, TAU};
use std::sync::OnceLock;

/// Slack added to every face, m.
const SLACK: f64 = 0.05;
/// No part of the ship is further from the origin than this, m.
pub const REACH: f64 = 52.0;

/// One slice: from `x0` to `x1`, with the largest extent of the hull in the eight directions
/// across the axis, starting at +Y and turning towards +Z in steps of 45°.
type Slice = (f64, f64, [f64; 8]);

#[rustfmt::skip]
const SLICES: [Slice; 21] = [
    (-50.0, -46.0, [7.5; 8]),
    (-46.0, -44.0, [6.0; 8]),
    (-44.0, -40.0, [5.43; 8]),
    (-40.0, -38.0, [7.66, 10.61, 7.66, 10.61, 7.66, 10.61, 7.66, 10.61]),
    (-38.0, -33.0, [11.21, 12.2, 11.21, 12.2, 11.21, 12.2, 11.21, 12.2]),
    (-33.0, -31.0, [8.41, 8.12, 7.93, 8.12, 8.41, 8.12, 7.93, 8.12]),
    (-31.0, -22.0, [9.68, 10.36, 10.58, 10.36, 9.68, 10.36, 10.58, 10.36]),
    (-22.0, -16.0, [9.68, 10.36, 10.58, 10.36, 9.68, 10.36, 10.58, 10.36]),
    (-16.0, 0.0, [9.68, 10.36, 10.8, 10.36, 9.68, 10.44, 10.58, 10.44]),
    (0.0, 8.0, [9.49, 7.87, 10.77, 7.87, 9.49, 10.48, 5.72, 10.48]),
    (8.0, 12.0, [9.44, 7.76, 10.8, 7.76, 9.44, 10.47, 5.55, 10.47]),
    (12.0, 14.0, [7.37, 6.07, 8.46, 6.07, 7.37, 8.19, 4.47, 8.19]),
    (14.0, 16.0, [8.42, 6.51, 6.27, 6.8, 6.7, 6.16, 5.06, 6.72]),
    (16.0, 22.0, [9.94, 7.85, 7.5, 7.62, 7.43, 7.28, 5.88, 8.34]),
    (22.0, 24.0, [9.84, 7.82, 8.68, 7.62, 8.1, 7.28, 5.88, 8.31]),
    (24.0, 30.0, [9.94, 7.68, 8.68, 8.63, 10.15, 8.29, 5.75, 8.24]),
    (30.0, 33.0, [9.7, 7.66, 6.85, 7.23, 8.1, 6.99, 5.67, 8.22]),
    (33.0, 39.0, [9.06, 12.2, 9.06, 12.2, 9.06, 12.2, 9.06, 12.2]),
    (39.0, 40.0, [5.0, 4.97, 4.02, 4.67, 4.9, 5.19, 4.1, 4.73]),
    (40.0, 44.0, [4.73, 4.35, 3.24, 4.56, 4.73, 4.47, 3.41, 4.68]),
    (44.0, 50.0, [3.02, 2.57, 1.94, 2.9, 2.87, 3.03, 2.54, 3.45]),
];

/// Azimuths of the radiator fins about the nose axis, in degrees from +Y towards +Z.
const FIN_AZIMUTHS: [f64; 3] = [90.0, 210.0, 330.0];
/// Half thickness of a fin, m.
const FIN_HALF: f64 = 0.45;
/// Outline of a fin as (x, distance from the axis), counter-clockwise.
const FIN: [(f64, f64); 6] =
    [(-16.0, 26.55), (-15.62, 25.82), (-4.43, 10.8), (9.7, 10.8), (2.57, 17.12), (-9.41, 26.55)];

/// A face: the points `p` with `normal · p <= offset` are inside.
#[derive(Clone, Copy)]
struct Face {
    normal: Vec3,
    offset: f64,
}

/// The convex shapes, each as its faces.
fn shapes() -> &'static [Vec<Face>] {
    static SHAPES: OnceLock<Vec<Vec<Face>>> = OnceLock::new();
    SHAPES.get_or_init(|| {
        let face = |normal: Vec3, offset: f64| Face { normal, offset: offset + SLACK };
        let slices = SLICES.iter().map(|&(x0, x1, support)| {
            let h = FRAC_1_SQRT_2;
            let across = [
                (1.0, 0.0),
                (h, h),
                (0.0, 1.0),
                (-h, h),
                (-1.0, 0.0),
                (-h, -h),
                (0.0, -1.0),
                (h, -h),
            ];
            let mut faces =
                vec![face(Vec3::new(-1.0, 0.0, 0.0), -x0), face(Vec3::new(1.0, 0.0, 0.0), x1)];
            faces.extend(
                across.iter().zip(support).map(|(&(y, z), d)| face(Vec3::new(0.0, y, z), d)),
            );
            faces
        });
        let fins = FIN_AZIMUTHS.iter().map(|azimuth| {
            let (s, c) = (azimuth * TAU / 360.0).sin_cos();
            let (out, side) = (Vec3::new(0.0, c, s), Vec3::new(0.0, -s, c));
            let mut faces = vec![face(side, FIN_HALF), face(-side, FIN_HALF)];
            for (i, &(x, r)) in FIN.iter().enumerate() {
                let (x1, r1) = FIN[(i + 1) % FIN.len()];
                // Outward normal of a counter-clockwise edge.
                let (nx, nr) = (r1 - r, x - x1);
                let length = f64::hypot(nx, nr);
                let normal = Vec3::new(nx / length, 0.0, 0.0) + out * (nr / length);
                faces.push(face(normal, (nx * x + nr * r) / length));
            }
            faces
        });
        slices.chain(fins).collect()
    })
}

/// Where the segment from `a` to `b` first lies inside one shape with its faces moved out by
/// `grow`, as a fraction of the segment.
fn enter(faces: &[Face], a: Vec3, b: Vec3, grow: f64) -> Option<f64> {
    let (mut first, mut last) = (0.0_f64, 1.0_f64);
    for f in faces {
        let start = f.normal.dot(a) - f.offset - grow;
        let end = f.normal.dot(b) - f.offset - grow;
        if start > 0.0 && end > 0.0 {
            return None;
        }
        if start > 0.0 {
            first = first.max(start / (start - end));
        } else if end > 0.0 {
            last = last.min(start / (start - end));
        }
        if first > last {
            return None;
        }
    }
    Some(first)
}

/// Where a ball of `radius` m moving straight from `a` to `b` (body frame) first touches the
/// ship, as a fraction of the way; `None` if it passes.
pub fn sweep(a: Vec3, b: Vec3, radius: f64) -> Option<f64> {
    // Nothing of the ship is further out than [`REACH`].
    let way = b - a;
    let along = (-a.dot(way) / way.dot(way).max(f64::MIN_POSITIVE)).clamp(0.0, 1.0);
    if (a + way * along).length() > REACH + 2.0 * radius {
        return None;
    }
    shapes().iter().filter_map(|s| enter(s, a, b, radius)).min_by(f64::total_cmp)
}

/// Whether the point lies inside the shapes.
pub fn contains(point: Vec3) -> bool {
    shapes().iter().any(|s| s.iter().all(|f| f.normal.dot(point) <= f.offset))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ball_touches_where_it_should() {
        // Straight down onto the top of the hull at x = -27: the face is at z = 10.58.
        let t = sweep(Vec3::new(-27.0, 0.0, 30.0), Vec3::new(-27.0, 0.0, 0.0), 1.0).unwrap();
        assert!((30.0 * (1.0 - t) - (10.58 + SLACK + 1.0)).abs() < 1e-9, "{t}");
        // Past the nose.
        assert_eq!(sweep(Vec3::new(60.0, -30.0, 0.0), Vec3::new(60.0, 30.0, 0.0), 2.0), None);
        // A fin is thin, but there.
        assert!(sweep(Vec3::new(-8.0, 10.0, 20.0), Vec3::new(-8.0, -10.0, 20.0), 0.0).is_some());
        assert!(contains(Vec3::ZERO));
        assert!(!contains(Vec3::new(0.0, 0.0, 30.0)));
    }
}
