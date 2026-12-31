//! Everything of a swarm that only shows: tracers, muzzle flashes, sparks, dust, splinters, the
//! jolt of a hit and rocks that leave the picture. Nothing here acts back on the defence.
//!
//! All positions are relative to the ship. Inputs are in ecliptic axes, the meshes and pieces that
//! come out are in the axes of the 3D scene ([`to_scene`]). The meshes are drawn unlit: [`Glow`]
//! adds to the picture, [`Dust`] covers it.
//!
//! [`Glow`]: Effects::glow
//! [`Dust`]: Effects::dust

use super::{Rock, Size, shapes::SHAPES, turret::Turret};
use crate::fleet::design;
use crate::{model::MeshData, noise::hash, scene::to_scene};
use sim::ShipId;
use sim::{
    Quat, Vec3,
    debris::{Event, Rng, Round, TICK},
};
use std::f64::consts::TAU;

/// Longest tracer behind a round, m.
pub const TRACER_LENGTH: f64 = 16.0;
/// Colour of a tracer, linear and bright enough to bloom: a warm amber like the display.
const TRACER: [f64; 3] = [10.0, 4.4, 1.0];
/// A muzzle flash fades out within this time, s.
const FLASH_FADE: f64 = 0.06;
/// A rock that is forgotten shrinks away within this time, s.
const LEAVING: f64 = 2.0;
/// Rocks that vanish further out than this while moving off are only forgotten, m.
const FAR: f64 = 1450.0;
/// The jolt of a hit dies away within about this time, s.
const JOLT: f64 = 0.9;
/// Most particles at once; older ones make room.
const MOST: usize = 600;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    /// A short bright stroke.
    Spark,
    /// A round glow that swells and fades.
    Flash,
    /// A soft cloud of dust.
    Dust,
    /// A small piece of rock.
    Splinter,
}

#[derive(Clone, Copy, Debug)]
struct Particle {
    kind: Kind,
    born: f64,
    life: f64,
    pos: Vec3,
    vel: Vec3,
    /// m.
    size: f64,
    seed: u64,
}

/// A small piece of rock or a rock that leaves the picture, to be drawn with a rock mesh.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Piece {
    /// Place in the scene relative to the ship, m.
    pub position: Vec3,
    /// Radius, m.
    pub radius: f64,
    /// Which of the [`SHAPES`] meshes.
    pub shape: usize,
    /// Turn of the mesh.
    pub rotation: Quat,
}

/// The turn of a rock or piece at `time` s: a fixed pose from `seed`, then `spin` (rad/s, ecliptic
/// axes) for that long.
pub fn tumble(seed: u64, spin: Vec3, time: f64) -> Quat {
    let mut rng = Rng(seed ^ 0x7475_6d62);
    let pose = Quat::from_axis_angle(rng.direction(), rng.range(0.0, TAU));
    let rate = spin.length();
    if rate == 0.0 {
        return pose;
    }
    Quat::from_axis_angle(to_scene(spin * (1.0 / rate)), (rate * time) % TAU) * pose
}

/// The radius at which a rock is drawn: its own, but never below a couple of pixels, so that one
/// sees what the guns fire at (as the planets on the map). `distance` from the camera, `pixel` the
/// angle of one pixel.
pub fn drawn_radius(radius: f64, distance: f64, pixel: f64) -> f64 {
    let pixels = 0.7 + 0.45 * radius.min(5.0).sqrt();
    radius.max(pixels * pixel * distance)
}

/// Which mesh the rock with this id has.
pub fn shape_of(id: u32) -> usize {
    (hash(i64::from(id), 0, 0, 0x7368) as usize) % SHAPES
}

/// State of all effects.
#[derive(Clone, Debug, Default)]
pub struct Effects {
    /// Whose guns flash.
    pub ship: ShipId,
    /// Seconds that have passed, the clock of the particles.
    time: f64,
    particles: Vec<Particle>,
    /// When each gun last fired.
    fired: Vec<Option<f64>>,
    /// The rocks of the last call, to see which ones are gone.
    rocks: Vec<Rock>,
    /// Rocks on their way out of the picture, with the time they were dropped.
    leaving: Vec<(Rock, f64)>,
    /// The last hit: when and how hard (0 to 1).
    hit: Option<(f64, f64)>,
    made: u64,
}

impl Effects {
    /// Forgets everything, for a new journey.
    pub fn clear(&mut self) {
        *self = Self { ship: self.ship, ..Self::default() };
    }

    /// `dt` seconds pass (0 while paused).
    pub fn advance(&mut self, dt: f64) {
        self.time += dt.clamp(0.0, 0.25);
        let time = self.time;
        self.particles.retain(|p| time - p.born < p.life);
        self.leaving.retain(|l| time - l.1 < LEAVING);
    }

    /// Takes note of the rocks around: one that is dropped while moving off shrinks away instead
    /// of vanishing.
    pub fn watch(&mut self, rocks: &[Rock]) {
        for old in &self.rocks {
            let gone = !rocks.iter().any(|r| r.id == old.id);
            if gone && old.pos.length() > FAR && old.pos.dot(old.vel) > 0.0 {
                self.leaving.push((*old, self.time));
            }
        }
        self.rocks.clear();
        self.rocks.extend_from_slice(rocks);
    }

    fn spawn(&mut self, kind: Kind, pos: Vec3, vel: Vec3, size: f64, life: f64) {
        if self.particles.len() >= MOST {
            self.particles.drain(..MOST / 4);
        }
        self.made += 1;
        let (born, seed) = (self.time, self.made);
        self.particles.push(Particle { kind, born, life, pos, vel, size, seed });
    }

    /// Sparks and dust for something that happened. `attitude` is that of the ship.
    pub fn add(&mut self, event: Event, attitude: Quat) {
        let mut rng = Rng(self.made.wrapping_mul(31) + 7);
        match event {
            Event::Spark { pos, vel } => {
                for _ in 0..4 {
                    let out = rng.direction() * rng.range(15.0, 60.0);
                    self.spawn(Kind::Spark, pos, vel + out, 0.09, rng.range(0.12, 0.4));
                }
                self.spawn(Kind::Flash, pos, vel, 1.1, 0.09);
                if rng.unit() < 0.35 {
                    let out = rng.direction() * rng.range(2.0, 6.0);
                    self.spawn(Kind::Dust, pos, vel + out, 0.7, rng.range(0.5, 1.0));
                }
            }
            Event::Break { pos, vel, size } => {
                let radius = size.radius();
                self.spawn(Kind::Flash, pos, vel, 2.5 * radius + 2.0, 0.5);
                for _ in 0..6 {
                    let out = rng.direction();
                    let speed = rng.range(0.6, 2.2) * radius;
                    let at = pos + out * (0.5 * radius);
                    let size = radius * rng.range(0.7, 1.2);
                    self.spawn(Kind::Dust, at, vel + out * speed, size, rng.range(1.4, 2.8));
                }
                let pieces = match size {
                    Size::Small => 6,
                    Size::Medium => 10,
                    Size::Large => 18,
                };
                for _ in 0..pieces {
                    let out = rng.direction() * rng.range(8.0, 34.0);
                    let size = (radius * rng.range(0.08, 0.22)).max(0.12);
                    self.spawn(Kind::Splinter, pos, vel + out, size, rng.range(1.0, 2.6));
                    self.spawn(Kind::Spark, pos, vel + out * 2.0, 0.12, rng.range(0.15, 0.45));
                }
            }
            Event::Strike(strike) => {
                let pos = attitude.rotate(strike.at);
                let out = if pos.length() > 0.0 { pos.normalize() } else { Vec3::Z };
                let radius = strike.size.radius();
                let power = match strike.size {
                    Size::Small => 0.45,
                    Size::Medium => 0.7,
                    Size::Large => 1.0,
                };
                self.hit = Some((self.time, power));
                // In front of the hull, so that the ship does not cut the glow in half.
                self.spawn(Kind::Flash, pos + out * 4.0, Vec3::ZERO, 9.0 + 3.0 * radius, 0.45);
                for _ in 0..70 {
                    let way = (rng.direction() + out * 1.2) * rng.range(10.0, 70.0);
                    self.spawn(Kind::Spark, pos, way, 0.16, rng.range(0.25, 0.9));
                }
                for _ in 0..7 {
                    let way = (rng.direction() + out) * rng.range(1.0, 7.0);
                    self.spawn(Kind::Dust, pos, way, 1.0 + radius * 0.6, rng.range(1.0, 2.5));
                    let size = rng.range(0.15, 0.2 + 0.1 * radius);
                    self.spawn(Kind::Splinter, pos, way * 3.0, size, rng.range(1.0, 2.0));
                }
            }
        }
    }

    /// Offset of the view from a hit, yaw and pitch in rad.
    pub fn jolt(&self) -> [f64; 2] {
        let Some((when, power)) = self.hit else { return [0.0; 2] };
        let age = self.time - when;
        if age >= JOLT {
            return [0.0; 2];
        }
        let size = 0.022 * power * (-age / 0.22).exp() * (1.0 - age / JOLT);
        [size * (61.0 * age).sin(), size * (47.0 * age + 1.3).sin()]
    }

    /// Strength of the flash over the whole picture after a hit, 0 to 1.
    pub fn flash(&self) -> f64 {
        let Some((when, power)) = self.hit else { return 0.0 };
        let left = 1.0 - (self.time - when) / 0.35;
        if left > 0.0 { power * left * left } else { 0.0 }
    }

    /// Notes which guns have just fired.
    pub fn guns(&mut self, turrets: &[Turret]) {
        self.fired.resize(turrets.len(), None);
        for (fired, turret) in self.fired.iter_mut().zip(turrets) {
            if turret.flash {
                *fired = Some(self.time);
            }
        }
    }

    /// How bright the muzzle flash of a gun is now, 0 to 1, with a little flicker.
    pub fn muzzle_flash(&self, gun: usize) -> f64 {
        let Some(&Some(fired)) = self.fired.get(gun) else { return 0.0 };
        let left = 1.0 - (self.time - fired) / FLASH_FADE;
        let step = (self.time * 40.0) as i64;
        let flicker = 0.65 + 0.35 * (hash(step, gun as i64, 0, 5) % 1000) as f64 / 1000.0;
        left.max(0.0) * flicker
    }

    /// Splinters and leaving rocks to draw.
    pub fn pieces(&self) -> Vec<Piece> {
        let splinters = self.particles.iter().filter(|p| p.kind == Kind::Splinter).map(|p| {
            let age = self.time - p.born;
            let left = 1.0 - age / p.life;
            let mut rng = Rng(p.seed);
            let spin = rng.direction() * rng.range(2.0, 9.0);
            Piece {
                position: to_scene(p.pos + p.vel * age),
                radius: p.size * (2.0 * left).min(1.0),
                shape: p.seed as usize % SHAPES,
                rotation: tumble(p.seed, spin, age),
            }
        });
        let leaving = self.leaving.iter().map(|&(rock, when)| {
            let age = self.time - when;
            let left = (1.0 - age / LEAVING).clamp(0.0, 1.0);
            Piece {
                position: to_scene(rock.pos + rock.vel * age),
                radius: rock.size.radius() * left,
                shape: shape_of(rock.id),
                rotation: tumble(u64::from(rock.id), rock.spin, self.time),
            }
        });
        splinters.chain(leaving).collect()
    }

    /// Tracers, muzzle flashes, sparks and glows as one mesh for a camera at `eye` (scene axes).
    /// `rounds` are moved on by `ahead` s, the part of the tick not yet flown; `attitude` is the
    /// ship's, `pixel` the angle of one pixel.
    pub fn glow(
        &self,
        rounds: &[Round],
        ahead: f64,
        turrets: &[Turret],
        attitude: Quat,
        eye: Vec3,
        pixel: f64,
    ) -> MeshData {
        let mut mesh = MeshData::default();
        // Never thinner than about a pixel and a half.
        let thin = |at: Vec3, width: f64| width.max(0.75 * pixel * (at - eye).length());
        for round in rounds {
            let speed = round.vel.length();
            if speed == 0.0 {
                continue;
            }
            let head = round.pos + round.vel * ahead;
            let flown = speed * (f64::from(round.age) * TICK + ahead);
            let tail = head - round.vel * (flown.min(TRACER_LENGTH) / speed);
            let [head, tail] = [head, tail].map(to_scene);
            // Soft edges: what is seen is about half as wide.
            let width = thin(head, 0.1).max(1.7 * pixel * (head - eye).length());
            stroke(&mut mesh, eye, [tail, head], width, TRACER, 0.0);
        }
        for (gun, (turret, mount)) in turrets.iter().zip(design(self.ship).mounts).enumerate() {
            let strength = self.muzzle_flash(gun);
            if strength <= 0.0 {
                continue;
            }
            let way = turret.direction(mount);
            let muzzle = to_scene(attitude.rotate(mount.pivot() + way * mount.muzzle()));
            let way = to_scene(attitude.rotate(way));
            let size = mount.scale;
            let color = [9.0, 4.2, 1.1].map(|c| c * strength);
            let long = (1.6 + 1.8 * strength) * size;
            stroke(
                &mut mesh,
                eye,
                [muzzle, muzzle + way * long],
                thin(muzzle, 0.26 * size),
                color,
                0.15,
            );
            // A soft glow around the mouth, so that the flame has no hard shape.
            let mouth = muzzle + way * (0.35 * size);
            glow_disc(&mut mesh, eye, mouth, (1.3 + 0.6 * strength) * size, color.map(|c| 0.5 * c));
            let side = way.cross((eye - muzzle).normalize()).normalize();
            for turn in [1.0, -1.0] {
                let out = muzzle + (way * 0.5 + side * turn) * (0.9 * strength * size);
                stroke(&mut mesh, eye, [muzzle, out], thin(muzzle, 0.18 * size), color, 0.7);
            }
            glow_disc(
                &mut mesh,
                eye,
                muzzle + way * (0.3 * size),
                (1.1 * strength + 0.3) * size,
                color.map(|c| 0.3 * c),
            );
        }
        for p in &self.particles {
            let age = self.time - p.born;
            let left = (1.0 - age / p.life).clamp(0.0, 1.0);
            let at = to_scene(p.pos + p.vel * age);
            match p.kind {
                Kind::Spark => {
                    let tail = to_scene(p.pos + p.vel * (age - 0.035).max(0.0));
                    let color = [7.0 * left, 3.4 * left * left, 1.2 * left.powi(3)];
                    stroke(&mut mesh, eye, [tail, at], thin(at, p.size), color, 0.2);
                }
                Kind::Flash => {
                    let swell = 0.55 + 0.45 * (1.0 - left);
                    let color = [6.0, 3.2, 1.3].map(|c| c * left * left);
                    // A rock that breaks far away still shows: a few pixels per metre of glow.
                    let least = (1.6 * p.size).min(24.0) * pixel * (at - eye).length();
                    let radius = (p.size * swell).max(least * swell);
                    glow_disc(&mut mesh, eye, at, radius, color);
                }
                Kind::Dust | Kind::Splinter => {}
            }
        }
        mesh
    }

    /// The clouds of dust for a camera at `eye` (scene axes), lit with `light` (1 in full sun at
    /// 1 AU); `pixel` is the angle of one pixel. They cover what is behind them.
    pub fn dust(&self, eye: Vec3, light: f64, pixel: f64) -> MeshData {
        let mut mesh = MeshData::default();
        let color = [0.19, 0.155, 0.12].map(|c| c * light.clamp(0.04, 1.5));
        for p in self.particles.iter().filter(|p| p.kind == Kind::Dust) {
            let age = self.time - p.born;
            let done = (age / p.life).clamp(0.0, 1.0);
            let at = to_scene(p.pos + p.vel * age);
            let least = (2.0 * p.size).min(6.0) * pixel * (at - eye).length();
            let radius = p.size.max(least) * (0.7 + 2.4 * done.sqrt());
            let alpha = 0.5 * (1.0 - done) * (1.0 - done) * (age / 0.08).min(1.0);
            puff(&mut mesh, eye, at, radius, color, alpha, p.seed);
        }
        mesh
    }

    /// Whether anything is left to show.
    pub fn quiet(&self) -> bool {
        self.particles.is_empty()
            && self.leaving.is_empty()
            && (0..self.fired.len()).all(|gun| self.muzzle_flash(gun) == 0.0)
    }
}

/// Two directions across the line of sight to `at`.
fn across(eye: Vec3, at: Vec3) -> (Vec3, Vec3, Vec3) {
    let view = (at - eye).normalize();
    let hint = if view.y.abs() < 0.9 { Vec3::new(0.0, 1.0, 0.0) } else { Vec3::new(1.0, 0.0, 0.0) };
    let right = view.cross(hint).normalize();
    (view, right, right.cross(view))
}

fn add(mesh: &mut MeshData, at: Vec3, normal: Vec3, color: [f64; 3], alpha: f64) -> u32 {
    let index = mesh.vertex(at, normal);
    let [r, g, b] = color.map(|x| x as f32);
    mesh.colors.push([r, g, b, alpha as f32]);
    index
}

/// A glowing line from `tail` to `head` with soft edges, turned towards the camera: full at the
/// head, `back` of it at the tail. `width` is half its width.
fn stroke(
    mesh: &mut MeshData,
    eye: Vec3,
    [tail, head]: [Vec3; 2],
    width: f64,
    color: [f64; 3],
    back: f64,
) {
    let along = head - tail;
    let long = along.length();
    let view = (head - eye).normalize();
    let along = if long > 1e-6 { along * (1.0 / long) } else { across(eye, head).1 };
    let side = along.cross(view);
    let side = if side.length() > 1e-6 { side.normalize() } else { across(eye, head).1 } * width;
    let tip = head + along * width;
    let end = tail - along * width;
    // Middle line bright, both edges dark.
    let dim = color.map(|c| c * back);
    let dark = [0.0; 3];
    let base = add(mesh, end, -view, dark, 1.0);
    add(mesh, tail, -view, dim, 1.0);
    add(mesh, head, -view, color, 1.0);
    add(mesh, tip, -view, dark, 1.0);
    add(mesh, tail + side, -view, dark, 1.0);
    add(mesh, head + side, -view, dark, 1.0);
    add(mesh, tail - side, -view, dark, 1.0);
    add(mesh, head - side, -view, dark, 1.0);
    for [a, b, c] in
        [[0, 1, 4], [1, 5, 4], [1, 2, 5], [2, 3, 5], [0, 6, 1], [1, 6, 7], [1, 7, 2], [2, 7, 3]]
    {
        mesh.indices.extend([base + a, base + b, base + c]);
    }
}

/// A round glow that fades to nothing at its rim.
fn glow_disc(mesh: &mut MeshData, eye: Vec3, at: Vec3, radius: f64, color: [f64; 3]) {
    const SIDES: u32 = 18;
    // Falls off steeply, so that no edge shows even where the glow is far above white.
    const RINGS: [(f64, f64); 4] = [(0.14, 0.42), (0.34, 0.12), (0.62, 0.03), (1.0, 0.0)];
    let (view, right, up) = across(eye, at);
    let base = add(mesh, at, -view, color, 1.0);
    for (ring, share) in RINGS {
        for i in 0..SIDES {
            let (s, c) = (TAU * f64::from(i) / f64::from(SIDES)).sin_cos();
            let p = at + (right * c + up * s) * (radius * ring);
            add(mesh, p, -view, color.map(|x| x * share), 1.0);
        }
    }
    for i in 0..SIDES {
        let j = (i + 1) % SIDES;
        mesh.indices.extend([base, base + 1 + i, base + 1 + j]);
        for ring in 0..RINGS.len() as u32 - 1 {
            let [a, b] = [base + 1 + ring * SIDES + i, base + 1 + ring * SIDES + j];
            let [c, d] = [a + SIDES, b + SIDES];
            mesh.indices.extend([a, c, d, a, d, b]);
        }
    }
}

/// A ragged soft cloud.
fn puff(
    mesh: &mut MeshData,
    eye: Vec3,
    at: Vec3,
    radius: f64,
    color: [f64; 3],
    alpha: f64,
    seed: u64,
) {
    const SIDES: u32 = 12;
    let (view, right, up) = across(eye, at);
    let mut rng = Rng(seed);
    let base = add(mesh, at, -view, color, alpha);
    let rim: Vec<f64> = (0..SIDES).map(|_| rng.range(0.65, 1.3)).collect();
    for (ring, share) in [(0.55, 0.6), (1.0, 0.0)] {
        for i in 0..SIDES {
            let (s, c) = (TAU * f64::from(i) / f64::from(SIDES)).sin_cos();
            let p = at + (right * c + up * s) * (radius * ring * rim[i as usize]);
            add(mesh, p, -view, color, alpha * share);
        }
    }
    for i in 0..SIDES {
        let j = (i + 1) % SIDES;
        let [a, b] = [base + 1 + i, base + 1 + j];
        let [c, d] = [a + SIDES, b + SIDES];
        mesh.indices.extend([base, a, b, a, c, d, a, d, b]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim::debris::Field;

    fn finite(mesh: &MeshData) -> bool {
        mesh.positions.iter().flatten().chain(mesh.colors.iter().flatten()).all(|x| x.is_finite())
            && mesh.indices.iter().all(|&i| (i as usize) < mesh.positions.len())
            && mesh.colors.len() == mesh.positions.len()
    }

    #[test]
    fn a_break_shows_and_goes_out_again() {
        let mut fx = Effects::default();
        assert!(fx.quiet());
        let at = Vec3::new(500.0, 100.0, 0.0);
        let q = Quat::identity();
        fx.add(Event::Break { pos: at, vel: Vec3::ZERO, size: Size::Large }, q);
        fx.advance(0.05);
        let eye = Vec3::new(0.0, 0.0, 200.0);
        let turrets = <[Turret; 4]>::default();
        let glow = fx.glow(&[], 0.0, &turrets, q, eye, 1e-3);
        let dust = fx.dust(eye, 1.0, 1e-3);
        assert!(!glow.positions.is_empty() && finite(&glow));
        assert!(!dust.positions.is_empty() && finite(&dust));
        assert!(!fx.pieces().is_empty() && !fx.quiet());
        assert_eq!(fx.flash(), 0.0, "no hit of the ship");
        for _ in 0..40 {
            fx.advance(0.1);
        }
        assert!(fx.quiet() && fx.pieces().is_empty());
    }

    #[test]
    fn a_hit_jolts_the_view_briefly() {
        let mut fx = Effects::default();
        let strike = sim::debris::Strike {
            size: Size::Large,
            at: Vec3::new(-20.0, 0.0, 12.0),
            velocity: Vec3::new(0.0, 0.0, -150.0),
        };
        fx.add(Event::Strike(strike), Quat::identity());
        fx.advance(0.02);
        assert!(fx.flash() > 0.8 && fx.jolt().iter().any(|x| x.abs() > 1e-3));
        assert!(fx.jolt().iter().all(|x| x.abs() < 0.03));
        for _ in 0..10 {
            fx.advance(0.1);
        }
        assert_eq!((fx.flash(), fx.jolt()), (0.0, [0.0; 2]));
    }

    #[test]
    fn a_tracer_starts_at_the_muzzle_and_grows_to_its_length() {
        let fx = Effects::default();
        let mut field = Field::new(1);
        // After one tick a round has flown 10 m, less than a whole tracer.
        let vel = Vec3::new(640.0, 0.0, 0.0);
        field.fire(Round { pos: Vec3::new(10.0, 50.0, 0.0), vel, age: 1, target: 0, gun: 0 });
        field.fire(Round { pos: Vec3::new(900.0, 50.0, 0.0), vel, age: 60, target: 0, gun: 0 });
        let turrets = <[Turret; 4]>::default();
        let eye = Vec3::new(0.0, 0.0, 200.0);
        let mesh = fx.glow(&field.rounds, 0.0, &turrets, Quat::identity(), eye, 0.0);
        let span = |part: &[[f32; 3]]| {
            let x = part.iter().map(|p| p[0]);
            x.clone().fold(f32::MIN, f32::max) - x.fold(f32::MAX, f32::min)
        };
        let [young, old] = [&mesh.positions[..8], &mesh.positions[8..]];
        assert!((span(old) - TRACER_LENGTH as f32) < 0.5 && span(old) > 16.0);
        assert!(span(young) < 11.0, "not longer than it has flown");
    }

    #[test]
    fn a_forgotten_rock_shrinks_away() {
        let mut fx = Effects::default();
        let mut field = Field::new(1);
        let out = Vec3::new(1600.0, 0.0, 0.0);
        field.add(Size::Medium, out, Vec3::new(100.0, 0.0, 0.0));
        field.add(Size::Medium, Vec3::new(300.0, 0.0, 0.0), Vec3::new(100.0, 0.0, 0.0));
        fx.watch(&field.rocks);
        // Both gone: the far one leaves slowly, the near one broke or struck.
        fx.watch(&[]);
        assert_eq!(fx.pieces().len(), 1);
        let first = fx.pieces()[0].radius;
        for _ in 0..4 {
            fx.advance(0.25);
        }
        assert!(fx.pieces()[0].radius < 0.6 * first);
        for _ in 0..5 {
            fx.advance(0.25);
        }
        assert!(fx.pieces().is_empty());
    }
}
