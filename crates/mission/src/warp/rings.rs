//! The three rings of a warp gate as meshes, in the family look of the stations: anthracite,
//! broken white and ochre, with segment joints, coil housings, conduits, bearing pods and lights.
//! Each ring lies in the y-z plane of the gate, its middle at the origin, and turns about the axis
//! [`super::RING_AXES`].

use super::RING_AXES;
use crate::model::MeshData;
use sim::Vec3;
use std::f64::consts::{PI, TAU};

/// Radius of the middle of each ring's frame, m: inner, middle, outer.
pub const RADII: [f64; 3] = [126.0, 153.0, 181.0];
/// Half the size of the frame towards the middle of the ring, m.
pub const HALF_WIDTH: f64 = 5.5;
/// Half its size along the way through, m.
pub const HALF_DEPTH: f64 = 4.5;
/// How far coil housings and pods stand out of the frame, m.
pub const FITTINGS: f64 = 2.8;
/// Segments of a ring.
const SEGMENTS: u32 = 48;

/// Factor on the radius while the rings fly apart, `dissolved` from 0 to 1.
pub fn dissolved_scale(dissolved: f64) -> f64 {
    1.0 + 0.3 * dissolved * dissolved
}

/// Linear colours.
const WHITE: [f32; 4] = [0.52, 0.50, 0.45, 1.0];
const PALE: [f32; 4] = [0.40, 0.39, 0.36, 1.0];
const DARK: [f32; 4] = [0.045, 0.048, 0.055, 1.0];
const BLACK: [f32; 4] = [0.015, 0.015, 0.018, 1.0];
const OCHRE: [f32; 4] = [0.45, 0.24, 0.045, 1.0];
const COPPER: [f32; 4] = [0.30, 0.13, 0.055, 1.0];
/// Lights: cold strips, warm windows and red beacons. Above 1 they bloom.
const STRIP: [f32; 4] = [1.6, 4.2, 6.0, 1.0];
const WINDOW: [f32; 4] = [3.0, 2.3, 1.2, 1.0];
const BEACON: [f32; 4] = [9.0, 1.1, 0.5, 1.0];

/// One ring: the hull and, as a mesh of its own, what glows.
#[derive(Clone, Debug, Default)]
pub struct Ring {
    /// Lit surfaces with vertex colours.
    pub hull: MeshData,
    /// Lights, unlit.
    pub lights: MeshData,
}

/// A place on a ring: outwards, along it and along the way through.
#[derive(Clone, Copy)]
struct Station {
    radial: Vec3,
    tangent: Vec3,
}

const AXIAL: Vec3 = Vec3::new(1.0, 0.0, 0.0);

fn station(u: f64) -> Station {
    let (s, c) = u.sin_cos();
    Station { radial: Vec3::new(0.0, c, s), tangent: Vec3::new(0.0, -s, c) }
}

/// A flat quadrilateral facing away from `inside`.
fn quad(mesh: &mut MeshData, corners: [Vec3; 4], inside: Vec3, color: [f32; 4]) {
    let [a, b, c, d] = corners;
    let mut normal = (c - a).cross(d - b);
    if normal.length() < 1e-12 {
        return;
    }
    normal = normal.normalize();
    let outward = (a + b + c + d) * 0.25 - inside;
    let flip = normal.dot(outward) < 0.0;
    if flip {
        normal = -normal;
    }
    let first = mesh.positions.len() as u32;
    for p in corners {
        mesh.vertex(p, normal);
        mesh.colors.push(color);
    }
    // Counter-clockwise seen from where the normal points.
    let order: [u32; 6] = if (b - a).cross(c - a).dot(normal) > 0.0 {
        [0, 1, 2, 0, 2, 3]
    } else {
        [0, 2, 1, 0, 3, 2]
    };
    mesh.indices.extend(order.map(|i| first + i));
}

/// The closed profile `profile` of (outwards, along the way) swept from angle `from` to `to` at
/// radius `radius`, with ends. `colors` by edge of the profile.
fn sweep(
    mesh: &mut MeshData,
    radius: f64,
    profile: &[(f64, f64)],
    colors: &[[f32; 4]],
    from: f64,
    to: f64,
) {
    let steps = ((to - from) / (TAU / 160.0)).ceil().max(1.0) as u32;
    let n = profile.len();
    let middle =
        profile.iter().fold((0.0, 0.0), |m, p| (m.0 + p.0 / n as f64, m.1 + p.1 / n as f64));
    let at = |u: f64, p: (f64, f64)| station(u).radial * (radius + p.0) + AXIAL * p.1;
    for k in 0..steps {
        let u0 = from + (to - from) * f64::from(k) / f64::from(steps);
        let u1 = from + (to - from) * f64::from(k + 1) / f64::from(steps);
        let inside = at(0.5 * (u0 + u1), middle);
        for i in 0..n {
            let (p, q) = (profile[i], profile[(i + 1) % n]);
            quad(
                mesh,
                [at(u0, p), at(u1, p), at(u1, q), at(u0, q)],
                inside,
                colors[i % colors.len()],
            );
        }
    }
    for u in [from, to] {
        let inside = at(0.5 * (from + to), middle);
        for i in 1..n.saturating_sub(1) {
            let corners = [at(u, profile[0]), at(u, profile[i]), at(u, profile[i + 1])];
            quad(mesh, [corners[0], corners[1], corners[2], corners[2]], inside, DARK);
        }
    }
}

/// A box at angle `u`: its middle `out` from the ring's radius and `along` the way, with half
/// sizes outwards, along the ring and along the way.
fn block(
    mesh: &mut MeshData,
    radius: f64,
    u: f64,
    [out, along]: [f64; 2],
    [r, t, x]: [f64; 3],
    color: [f32; 4],
) {
    let s = station(u);
    let middle = s.radial * (radius + out) + AXIAL * along;
    let corner = |a: f64, b: f64, c: f64| {
        middle + s.radial * (a * r) + s.tangent * (b * t) + AXIAL * (c * x)
    };
    for side in [-1.0, 1.0] {
        let face =
            |f: &dyn Fn(f64, f64) -> Vec3| [f(-1.0, -1.0), f(1.0, -1.0), f(1.0, 1.0), f(-1.0, 1.0)];
        quad(mesh, face(&|a, b| corner(side, a, b)), middle, color);
        quad(mesh, face(&|a, b| corner(a, side, b)), middle, color);
        quad(mesh, face(&|a, b| corner(a, b, side)), middle, color);
    }
}

/// Ring `i`, inner to outer.
pub fn ring(i: usize) -> Ring {
    let radius = RADII[i];
    let mut ring = Ring::default();
    let (hw, hd) = (HALF_WIDTH, HALF_DEPTH);
    // Octagonal frame.
    let profile = [
        (-hw, -hd * 0.55),
        (-hw * 0.55, -hd),
        (hw * 0.55, -hd),
        (hw, -hd * 0.55),
        (hw, hd * 0.55),
        (hw * 0.55, hd),
        (-hw * 0.55, hd),
        (-hw, hd * 0.55),
    ];
    let step = TAU / f64::from(SEGMENTS);
    let gap = 0.55 / radius;
    for s in 0..SEGMENTS {
        let from = f64::from(s) * step;
        // The pattern mirrors, so that a gate looks the same from both sides.
        let m = s.min(SEGMENTS - 1 - s);
        let quarter = m % (SEGMENTS / 4);
        let main = match (quarter, (m * 7 + i as u32 * 3) % 11) {
            (0 | 11, _) => OCHRE,
            (1 | 10, _) => DARK,
            (_, 0 | 1) => PALE,
            (_, 2) => DARK,
            _ => WHITE,
        };
        // Faces: chamfer, side, chamfer, outside, chamfer, side, chamfer, inside.
        let colors = [PALE, main, PALE, main, PALE, main, DARK, BLACK];
        sweep(&mut ring.hull, radius, &profile, &colors, from + gap, from + step - gap);
        // The core seen in the joints.
        let core = [
            (-hw * 0.6, -hd * 0.6),
            (hw * 0.6, -hd * 0.6),
            (hw * 0.6, hd * 0.6),
            (-hw * 0.6, hd * 0.6),
        ];
        sweep(&mut ring.hull, radius, &core, &[BLACK], from - gap, from + gap);
        // Raised panels on both sides and outside, different from segment to segment.
        let middle = from + 0.5 * step;
        let half = 0.5 * step * radius - 1.6;
        for side in [-1.0, 1.0] {
            let shift = if m % 3 == 0 { -0.3 } else { 0.25 };
            let shift = if m == s { shift } else { -shift };
            let tone = if m % 5 == 2 { DARK } else { PALE };
            block(
                &mut ring.hull,
                radius,
                middle + shift * step * 0.3,
                [0.6, side * (hd + 0.15)],
                [hw * 0.34, half * 0.55, 0.25],
                tone,
            );
            // A row of small windows: they give the size.
            if (m + i as u32) % 3 != 1 {
                for w in 0..6 {
                    let u = middle + (f64::from(w) - 2.5) * 1.5 / radius;
                    block(
                        &mut ring.lights,
                        radius,
                        u,
                        [-2.1, side * (hd + 0.12)],
                        [0.28, 0.42, 0.12],
                        WINDOW,
                    );
                }
            }
        }
        if m % 2 == 0 {
            block(
                &mut ring.hull,
                radius,
                middle,
                [hw + 0.45, 0.0],
                [0.45, half * 0.6, hd * 0.4],
                DARK,
            );
        }
        // Coil housings towards the middle, with copper windings.
        block(
            &mut ring.hull,
            radius,
            middle,
            [-hw - 0.9, 0.0],
            [0.9, half * 0.62, hd * 0.72],
            DARK,
        );
        for k in -3..=3 {
            let u = middle + f64::from(k) * half * 0.17 / radius;
            block(&mut ring.hull, radius, u, [-hw - 1.25, 0.0], [1.15, 0.28, hd * 0.82], COPPER);
        }
        // The light strip between the coils, on both edges of the inner face.
        for side in [-1.0, 1.0] {
            let at = [-hw - 0.15, side * hd * 0.93];
            sweep(
                &mut ring.lights,
                radius + at[0],
                &[
                    (-0.3, at[1] - 0.28),
                    (0.3, at[1] - 0.28),
                    (0.3, at[1] + 0.28),
                    (-0.3, at[1] + 0.28),
                ],
                &[STRIP],
                from + 2.5 * gap,
                from + step - 2.5 * gap,
            );
        }
    }
    // Conduits along both sides.
    for side in [-1.0, 1.0] {
        for (out, color) in [(2.4, DARK), (3.6, OCHRE)] {
            let at = side * (hd + 0.45);
            let pipe = [
                (out - 0.3, at - 0.3),
                (out + 0.3, at - 0.3),
                (out + 0.3, at + 0.3),
                (out - 0.3, at + 0.3),
            ];
            sweep(&mut ring.hull, radius, &pipe, &[color], 0.0, TAU);
        }
    }
    // Pods where the ring is borne, and beacons between them.
    let axis = RING_AXES[i];
    let pivot = axis.z.atan2(axis.y);
    for half_turn in [0.0, PI] {
        let u = pivot + half_turn;
        block(&mut ring.hull, radius, u, [0.0, 0.0], [hw + 1.6, 7.5, hd + 1.4], PALE);
        block(&mut ring.hull, radius, u, [0.0, 0.0], [hw + 2.4, 3.2, hd + 0.4], DARK);
        for side in [-1.0, 1.0] {
            block(
                &mut ring.hull,
                radius,
                u + side * 9.0 / radius,
                [0.0, 0.0],
                [hw + 0.9, 0.9, hd + 1.0],
                OCHRE,
            );
            block(&mut ring.lights, radius, u, [2.0, side * (hd + 1.55)], [0.9, 2.4, 0.15], STRIP);
        }
        block(&mut ring.lights, radius, u + PI / 2.0, [hw + 1.6, 0.0], [0.6, 0.9, 0.9], BEACON);
        block(&mut ring.hull, radius, u + PI / 2.0, [hw + 0.5, 0.0], [0.6, 1.6, 1.6], DARK);
    }
    ring
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn meshes_stay_within_their_size() {
        let reach = HALF_WIDTH + FITTINGS;
        for (i, radius) in RADII.into_iter().enumerate() {
            let ring = ring(i);
            for mesh in [&ring.hull, &ring.lights] {
                assert_eq!(mesh.colors.len(), mesh.positions.len());
                assert_eq!(mesh.normals.len(), mesh.positions.len());
                assert!(mesh.indices.iter().all(|&k| (k as usize) < mesh.positions.len()));
                for p in &mesh.positions {
                    let [x, y, z] = p.map(f64::from);
                    assert!((y.hypot(z) - radius).abs() < reach + 0.6, "{}", y.hypot(z) - radius);
                    assert!(x.abs() < HALF_DEPTH + FITTINGS, "{x}");
                }
            }
            assert!(ring.hull.indices.len() / 3 < 60_000);
        }
    }

    /// Winding and normal agree, so back-face culling shows the outside.
    #[test]
    fn faces_point_the_way_of_their_normals() {
        let mesh = ring(0).hull;
        for t in mesh.indices.chunks(3) {
            let [a, b, c] = [t[0], t[1], t[2]].map(|i| {
                let [x, y, z] = mesh.positions[i as usize].map(f64::from);
                Vec3::new(x, y, z)
            });
            let [x, y, z] = mesh.normals[t[0] as usize].map(f64::from);
            assert!((b - a).cross(c - a).dot(Vec3::new(x, y, z)) >= -1e-6);
        }
    }
}
