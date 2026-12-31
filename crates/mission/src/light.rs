//! The light on the ship apart from the Sun: reflection from nearby bodies and the ship's own
//! exhaust plume. Only numbers; `game` sets its lamps from them. Strengths are factors of the Sun
//! at 1 AU. Directions and lamp positions are in the axes of the 3D scene (see [`crate::scene`]),
//! body positions are ecliptic.
//!
//! The lamps only hit the ship: planets, stars and plume have their own lighting or none.

use crate::fleet::{NOZZLE_RADIUS, design};
use crate::scene::{render_light, to_scene};
use sim::ShipId;
use sim::{Body, Vec3};
use std::f64::consts::{FRAC_PI_2, PI};

/// Spherical (Bond) albedo per body, not the geometric one. Source: table in
/// <https://en.wikipedia.org/wiki/Bond_albedo> (retrieved 28.12.2026), taken there from NASA fact
/// sheets and measurements (Venus Haus 2016, Jupiter Li 2018, Saturn Hanel 1983, Uranus and Neptune
/// Pearl 1990/91). The values are certain to 5 to 10 %, older fact sheets differ by that much for
/// Venus and Jupiter.
///
/// Computed as a Lambert sphere, a body has the geometric albedo 2/3 A. The measured one differs
/// (Earth 0.43 instead of 0.20, Moon 0.12 instead of 0.07), because real surfaces and clouds do not
/// scatter uniformly. At full phase the shine is therefore too weak or (Mars) too strong by up to a
/// factor of 2.
pub fn bond_albedo(body: Body) -> f64 {
    match body {
        Body::Sun => 0.0,
        Body::Mercury => 0.088,
        Body::Venus => 0.76,
        Body::Earth => 0.306,
        Body::Moon => 0.11,
        Body::Mars => 0.25,
        Body::Jupiter => 0.503,
        Body::Saturn => 0.342,
        Body::Uranus => 0.300,
        Body::Neptune => 0.290,
        // Dawn measured Ceres and Vesta; the other two guessed from their geometric albedo.
        Body::Ceres => 0.034,
        Body::Vesta => 0.20,
        Body::Pallas => 0.06,
        Body::Hygiea => 0.028,
    }
}

/// Linear colour of the shine, brightest channel 1. Deliberately paler than the disc, otherwise the
/// ship looks painted.
pub fn shine_color(body: Body) -> [f32; 3] {
    match body {
        Body::Sun | Body::Moon | Body::Mercury => [1.0, 0.96, 0.92],
        Body::Ceres | Body::Vesta | Body::Pallas | Body::Hygiea => [1.0, 0.96, 0.92],
        Body::Venus => [1.0, 0.92, 0.76],
        Body::Earth => [0.62, 0.77, 1.0],
        Body::Mars => [1.0, 0.64, 0.44],
        Body::Jupiter => [1.0, 0.89, 0.76],
        Body::Saturn => [1.0, 0.89, 0.68],
        Body::Uranus => [0.74, 0.93, 1.0],
        Body::Neptune => [0.60, 0.74, 1.0],
    }
}

/// Phase function of the Lambert sphere, 1 at full phase. `angle` is the angle Sun–body–observer in
/// radians.
pub fn lambert_phase(angle: f64) -> f64 {
    let a = angle.clamp(0.0, PI);
    ((a.sin() + (PI - a) * a.cos()) / PI).max(0.0)
}

/// Illuminance from a Lambert sphere relative to the Sun at the body: `2/3 A (R/d)² Φ(a)`, on a
/// surface facing the body.
///
/// The formula holds from afar. Close to the body only a cap is visible: the distance counts as at
/// least `R`, and the phase angle is stretched with the half opening angle of the cap (unchanged
/// far away, zero just above the night side). This is an approximation, not an integration over the
/// cap: against a numerical integration of the Lambert sphere it agrees to 2 % at 50 R, to within
/// 20 % at 3 R (crescent 50 % too bright) and is up to about 55 % too weak close to the body.
pub fn shine_ratio(albedo: f64, radius: f64, distance: f64, phase: f64) -> f64 {
    let d = distance.max(radius);
    let cap = (radius / d).acos();
    let stretched = phase * PI / (FRAC_PI_2 + cap);
    2.0 / 3.0 * albedo * (radius / d).powi(2) * lambert_phase(stretched)
}

/// Weaker shines are left out; in open space that is all of them.
const SHINE_FLOOR: f64 = 3e-4;

/// A directional light from a body.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shine {
    /// The body that reflects.
    pub body: Body,
    /// Direction from the ship to the body (scene, unit vector).
    pub toward: Vec3,
    /// Linear colour, see [`shine_color`].
    pub color: [f32; 3],
    /// Strength as a factor of the Sun at 1 AU, like [`render_light`].
    pub strength: f64,
}

/// The two strongest shines at time `t` at the position `ship` (ecliptic, m), from the true
/// positions.
///
/// The third strongest (at least the threshold) is subtracted from both. So nothing changes
/// abruptly when the ranking of the bodies changes.
pub fn planetshine(ship: Vec3, t: f64) -> [Option<Shine>; 2] {
    let mut all: Vec<Shine> = Body::ALL
        .into_iter()
        .filter(|&body| body != Body::Sun)
        .map(|body| {
            let center = body.position(t);
            let to_ship = ship - center;
            let distance = to_ship.length();
            let cos = (-center).normalize().dot(to_ship.normalize());
            let phase = cos.clamp(-1.0, 1.0).acos();
            let ratio = shine_ratio(bond_albedo(body), body.radius(), distance, phase);
            Shine {
                body,
                toward: to_scene(-to_ship.normalize()),
                color: shine_color(body),
                strength: ratio * render_light(center),
            }
        })
        .collect();
    all.sort_by(|a, b| b.strength.total_cmp(&a.strength));
    let cut = all[2].strength.max(SHINE_FLOOR);
    std::array::from_fn(|i| {
        let strength = all[i].strength - cut;
        (strength > 0.0).then_some(Shine { strength, ..all[i] })
    })
}

/// Colour of the engine light, linear.
pub const ENGINE_COLOR: [f32; 3] = [0.36, 0.56, 1.0];
/// Illuminance 20 m in front of one lamp at full thrust, as a factor of the Sun at 1 AU. All three
/// lamps only meet on the axis.
const ENGINE_AT_20_M: f64 = 0.35;
/// How far a lamp of the Kestrel reaches in m: to the back of the shield, never to the bow.
const ENGINE_RANGE: f64 = 45.0;
/// Placement of the three lamps of the Kestrel: just behind the nozzle mouth and just outside it,
/// so that they look into the nozzle and past the outside of the cone onto the shield. They are
/// spotlights: one shadow map each instead of six as with point lights.
const ENGINE_BEHIND: f64 = 6.0;
const ENGINE_RADIUS: f64 = 9.5;
/// How far in front of the mouth the lamps aim.
const ENGINE_AHEAD: f64 = 10.0;
/// Half the opening angle of a lamp in radians: the nozzle rim and the back of the shield lie
/// inside.
pub const ENGINE_ANGLE: f64 = 1.1;

/// Where the lamps of the exhaust belong. Three lamps serve all engines of a ship together: they
/// are placed around the middle of the cluster and grow with it.
#[derive(Clone, Copy, Debug)]
pub struct EngineLight {
    /// Middle of the nozzle mouths, body frame of the scene (nose +X).
    pub centre: Vec3,
    /// Size of the cluster, 1 for the Kestrel. Distances grow with it, the strength with its
    /// square.
    pub size: f64,
}

/// The engine light of a ship.
pub fn engine_light(ship: ShipId) -> EngineLight {
    let nozzles = design(ship).nozzles;
    let sum = nozzles.iter().fold(Vec3::ZERO, |sum, n| sum + n.mouth);
    let centre = sum * (1.0 / nozzles.len() as f64);
    let reach = nozzles.iter().map(|n| (n.mouth - centre).length() + n.radius);
    EngineLight { centre: to_scene(centre), size: reach.fold(0.0, f64::max) / NOZZLE_RADIUS }
}

impl EngineLight {
    /// The position of lamp `index`, 0 to 2.
    pub fn position(&self, index: u32) -> Vec3 {
        let angle = 2.0 * PI * (f64::from(index) + 0.25) / 3.0;
        let (s, c) = angle.sin_cos();
        let ring = Vec3::new(-ENGINE_BEHIND, ENGINE_RADIUS * c, ENGINE_RADIUS * s);
        self.centre + ring * self.size
    }

    /// Where the lamps aim, on the axis of the cluster (in front of the nozzle throat).
    pub fn aim(&self) -> Vec3 {
        self.centre + Vec3::new(ENGINE_AHEAD * self.size, 0.0, 0.0)
    }

    /// How far a lamp reaches, m.
    pub fn range(&self) -> f64 {
        ENGINE_RANGE * self.size
    }
}

/// Strength of each lamp at a throttle of 0 to 1: illuminance at 20 m as a factor of the Sun at 1
/// AU. It follows the radiated power, so it is linear.
pub fn engine_strength(exhaust: f64) -> f64 {
    ENGINE_AT_20_M * exhaust.clamp(0.0, 1.0)
}

/// From this time on, in s after switching on the on-board power, the display is there.
pub const HUD_AFTER: f64 = 0.9;

/// Brightness of the on-board lights `t` seconds after switching on, 0 to 1: a short flicker, soft
/// and without harsh flashes.
pub fn power_up(t: f64) -> f64 {
    // Nodes (time, brightness), linear in between.
    const CURVE: [(f64, f64); 7] =
        [(0.0, 0.0), (0.25, 0.4), (0.4, 0.15), (0.65, 0.65), (0.8, 0.4), (1.1, 0.85), (1.6, 1.0)];
    let mut from = CURVE[0];
    for to in CURVE {
        if t < to.0 {
            let share = ((t - from.0) / (to.0 - from.0).max(1e-9)).clamp(0.0, 1.0);
            return from.1 + (to.1 - from.1) * share;
        }
        from = to;
    }
    1.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::globe::viewpoint;
    use crate::model::TAIL_X;
    use sim::{AU, time::from_date};

    #[test]
    fn lambert_phase_at_full_half_and_new() {
        assert!((lambert_phase(0.0) - 1.0).abs() < 1e-12);
        assert!((lambert_phase(FRAC_PI_2) - 1.0 / PI).abs() < 1e-12);
        assert!(lambert_phase(PI).abs() < 1e-12);
    }

    #[test]
    fn shine_far_away_follows_the_formula() {
        let (a, r) = (0.3, 6.4e6);
        let d = 1e4 * r;
        let at = |phase| shine_ratio(a, r, d, phase);
        let full = 2.0 / 3.0 * a * (r / d).powi(2);
        assert!((at(0.0) / full - 1.0).abs() < 1e-9);
        assert!((at(FRAC_PI_2) / full - 1.0 / PI).abs() < 1e-3);
        assert!(at(PI).abs() < 1e-18);
        // Twice the distance, a quarter.
        assert!((shine_ratio(a, r, 2.0 * d, 1.0) / at(1.0) - 0.25).abs() < 1e-3);
    }

    #[test]
    fn shine_stays_bounded_near_and_inside() {
        let r = 6.4e6;
        let surface = shine_ratio(0.3, r, r, 0.0);
        assert!((surface - 0.2).abs() < 1e-12);
        assert_eq!(shine_ratio(0.3, r, 0.5 * r, 0.0), surface);
        assert_eq!(shine_ratio(0.3, r, 0.0, 0.0), surface);
        // Just above the night side nothing arrives.
        assert!(shine_ratio(0.3, r, 1.001 * r, 2.0) < 1e-9);
    }

    #[test]
    fn earth_nearby_lights_the_ship_from_its_side() {
        let t = from_date(2035, 6, 21);
        let ship = viewpoint(Body::Earth, t, 1.3, 0.2, 0.0);
        let [first, _] = planetshine(ship, t);
        let shine = first.unwrap();
        assert_eq!(shine.body, Body::Earth);
        // Expected: 2/3 * 0.306 / 1.3², a little less because of the phase.
        assert!(shine.strength > 0.09 && shine.strength < 0.121, "{}", shine.strength);
        let down = to_scene(Body::Earth.position(t) - ship).normalize();
        assert!((shine.toward - down).length() < 1e-9);
    }

    #[test]
    fn open_space_has_no_shine() {
        let t = from_date(2035, 9, 10);
        assert_eq!(planetshine(Vec3::new(2.0 * AU, 0.0, 0.3 * AU), t), [None, None]);
    }

    #[test]
    fn shine_changes_without_jumps() {
        // Flight from the Earth to the Moon: the ranking changes on the way.
        let t = from_date(2035, 6, 21);
        let (earth, moon) = (Body::Earth.position(t), Body::Moon.position(t));
        let line = (moon - earth).normalize();
        let (from, to) = (
            earth + line * (1.5 * Body::Earth.radius()),
            moon - line * (1.5 * Body::Moon.radius()),
        );
        // Largest step of the sum and of each light alone with `n` parts.
        let largest = |n: u32| {
            let at = |k: u32| {
                let pos = from + (to - from) * (f64::from(k) / f64::from(n));
                let shine = planetshine(pos, t);
                [0, 1].map(|i| shine[i].map_or(0.0, |s| s.strength))
            };
            (1..=n).fold(0.0_f64, |max, k| {
                let (a, b) = (at(k - 1), at(k));
                max.max((a[0] + a[1] - b[0] - b[1]).abs()).max((a[1] - b[1]).abs())
            })
        };
        // Continuous: steps four times finer make the largest one much smaller. A jump at a change
        // of rank would stay the same size.
        let (coarse, fine) = (largest(20_000), largest(80_000));
        assert!(coarse > 0.0 && fine < 0.3 * coarse, "{coarse} {fine}");
    }

    #[test]
    fn engine_lamps_follow_the_throttle() {
        assert_eq!(engine_strength(0.0), 0.0);
        assert_eq!(engine_strength(0.5) * 2.0, engine_strength(1.0));
        assert_eq!(engine_strength(3.0), engine_strength(1.0));
        let lamps = engine_light(ShipId::Kestrel);
        assert_eq!((lamps.centre, lamps.size), (Vec3::new(TAIL_X, 0.0, 0.0), 1.0));
        for i in 0..3 {
            let p = lamps.position(i);
            assert!(p.x < TAIL_X);
            assert!((p.y.hypot(p.z) - ENGINE_RADIUS).abs() < 1e-9);
            // Rim of the mouth and rim of the shield lie inside the cone.
            let axis = (lamps.aim() - p).normalize();
            for target in [Vec3::new(TAIL_X, 7.5, 0.0), Vec3::new(TAIL_X + 15.0, 11.3, 0.0)] {
                for flip in [-1.0, 1.0] {
                    let target = Vec3::new(target.x, flip * target.y, 0.0);
                    let cos = axis.dot((target - p).normalize());
                    assert!(cos > ENGINE_ANGLE.cos(), "{i} {target:?} {cos}");
                }
            }
            // The range ends far before the bow.
            assert!(p.x + ENGINE_RANGE < 0.0);
        }
    }

    #[test]
    fn lights_come_on_gently() {
        assert_eq!((power_up(-1.0), power_up(0.0), power_up(5.0)), (0.0, 0.0, 1.0));
        // Even at 60 frames per second never more than a tenth per frame.
        for i in 0..120 {
            let (a, b) = (power_up(f64::from(i) / 60.0), power_up(f64::from(i + 1) / 60.0));
            assert!((a - b).abs() < 0.1 && (0.0..=1.0).contains(&b), "{i}: {a} {b}");
        }
    }
}
