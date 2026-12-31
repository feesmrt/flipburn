//! Where the lens flares of the ship view come from and how strong they are. The shader
//! `space.wgsl` in `game` draws them; what the ship, a station or a rock covers it finds itself in
//! the depth buffer, planets are computed here.

use super::smooth;
use sim::{AU, Body, Quat, Vec3};
use std::f64::consts::PI;

/// Beyond this share of half the picture the flare starts to fade, and is gone at [`GONE`].
const FADING: f64 = 0.85;
const GONE: f64 = 1.25;

/// Where a direction (scene axes) appears, in normalised device coordinates (x right, y up, -1 to
/// 1 inside the picture); `None` behind the camera. `rotation` is that of the camera.
pub fn project(direction: Vec3, rotation: Quat, fov_y: f64, aspect: f64) -> Option<[f64; 2]> {
    let v = rotation.inverse().rotate(direction.normalize());
    // A little short of sideways, so that nothing divides by almost nothing.
    if v.z > -0.05 {
        return None;
    }
    let tan = (0.5 * fov_y).tan();
    Some([v.x / (tan * aspect) / -v.z, v.y / tan / -v.z])
}

/// 1 while the source is well inside the picture, fading to 0 once it has left it.
pub fn edge_fade(ndc: [f64; 2]) -> f64 {
    smooth(GONE, FADING, ndc[0].abs().max(ndc[1].abs()))
}

/// Area two discs with radii `a` and `b` share, their centres `d` apart.
fn overlap(a: f64, b: f64, d: f64) -> f64 {
    if d >= a + b {
        return 0.0;
    }
    if d <= (a - b).abs() {
        return PI * a.min(b).powi(2);
    }
    let half =
        |r: f64, other: f64| ((d * d + r * r - other * other) / (2.0 * d * r)).clamp(-1.0, 1.0);
    let (alpha, beta) = (half(a, b).acos(), half(b, a).acos());
    a * a * (alpha - 0.5 * (2.0 * alpha).sin()) + b * b * (beta - 0.5 * (2.0 * beta).sin())
}

/// Share of the Sun's disc, from 0 to 1, that no planet or moon covers as seen from `eye`
/// (heliocentric ecliptic, m) at time `t`. Angles are small, so the discs are treated as flat.
pub fn sun_visible(eye: Vec3, t: f64) -> f64 {
    let distance = eye.length();
    let sun_radius = Body::Sun.radius();
    if distance <= sun_radius {
        return 1.0;
    }
    let toward = -eye * (1.0 / distance);
    let sun = (sun_radius / distance).asin();
    let mut visible = 1.0;
    for body in Body::ALL {
        if body == Body::Sun {
            continue;
        }
        let to = body.position(t) - eye;
        let (d, radius) = (to.length(), body.radius());
        if d <= radius {
            return 0.0;
        }
        // Only what is nearer than the Sun can cover it.
        if d >= distance {
            continue;
        }
        let size = (radius / d).asin();
        let apart = (to.dot(toward) / d).clamp(-1.0, 1.0).acos();
        visible *= 1.0 - (overlap(sun, size, apart) / (PI * sun * sun)).clamp(0.0, 1.0);
    }
    visible
}

/// Strength of the flare of the Sun at the distance `distance` (m): as at Earth, somewhat stronger
/// closer in and weaker far out, never gone.
pub fn sun_strength(distance: f64) -> f64 {
    (AU / distance.max(0.2 * AU)).powf(0.45).clamp(0.4, 1.6)
}

/// An engine seen from `distance` m flares less the smaller it gets, and from far off not at all:
/// a streak across the whole picture from a ship one can hardly see would look wrong.
pub fn jet_reach(distance: f64) -> f64 {
    smooth(2_000.0, 200.0, distance)
}

/// Strength of the flare of an engine: `jet` is the power of the jet (0 to 1), `along` the direction
/// the gas flows and `to_eye` the direction from the nozzle to the camera. Strongest when one looks
/// into the nozzle, weak from the side, none from ahead.
pub fn jet_strength(jet: f64, along: Vec3, to_eye: Vec3) -> f64 {
    let facing = along.normalize().dot(to_eye.normalize());
    jet.clamp(0.0, 1.0) * (0.15 * smooth(-0.3, 0.2, facing) + 0.85 * smooth(0.3, 0.95, facing))
}

#[cfg(test)]
mod tests {
    use super::*;

    const FOV: f64 = 0.9;

    #[test]
    fn what_is_ahead_is_in_the_middle_and_behind_is_nowhere() {
        let still = Quat::identity();
        let ahead = project(Vec3::new(0.0, 0.0, -1.0), still, FOV, 16.0 / 9.0).unwrap();
        assert!(ahead[0].abs() < 1e-12 && ahead[1].abs() < 1e-12);
        assert_eq!(project(Vec3::new(0.0, 0.0, 1.0), still, FOV, 1.0), None);
        let top = Vec3::new(0.0, (0.5 * FOV).tan(), -1.0);
        assert!((project(top, still, FOV, 1.0).unwrap()[1] - 1.0).abs() < 1e-12);
    }

    #[test]
    fn the_flare_fades_smoothly_at_the_edge() {
        assert_eq!(edge_fade([0.0, 0.0]), 1.0);
        assert_eq!(edge_fade([0.5, -0.8]), 1.0);
        assert_eq!(edge_fade([1.3, 0.0]), 0.0);
        let mut last = 1.0;
        for i in 0..=100 {
            let x = 0.8 + 0.005 * f64::from(i);
            let f = edge_fade([x, 0.0]);
            assert!(f <= last && last - f < 0.03, "{x}: {f}");
            last = f;
        }
    }

    #[test]
    fn a_planet_in_front_of_the_sun_hides_it_and_half_way_hides_a_part() {
        let t = 8e8;
        let earth = Body::Earth.position(t);
        let away = earth.normalize();
        // Behind the Earth as seen from the Sun, close enough that it is far larger than the Sun.
        let behind = earth + away * 3.0 * Body::Earth.radius();
        assert!(sun_visible(behind, t) < 1e-6);
        // On the day side nothing is in the way.
        let before = earth - away * 3.0 * Body::Earth.radius();
        assert!(sun_visible(before, t) > 0.999);
        // At the limb: the centre of the Sun on the edge of the planet.
        let range = 3.0 * Body::Earth.radius();
        let angle = (Body::Earth.radius() / range).asin();
        let side = away.cross(Vec3::new(0.0, 0.0, 1.0)).normalize();
        let limb = earth + (away * angle.cos() + side * angle.sin()) * range;
        let half = sun_visible(limb, t);
        assert!((0.2..0.8).contains(&half), "{half}");
    }

    #[test]
    fn the_jet_flares_when_seen_from_behind_only() {
        let aft = Vec3::new(-1.0, 0.0, 0.0);
        let into = jet_strength(1.0, aft, aft);
        let side = jet_strength(1.0, aft, Vec3::new(0.0, 1.0, 0.0));
        assert!(into > 0.9 && side < 0.2 && side > 0.0);
        assert_eq!(jet_strength(1.0, aft, -aft), 0.0);
        assert_eq!(jet_strength(0.0, aft, aft), 0.0);
        assert_eq!((jet_reach(100.0), jet_reach(5_000.0)), (1.0, 0.0));
    }

    #[test]
    fn the_sun_flares_less_far_out() {
        assert!((sun_strength(AU) - 1.0).abs() < 1e-12);
        assert!(sun_strength(0.4 * AU) > 1.2 && sun_strength(5.0 * AU) < 0.6);
        assert!(sun_strength(30.0 * AU) >= 0.4 && sun_strength(0.0) <= 1.6);
    }
}
