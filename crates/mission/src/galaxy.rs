//! The galactic coordinate system J2000, expressed in the axes of the 3D scene (see
//! [`crate::scene`]: x as in the ecliptic frame, y ecliptic north, z minus ecliptic y). The Milky
//! Way and the star density hang from it; both are fixed relative to the ecliptic.

use crate::scene::to_scene;
use sim::{Quat, Vec3, rotation::OBLIQUITY};

/// North pole of the Milky Way (ICRS, J2000) in degrees: right ascension and declination.
const POLE_RA: f64 = 192.859_48;
const POLE_DEC: f64 = 27.128_25;
/// Galactic longitude of the north celestial pole in degrees.
const NCP_LONGITUDE: f64 = 122.931_92;

/// The direction in scene axes (unit vector) of a right ascension and declination in degrees.
pub fn equatorial(ra: f64, dec: f64) -> Vec3 {
    let (sa, ca) = ra.to_radians().sin_cos();
    let (sd, cd) = dec.to_radians().sin_cos();
    let (se, ce) = OBLIQUITY.to_radians().sin_cos();
    let (x, y, z) = (cd * ca, cd * sa, sd);
    to_scene(Vec3::new(x, y * ce + z * se, z * ce - y * se))
}

/// The axes of the galactic system as unit vectors in the scene.
#[derive(Clone, Copy, Debug)]
pub struct Frame {
    /// Towards the galactic centre (l = 0, b = 0).
    pub center: Vec3,
    /// Towards l = 90 degrees in the galactic plane.
    pub ahead: Vec3,
    /// Towards the galactic north pole.
    pub pole: Vec3,
}

impl Frame {
    /// Builds the axes from the pole and the longitude of the celestial pole.
    pub fn new() -> Self {
        let pole = equatorial(POLE_RA, POLE_DEC);
        let north = equatorial(0.0, 90.0);
        // The celestial pole, projected into the plane, has the longitude NCP_LONGITUDE.
        let toward = (north - pole * north.dot(pole)).normalize();
        let center = Quat::from_axis_angle(pole, -NCP_LONGITUDE.to_radians()).rotate(toward);
        Self { center, ahead: pole.cross(center), pole }
    }

    /// Turns a scene direction into galactic components (center, ahead, pole).
    pub fn local(&self, d: Vec3) -> Vec3 {
        Vec3::new(d.dot(self.center), d.dot(self.ahead), d.dot(self.pole))
    }

    /// The scene direction of galactic longitude `l` and latitude `b` in degrees.
    pub fn direction(&self, l: f64, b: f64) -> Vec3 {
        let (sl, cl) = l.to_radians().sin_cos();
        let (sb, cb) = b.to_radians().sin_cos();
        self.center * (cb * cl) + self.ahead * (cb * sl) + self.pole * sb
    }
}

impl Default for Frame {
    fn default() -> Self {
        Self::new()
    }
}

/// Relative density of the stars in the galactic direction `g` (as returned by [`Frame::local`]),
/// between 1 and [`MAX_DENSITY`].
pub fn star_density(g: Vec3) -> f64 {
    let b = g.z.clamp(-1.0, 1.0).asin().to_degrees();
    let l = g.y.atan2(g.x).to_degrees();
    1.0 + (1.6 + 0.9 * (-(l / 60.0).powi(2)).exp()) * (-(b / 14.0).powi(2)).exp()
}

/// Upper bound of [`star_density`].
pub const MAX_DENSITY: f64 = 3.6;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::from_scene;

    /// RA and dec in degrees, recovered from a scene direction.
    fn ra_dec(d: Vec3) -> (f64, f64) {
        let e = from_scene(d);
        let (s, c) = sim::rotation::OBLIQUITY.to_radians().sin_cos();
        let q = Vec3::new(e.x, e.y * c - e.z * s, e.y * s + e.z * c);
        (q.y.atan2(q.x).to_degrees().rem_euclid(360.0), q.z.asin().to_degrees())
    }

    #[test]
    fn equatorial_directions_match_the_ecliptic() {
        // The vernal equinox lies on +X, the celestial pole is tilted by the obliquity.
        assert!((equatorial(0.0, 0.0) - Vec3::new(1.0, 0.0, 0.0)).length() < 1e-12);
        let pole = from_scene(equatorial(0.0, 90.0));
        let e = sim::rotation::OBLIQUITY.to_radians();
        assert!((pole - Vec3::new(0.0, e.sin(), e.cos())).length() < 1e-12, "{pole:?}");
    }

    #[test]
    fn galactic_center_lies_in_sagittarius() {
        let frame = Frame::new();
        let (ra, dec) = ra_dec(frame.center);
        assert!((ra - 266.405).abs() < 2e-3 && (dec + 28.936).abs() < 2e-3, "{ra} {dec}");
        let (ra, dec) = ra_dec(frame.pole);
        assert!((ra - POLE_RA).abs() < 1e-9 && (dec - POLE_DEC).abs() < 1e-9);
    }

    #[test]
    fn frame_is_right_handed_and_orthonormal() {
        let f = Frame::new();
        for v in [f.center, f.ahead, f.pole] {
            assert!((v.length() - 1.0).abs() < 1e-12);
        }
        assert!(f.center.dot(f.pole).abs() < 1e-5 && f.center.dot(f.ahead).abs() < 1e-12);
        assert!((f.center.cross(f.ahead) - f.pole).length() < 1e-5);
        // The north celestial pole has the prescribed longitude.
        let n = f.local(equatorial(0.0, 90.0));
        assert!((n.y.atan2(n.x).to_degrees() - NCP_LONGITUDE).abs() < 1e-3);
    }

    #[test]
    fn stars_crowd_the_band() {
        let at = |l: f64, b: f64| {
            let (sl, cl) = l.to_radians().sin_cos();
            let (sb, cb) = b.to_radians().sin_cos();
            star_density(Vec3::new(cb * cl, cb * sl, sb))
        };
        assert!(at(90.0, 0.0) > 2.0 * at(90.0, 80.0));
        assert!(at(0.0, 0.0) > 1.2 * at(180.0, 0.0));
        for l in 0..36 {
            for b in -9..=9 {
                let d = at(f64::from(l) * 10.0, f64::from(b) * 10.0);
                assert!((1.0..=MAX_DENSITY).contains(&d), "{d}");
            }
        }
    }
}
