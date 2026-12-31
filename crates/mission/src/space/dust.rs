//! Fine particles around the ship that drift past as it moves relative to its surroundings: nearly
//! still points beside a station, short streaks at speed. They fill a box around the camera that
//! repeats itself, so there are always some. Sparse and faint in empty space, denser inside a
//! nebula. Only looks: they run in real time and never touch the flight.
//!
//! Positions are in scene axes relative to the ship, in m.

use super::smooth;
use crate::{model::MeshData, noise::hash};
use sim::Vec3;

/// Number of particles there are.
pub const COUNT: usize = 2400;
/// Half the edge of the box around the camera, m.
pub const HALF: f64 = 220.0;
/// Share of the particles drawn in empty space.
const EMPTY_SHARE: f64 = 0.22;
/// Length of a streak in seconds of its own drift.
const EXPOSURE: f64 = 0.045;
/// Longest streak, m.
const LONGEST: f64 = 16.0;
/// Colour of the dust in empty space, linear.
const PALE: [f64; 3] = [0.48, 0.64, 0.92];

/// How fast the particles drift past, m/s in the scene, for a ship moving at `velocity` (m/s,
/// scene axes) relative to its surroundings. Real speeds of many km/s would only flicker, so the
/// speed grows with the logarithm.
pub fn drift(velocity: Vec3) -> Vec3 {
    let speed = velocity.length();
    if speed <= 1e-9 || !speed.is_finite() {
        return Vec3::ZERO;
    }
    velocity * (-55.0 * (speed / 40.0).ln_1p() / speed)
}

/// Strength of the particles at a time warp: all up to 10x, half at 100x, none from 1000x on,
/// where they would only flicker.
pub fn warp_fade(warp: u32) -> f64 {
    match warp {
        0..=10 => 1.0,
        11..=100 => 0.45,
        _ => 0.0,
    }
}

/// Advances the offset of the box by `dt` seconds of real time.
pub fn advance(offset: Vec3, drift: Vec3, dt: f64) -> Vec3 {
    let wrap = |x: f64| x.rem_euclid(2.0 * HALF);
    let next = offset + drift * dt;
    Vec3::new(wrap(next.x), wrap(next.y), wrap(next.z))
}

/// The number from 0 to 1 that belongs to particle `i`, a different one for every `k`.
fn chance(i: usize, k: i64) -> f64 {
    (hash(i as i64, k, 0, 0x6475_7374) >> 11) as f64 / (1u64 << 53) as f64
}

/// Position of particle `i` within the box around `camera`, with the box drifted by `offset`.
fn place(i: usize, offset: Vec3, camera: Vec3) -> Vec3 {
    let at = |k: i64, offset: f64, camera: f64| {
        let p = chance(i, k) * 2.0 * HALF + offset - camera;
        camera + p.rem_euclid(2.0 * HALF) - HALF
    };
    Vec3::new(at(0, offset.x, camera.x), at(1, offset.y, camera.y), at(2, offset.z, camera.z))
}

/// What the particles look like in one frame.
#[derive(Clone, Copy, Debug)]
pub struct Look {
    /// Offset of the box, from [`advance`].
    pub offset: Vec3,
    /// From [`drift`].
    pub drift: Vec3,
    /// Position of the camera.
    pub camera: Vec3,
    /// Angle of one pixel, rad.
    pub pixel_angle: f64,
    /// Density of nebula gas at the ship, from [`super::nebula::density`].
    pub gas: f64,
    /// Colour of that gas.
    pub gas_color: [f64; 3],
    /// Overall strength, 0 to 1: setting and time warp.
    pub strength: f64,
}

/// The particles as one mesh of little kites, to be added to the picture. There are always the
/// same number of vertices; what is not to be seen has no area.
pub fn mesh(look: &Look) -> MeshData {
    let mut mesh = MeshData::default();
    let inside = smooth(0.0, 0.8, look.gas);
    let share = EMPTY_SHARE + (1.0 - EMPTY_SHARE) * inside;
    let tint: [f64; 3] =
        std::array::from_fn(|c| PALE[c] + (look.gas_color[c] * 2.6 + 0.35 - PALE[c]) * inside);
    let speed = look.drift.length();
    let trail = if speed > 0.0 {
        look.drift * (-(speed * EXPOSURE).min(LONGEST) / speed)
    } else {
        Vec3::ZERO
    };
    for i in 0..COUNT {
        let head = place(i, look.offset, look.camera);
        let from_eye = head - look.camera;
        let distance = from_eye.length();
        // Softly in and out as the share grows.
        let rank = i as f64 / COUNT as f64;
        let wanted = smooth(rank - 0.02, rank + 0.02, share * 1.04 - 0.02);
        // Gone before it reaches the faces of the box, and nothing right before the eye.
        let out = from_eye.x.abs().max(from_eye.y.abs()).max(from_eye.z.abs());
        let near = smooth(3.0, 25.0, distance) * smooth(HALF, 0.6 * HALF, out);
        // Longer streaks spread the same light.
        let size = 0.8 + 1.4 * chance(i, 3).powi(3);
        let width = distance * look.pixel_angle * size;
        let spread = (1.0 + trail.length() / (width * 6.0).max(1e-6)).sqrt().recip();
        let light =
            look.strength * wanted * near * (0.25 + 0.75 * chance(i, 4)) * (0.45 + 0.55 * spread);
        let toward =
            if distance > 1e-6 { from_eye * (1.0 / distance) } else { Vec3::new(0.0, 0.0, -1.0) };
        // Across the view ray, along the streak as far as it can be seen.
        let flat = trail - toward * trail.dot(toward);
        let other =
            if toward.y.abs() < 0.9 { Vec3::new(0.0, 1.0, 0.0) } else { Vec3::new(1.0, 0.0, 0.0) };
        let along =
            if flat.length() > width { flat.normalize() } else { toward.cross(other).normalize() };
        let across = along.cross(toward).normalize() * width;
        let tail = head + trail + along * width;
        let front = head - along * width;
        let shown = if light > 0.002 { 1.0 } else { 0.0 };
        let level = [tint[0] * light, tint[1] * light, tint[2] * light].map(|x| x as f32);
        let normal = -toward;
        let base = mesh.vertex(head, normal);
        mesh.colors.push([level[0], level[1], level[2], 1.0]);
        for corner in [front, head + across, tail, head - across] {
            mesh.vertex(head + (corner - head) * shown, normal);
            mesh.colors.push([0.0, 0.0, 0.0, 1.0]);
        }
        for k in 0..4 {
            mesh.indices.extend([base, base + 1 + k, base + 1 + (k + 1) % 4]);
        }
    }
    mesh
}

#[cfg(test)]
mod tests {
    use super::*;

    fn look() -> Look {
        Look {
            offset: Vec3::ZERO,
            drift: Vec3::ZERO,
            camera: Vec3::new(100.0, 50.0, 200.0),
            pixel_angle: 1e-3,
            gas: 0.0,
            gas_color: [0.0; 3],
            strength: 1.0,
        }
    }

    fn lit(mesh: &MeshData) -> usize {
        mesh.colors.chunks(5).filter(|c| c[0][2] > 0.01).count()
    }

    #[test]
    fn speed_drifts_backwards_and_grows_slowly() {
        assert_eq!(drift(Vec3::ZERO), Vec3::ZERO);
        let ahead = Vec3::new(1.0, 0.0, 0.0);
        let slow = drift(ahead * 1.0);
        let fast = drift(ahead * 500e3);
        assert!(slow.x < 0.0 && slow.length() < 2.0, "{slow:?}");
        assert!(fast.length() > 300.0 && fast.length() < 700.0, "{fast:?}");
        assert_eq!(drift(Vec3::new(f64::NAN, 0.0, 0.0)), Vec3::ZERO);
    }

    #[test]
    fn they_fade_out_at_high_time_warp() {
        assert_eq!((warp_fade(1), warp_fade(10)), (1.0, 1.0));
        assert!(warp_fade(100) < 1.0 && warp_fade(100) > 0.0);
        assert_eq!((warp_fade(1_000), warp_fade(100_000)), (0.0, 0.0));
        assert_eq!(lit(&mesh(&Look { strength: 0.0, ..look() })), 0);
    }

    #[test]
    fn the_box_stays_around_the_camera_however_far_it_drifts() {
        let mut offset = Vec3::ZERO;
        for _ in 0..10_000 {
            offset = advance(offset, Vec3::new(-700.0, 3.0, 11.0), 0.016);
        }
        let camera = Vec3::new(-3000.0, 20.0, 15_000.0);
        for i in 0..COUNT {
            let p = place(i, offset, camera) - camera;
            assert!([p.x, p.y, p.z].iter().all(|x| x.abs() <= HALF + 1e-9), "{p:?}");
        }
    }

    #[test]
    fn a_particle_moves_with_the_drift_and_not_with_the_camera() {
        let camera = Vec3::new(1.0, 2.0, 3.0);
        let p = place(7, Vec3::ZERO, camera);
        let moved = place(7, Vec3::new(0.5, 0.0, 0.0), camera) - p;
        let same = place(7, Vec3::ZERO, camera + Vec3::new(0.5, 0.0, 0.0)) - p;
        assert!((moved.x - 0.5).abs() < 1e-9 || (moved.x + 2.0 * HALF - 0.5).abs() < 1e-9);
        assert!(same.length() < 1e-9 || (same.length() - 2.0 * HALF).abs() < 1e-9);
    }

    #[test]
    fn sparse_in_empty_space_dense_in_gas_and_streaks_at_speed() {
        let empty = mesh(&look());
        let dense = mesh(&Look { gas: 1.0, gas_color: [0.1, 0.4, 0.5], ..look() });
        assert_eq!(empty.positions.len(), dense.positions.len());
        assert!(lit(&dense) > 3 * lit(&empty), "{} {}", lit(&dense), lit(&empty));
        let length = |m: &MeshData| {
            m.positions
                .chunks(5)
                .filter(|v| v[0] != v[3])
                .map(|v| (0..3).map(|c| (v[3][c] - v[0][c]).powi(2)).sum::<f32>().sqrt())
                .fold(0.0, f32::max)
        };
        let fast = mesh(&Look { drift: drift(Vec3::new(3e5, 0.0, 0.0)), ..look() });
        assert!(length(&fast) > 5.0 * length(&empty), "{} {}", length(&fast), length(&empty));
        assert!(fast.positions.iter().all(|p| p.iter().all(|x| x.is_finite())));
    }
}
