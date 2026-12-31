//! Sunlight on the solar arrays: how much power they give, how much of the Sun a body
//! hides and how far an array has to turn about its mast to face the Sun.
//!
//! An array stands on a mast that points away from the ship's axis, at an azimuth in degrees from
//! body +Y towards +Z, and turns about that mast only. Which arrays a ship has is part of its
//! description ([`crate::fleet`]). Its cells are on one side. All directions are in the body frame of
//! the ship (nose +X, up +Z, starboard -Y). The arrays have no part in the physics of flight.

use crate::{AU, Body, Vec3};
use std::f64::consts::{PI, TAU};

/// One array of a ship.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Array {
    /// Azimuth of the mast in degrees, from body +Y towards +Z.
    pub azimuth: f64,
    /// Area that catches light when unfolded, m² (the folds taken off).
    pub area: f64,
}

/// Sunlight at 1 AU, W/m².
pub const SOLAR_CONSTANT: f64 = 1361.0;
/// Share of the light that becomes electric power.
pub const EFFICIENCY: f64 = 0.30;

/// Direction of the mast at `azimuth` degrees.
pub fn mast(azimuth: f64) -> Vec3 {
    let (s, c) = azimuth.to_radians().sin_cos();
    Vec3::new(0.0, c, s)
}

/// Direction the cells of the array at `azimuth` face, turned by `turn` radians about its mast
/// (right-handed).
pub fn normal(azimuth: f64, turn: f64) -> Vec3 {
    let (s, c) = azimuth.to_radians().sin_cos();
    let (st, ct) = turn.sin_cos();
    Vec3::new(st, -s * ct, c * ct)
}

/// The turn at which the array at `azimuth` catches most of the light from `sun` (unit vector
/// towards the Sun), in -π to π; `None` if the Sun stands along the mast, so that no turn helps.
pub fn best_turn(azimuth: f64, sun: Vec3) -> Option<f64> {
    let (along, across) = (sun.x, sun.dot(normal(azimuth, 0.0)));
    (along.hypot(across) > 0.05).then(|| along.atan2(across))
}

/// Share of the disc of the Sun that the bodies hide, seen from `pos` (heliocentric, m), with
/// the places of [`Body::ALL`]. 0 in full light, 1 in the umbra, between them in the penumbra.
pub fn covered(pos: Vec3, bodies: &[Vec3; Body::ALL.len()]) -> f64 {
    let sun_distance = pos.length();
    let sun = -pos;
    let radius = (Body::Sun.radius() / sun_distance).min(1.0).asin();
    let mut free = 1.0;
    for (body, &at) in Body::ALL.into_iter().zip(bodies) {
        if body == Body::Sun {
            continue;
        }
        let to = at - pos;
        let distance = to.length();
        if distance >= sun_distance {
            continue;
        }
        let disc = (body.radius() / distance).min(1.0).asin();
        // Cheap and exact enough for a first look.
        if to.dot(sun) <= 0.0 && disc < 1.0 {
            continue;
        }
        let apart = to.cross(sun).length().atan2(to.dot(sun));
        free *= 1.0 - overlap(radius, disc, apart);
    }
    1.0 - free
}

/// Share of a disc of radius `a` that a disc of radius `b` covers with their middles `d` apart
/// (all angles). The discs count as flat: the Sun is small.
fn overlap(a: f64, b: f64, d: f64) -> f64 {
    if d >= a + b {
        return 0.0;
    }
    if d <= (a - b).abs() {
        return if b >= a { 1.0 } else { (b / a).powi(2) };
    }
    let part = |r: f64, other: f64| {
        r * r * ((d * d + r * r - other * other) / (2.0 * d * r)).clamp(-1.0, 1.0).acos()
    };
    let kite = (-d + a + b) * (d + a - b) * (d - a + b) * (d + a + b);
    ((part(a, b) + part(b, a) - 0.5 * kite.max(0.0).sqrt()) / (PI * a * a)).clamp(0.0, 1.0)
}

/// Electric power in W of `area` m² of cells whose normal makes the cosine `cos` with the
/// direction to the Sun, `distance` m from it, with the share `covered` of the Sun hidden.
pub fn output(area: f64, cos: f64, distance: f64, covered: f64) -> f64 {
    let au = distance / AU;
    SOLAR_CONSTANT * EFFICIENCY * area * cos.max(0.0) / (au * au) * (1.0 - covered)
}

/// The angle `a` brought into -π to π.
pub fn wrap(a: f64) -> f64 {
    (a + PI).rem_euclid(TAU) - PI
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ephemeris::positions, fleet::ShipId, time::from_date};

    fn arrays() -> &'static [Array] {
        ShipId::Kestrel.spec().arrays
    }

    #[test]
    fn output_matches_the_spec_at_earth_mars_and_jupiter() {
        let all: f64 = arrays().iter().map(|a| a.area).sum();
        for (au, kw) in [(1.0, 285.4), (1.524, 122.9), (5.2, 10.56)] {
            let p = output(all, 1.0, au * AU, 0.0) / 1e3;
            assert!((p - kw).abs() < 0.1, "{au}: {p}");
        }
        assert_eq!(output(all, -0.5, AU, 0.0), 0.0);
        assert_eq!(output(all, 1.0, AU, 1.0), 0.0);
    }

    #[test]
    fn frame_of_an_array() {
        for k in arrays().iter().map(|a| a.azimuth) {
            for turn in [0.0, 0.7, -2.5] {
                let n = normal(k, turn);
                assert!((n.length() - 1.0).abs() < 1e-12 && n.dot(mast(k)).abs() < 1e-12);
                // Right-handed about the mast.
                let turned = normal(k, turn + 1e-6);
                assert!((turned - n).dot(mast(k).cross(n)) > 0.0);
            }
        }
    }

    #[test]
    fn best_turn_against_brute_force() {
        let mut seed = 3_u64;
        let mut random = || {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            (seed >> 11) as f64 / (1_u64 << 53) as f64 * 2.0 - 1.0
        };
        for _ in 0..60 {
            let sun = Vec3::new(random(), random(), random()).normalize();
            for k in arrays().iter().map(|a| a.azimuth) {
                let Some(turn) = best_turn(k, sun) else { continue };
                let best = (0..36_000)
                    .map(|i| normal(k, f64::from(i) * TAU / 36_000.0).dot(sun))
                    .fold(f64::MIN, f64::max);
                let got = normal(k, turn).dot(sun);
                assert!(got >= best - 1e-12 && got - best < 1e-6, "{got} {best}");
                // The sine of the angle between mast and Sun.
                assert!((got - mast(k).cross(sun).length()).abs() < 1e-12);
            }
        }
        assert_eq!(best_turn(90.0, mast(90.0)), None);
    }

    /// Share of the Sun's disc hidden, by rays towards points spread over it.
    fn by_rays(pos: Vec3, bodies: &[Vec3; Body::ALL.len()]) -> f64 {
        let to_sun = -pos;
        let distance = to_sun.length();
        let axis = to_sun.normalize();
        let side = axis.cross(Vec3::Z).normalize();
        let up = axis.cross(side);
        let angle = (Body::Sun.radius() / distance).asin();
        let count = 40_000;
        let hidden = (0..count)
            .filter(|&i| {
                // Sunflower: even over the disc.
                let r = angle * ((f64::from(i) + 0.5) / f64::from(count)).sqrt();
                let phi = f64::from(i) * 2.399_963_229_728_653;
                let dir = (axis + side * (r * phi.cos()) + up * (r * phi.sin())).normalize();
                Body::ALL.into_iter().zip(bodies).any(|(b, &at)| {
                    let to = at - pos;
                    let along = to.dot(dir);
                    b != Body::Sun
                        && along > 0.0
                        && along < distance
                        && to.cross(dir).length() < b.radius()
                })
            })
            .count();
        hidden as f64 / f64::from(count)
    }

    #[test]
    fn covered_share_against_rays() {
        let t = from_date(2035, 9, 10);
        let bodies = positions(t);
        for body in [Body::Earth, Body::Mars, Body::Jupiter, Body::Moon] {
            let at = body.position(t);
            let away = at.normalize();
            let side = away.cross(Vec3::Z).normalize();
            // Just above the ground, high up and far behind, where the planet is smaller than
            // the Sun.
            for behind in [1.06, 5.0, 300.0] {
                let distance = behind * body.radius();
                let limb = (body.radius() / distance).asin();
                let sun = (Body::Sun.radius() / at.length()).asin();
                for k in [-1.2, -0.5, 0.0, 0.5, 1.2] {
                    let angle = limb + k * sun;
                    let pos = at + (away * angle.cos() + side * angle.sin()) * distance;
                    let (got, want) = (covered(pos, &bodies), by_rays(pos, &bodies));
                    assert!((got - want).abs() < 0.01, "{body:?} {behind} {k}: {got} {want}");
                }
            }
        }
    }

    #[test]
    fn a_low_orbit_spends_the_geometric_share_in_the_shadow() {
        let t = from_date(2035, 9, 10);
        let bodies = positions(t);
        let earth = Body::Earth.position(t);
        let away = earth.normalize();
        let side = away.cross(Vec3::Z).normalize();
        for height in [400e3, 2_000e3, 36_000e3] {
            let r = Body::Earth.radius() + height;
            let steps = 100_000;
            let shade: f64 = (0..steps)
                .map(|i| {
                    let a = f64::from(i) * TAU / f64::from(steps);
                    covered(earth + (away * a.cos() + side * a.sin()) * r, &bodies)
                })
                .sum::<f64>()
                / f64::from(steps);
            // The middle of the Sun is at the limb after this half angle of the orbit.
            let want = (Body::Earth.radius() / r).asin() / PI;
            assert!((shade - want).abs() < 2e-3 * want + 2e-4, "{height}: {shade} {want}");
        }
    }
}
