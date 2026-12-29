//! The sky behind the stars: the Milky Way with dust clouds and a few invented colour nebulae, as a
//! pure function of the direction. It is fixed relative to the ecliptic.
//!
//! Directions are in the axes of the 3D scene, the band is computed in galactic coordinates
//! ([`crate::galaxy::Frame`]). [`Sky::cubemap`] renders it once into a cube map. The results do not
//! depend on time or on the number of threads.

use crate::{
    galaxy::Frame,
    noise::{fbm, hash, noise, ridged},
    sky_map::{face_direction, mirrored},
};
use sim::Vec3;
use std::sync::{Mutex, PoisonError};

/// Seed of the game.
pub const SEED: u64 = 7;

/// Invented colour nebula; the radius is the outermost limit in degrees.
#[derive(Clone, Copy, Debug)]
pub struct Nebula {
    /// Centre in scene axes.
    pub direction: Vec3,
    /// Radius in degrees.
    pub radius: f64,
    color: [f64; 3],
}

/// The sky of one seed.
#[derive(Clone, Debug)]
pub struct Sky {
    /// Axes of the galaxy in the scene.
    pub frame: Frame,
    /// The colour nebulae.
    pub nebulae: [Nebula; 4],
    seed: u64,
}

/// Nebulae: galactic longitude, latitude, radius in degrees, linear colour.
const NEBULAE: [(f64, f64, f64, [f64; 3]); 4] = [
    // Reddish, to the side in the default view.
    (-153.0, 7.0, 5.5, [0.215, 0.043, 0.060]),
    // Blue-green, above the band.
    (60.0, 38.0, 4.5, [0.020, 0.125, 0.135]),
    // Violet, below it.
    (-60.0, -34.0, 6.0, [0.095, 0.045, 0.190]),
    // Dull copper red below the centre.
    (22.0, -22.0, 3.5, [0.180, 0.062, 0.034]),
];

/// Brightness of the central bulge.
const BULGE: f64 = 0.14;
/// Colour of the band: cool outside, warm towards the centre and in the bulge.
const COOL: [f64; 3] = [0.76, 0.86, 1.05];
const WARM: [f64; 3] = [1.0, 0.85, 0.64];
/// Dust absorbs blue more strongly than red.
const REDDENING: [f64; 3] = [0.82, 1.0, 1.22];
/// Cells per radian for the single distant stars.
const GRAIN_CELLS: f64 = 420.0;

fn smooth(from: f64, to: f64, x: f64) -> f64 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl Sky {
    /// The sky with the fixed nebulae and noise from `seed`.
    pub fn new(seed: u64) -> Self {
        let frame = Frame::new();
        let nebulae = NEBULAE.map(|(l, b, radius, color)| Nebula {
            direction: frame.direction(l, b),
            radius,
            color,
        });
        Self { frame, nebulae, seed }
    }

    /// Linear RGB brightness in direction `direction` (scene axes).
    pub fn radiance(&self, direction: Vec3) -> [f64; 3] {
        let d = direction.normalize();
        let mut light = self.milky_way(self.frame.local(d));
        for (i, nebula) in self.nebulae.iter().enumerate() {
            let glow = self.nebula(nebula, d, self.seed.wrapping_add(1000 + 100 * i as u64));
            for c in 0..3 {
                light[c] += glow[c];
            }
        }
        light
    }

    /// The band in galactic coordinates.
    fn milky_way(&self, g: Vec3) -> [f64; 3] {
        let b = g.z.clamp(-1.0, 1.0).asin().to_degrees();
        // Far from the band it stays black.
        let fade = smooth(42.0, 24.0, b.abs());
        if fade == 0.0 {
            return [0.0; 3];
        }
        let l = g.y.atan2(g.x).to_degrees();
        let seed = self.seed;
        // Distortion, so that nothing looks uniform or straight.
        let warp = Vec3::new(
            fbm(g * 4.0, 3, seed),
            fbm(g * 4.0, 3, seed.wrapping_add(11)),
            fbm(g * 4.0, 3, seed.wrapping_add(23)),
        );
        let w = g + warp * 0.07;

        let toward_center = (-(l / 65.0).powi(2)).exp();
        // The edges are not smooth: the width varies.
        let width = (4.6 + 3.4 * toward_center) * (1.0 + 0.3 * fbm(w * 5.0, 3, seed + 31));
        let height = b + 1.6 * fbm(w * 3.0, 3, seed + 37);
        let profile = 0.9 * (-0.5 * (height / width).powi(2)).exp()
            + 0.1 * (-b.abs() / (9.0 + 5.0 * toward_center)).exp();
        let disk = (0.022 + 0.040 * toward_center) * profile;
        let bulge = BULGE * (-((l / 18.0).powi(2) + (height / 10.0).powi(2))).exp();
        // Star clouds: bright clumps and thinner places, only within the band itself.
        let near = (-(height / (1.7 * width)).powi(2)).exp();
        let clouds = (1.0 + 1.6 * near * fbm(w * 13.0, 5, seed + 41)).clamp(0.3, 1.9);
        let mut glow = (disk * clouds + bulge * (0.7 + 0.3 * clouds)) * fade;

        // Grain of distant stars, only where the band can be seen.
        let mut points = 0.0;
        if glow > 0.001 {
            let fine = noise(g * 260.0, seed + 43);
            let finer = noise(g * 640.0, seed + 47);
            glow *= (1.0 + 0.24 * fine + 0.28 * finer).max(0.2);
            // Soft shoulder, so that the bulge does not become glaring anywhere.
            glow /= 1.0 + 0.9 * glow;
            points = self.distant_star(g) * smooth(0.002, 0.05, glow) * (0.03 + 0.6 * glow);
        }

        // Dust: ridges give branching lanes, stretched along the plane.
        let wave = 2.6 * fbm(g * 3.5, 3, seed + 53);
        let lane = (-((b - wave) / (3.4 + 1.8 * toward_center)).powi(2)).exp();
        let patches = 0.3 * (-((b - wave) / 11.0).powi(2)).exp();
        let strength = lane + patches;
        let mut tau = 0.0;
        if strength > 0.01 {
            let q = Vec3::new(w.x, w.y, w.z * 2.4);
            let branches = ridged(q * 12.0, 5, seed + 61);
            let clumps = fbm(q * 9.0, 6, seed + 71);
            let dense = smooth(0.22, 0.85, branches + 0.8 * clumps);
            let large = smooth(-0.05, 0.5, fbm(q * 4.0, 4, seed + 79));
            let mix = (0.7 * dense + 0.9 * large * smooth(-0.35, 0.4, clumps)).min(1.3);
            tau = 2.3 * mix * strength * (0.55 + 0.45 * (-(l / 90.0).powi(2)).exp());
            // Finely frayed, so that the edges do not look painted; where there is hardly any dust
            // the computation is not worth it.
            if tau > 0.03 {
                tau *= (1.0 + 1.1 * fbm(q * 45.0, 3, seed + 89)).max(0.0);
            }
        }

        let warm = (toward_center * 0.55 + bulge / BULGE).min(1.0);
        std::array::from_fn(|c| {
            let tint = COOL[c] + (WARM[c] - COOL[c]) * warm;
            (glow + points) * tint * (-tau * REDDENING[c]).exp()
        })
    }

    /// At most one point of light per lattice cell, 0 to 1.
    fn distant_star(&self, g: Vec3) -> f64 {
        let p = g * GRAIN_CELLS;
        let cell = [p.x.floor(), p.y.floor(), p.z.floor()];
        let h = hash(cell[0] as i64, cell[1] as i64, cell[2] as i64, self.seed + 83);
        let part = |shift: u32| 0.25 + 0.5 * f64::from((h >> shift) as u16) / 65536.0;
        let star = Vec3::new(cell[0] + part(0), cell[1] + part(16), cell[2] + part(32));
        let distance = (star.normalize() - g).length() * GRAIN_CELLS;
        let brightness = (f64::from((h >> 48) as u16) / 65536.0).powi(6);
        brightness * (-(distance / 0.28).powi(2)).exp()
    }

    fn nebula(&self, nebula: &Nebula, d: Vec3, seed: u64) -> [f64; 3] {
        let radius = nebula.radius.to_radians();
        let offset = d - nebula.direction;
        let reach = offset.length();
        if reach >= radius {
            return [0.0; 3];
        }
        let p = d * (2.2 / radius);
        let warp = Vec3::new(fbm(p, 4, seed), fbm(p, 4, seed + 7), fbm(p, 4, seed + 13));
        // Stretched and dented, so that no circles appear; each nebula in its own direction on the
        // sky.
        let mut q = offset * (1.0 / radius);
        q += warp * 1.1;
        let across = fbm(nebula.direction * 3.0, 2, seed + 3).atan2(fbm(
            nebula.direction * 3.0,
            2,
            seed + 5,
        ));
        let east = nebula.direction.cross(self.frame.pole).normalize();
        let north = east.cross(nebula.direction);
        let squeeze = east * across.cos() + north * across.sin();
        q += squeeze * (1.1 * q.dot(squeeze));
        let body = smooth(1.05, 0.05, q.length()) * smooth(1.0, 0.6, reach / radius);
        if body == 0.0 {
            return [0.0; 3];
        }
        let wisps = ridged(p * 1.3 + warp * 2.5, 6, seed + 19);
        let puffs = (0.55 + 1.3 * fbm(p * 2.2 + warp, 5, seed + 29)).max(0.0);
        let lanes = 1.0 - 0.75 * smooth(0.02, 0.35, fbm(p * 1.7 - warp * 1.5, 5, seed + 37));
        let density = body * (0.15 + 1.5 * wisps * wisps) * puffs * lanes;
        // A second hue in places, so that it does not look monochrome.
        let shift = smooth(-0.25, 0.3, fbm(p * 1.1, 3, seed + 41));
        let other = [nebula.color[1], nebula.color[2], nebula.color[0]];
        std::array::from_fn(|c| {
            let color = nebula.color[c] + 0.35 * shift * (other[c] - nebula.color[c]);
            color * density.min(1.6)
        })
    }

    /// Six faces of `size` x `size` texels as Rgb9e5, for Bevy's left-handed cube maps, computed on
    /// `threads` threads.
    pub fn cubemap(&self, size: u32, threads: usize) -> Vec<u8> {
        let size = size as usize;
        let at = |i: usize| 2.0 * (i as f64 + 0.5) / size as f64 - 1.0;
        let mut data = vec![0; 6 * size * size * 4];
        // Hand out rows one by one: their costs differ a lot.
        let rows = Mutex::new(data.chunks_mut(size * 4).enumerate());
        std::thread::scope(|scope| {
            for _ in 0..threads.max(1) {
                scope.spawn(|| {
                    loop {
                        let next = rows.lock().unwrap_or_else(PoisonError::into_inner).next();
                        let Some((row, texels)) = next else { break };
                        let (face, y) = (row / size, row % size);
                        for (x, texel) in texels.chunks_mut(4).enumerate() {
                            let d = mirrored(face_direction(face, at(x), at(y)));
                            texel.copy_from_slice(&rgb9e5(self.radiance(d)).to_le_bytes());
                        }
                    }
                });
            }
        });
        data
    }
}

/// Three channels with a shared exponent (`Rgb9e5Ufloat`).
pub fn rgb9e5(color: [f64; 3]) -> u32 {
    // Largest representable value: 511/512 · 2^16.
    let c = color.map(|x| x.clamp(0.0, 65408.0));
    let max = c.into_iter().fold(0.0, f64::max);
    let mut exponent = (max.log2().floor().max(-16.0) as i32) + 16;
    let mut scale = 2f64.powi(exponent - 24);
    if (max / scale).round() >= 512.0 {
        exponent += 1;
        scale *= 2.0;
    }
    if max == 0.0 {
        return 0;
    }
    let [r, g, b] = c.map(|x| (x / scale).round() as u32);
    r | g << 9 | b << 18 | (exponent as u32) << 27
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        scene::OrbitCamera,
        sky_map::{face_direction, mirrored},
    };

    fn sum(c: [f64; 3]) -> f64 {
        c.iter().sum()
    }

    /// Directions spread evenly over the sphere.
    fn sphere(n: u32) -> impl Iterator<Item = Vec3> {
        (0..n).map(move |i| {
            let z = 1.0 - 2.0 * (f64::from(i) + 0.5) / f64::from(n);
            let (s, c) = (f64::from(i) * 2.399_963).sin_cos();
            let r = (1.0 - z * z).sqrt();
            Vec3::new(r * c, z, r * s)
        })
    }

    /// Mean over a disc of `radius` degrees around (l, b).
    fn mean(sky: &Sky, l: f64, b: f64, radius: f64) -> f64 {
        let mut total = 0.0;
        let mut count = 0.0;
        for i in -10..=10 {
            for j in -10..=10 {
                let (x, y) = (f64::from(i) / 10.0, f64::from(j) / 10.0);
                if x * x + y * y <= 1.0 {
                    let d = sky.frame.direction(l + radius * x, b + radius * y);
                    total += sum(sky.radiance(d));
                    count += 1.0;
                }
            }
        }
        total / count
    }

    #[test]
    fn center_outshines_anticenter() {
        let sky = Sky::new(SEED);
        let (center, anti) = (mean(&sky, 0.0, 0.0, 12.0), mean(&sky, 180.0, 0.0, 12.0));
        assert!(center > 1.8 * anti, "{center} {anti}");
        assert!(anti > 5.0 * mean(&sky, 180.0, 60.0, 12.0));
    }

    #[test]
    fn band_is_perpendicular_to_the_galactic_pole() {
        let sky = Sky::new(SEED);
        // Second moments of the brightness: smallest along the pole.
        let mut moment = [0.0; 3];
        for d in sphere(20_000) {
            let g = sky.frame.local(d);
            let light = sum(sky.radiance(d));
            for (m, x) in moment.iter_mut().zip([g.x, g.y, g.z]) {
                *m += light * x * x;
            }
        }
        let total: f64 = moment.iter().sum();
        assert!(moment[2] < 0.12 * total, "{moment:?}");
        assert!(moment[0] > 0.3 * total && moment[1] > 0.2 * total, "{moment:?}");
    }

    #[test]
    fn sky_stays_mostly_black_and_never_bright() {
        let sky = Sky::new(SEED);
        let lights: Vec<f64> = sphere(40_000).map(|d| sum(sky.radiance(d))).collect();
        let dark = lights.iter().filter(|&&l| l < 0.006).count() as f64 / lights.len() as f64;
        assert!(dark > 0.55, "{dark}");
        let max = lights.iter().copied().fold(0.0, f64::max);
        assert!(lights.iter().all(|&l| l >= 0.0) && max < 0.8, "{max}");
    }

    #[test]
    fn dust_breaks_up_the_band() {
        let sky = Sky::new(SEED);
        let along: Vec<f64> = (0..900)
            .map(|i| sum(sky.radiance(sky.frame.direction(f64::from(i) * 0.1 - 45.0, 0.0))))
            .collect();
        let max = along.iter().copied().fold(0.0, f64::max);
        let min = along.iter().copied().fold(f64::INFINITY, f64::min);
        assert!(max > 3.0 * min, "{max} {min}");
    }

    #[test]
    fn same_seed_same_sky() {
        let (a, b, c) = (Sky::new(SEED), Sky::new(SEED), Sky::new(SEED + 1));
        let dirs = || sphere(3000);
        assert!(dirs().all(|d| a.radiance(d) == b.radiance(d)));
        assert!(dirs().any(|d| a.radiance(d) != c.radiance(d)));
    }

    #[test]
    fn nebulae_are_small_and_far_apart() {
        let sky = Sky::new(SEED);
        for (i, n) in sky.nebulae.iter().enumerate() {
            assert!((2.0..=6.0).contains(&n.radius));
            for other in &sky.nebulae[i + 1..] {
                assert!(n.direction.dot(other.direction) < 0.5, "{n:?} {other:?}");
            }
            // Outside its radius it contributes nothing.
            let mut without = sky.clone();
            without.nebulae[i].color = [0.0; 3];
            let mut inside = 0.0;
            for d in sphere(60_000) {
                let angle = d.dot(n.direction).clamp(-1.0, 1.0).acos().to_degrees();
                if angle > n.radius {
                    assert_eq!(sky.radiance(d), without.radiance(d));
                } else {
                    inside += sum(sky.radiance(d)) - sum(without.radiance(d));
                }
            }
            assert!(inside > 0.1, "{i}: {inside}");
        }
    }

    #[test]
    fn one_nebula_is_in_the_default_view() {
        let sky = Sky::new(SEED);
        let camera = OrbitCamera::default();
        let q = camera.rotation().inverse();
        let tan = (0.45_f64).tan();
        let seen = sky.nebulae.iter().any(|n| {
            let v = q.rotate(n.direction);
            let (x, y) = (v.x / -v.z / (tan * 16.0 / 9.0), v.y / -v.z / tan);
            // In the picture and not behind the ship in the middle.
            v.z < 0.0 && x.abs() < 0.85 && y.abs() < 0.85 && x.hypot(y) > 0.3
        });
        assert!(seen);
    }

    #[test]
    fn packed_colors_keep_their_precision() {
        let unpack = |p: u32| {
            let scale = 2f64.powi((p >> 27) as i32 - 24);
            [p, p >> 9, p >> 18].map(|m| f64::from(m & 511) * scale)
        };
        assert_eq!(rgb9e5([0.0; 3]), 0);
        for c in [[1.0, 0.5, 0.25], [0.0011, 0.0007, 0.0004], [0.06, 0.061, 0.08], [3.0, 0.0, 1e-9]]
        {
            let back = unpack(rgb9e5(c));
            let max = c.into_iter().fold(0.0, f64::max);
            for i in 0..3 {
                assert!((back[i] - c[i]).abs() <= max / 500.0, "{c:?} {back:?}");
            }
        }
        // The carry of the mantissa raises the exponent.
        assert!((unpack(rgb9e5([0.999_999, 0.0, 0.0]))[0] - 1.0).abs() < 1e-9);
    }

    #[test]
    fn cubemap_does_not_depend_on_the_threads() {
        let sky = Sky::new(SEED);
        let size = 12;
        let data = sky.cubemap(size, 1);
        assert_eq!(data.len(), 6 * 12 * 12 * 4);
        assert!(data == sky.cubemap(size, 5));
        // Texel (3, 7) of face +Y.
        let at = |i: u32| 2.0 * (f64::from(i) + 0.5) / f64::from(size) - 1.0;
        let d = mirrored(face_direction(2, at(3), at(7)));
        let i = (2 * 12 * 12 + 7 * 12 + 3) * 4;
        assert_eq!(data[i..i + 4], rgb9e5(sky.radiance(d)).to_le_bytes());
    }
}
