//! Explosion of the ship: course, paths, sizes and colours as pure functions of the time since the
//! touch (real time in s). Fixed seed, so it is the same on every machine and at every frame rate;
//! `game` only draws.
//!
//! All positions are in the axes of the 3D scene in m, the origin is the middle of the ship. The
//! sequence: the hull glows up to [`FLASH_AT`], then the main flash, fragments, sparks and clouds
//! ([`lobes`]), followed by secondary explosions. The motion is prescribed, not simulated: drag is
//! imitated by an exponential slow-down and only the ground and gravity of [`Site`] are considered.

use crate::{fleet::design, model::MeshData, noise::hash};
use sim::{Quat, ShipId, Vec3};
use std::f64::consts::TAU;

/// From here on the flash; before it the ship glows up.
pub const FLASH_AT: f64 = 1.0;
/// From here on the ship is gone (at the brightest moment of the flash).
pub const GONE_AT: f64 = 1.05;
/// How far the ship rises after the touch, so that it lies on the ground instead of half inside it;
/// `axis` is its long axis, `up` the normal.
pub fn lift(ship: ShipId, axis: Vec3, up: Vec3) -> Vec3 {
    let along = axis.dot(up).abs().min(1.0);
    let ship = design(ship);
    up * (ship.nose_x * along + ship.half_width * (1.0 - along * along).sqrt())
}
/// The camera pulls back to this distance, in m.
pub const PULL_DISTANCE: f64 = 640.0;
const SEED: u64 = 0x426c_6173;

/// Random number 0 to 1 for part `i`, property `k`.
fn rnd(i: usize, k: u32) -> f64 {
    (hash(i as i64, i64::from(k), 0, SEED) >> 11) as f64 / (1_u64 << 53) as f64
}

fn between(i: usize, k: u32, from: f64, to: f64) -> f64 {
    from + (to - from) * rnd(i, k)
}

/// Uniformly distributed direction.
fn sphere(i: usize, k: u32) -> Vec3 {
    let z = 2.0 * rnd(i, k) - 1.0;
    let (s, c) = (TAU * rnd(i, k + 1)).sin_cos();
    let ring = (1.0 - z * z).sqrt();
    Vec3::new(ring * c, ring * s, z)
}

fn smooth(from: f64, to: f64, x: f64) -> f64 {
    let u = ((x - from) / (to - from)).clamp(0.0, 1.0);
    u * u * (3.0 - 2.0 * u)
}

/// The time everything computes with: finite and not negative.
fn clean(t: f64) -> f64 {
    if t.is_nan() { 0.0 } else { t.clamp(0.0, 1e5) }
}

/// Distance covered at initial speed 1 when it decays with the time constant `tau`.
fn travel(t: f64, tau: f64) -> f64 {
    tau * (1.0 - (-t / tau).exp())
}

/// Circumstances of the impact in scene axes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Site {
    /// Normal of the surface; `None`: free in space.
    pub up: Option<Vec3>,
    /// Long axis of the ship (towards the nose).
    pub axis: Vec3,
    /// Gravitational acceleration in m/s².
    pub gravity: f64,
    /// Additional speed of the debris in m/s from the impact, along the surface.
    pub drift: Vec3,
    /// Size of the whole explosion, 1 for the Kestrel ([`crate::fleet::Design::blast_size`]).
    pub size: f64,
}

impl Site {
    /// `normal` and `velocity` (relative to the body) in scene axes; a normal of length 0 means
    /// free in space.
    pub fn new(normal: Vec3, velocity: Vec3, axis: Vec3, gravity: f64) -> Self {
        let finite = |v: Vec3| v.length().is_finite();
        let up = (finite(normal) && normal.length() > 1e-9).then(|| normal.normalize());
        let axis = if finite(axis) && axis.length() > 1e-9 {
            axis.normalize()
        } else {
            Vec3::new(1.0, 0.0, 0.0)
        };
        let mut drift = Vec3::ZERO;
        if let Some(up) = up
            && finite(velocity)
        {
            let along = velocity - up * velocity.dot(up);
            // A grazing impact throws everything forwards, limited so that it stays in the picture.
            let speed = along.length();
            if speed > 1.0 {
                drift = along * (25.0 * (speed / 8e3).min(1.0) / speed);
            }
        }
        let gravity = if up.is_some() && gravity.is_finite() { gravity.max(0.0) } else { 0.0 };
        Self { up, axis, gravity, drift, size: 1.0 }
    }

    /// The explosion of a ship of this size: every place and length grows with it.
    pub fn sized(mut self, size: f64) -> Self {
        self.size = size;
        self
    }

    /// Mirrors a direction out of the ground and raises it a little.
    fn out(&self, dir: Vec3, lift: f64) -> Vec3 {
        match self.up {
            Some(up) => {
                let h = dir.dot(up);
                (dir + up * (h.abs() - h + lift)).normalize()
            }
            None => dir,
        }
    }

    /// Raises a position to at least `min` above the ground.
    fn lift(&self, pos: Vec3, min: f64) -> Vec3 {
        match self.up {
            Some(up) => pos + up * (min - pos.dot(up)).max(0.0),
            None => pos,
        }
    }

    /// Two unit vectors across the normal (or the axis).
    pub fn plane(&self) -> (Vec3, Vec3) {
        let n = self.up.unwrap_or(self.axis);
        let other =
            if n.x.abs() < 0.9 { Vec3::new(1.0, 0.0, 0.0) } else { Vec3::new(0.0, 0.0, 1.0) };
        let a = n.cross(other).normalize();
        (a, n.cross(a))
    }

    /// Throw from `from` with velocity `v` and the drag substitute `tau`: position after `t`
    /// seconds, and the time flown until it lies on the ground. There it stays.
    fn throw(&self, from: Vec3, v: Vec3, tau: f64, t: f64) -> (Vec3, f64) {
        let at = |t: f64| {
            let p = from + v * travel(t, tau);
            match self.up {
                Some(up) => p - up * (0.5 * self.gravity * t * t),
                None => p,
            }
        };
        let Some(up) = self.up else { return (at(t), t) };
        if at(t).dot(up) >= 0.0 {
            return (at(t), t);
        }
        // Time of impact by bisection, within fixed bounds, so that the piece stays exactly where
        // it is afterwards.
        let (mut low, mut high) = (0.0, t.max(1e3));
        for _ in 0..26 {
            let mid = 0.5 * (low + high);
            if at(mid).dot(up) >= 0.0 {
                low = mid;
            } else {
                high = mid;
            }
        }
        (self.lift(at(low), 0.5), low)
    }
}

/// Share of its own colour that the sooting hull still shows.
pub fn hull_char(t: f64) -> f32 {
    (1.0 - 0.97 * smooth(0.0, 0.45 * FLASH_AT, clean(t))) as f32
}

/// Glow of the hull before the flash: linear colour with strength, also above 1.
pub fn hull_glow(t: f64) -> [f32; 3] {
    let t = clean(t);
    let heat = smooth(0.0, FLASH_AT, t);
    // Flicker, faster towards the end.
    let flicker = 1.0 + 0.25 * heat * ((34.0 * t * (1.0 + t)).sin() + (71.0 * t).sin()) * 0.5;
    let strength = (0.03 + 12.0 * heat.powi(5) + 3.0 * heat * heat) * flicker;
    let green = 0.06 + 0.7 * heat.powi(6);
    let blue = 0.002 + 0.5 * heat.powi(10);
    [strength as f32, (strength * green) as f32, (strength * blue) as f32]
}

/// Trembling of the ship before the flash in m.
pub fn jitter(t: f64) -> Vec3 {
    let t = clean(t);
    if t >= GONE_AT {
        return Vec3::ZERO;
    }
    let a = 1.3 * smooth(0.0, FLASH_AT, t).powi(2);
    Vec3::new((97.0 * t).sin(), (131.0 * t + 1.0).sin(), (113.0 * t + 2.0).sin()) * a
}

/// Shaking of the camera: rotation about its own vertical and transverse axis in radians.
pub fn shake(t: f64) -> [f64; 2] {
    let t = clean(t);
    let before = 0.002 * smooth(0.3, FLASH_AT, t);
    let after = if t < FLASH_AT {
        0.0
    } else {
        let s = t - FLASH_AT;
        0.02 * (-s / 0.7).exp() * smooth(0.0, 0.05, s)
    };
    let a = if t < FLASH_AT { before } else { after };
    [a * ((47.0 * t).sin() + 0.5 * (83.0 * t).sin()), a * ((59.0 * t + 1.0).sin())]
}

/// Share 0 to 1 by which the camera has pulled back.
pub fn pull(t: f64) -> f64 {
    smooth(0.3, 2.6, clean(t))
}

/// A glow: centre, radius in m and strength (linear, above 1 for bloom).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Glow {
    /// Middle of the glow, m from the middle of the ship.
    pub center: Vec3,
    /// Radius in m.
    pub radius: f64,
    /// Brightness; 0 while the flash is not happening.
    pub strength: f64,
}

/// Number of flashes: the big one and the secondary explosions.
pub const FLASHES: usize = 6;
/// Times of the secondary explosions.
const SECONDARY: [f64; FLASHES - 1] = [1.45, 1.9, 2.5, 3.3, 4.6];

fn secondary_center(site: &Site, i: usize) -> Vec3 {
    let dir = site.out(sphere(i, 90), 0.3);
    site.lift(dir * between(i, 92, 55.0, 120.0), 15.0)
}

/// Brightness of a flash `s` seconds after its start.
fn burst(s: f64, decay: f64) -> f64 {
    if s < 0.0 { 0.0 } else { smooth(-0.02, 0.03, s) * (-s / decay).exp() }
}

/// All flashes at time `t`; the first is the big one.
pub fn flashes(site: &Site, t: f64) -> [Glow; FLASHES] {
    unsized_flashes(site, t).map(|g| Glow {
        center: g.center * site.size,
        radius: g.radius * site.size,
        ..g
    })
}

fn unsized_flashes(site: &Site, t: f64) -> [Glow; FLASHES] {
    let t = clean(t);
    std::array::from_fn(|i| {
        if i == 0 {
            let s = t - FLASH_AT;
            Glow {
                center: site.lift(Vec3::ZERO, 8.0),
                radius: 90.0 + 420.0 * smooth(0.0, 0.25, s),
                strength: 14.0 * burst(s, 0.11) + 0.5 * burst(s, 0.7),
            }
        } else {
            let s = t - SECONDARY[i - 1];
            Glow {
                center: secondary_center(site, i),
                radius: 35.0 + 80.0 * smooth(0.0, 0.2, s),
                strength: 6.0 * burst(s, 0.08),
            }
        }
    })
}

/// Number of lobes of the cloud, as in `blast.wgsl`.
pub const LOBES: usize = 24;
const JETS: usize = 4;
const CORE: usize = 9;
const DUST: usize = 6;

/// A lobe of fire, smoke or dust.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Lobe {
    /// Middle of the lobe, m from the middle of the ship.
    pub center: Vec3,
    /// Radius in m.
    pub radius: f64,
    /// 1: white, 0: cold smoke.
    pub heat: f64,
    /// Density 0 to 1; 0: not there.
    pub density: f64,
    /// 0: fire and smoke, 1: stirred-up ground.
    pub dust: f64,
    /// Seconds since it came into being; older ones fray.
    pub age: f64,
}

/// The lobes: first jets of flame out of the hull, then the fireball, the secondary explosions and,
/// on the ground, a ring of dust.
pub fn lobes(site: &Site, t: f64) -> [Lobe; LOBES] {
    unsized_lobes(site, t).map(|l| Lobe {
        center: l.center * site.size,
        radius: l.radius * site.size,
        ..l
    })
}

fn unsized_lobes(site: &Site, t: f64) -> [Lobe; LOBES] {
    let t = clean(t);
    let (e1, e2) = site.plane();
    // Everything drifts away at the end.
    let fade = 1.0 - smooth(5.0, 11.5, t);
    // In space the cloud keeps expanding, on the ground it rises.
    let rise = |s: f64| site.up.map_or(Vec3::ZERO, |up| up * (6.0 * s));
    std::array::from_fn(|i| {
        if i < JETS {
            // Jets of flame: short, away from the hull.
            let start = 0.2 + 0.2 * i as f64;
            let s = t - start;
            if s < 0.0 || t > GONE_AT {
                return Lobe::default();
            }
            let along = site.axis * between(i, 1, -40.0, 40.0);
            let side = sphere(i, 2);
            let side = site.out(side - site.axis * side.dot(site.axis), 0.2);
            let length = 26.0 * travel(s, 0.25) / 0.25;
            Lobe {
                center: site.lift(along + side * (9.0 + 0.7 * length), 4.0),
                radius: 4.0 + 0.45 * length,
                heat: 0.66 - 0.2 * s,
                density: 0.55 * smooth(0.0, 0.08, s),
                dust: 0.0,
                age: s,
            }
        } else if i < JETS + CORE {
            let k = i - JETS;
            let s = t - FLASH_AT - 0.04 * rnd(i, 3);
            if s < 0.0 {
                return Lobe::default();
            }
            // First along the hull, then in all directions.
            let along = site.axis * (90.0 * (k as f64 / (CORE - 1) as f64 - 0.5));
            let dir = site.out(sphere(i, 4), 0.25);
            let (reach, size) = if k == 0 { (10.0, 80.0) } else { (95.0, 58.0) };
            let speed = between(i, 6, 0.35, 1.0);
            let center = along
                + dir * (reach * speed * (travel(s, 0.45) / 0.45 + 0.07 * s))
                + site.drift * travel(s, 3.0) * 0.5
                + rise(s) * between(i, 7, 0.2, 1.0);
            let radius = 14.0
                + size * between(i, 8, 0.65, 1.15) * travel(s, 0.35) / 0.35
                + 4.0 * s * between(i, 9, 0.5, 1.5);
            // Some lobes turn sooty quickly, others keep glowing.
            let cool = between(i, 10, 0.9, 3.2);
            Lobe {
                center: site.lift(center, 0.25 * radius),
                radius,
                heat: 1.05 * (-s / cool).exp(),
                density: fade * (1.0 - 0.45 * smooth(2.5, 8.0, s)),
                dust: 0.0,
                age: s,
            }
        } else if i < LOBES - DUST {
            // Secondary explosions.
            let k = i - JETS - CORE;
            let which = k % (FLASHES - 1);
            let s = t - SECONDARY[which] - 0.03 * (k / (FLASHES - 1)) as f64;
            if s < 0.0 {
                return Lobe::default();
            }
            let spread = sphere(i, 11);
            let center = secondary_center(site, which + 1)
                + site.out(spread, 0.2) * (14.0 * travel(s, 0.3) / 0.3)
                + site.drift * travel(s, 3.0) * 0.4
                + rise(s) * 0.6;
            let radius = 8.0 + between(i, 12, 16.0, 30.0) * travel(s, 0.3) / 0.3 + 3.0 * s;
            Lobe {
                center: site.lift(center, 0.3 * radius),
                radius,
                heat: (-s / between(i, 13, 0.5, 1.1)).exp(),
                density: fade * (1.0 - 0.7 * smooth(1.0, 4.0, s)),
                dust: 0.0,
                age: s,
            }
        } else {
            let s = t - FLASH_AT - 0.08;
            if s < 0.0 || site.up.is_none() {
                return Lobe::default();
            }
            let k = i - (LOBES - DUST);
            let angle = TAU * (k as f64 + between(i, 14, -0.3, 0.3)) / DUST as f64;
            let dir = e1 * angle.cos() + e2 * angle.sin();
            let reach = between(i, 15, 130.0, 230.0) * travel(s, 1.3) / 1.3;
            let radius = 12.0 + between(i, 16, 28.0, 48.0) * travel(s, 1.0) + 2.0 * s;
            let center = dir * reach + site.drift * travel(s, 3.0);
            Lobe {
                center: site.lift(center, 0.3 * radius),
                radius,
                heat: 0.55 * (-s / 0.35).exp(),
                density: 0.55 * fade * smooth(0.0, 0.2, s) * (1.0 - 0.6 * smooth(2.0, 8.0, s)),
                dust: 1.0,
                age: s,
            }
        }
    })
}

/// Shock wave: radius in m and strength. `None` before and after.
pub fn shock(t: f64) -> Option<(f64, f64)> {
    let s = clean(t) - FLASH_AT;
    if !(0.0..1.2).contains(&s) {
        return None;
    }
    let radius = 30.0 + 420.0 * s + 260.0 * travel(s, 0.25);
    Some((radius, (1.0 - s / 1.2).powi(5)))
}

/// Light of the explosion on the debris: position and illuminance at 100 m as a factor of the Sun
/// at 1 AU.
pub fn light(site: &Site, t: f64) -> (Vec3, f64) {
    let t = clean(t);
    let s = t - FLASH_AT;
    let strength = if s < 0.0 {
        0.012 * smooth(0.0, FLASH_AT, t).powi(2)
    } else {
        let after: f64 =
            SECONDARY.iter().map(|&at| 1.5 * burst(t - at, 0.15)).sum::<f64>() * (1.0 - 0.1 * s);
        12.0 * (-s / 0.12).exp() + 2.0 * (-s / 1.8).exp() + after.max(0.0)
    };
    (site.lift(Vec3::ZERO, 25.0) * site.size, strength * (1.0 - smooth(9.0, 12.0, t)))
}

/// Reflection on the ground: radius and strength.
pub fn ground_glow(t: f64) -> (f64, f64) {
    let t = clean(t);
    let s = t - FLASH_AT;
    let strength = if s < 0.0 {
        0.35 * smooth(0.0, FLASH_AT, t).powi(2)
    } else {
        2.5 * (-s / 0.2).exp() + 0.7 * (-s / 2.2).exp() + 0.04 * (1.0 - smooth(10.0, 20.0, s))
    };
    let radius = 120.0 + 330.0 * smooth(0.0, 0.4, s);
    (radius, strength)
}

/// Number of fragments.
pub const FRAGMENTS: usize = 60;
/// Different meshes for them ([`fragment_mesh`]).
pub const SHAPES: usize = 4;

/// A piece of wreckage at one moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fragment {
    /// Position in m from the middle of the ship.
    pub position: Vec3,
    /// Orientation in the scene.
    pub rotation: Quat,
    /// Half size in m per axis.
    pub size: Vec3,
    /// Embers 1 to 0.
    pub heat: f64,
}

/// Fragment `i` at time `t`; `None` before the flash.
pub fn fragment(site: &Site, i: usize, t: f64) -> Option<Fragment> {
    unsized_fragment(site, i, t).map(|f| Fragment {
        position: f.position * site.size,
        size: f.size * site.size,
        ..f
    })
}

fn unsized_fragment(site: &Site, i: usize, t: f64) -> Option<Fragment> {
    let s = clean(t) - GONE_AT;
    if s < 0.0 {
        return None;
    }
    let from = site.axis * between(i, 20, -45.0, 45.0) + sphere(i, 21) * 8.0;
    let from = site.lift(from, 2.0);
    // A few large, slow chunks, many small, fast ones.
    let small = rnd(i, 23);
    let speed = between(i, 24, 25.0, 60.0) + 90.0 * small * small;
    let v = site.out(sphere(i, 25), 0.35) * speed + site.drift;
    let (position, flown) = site.throw(from, v, 14.0, s);
    let size = 2.0 + 10.0 * (1.0 - small).powi(3);
    let shape = Vec3::new(
        size * between(i, 27, 0.8, 1.8),
        size * between(i, 28, 0.35, 0.85),
        size * between(i, 29, 0.5, 1.1),
    );
    let spin = between(i, 30, 1.0, 6.0) * (1.0 - 0.5 * small);
    let rotation = Quat::from_axis_angle(sphere(i, 31), spin * flown + TAU * rnd(i, 33));
    // Every third piece goes on smouldering for a long time.
    let embers = if i.is_multiple_of(3) { between(i, 36, 0.3, 0.52) } else { 0.0 };
    let heat = (between(i, 34, 0.45, 1.0) * (-s / between(i, 35, 1.5, 6.0)).exp())
        .max(embers * (1.0 - smooth(9.0, 25.0, s)));
    Some(Fragment { position, rotation, size: shape, heat })
}

/// A fragment with flat faces, about within the cube from -1 to 1: torn, bent sheets and girders.
/// The outline lies in the x-z plane.
pub fn fragment_mesh(shape: usize) -> MeshData {
    const CORNERS: usize = 9;
    // Half width, thickness and bend per shape.
    let (width, thick, bend) =
        [(1.0, 0.35, 0.5), (0.8, 0.9, -0.2), (0.22, 0.6, 0.35), (0.65, 0.3, -0.8)][shape % SHAPES];
    let point = |x: f64, y: f64, z: f64| Vec3::new(x, y + bend * (x * x - 0.4), z);
    let outline: [(f64, f64, f64); CORNERS] = std::array::from_fn(|k| {
        let i = 100 + shape * 16 + k;
        let angle = TAU * (k as f64 + between(i, 40, -0.35, 0.35)) / CORNERS as f64;
        // Spikes and notches.
        let r = between(i, 41, 0.45, 1.25);
        (r * angle.cos(), r * angle.sin() * width, thick * between(i, 42, 0.3, 1.0))
    });
    let mut mesh = MeshData::default();
    let mut face = |[a, b, c]: [Vec3; 3]| {
        let normal = (b - a).cross(c - a).normalize();
        let base = mesh.vertex(a, normal);
        mesh.vertex(b, normal);
        mesh.vertex(c, normal);
        mesh.indices.extend([base, base + 1, base + 2]);
    };
    let top = outline.map(|(x, z, h)| point(x, h, z));
    let bottom = outline.map(|(x, z, h)| point(x, -h, z));
    let middle = [point(0.0, thick, 0.0), point(0.0, -thick, 0.0)];
    for k in 0..CORNERS {
        let n = (k + 1) % CORNERS;
        face([middle[0], top[n], top[k]]);
        face([middle[1], bottom[k], bottom[n]]);
        face([top[k], top[n], bottom[k]]);
        face([top[n], bottom[n], bottom[k]]);
    }
    mesh
}

/// Number of free sparks.
pub const SPARKS: usize = 900;
/// Segments of the spark trail per fragment.
const TRAIL: usize = 12;

/// Colour of an ember, `age` from 0 (white) to 1 (gone out).
fn ember(age: f64) -> [f64; 3] {
    let left = (1.0 - age).clamp(0.0, 1.0);
    [left.sqrt(), 0.75 * left * left, 0.55 * left.powi(5)]
}

/// A stroke from `tail` to `head`, turned towards the camera; dark at the back.
fn streak(
    mesh: &mut MeshData,
    eye: Vec3,
    [tail, head]: [Vec3; 2],
    width: f64,
    color: [f64; 3],
    fade_tail: f64,
) {
    // At least about one pixel wide even far away.
    let width = width.max(4e-4 * (head - eye).length());
    let along = head - tail;
    let long = along.length();
    let view = (head - eye).normalize();
    let along = if long > 1e-6 { along * (1.0 / long) } else { Vec3::new(0.0, 1.0, 0.0) };
    let side = along.cross(view);
    let side = if side.length() > 1e-6 {
        side.normalize() * width
    } else {
        view.cross(Vec3::new(0.0, 1.0, 0.0)).normalize() * width
    };
    let base = mesh.positions.len() as u32;
    // Head and tail pointed, so that short strokes look round too.
    for (p, level) in [
        (tail - along * width, 0.0),
        (tail + side, fade_tail),
        (head + side, 1.0),
        (head + along * width, 0.4),
        (head - side, 1.0),
        (tail - side, fade_tail),
    ] {
        mesh.vertex(p, -view);
        let c = color.map(|x| (x * level) as f32);
        mesh.colors.push([c[0], c[1], c[2], 1.0]);
    }
    for [a, b, c] in [[0, 1, 5], [1, 2, 4], [1, 4, 5], [2, 3, 4]] {
        mesh.indices.extend([base + a, base + b, base + c]);
    }
}

/// All sparks and the trails of the fragments as one mesh for the camera at `eye`. It is empty
/// before the flash and once everything has gone out.
pub fn sparks(site: &Site, eye: Vec3, t: f64) -> MeshData {
    let t = clean(t);
    let mut mesh = MeshData::default();
    // Worked out for the usual size and grown at the end.
    let eye = eye * (1.0 / site.size);
    let s = t - FLASH_AT;
    if s < 0.0 {
        return mesh;
    }
    for i in 0..SPARKS {
        // Some only come with the secondary explosions.
        let (start, from) = match i % 9 {
            0 => {
                let k = (i / 9) % (FLASHES - 1);
                (SECONDARY[k], secondary_center(site, k + 1))
            }
            _ => (GONE_AT + 0.1 * rnd(i, 50), site.axis * between(i, 51, -45.0, 45.0)),
        };
        let age = t - start;
        // Most go out quickly, some fly for long.
        let life = 0.5 + 7.5 * rnd(i, 52).powi(3);
        if !(0.0..life).contains(&age) {
            continue;
        }
        let from = site.lift(from, 2.0);
        let speed = between(i, 53, 30.0, 130.0) + 260.0 * rnd(i, 54).powi(4);
        let v = site.out(sphere(i, 55), 0.15) * speed + site.drift;
        let tau = between(i, 57, 0.8, 3.0);
        let (head, flown) = site.throw(from, v, tau, age);
        let (tail, _) = site.throw(from, v, tau, (flown - 0.06).max(0.0));
        let flicker = 0.75 + 0.25 * (age * between(i, 58, 20.0, 60.0) + rnd(i, 59) * TAU).sin();
        let glow = between(i, 60, 1.5, 7.0) * flicker;
        let color = ember(age / life).map(|x| x * glow);
        streak(&mut mesh, eye, [tail, head], between(i, 61, 0.25, 0.7), color, 0.0);
    }
    // Trails: embers that stay behind each piece and go out there.
    for i in 0..FRAGMENTS {
        if i % 3 == 2 {
            continue;
        }
        let glow_time = between(i, 62, 2.0, 7.0);
        let power = 1.0 - smooth(0.5 * glow_time, glow_time, s);
        if power <= 0.0 {
            continue;
        }
        let at = |back: f64| unsized_fragment(site, i, t - back).map(|f| f.position);
        for k in 0..TRAIL {
            let step = 0.07;
            let (Some(head), Some(tail)) = (at(step * k as f64), at(step * (k + 1) as f64)) else {
                break;
            };
            let age = k as f64 / TRAIL as f64;
            let glow = 2.5 * power * (1.0 - age);
            let color = ember(0.25 + 0.6 * age).map(|x| x * glow);
            streak(&mut mesh, eye, [tail, head], 1.1 * (1.0 - 0.7 * age), color, 0.8);
        }
    }
    let size = site.size as f32;
    mesh.positions.iter_mut().for_each(|p| *p = p.map(|x| x * size));
    mesh
}

/// Disc of radius 1 in the x-z plane: white in the middle, softly down to black outwards. For the
/// secondary explosions and the reflection on the ground, drawn additively.
pub fn glow_disc() -> MeshData {
    disc(&fine_radii(), 96, |_, r| halo(r))
}

/// The big flash: bright core, soft fall-off and fine, unequal rays.
pub fn flash_disc() -> MeshData {
    const RAYS: u64 = 22;
    let rays: Vec<[f64; 3]> = (0..RAYS)
        .map(|i| {
            let random = |n| (hash(i as i64, n, 0, SEED + 31) >> 40) as f64 / (1_u64 << 24) as f64;
            // Direction, length, brightness.
            [(i as f64 + 0.8 * random(0)) / RAYS as f64, 0.35 + 0.65 * random(1), random(2)]
        })
        .collect();
    disc(&fine_radii(), 720, |side, r| {
        let ray: f64 = rays
            .iter()
            .map(|&[at, length, bright]| {
                let turn = (side - at + 0.5).rem_euclid(1.0) - 0.5;
                // Equally wide all the way out: measured across in disc radii.
                let across = TAU * turn * r / 0.011;
                let along = (1.0 - r / length).max(0.0);
                (0.015 + 0.05 * bright) * along * along * (-across * across).exp()
            })
            .sum();
        // In the middle the rays would run together into one blot.
        halo(r) + ray * smooth(0.04, 0.16, r)
    })
}

/// Brightness of a glow at radius `r`.
fn halo(r: f64) -> f64 {
    let edge = (1.0 - r * r).max(0.0);
    edge * edge * (0.006 / (0.006 + r * r)) * 0.8 + 0.2 * edge.powi(6) * (-r * r / 0.02).exp()
}

/// Dense in the middle; fine enough that no steps appear.
fn fine_radii() -> [f64; 48] {
    std::array::from_fn(|i| (i as f64 / 47.0).powf(1.6))
}

/// Thin ring with outer radius 1, unevenly bright; a breath of it in front.
pub fn ring_mesh() -> MeshData {
    const PROFILE: [(f64, f64); 8] = [
        (0.8, 0.0),
        (0.9, 0.02),
        (0.95, 0.07),
        (0.97, 0.3),
        (0.981, 0.85),
        (0.988, 1.0),
        (0.994, 0.45),
        (1.0, 0.0),
    ];
    disc(&PROFILE.map(|p| p.0), 192, |side, r| {
        let base = PROFILE.iter().find(|p| p.0 >= r).map_or(0.0, |p| p.1);
        let angle = TAU * side;
        let uneven = 0.55
            + 0.3 * (3.0 * angle + 1.0).sin()
            + 0.25 * (7.0 * angle + 4.0).sin()
            + 0.2 * (17.0 * angle + 2.0).sin();
        base * uneven.clamp(0.08, 1.0)
    })
}

/// Rings around the centre; `level` receives the share of the way round and the radius.
fn disc(radii: &[f64], sides: u32, level: impl Fn(f64, f64) -> f64) -> MeshData {
    let mut mesh = MeshData::default();
    let up = Vec3::new(0.0, 1.0, 0.0);
    for &r in radii {
        for k in 0..sides {
            let side = f64::from(k) / f64::from(sides);
            let (s, c) = (TAU * side).sin_cos();
            mesh.vertex(Vec3::new(r * c, 0.0, -r * s), up);
            let l = level(side, r) as f32;
            mesh.colors.push([l, l, l, 1.0]);
        }
    }
    for ring in 0..radii.len() as u32 - 1 {
        for k in 0..sides {
            let [a, b] = [ring * sides + k, ring * sides + (k + 1) % sides];
            mesh.indices.extend([a, a + sides, b + sides, a, b + sides, b]);
        }
    }
    mesh
}

/// Lattice noise 0 to 1 that repeats after `period` cells.
fn tiled(p: [f64; 3], period: i64, seed: u64) -> f64 {
    let q = p.map(|x| x * period as f64);
    let base = q.map(|x| x.floor() as i64);
    let f = std::array::from_fn::<f64, 3, _>(|i| {
        let u = q[i] - base[i] as f64;
        u * u * (3.0 - 2.0 * u)
    });
    let corner = |d: [i64; 3]| {
        let c = std::array::from_fn::<i64, 3, _>(|i| (base[i] + d[i]).rem_euclid(period));
        (hash(c[0], c[1], c[2], seed) >> 40) as f64 / (1_u64 << 24) as f64
    };
    let mix = |a: f64, b: f64, t: f64| a + (b - a) * t;
    let plane = |z| {
        mix(
            mix(corner([0, 0, z]), corner([1, 0, z]), f[0]),
            mix(corner([0, 1, z]), corner([1, 1, z]), f[0]),
            f[1],
        )
    };
    mix(plane(0), plane(1), f[2])
}

/// Repeatable noise in the cube 0 to 1: soft clouds, cauliflower (folded noise) and fine grain,
/// each about 0 to 1.
fn turbulence(p: [f64; 3]) -> [f64; 3] {
    let (mut soft, mut billow, mut weight, mut total) = (0.0, 0.0, 1.0, 0.0);
    for (octave, period) in [4, 8, 16].into_iter().enumerate() {
        let n = tiled(p, period, SEED + octave as u64);
        soft += weight * n;
        billow += weight * (2.0 * tiled(p, period, SEED + 7 + octave as u64) - 1.0).abs();
        total += weight;
        weight *= 0.55;
    }
    let fine = 0.65 * tiled(p, 16, SEED + 20) + 0.35 * tiled(p, 32, SEED + 21);
    // Spread, otherwise everything lies near the middle.
    let spread = |x: f64, mid: f64| (0.5 + 1.7 * (x - mid)).clamp(0.0, 1.0);
    [spread(soft / total, 0.5), spread(billow / total, 0.4), spread(fine, 0.5)]
}

/// The noise as a volume image with `size`³ RGBA points, x running fastest.
pub fn noise_volume(size: u32) -> Vec<u8> {
    let at = |i: u32| (f64::from(i) + 0.5) / f64::from(size);
    let byte = |x: f64| (255.0 * x).round() as u8;
    let mut data = Vec::with_capacity(4 * (size as usize).pow(3));
    for z in 0..size {
        for y in 0..size {
            for x in 0..size {
                let [a, b, c] = turbulence([at(x), at(y), at(z)]);
                data.extend([byte(a), byte(b), byte(c), 255]);
            }
        }
    }
    data
}

/// Blotchy embers as a repeatable picture of the hull, `size`² RGBA (sRGB).
pub fn hull_pattern(size: u32) -> Vec<u8> {
    let at = |i: u32| (f64::from(i) + 0.5) / f64::from(size);
    let mut data = Vec::with_capacity(4 * (size as usize).pow(2));
    for y in 0..size {
        for x in 0..size {
            let [soft, billow, fine] = turbulence([at(x), at(y), 0.37]);
            // Hard contrasts: almost dark plates between glowing cracks.
            let level =
                (0.22 + 1.8 * soft.powi(3) + 1.4 * (1.0 - billow).powi(8)) * (0.6 + 0.8 * fine);
            let v = (255.0 * level.clamp(0.0, 1.0)) as u8;
            data.extend([v, v, v, 255]);
        }
    }
    data
}

#[cfg(test)]
mod tests {
    use super::*;

    const Y: Vec3 = Vec3::new(0.0, 1.0, 0.0);

    fn sites() -> [Site; 2] {
        let axis = Vec3::new(1.0, -0.3, 0.2);
        [
            Site::new(Vec3::ZERO, Vec3::ZERO, axis, 9.8),
            Site::new(Y, Vec3::new(5e3, -3e3, 0.0), axis, 9.8),
        ]
    }

    const TIMES: [f64; 14] = [
        f64::NAN,
        f64::NEG_INFINITY,
        -1.0,
        0.0,
        0.6,
        1.0,
        1.05,
        1.5,
        2.5,
        4.0,
        7.0,
        11.0,
        100.0,
        f64::INFINITY,
    ];

    fn finite(v: Vec3) -> bool {
        v.length().is_finite()
    }

    #[test]
    fn lifted_ship_rests_on_the_ground() {
        let up = Vec3::new(0.0, 1.0, 0.0);
        assert!((lift(ShipId::Kestrel, Vec3::new(1.0, 0.0, 0.0), up) - up * 18.0).length() < 1e-9);
        assert!(
            (lift(ShipId::Kestrel, -up, up) - up * design(ShipId::Kestrel).nose_x).length() < 1e-9
        );
        assert_eq!(lift(ShipId::Kestrel, up, Vec3::ZERO), Vec3::ZERO);
    }

    #[test]
    fn everything_is_finite_and_repeatable() {
        for site in sites() {
            for t in TIMES {
                for l in lobes(&site, t) {
                    assert!(finite(l.center) && l.radius.is_finite() && l.radius >= 0.0, "{t}");
                    assert!((0.0..=1.1).contains(&l.heat) && (0.0..=1.0).contains(&l.density));
                }
                for f in flashes(&site, t) {
                    assert!(finite(f.center) && f.radius.is_finite() && f.strength >= 0.0);
                }
                for i in 0..FRAGMENTS {
                    if let Some(f) = fragment(&site, i, t) {
                        assert!(finite(f.position) && finite(f.size), "{i} {t}");
                        assert!(f.rotation.w.is_finite() && (0.0..=1.0).contains(&f.heat));
                    }
                }
                let mesh = sparks(&site, Vec3::new(0.0, 100.0, 600.0), t);
                assert!(mesh.positions.iter().flatten().all(|x| x.is_finite()));
                assert!(mesh.colors.iter().flatten().all(|x| x.is_finite() && *x >= 0.0));
                assert_eq!(mesh, sparks(&site, Vec3::new(0.0, 100.0, 600.0), t));
                let (pos, strength) = light(&site, t);
                assert!(finite(pos) && strength.is_finite() && strength >= 0.0);
                assert!(finite(jitter(t)) && shake(t).iter().all(|x| x.abs() < 0.05));
                assert!(hull_glow(t).iter().all(|x| x.is_finite() && *x >= 0.0));
                assert!((0.0..=1.0).contains(&pull(t)));
                assert!(ground_glow(t).1.is_finite());
            }
        }
    }

    #[test]
    fn course_of_events() {
        let [space, ground] = sites();
        // Before the flash only jets of flame at the ship, no debris.
        assert!(fragment(&ground, 0, 0.9).is_none());
        assert!(sparks(&ground, Vec3::Z, 0.9).positions.is_empty());
        assert!(lobes(&ground, 0.7).iter().skip(JETS).all(|l| l.density == 0.0));
        assert!(lobes(&ground, 0.7).iter().any(|l| l.density > 0.0));
        assert!(hull_glow(0.95)[0] > 10.0 * hull_glow(0.2)[0]);
        assert!(hull_char(0.0) == 1.0 && hull_char(0.8) < 0.05);
        // The flash is short.
        let flash = |t| flashes(&ground, t)[0].strength;
        assert!(flash(0.9) == 0.0 && flash(1.04) > 6.0 && flash(1.4) < 1.0);
        // The fireball grows, cools and drifts away.
        let core = |t| lobes(&ground, t)[JETS];
        assert!(core(1.1).radius < core(1.5).radius && core(1.5).radius < core(4.0).radius);
        assert!(core(1.1).heat > core(2.5).heat && core(2.5).heat > core(7.0).heat);
        assert!(lobes(&ground, 13.0).iter().all(|l| l.density == 0.0));
        assert!(sparks(&ground, Vec3::Z, 20.0).positions.is_empty());
        assert!(light(&ground, 12.0).1 == 0.0 && shock(3.0).is_none());
        // There is dust on the ground only.
        assert!(lobes(&space, 2.0).iter().all(|l| l.dust == 0.0 || l.density == 0.0));
        assert!(lobes(&ground, 2.0).iter().any(|l| l.dust > 0.0 && l.density > 0.0));
    }

    #[test]
    fn nothing_goes_into_the_ground() {
        for up in [Y, Vec3::new(-0.3, 0.2, 0.9)] {
            // Even when the ship strikes nose first.
            let site = Site::new(up, Vec3::new(3e3, 1e3, -2e3), -up, 9.8);
            let up = site.up.unwrap();
            for t in [0.5, 1.2, 2.0, 5.0, 10.0, 60.0] {
                for i in 0..FRAGMENTS {
                    if let Some(f) = fragment(&site, i, t) {
                        assert!(f.position.dot(up) >= -1e-6, "{i} {t}");
                    }
                }
                for l in lobes(&site, t).iter().filter(|l| l.density > 0.0) {
                    assert!(l.center.dot(up) > 0.0);
                }
                assert!(light(&site, t).0.dot(up) > 0.0);
            }
        }
    }

    #[test]
    fn fragments_move_steadily() {
        for site in sites() {
            for i in 0..FRAGMENTS {
                let at = |t| fragment(&site, i, t).unwrap().position;
                for k in 0..400 {
                    let t = 1.1 + 0.02 * f64::from(k);
                    assert!((at(t + 0.001) - at(t)).length() < 0.3, "{i} {t}");
                }
            }
        }
        // Under gravity they land and stay.
        let [_, ground] = sites();
        let at = |t| fragment(&ground, 0, t).unwrap();
        assert_eq!(at(80.0).position, at(90.0).position);
        assert_eq!(at(80.0).rotation, at(90.0).rotation);
    }

    #[test]
    fn meshes_are_closed_and_valid() {
        for mesh in (0..SHAPES).map(fragment_mesh).chain([glow_disc(), flash_disc(), ring_mesh()]) {
            assert_eq!(mesh.positions.len(), mesh.normals.len());
            assert!(mesh.indices.iter().all(|&i| (i as usize) < mesh.positions.len()));
            assert!(!mesh.indices.is_empty() && mesh.indices.len().is_multiple_of(3));
        }
        // The fragments are watertight and face outwards: every edge occurs once per direction, the
        // enclosed volume is positive.
        for mesh in (0..SHAPES).map(fragment_mesh) {
            let key = |i: u32| mesh.positions[i as usize].map(f32::to_bits);
            let mut edges = Vec::new();
            let mut volume = 0.0;
            for t in mesh.indices.chunks(3) {
                for k in 0..3 {
                    edges.push((key(t[k]), key(t[(k + 1) % 3])));
                }
                let [a, b, c] = [t[0], t[1], t[2]].map(|i| {
                    let [x, y, z] = mesh.positions[i as usize].map(f64::from);
                    Vec3::new(x, y, z)
                });
                volume += a.dot(b.cross(c)) / 6.0;
            }
            assert!(volume > 0.01, "{volume}");
            for &(a, b) in &edges {
                let count = |e| edges.iter().filter(|&&other| other == e).count();
                assert_eq!((count((a, b)), count((b, a))), (1, 1));
            }
        }
    }

    #[test]
    fn noise_wraps_around() {
        for p in [[0.0, 0.3, 0.7], [0.11, 0.0, 0.5], [0.9, 0.2, 0.0]] {
            let shifted = [p[0] + 1.0, p[1] + 1.0, p[2] + 1.0];
            for (a, b) in turbulence(p).into_iter().zip(turbulence(shifted)) {
                assert!((a - b).abs() < 1e-9 && (0.0..=1.0).contains(&a));
            }
        }
        assert_eq!(noise_volume(8).len(), 4 * 512);
        assert_eq!(noise_volume(8), noise_volume(8));
        assert_eq!(hull_pattern(16).len(), 4 * 256);
    }
}
