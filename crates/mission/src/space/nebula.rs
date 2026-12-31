//! Invented clouds of glowing gas that one can fly through. None of them exists and none of them
//! acts on the flight: they are only looks. Each is a flattened ball far larger than a planet, at a
//! fixed place relative to the Sun, so that the density is a pure function of the heliocentric
//! position. [`density`] says how thick the gas is somewhere, [`haze`] what one sees of it in a
//! direction and [`Haze::cubemap`] renders that all around into a small cube map for the sky.

use super::smooth;
use crate::{
    noise::{fbm, ridged},
    scene::from_scene,
    sky_map::{face_direction, mirrored},
};
use sim::{AU, Vec3};

/// One cloud.
#[derive(Clone, Copy, Debug)]
pub struct Cloud {
    /// Centre, heliocentric ecliptic, in AU.
    center: [f64; 3],
    /// Radius in the ecliptic and across it, in AU.
    radius: [f64; 2],
    /// The two colours of its gas, linear RGB.
    colors: [[f64; 3]; 2],
    seed: u64,
}

impl Cloud {
    /// Centre, heliocentric ecliptic, m.
    pub fn center(&self) -> Vec3 {
        Vec3::new(self.center[0], self.center[1], self.center[2]) * AU
    }

    /// Radius in the ecliptic, m.
    pub fn radius(&self) -> f64 {
        self.radius[0] * AU
    }

    /// Position relative to the centre in radii.
    fn local(&self, position: Vec3) -> Vec3 {
        let d = position - self.center();
        let [wide, flat] = self.radius.map(|r| r * AU);
        Vec3::new(d.x / wide, d.y / wide, d.z / flat)
    }
}

/// Teal, violet, rose, amber and blue gas.
const TEAL: [f64; 3] = [0.05, 0.42, 0.55];
const VIOLET: [f64; 3] = [0.34, 0.13, 0.62];
const ROSE: [f64; 3] = [0.58, 0.12, 0.30];
const BLUE: [f64; 3] = [0.09, 0.22, 0.70];
const AMBER: [f64; 3] = [0.55, 0.25, 0.09];

/// The clouds. The first lies on the way of the flight that the game starts with, the others
/// around the belt where the routes to Mars run, one towards Venus and one far out towards Jupiter.
/// The way of the Earth itself stays clear.
pub const CLOUDS: [Cloud; 7] = [
    Cloud {
        center: [1.175, -0.235, -0.02],
        radius: [0.085, 0.05],
        colors: [TEAL, VIOLET],
        seed: 11,
    },
    Cloud { center: [-1.10, 0.50, 0.02], radius: [0.12, 0.06], colors: [ROSE, VIOLET], seed: 23 },
    Cloud { center: [-0.33, -0.66, 0.01], radius: [0.09, 0.05], colors: [BLUE, TEAL], seed: 37 },
    Cloud { center: [0.35, 1.28, 0.0], radius: [0.15, 0.07], colors: [VIOLET, BLUE], seed: 41 },
    Cloud { center: [-0.55, -1.22, -0.01], radius: [0.13, 0.06], colors: [AMBER, ROSE], seed: 53 },
    Cloud { center: [0.62, 0.55, 0.01], radius: [0.08, 0.04], colors: [TEAL, BLUE], seed: 67 },
    Cloud { center: [2.6, 1.5, 0.05], radius: [0.45, 0.18], colors: [ROSE, BLUE], seed: 71 },
];

/// Gas at a place inside one cloud: density from 0 to about 1.5 and the colour.
fn gas(cloud: &Cloud, q: Vec3) -> (f64, [f64; 3]) {
    let r = q.length();
    if r >= 1.0 {
        return (0.0, [0.0; 3]);
    }
    let seed = cloud.seed;
    let p = q * 2.1;
    let warp = Vec3::new(fbm(p, 3, seed), fbm(p, 3, seed + 1), fbm(p, 3, seed + 2));
    // Dented, so that no ball appears; the second factor keeps the edge at the radius.
    let shape = smooth(1.0, 0.2, (q + warp * 0.45).length()) * smooth(1.0, 0.8, r);
    if shape <= 0.0 {
        return (0.0, [0.0; 3]);
    }
    let w = q * 3.0 + warp * 1.3;
    let lanes = ridged(w, 3, seed + 3);
    let puffs = fbm(w * 1.4, 4, seed + 5);
    let density = shape * (0.08 + 1.8 * lanes * lanes + 1.3 * (puffs + 0.05).max(0.0));
    let mix = smooth(-0.22, 0.22, fbm(p + warp, 3, seed + 7));
    let [a, b] = cloud.colors;
    (density.min(1.5), std::array::from_fn(|c| a[c] + (b[c] - a[c]) * mix))
}

/// The gas at `position` (heliocentric ecliptic, m): density, 0 in empty space, and the colour of
/// what glows there.
pub fn density(position: Vec3) -> (f64, [f64; 3]) {
    let (mut sum, mut color) = (0.0, [0.0; 3]);
    for cloud in &CLOUDS {
        let (d, c) = gas(cloud, cloud.local(position));
        sum += d;
        for i in 0..3 {
            color[i] += d * c[i];
        }
    }
    if sum > 0.0 {
        color = color.map(|c| c / sum);
    }
    (sum, color)
}

/// The length of gas that makes a thickness of one, m.
const UNIT: f64 = 0.07 * AU;
/// Steps through one cloud.
const STEPS: u32 = 26;
/// Brightness of the glow and dimming of what lies behind, per unit of thickness.
const GLOW: f64 = 0.34;
const DIM: f64 = 0.45;
/// Seen from within, gas glows less the farther it is, over this share of the radius: the near
/// structure stands out instead of everything adding up to one even veil.
const REACH: f64 = 0.45;
/// Dimming by the dark dust lanes, per unit of thickness.
const SOOT: f64 = 3.2;

/// Dark dust inside a cloud, 0 to 1: narrow lanes that glow not and hide what lies behind.
fn soot(cloud: &Cloud, q: Vec3) -> f64 {
    let r = q.length();
    if r >= 1.0 {
        return 0.0;
    }
    let warp = Vec3::new(
        fbm(q * 2.0, 2, cloud.seed + 11),
        fbm(q * 2.0, 2, cloud.seed + 12),
        fbm(q * 2.0, 2, cloud.seed + 13),
    );
    smooth(0.45, 0.85, ridged(q * 3.6 + warp * 1.6, 3, cloud.seed + 14)) * smooth(1.0, 0.7, r)
}

/// What one sees from `eye` (heliocentric ecliptic, m) towards `direction` (ecliptic, unit): the
/// light of the gas (linear RGB) and the share of the light from behind that gets through.
pub fn haze(eye: Vec3, direction: Vec3) -> ([f64; 3], f64) {
    let (mut light, mut through) = ([0.0; 3], 1.0);
    // Clouds hardly ever overlap; the nearest is drawn first.
    let mut spans: Vec<(f64, f64, &Cloud)> = CLOUDS
        .iter()
        .filter_map(|cloud| {
            let o = cloud.local(eye);
            let [wide, flat] = cloud.radius.map(|r| r * AU);
            let d = Vec3::new(direction.x / wide, direction.y / wide, direction.z / flat);
            let (a, b, c) = (d.dot(d), o.dot(d), o.dot(o) - 1.0);
            let root = b * b - a * c;
            if root <= 0.0 {
                return None;
            }
            let (near, far) = ((-b - root.sqrt()) / a, (-b + root.sqrt()) / a);
            (far > 0.0).then_some((near.max(0.0), far, cloud))
        })
        .collect();
    spans.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (near, far, cloud) in spans {
        let step = (far - near) / f64::from(STEPS);
        let reach = REACH * cloud.radius();
        for i in 0..STEPS {
            let along = (f64::from(i) + 0.5) * step;
            let at = eye + direction * (near + along);
            let q = cloud.local(at);
            let (d, color) = gas(cloud, q);
            if d <= 0.0 {
                continue;
            }
            let thick = d * step / UNIT;
            let dark = soot(cloud, q) * step / UNIT;
            let close = (-along / reach).exp() * 0.85 + 0.15;
            // Dense knots glow much more than thin gas.
            for c in 0..3 {
                light[c] += through * color[c] * thick * (0.25 + 0.9 * d * d) * close * GLOW;
            }
            through *= (-DIM * thick - SOOT * dark * close).exp();
        }
    }
    // A soft shoulder, so that looking along a whole cloud does not glare.
    let brightest = light[0].max(light[1]).max(light[2]);
    (light.map(|x| x / (1.0 + 2.5 * brightest)), through)
}

/// The haze all around one place as a cube map.
#[derive(Clone, Debug, PartialEq)]
pub struct Haze {
    /// Edge length of a face in texels.
    pub size: u32,
    /// Six faces of RGBA in half floats (the layout of `Rgba16Float`): light and the share that
    /// gets through.
    pub data: Vec<u8>,
}

/// A number from 0 up to 4 as a half float; what is below the smallest normal one becomes 0.
fn half(x: f64) -> u16 {
    let bits = (x.clamp(0.0, 4.0) as f32).to_bits();
    let exponent = (bits >> 23) as i32 - 127 + 15;
    if exponent <= 0 {
        return 0;
    }
    ((exponent as u32) << 10 | (bits >> 13) & 0x3ff) as u16
}

impl Haze {
    /// The empty haze: nothing glows and everything gets through.
    pub fn empty(size: u32) -> Self {
        let texel = [0, 0, 0, half(1.0)].map(u16::to_le_bytes);
        let data = texel.as_flattened().repeat(6 * (size * size) as usize);
        Self { size, data }
    }

    /// Renders the haze seen from `eye` with `threads` threads. The directions are those of a
    /// cube map in Bevy, sampled in the shader with the scene direction mirrored in z.
    pub fn cubemap(eye: Vec3, size: u32, threads: usize) -> Self {
        let at = |i: u32| 2.0 * (f64::from(i) + 0.5) / f64::from(size) - 1.0;
        let row = 8 * size as usize;
        let mut data = vec![0; 6 * size as usize * row];
        let rows_each = (6 * size as usize).div_ceil(threads.max(1));
        std::thread::scope(|scope| {
            for (chunk, part) in data.chunks_mut(rows_each * row).enumerate() {
                let at = &at;
                scope.spawn(move || {
                    for (i, line) in part.chunks_mut(row).enumerate() {
                        let y = chunk * rows_each + i;
                        let (face, y) = (y / size as usize, (y % size as usize) as u32);
                        for (x, texel) in line.chunks_mut(8).enumerate() {
                            let scene = mirrored(face_direction(face, at(x as u32), at(y)));
                            let (light, through) = haze(eye, from_scene(scene.normalize()));
                            let values = [light[0], light[1], light[2], through];
                            for (bytes, value) in texel.chunks_mut(2).zip(values) {
                                bytes.copy_from_slice(&half(value).to_le_bytes());
                            }
                        }
                    }
                });
            }
        });
        Self { size, data }
    }

    /// Edge length of a face that suits the view from `eye`. Inside or right beside a cloud its
    /// haze is all around and soft; from far off a cloud is a small patch that needs finer
    /// texels, and only the few that hit it cost anything.
    pub fn size_from(eye: Vec3) -> u32 {
        let near = CLOUDS.iter().any(|c| (eye - c.center()).length() < 1.6 * c.radius());
        if near { 112 } else { 224 }
    }

    /// Whether the haze seen from `eye` has moved enough from the one seen from `last` to be worth
    /// rendering again: a small share of the radius of the nearest cloud.
    pub fn outdated(last: Vec3, eye: Vec3) -> bool {
        let step = CLOUDS
            .iter()
            .map(|c| {
                let away = ((eye - c.center()).length() - c.radius()).max(0.0);
                (c.radius() + away) * 0.004
            })
            .fold(f64::INFINITY, f64::min);
        (eye - last).length() > step
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim::Body;

    #[test]
    fn empty_space_is_empty_and_the_centres_are_not() {
        assert_eq!(density(Vec3::ZERO).0, 0.0);
        assert_eq!(density(Vec3::new(0.0, 0.0, 5.0 * AU)).0, 0.0);
        for cloud in &CLOUDS {
            // Somewhere near the middle there is plenty of gas.
            let most = (0..200)
                .map(|i| {
                    let a = f64::from(i) * 0.7;
                    let r = 0.4 * cloud.radius() * f64::from(i % 10) / 10.0;
                    density(cloud.center() + Vec3::new(a.cos() * r, a.sin() * r, 0.0)).0
                })
                .fold(0.0, f64::max);
            assert!(most > 0.4, "{cloud:?}: {most}");
        }
    }

    #[test]
    fn one_enters_and_leaves_gradually() {
        let cloud = &CLOUDS[0];
        let step = cloud.radius() / 400.0;
        let mut last = 0.0;
        for i in -480..=480_i32 {
            let (d, color) = density(cloud.center() + Vec3::new(f64::from(i) * step, 0.0, 0.0));
            // Filaments inside are allowed to be sharp, the rim is not.
            assert!((d - last).abs() < 0.2, "a jump from {last} to {d}");
            assert!(i.abs() < 360 || d < 0.1, "thick at the rim: {d}");
            assert!(color.iter().all(|c| (0.0..=1.0).contains(c)));
            if i.abs() > 400 {
                assert_eq!(d, 0.0);
            }
            last = d;
        }
    }

    #[test]
    fn the_way_of_the_earth_stays_clear_and_the_start_flight_meets_gas() {
        for day in 0..366 {
            let t = 1.1e9 + 86_400.0 * f64::from(day);
            assert_eq!(density(Body::Earth.position(t)).0, 0.0);
        }
        // On the way from the Earth at the start to Mars.
        let met = (0..100)
            .map(|i| density(Vec3::new(0.98 + 0.004 * f64::from(i), -0.229, -0.02) * AU).0)
            .fold(0.0, f64::max);
        assert!(met > 0.2, "{met}");
    }

    #[test]
    fn inside_the_haze_is_all_around_and_outside_only_towards_a_cloud() {
        let inside = CLOUDS[3].center();
        for d in [[1.0, 0.0, 0.0], [-1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, -1.0]] {
            let (light, through) = haze(inside, Vec3::new(d[0], d[1], d[2]));
            assert!(light.iter().any(|&c| c > 0.005) && through < 0.99, "{light:?} {through}");
            assert!(light.iter().all(|&c| c < 0.4));
        }
        let (light, through) = haze(Vec3::ZERO, Vec3::new(0.0, 0.0, 1.0));
        assert_eq!((light, through), ([0.0; 3], 1.0));
    }

    #[test]
    fn the_cube_map_is_the_same_with_any_number_of_threads() {
        let eye = CLOUDS[0].center();
        let one = Haze::cubemap(eye, 4, 1);
        assert_eq!(one, Haze::cubemap(eye, 4, 7));
        assert_eq!(one.data.len(), 6 * 16 * 8);
        assert_eq!(Haze::empty(4).data.len(), one.data.len());
        assert_ne!(one, Haze::empty(4));
    }

    #[test]
    fn half_floats_and_refreshing() {
        assert_eq!((half(0.0), half(1.0), half(0.5), half(2.0)), (0, 0x3c00, 0x3800, 0x4000));
        let eye = CLOUDS[0].center();
        assert!(!Haze::outdated(eye, eye + Vec3::new(1e6, 0.0, 0.0)));
        assert!(Haze::outdated(eye, eye + Vec3::new(1e9, 0.0, 0.0)));
        assert!(Haze::size_from(eye) < Haze::size_from(Vec3::new(AU, 0.0, 0.0)));
    }
}
