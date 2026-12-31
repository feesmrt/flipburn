//! Orientation of the celestial bodies after the IAU Working Group on
//! Cartographic Coordinates and Rotational Elements (WGCCRE): for each body the
//! pole (right ascension α0, declination δ0 in the ICRF) and the rotation angle
//! W of the prime meridian.
//!
//! Values from the reports Archinal et al. 2011 (for 2009) and 2018 (for 2015),
//! *Celest. Mech. Dyn. Astron.*; compared with the NAIF file `pck00011.tpc`.
//! Mars uses the values of 2009, up to 2050 at most 0.004° off those of 2015.
//! Ceres, Vesta and Pallas after the report for 2015 (as in `pck00011.tpc`).
//! For Hygiea no pole is in those sources: it is set upright on the ecliptic,
//! and only its day (13.828 h, Small-Body Database) is real.
//! Small periodic terms are only included for the Moon and Neptune. The time
//! `t` is also used as TDB (about 69 s off UTC, 0.3° for the Earth).

use crate::{Body, Quat, Vec3, time::DAY};
use std::f64::consts::FRAC_PI_2;

/// Mean obliquity of the ecliptic at J2000 in degrees (IAU 1976): 23° 26'
/// 21.448".
pub const OBLIQUITY: f64 = 23.439_291_1;

/// Pole and rotation angle in degrees.
struct Elements {
    ra: f64,
    dec: f64,
    w: f64,
}

/// `d`: days, `cy`: Julian centuries since J2000.
fn elements(body: Body, d: f64, cy: f64) -> Elements {
    let at = |ra: f64, dec: f64, w: f64| Elements { ra, dec, w };
    match body {
        Body::Sun => at(286.13, 63.87, 84.176 + 14.184_4 * d),
        Body::Mercury => {
            at(281.010_3 - 0.032_8 * cy, 61.415_5 - 0.004_9 * cy, 329.598_8 + 6.138_510_8 * d)
        }
        Body::Venus => at(272.76, 67.16, 160.20 - 1.481_368_8 * d),
        Body::Earth => at(-0.641 * cy, 90.0 - 0.557 * cy, 190.147 + 360.985_623_5 * d),
        Body::Moon => moon(d, cy),
        Body::Ceres => at(291.418, 66.764, 170.650 + 952.153_2 * d),
        Body::Vesta => at(309.031, 42.235, 285.39 + 1_617.332_942_8 * d),
        Body::Pallas => at(33.0, -3.0, 38.0 + 1_105.803_6 * d),
        // The pole of the ecliptic in the ICRF.
        Body::Hygiea => at(270.0, 90.0 - OBLIQUITY, 624.82 * d),
        Body::Mars => {
            at(317.681_43 - 0.106_1 * cy, 52.886_50 - 0.060_9 * cy, 176.630 + 350.891_982_26 * d)
        }
        // System III (magnetic field).
        Body::Jupiter => {
            at(268.056_595 - 0.006_499 * cy, 64.495_303 + 0.002_413 * cy, 284.95 + 870.536 * d)
        }
        Body::Saturn => at(40.589 - 0.036 * cy, 83.537 - 0.004 * cy, 38.90 + 810.793_902_4 * d),
        Body::Uranus => at(257.311, -15.175, 203.81 - 501.160_092_8 * d),
        Body::Neptune => {
            let n = (357.85 + 52.316 * cy).to_radians();
            at(
                299.36 + 0.70 * n.sin(),
                43.46 - 0.51 * n.cos(),
                249.978 + 541.139_775_7 * d - 0.48 * n.sin(),
            )
        }
    }
}

/// The Moon with the terms E1 to E13 (mean Earth/polar axis frame).
fn moon(d: f64, cy: f64) -> Elements {
    // Arguments E1 to E13: value at J2000 and rate per day, in degrees.
    let e: [f64; 13] = [
        (125.045, -0.052_992_1),
        (250.089, -0.105_984_2),
        (260.008, 13.012_000_9),
        (176.625, 13.340_715_4),
        (357.529, 0.985_600_3),
        (311.589, 26.405_708_4),
        (134.963, 13.064_993_0),
        (276.617, 0.328_714_6),
        (34.226, 1.748_487_7),
        (15.134, -0.158_976_3),
        (119.743, 0.003_609_6),
        (239.961, 0.164_357_3),
        (25.053, 12.959_008_8),
    ]
    .map(|(base, rate)| (base + rate * d).to_radians());
    let sum = |terms: &[(usize, f64)], f: fn(f64) -> f64| -> f64 {
        terms.iter().map(|&(i, a)| a * f(e[i - 1])).sum()
    };
    let ra = 269.994_9
        + 0.003_1 * cy
        + sum(
            &[
                (1, -3.878_7),
                (2, -0.120_4),
                (3, 0.070_0),
                (4, -0.017_2),
                (6, 0.007_2),
                (10, -0.005_2),
                (13, 0.004_3),
            ],
            f64::sin,
        );
    let dec = 66.539_2
        + 0.013_0 * cy
        + sum(
            &[
                (1, 1.541_9),
                (2, 0.023_9),
                (3, -0.027_8),
                (4, 0.006_8),
                (6, -0.002_9),
                (7, 0.000_9),
                (10, 0.000_8),
                (13, -0.000_9),
            ],
            f64::cos,
        );
    let w = 38.321_3 + 13.176_358_15 * d - 1.4e-12 * d * d
        + sum(
            &[
                (1, 3.561_0),
                (2, 0.120_8),
                (3, -0.064_2),
                (4, 0.015_8),
                (5, 0.025_2),
                (6, -0.006_6),
                (7, -0.004_7),
                (8, -0.004_6),
                (9, 0.002_8),
                (10, 0.005_2),
                (11, 0.004_0),
                (12, 0.001_9),
                (13, -0.004_4),
            ],
            f64::sin,
        );
    Elements { ra, dec, w }
}

impl Body {
    /// Rotation from the body-fixed frame (IAU north pole +Z, prime meridian
    /// +X, east +Y) into the ecliptic J2000 at time `t` (seconds since J2000).
    /// Depends on `t` only.
    pub fn orientation(self, t: f64) -> Quat {
        let d = t / DAY;
        let el = elements(self, d, d / 36_525.0);
        let x = Vec3::new(1.0, 0.0, 0.0);
        let to_ecliptic = Quat::from_axis_angle(x, -OBLIQUITY.to_radians());
        // Read from right to left: turn the meridian by W around the pole, tilt
        // the pole down from the celestial pole, turn the node to α0 + 90°,
        // then go from the equator of the ICRF to the ecliptic.
        let node = Quat::from_axis_angle(Vec3::Z, el.ra.to_radians() + FRAC_PI_2);
        let tilt = Quat::from_axis_angle(x, FRAC_PI_2 - el.dec.to_radians());
        let spin = Quat::from_axis_angle(Vec3::Z, el.w.rem_euclid(360.0).to_radians());
        (to_ecliptic * node * tilt * spin).normalize()
    }
}
