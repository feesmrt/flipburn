//! Single scattering in the atmosphere: reference in `f64` for the computation in
//! `game/src/planet.wgsl`, so that it can be checked without graphics. Everything is measured in
//! body radii around the body's centre; directions may be given in any frame as long as eye, view
//! and Sun use the same one.
//!
//! [`column()`] approximates the air along a ray in closed form, [`scatter`] integrates the light
//! along a view ray with a few steps. Multiple scattering is not computed, only imitated
//! ([`RELIEF`], `Air::fill`). Change this module and the shader only together.

use crate::globe::Air;
use sim::Vec3;
use std::f64::consts::PI;

/// Sunlight before the atmosphere, in the brightnesses of the scene (chosen).
pub const SUNLIGHT: f64 = 6.0;
/// Multiple scattering is not computed. As a substitute the air consumes only this share of the
/// optical depth from the sunlight and from the light of the ground, otherwise horizon and clouds
/// at the limb turn yellow (chosen).
pub const RELIEF: f64 = 0.45;
/// The same share for the air when the Sun is high; otherwise the horizon turns olive green instead
/// of pale blue.
pub const RELIEF_HIGH: f64 = 0.15;
/// Forward scattering of the halo around the Sun (`Air::aureole`).
const AUREOLE: f64 = 0.82;
/// Steps per half of the view ray, as in the shader.
pub const STEPS: u32 = 8;

fn rgb(v: [f32; 3]) -> Vec3 {
    Vec3::new(v[0].into(), v[1].into(), v[2].into())
}

fn each(v: Vec3, f: impl Fn(f64) -> f64) -> Vec3 {
    Vec3::new(f(v.x), f(v.y), f(v.z))
}

fn mul(a: Vec3, b: Vec3) -> Vec3 {
    Vec3::new(a.x * b.x, a.y * b.y, a.z * b.z)
}

/// `exp(y²) erfc(y)` for `y >= 0`, to about 1 %: the lower and upper bound `2 / (√π (y + √(y² +
/// a)))` with `a` from 4/π (at 0) towards 2 (far out), the transition is fitted. Relatively
/// accurate for large `y` too.
fn erfcx(y: f64) -> f64 {
    let a = 2.0 - (2.0 - 4.0 / PI) / (1.0 + 1.5 * y);
    2.0 / (PI.sqrt() * (y + (y * y + a).sqrt()))
}

/// Air column from distance `r` in direction `mu` (cosine to the zenith) out into space, in
/// vertical columns above the ground; `h` is the scale height. Approximation of the Chapman
/// function for thin atmospheres (`h` small against the radius).
pub fn column(r: f64, mu: f64, h: f64) -> f64 {
    // Horizontally from distance `at` on.
    let level = |at: f64| (0.5 * PI * at / h).sqrt();
    let here = (-(r - 1.0) / h).exp() * level(r) * erfcx((0.5 * r / h).sqrt() * mu.abs());
    if mu >= 0.0 {
        return here;
    }
    let low = (r * (1.0 - mu * mu).max(0.0).sqrt()).max(1.0);
    2.0 * (-(low - 1.0) / h).exp() * level(low) - here
}

/// Path inside the sphere of radius `outer` from distance `r` in direction `mu`.
fn chord(r: f64, mu: f64, outer: f64) -> f64 {
    let half = (outer * outer - r * r * (1.0 - mu * mu)).max(0.0).sqrt();
    (half - r * mu).max(0.0) - (-half - r * mu).max(0.0)
}

/// Ozone column like [`column()`], in vertical columns: for the light path the layer is uniformly
/// dense, so that the path length can be computed in closed form.
pub fn ozone_column(air: &Air, r: f64, mu: f64) -> f64 {
    let [base, top] = air.ozone_layer.map(f64::from);
    if top <= base {
        return 0.0;
    }
    (chord(r, mu, 1.0 + top) - chord(r, mu, 1.0 + base)) / (top - base)
}

/// Ozone density for the view ray: a triangle over the layer with integral 1.
fn ozone_density(air: &Air, z: f64) -> f64 {
    let [base, top] = air.ozone_layer.map(f64::from);
    let half = 0.5 * (top - base);
    if half <= 0.0 {
        return 0.0;
    }
    (1.0 - (z - base - half).abs() / half).max(0.0) / half
}

/// Optical depth of gas and haze per colour from distance `r` in direction `mu` out into space.
pub fn depth(air: &Air, r: f64, mu: f64) -> Vec3 {
    let dust = rgb(air.haze) + rgb(air.absorb);
    rgb(air.rayleigh) * column(r, mu, air.scale.into())
        + dust * column(r, mu, air.haze_scale.into())
}

/// Scattered light and transmission along a view ray.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scatter {
    /// Light scattered into the ray, linear RGB as x, y, z.
    pub light: Vec3,
    /// Share of the light from behind that passes, per colour, 0 to 1.
    pub through: Vec3,
}

fn smoothstep(a: f64, b: f64, x: f64) -> f64 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// View ray from the eye `eye` in direction `dir`, Sun in direction `sun` (unit vectors). It ends
/// on the ground if it hits it.
pub fn scatter(air: &Air, eye: Vec3, dir: Vec3, sun: Vec3, steps: u32) -> Scatter {
    let (hr, hm) = (f64::from(air.scale), f64::from(air.haze_scale));
    let along = eye.dot(dir);
    let closest = eye - dir * along;
    let b = closest.length();
    let outer = 1.0 + f64::from(air.top());
    let half = ((outer - b) * (outer + b)).max(0.0).sqrt();
    let start = (-half).max(along);
    let ground = b < 1.0 && along < 0.0;
    let end = if ground { -((1.0 - b) * (1.0 + b)).sqrt() } else { half };

    let c = dir.dot(sun);
    let pr = 3.0 / (16.0 * PI) * (1.0 + c * c);
    // Half a lobe forwards, half uniform.
    let pm = each(rgb(air.g), |g| {
        let lobe = (1.0 - g * g) / (1.0 + g * g - 2.0 * g * c).powf(1.5);
        (0.5 + 0.5 * lobe) / (4.0 * PI)
    });

    let halo = (1.0 - AUREOLE * AUREOLE)
        / (1.0 + AUREOLE * AUREOLE - 2.0 * AUREOLE * c).powf(1.5)
        / (4.0 * PI);
    let mut out = Scatter { light: Vec3::ZERO, through: Vec3::new(1.0, 1.0, 1.0) };
    let mut step = |q: Vec3, ds: f64| {
        let r = q.length().max(1.0);
        let top = f64::from(air.top());
        let taper = smoothstep(0.0, 0.5 * top, top - (r - 1.0));
        let gas = rgb(air.rayleigh) * ((-(r - 1.0) / hr).exp() / hr * taper);
        let dust = (-(r - 1.0) / hm).exp() / hm * taper;
        let ozone = rgb(air.ozone) * ozone_density(air, r - 1.0);
        let extinction = gas + (rgb(air.haze) + rgb(air.absorb)) * dust + ozone;
        let mu = q.dot(sun) / q.length().max(1e-6);
        let low = r * (1.0 - mu * mu).max(0.0).sqrt();
        let visible = if mu >= 0.0 { 1.0 } else { smoothstep(1.0 - 2.0 * hr, 1.0, low) };
        let share = RELIEF + (RELIEF_HIGH - RELIEF) * smoothstep(0.0, 0.4, mu);
        // Multiple scattering does not replenish what is absorbed: ozone counts fully.
        let way = depth(air, r, mu) * share + rgb(air.ozone) * ozone_column(air, r, mu);
        let lit = each(way, |t| (-t).exp() * visible * SUNLIGHT);
        let glow = (mul(rgb(air.haze), pm) * f64::from(air.fill) + rgb(air.aureole) * halo) * dust;
        let source = mul(gas * pr + glow, lit);
        let through = each(extinction * ds, |t| (-t).exp());
        let part = |i: fn(Vec3) -> f64| i(source) / i(extinction).max(1e-6) * (1.0 - i(through));
        let added = Vec3::new(part(|v| v.x), part(|v| v.y), part(|v| v.z));
        out.light += mul(out.through, added);
        out.through = mul(out.through, through);
    };

    let n = f64::from(steps);
    let near = end.min(0.0);
    if near > start {
        for i in (0..steps).rev() {
            let x = (f64::from(i) + 0.5) / n;
            step(closest + dir * (near - (near - start) * x * x), (near - start) * 2.0 * x / n);
        }
    }
    let far = start.max(0.0);
    if end > far {
        for i in 0..steps {
            let x = (f64::from(i) + 0.5) / n;
            step(closest + dir * (far + (end - far) * x * x), (end - far) * 2.0 * x / n);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::globe::air;
    use sim::Body;

    fn airs() -> impl Iterator<Item = (Body, Air)> {
        Body::ALL.into_iter().filter_map(|b| air(b).map(|a| (b, a)))
    }

    /// View ray from far away that passes the centre at distance `b`.
    fn look(a: &Air, b: f64, sun: Vec3, steps: u32) -> Scatter {
        scatter(a, Vec3::new(-4.0, b, 0.0), Vec3::new(1.0, 0.0, 0.0), sun, steps)
    }

    #[test]
    fn column_matches_numeric_integration() {
        let h: f64 = 0.0093;
        for r in [1.0, 1.01, 1.03] {
            for mu in [1.0, 0.5, 0.1, 0.0, -0.05, -0.1_f64] {
                let sin = (1.0 - mu * mu).sqrt();
                // Below the ground the approximation does not apply.
                if mu < 0.0 && r * sin < 1.0 {
                    continue;
                }
                let ds = 2e-5;
                let sum: f64 = (0..60_000)
                    .map(|i| {
                        let s = (f64::from(i) + 0.5) * ds;
                        let q = (r * r + s * s + 2.0 * r * s * mu).sqrt();
                        (-(q - 1.0) / h).exp() * ds
                    })
                    .sum();
                let exact = sum / h;
                let got = column(r, mu, h);
                assert!((got / exact - 1.0).abs() < 0.03, "{r} {mu}: {got} {exact}");
            }
        }
    }

    #[test]
    fn optical_depth_is_plausible() {
        for (body, a) in airs() {
            let up = depth(&a, 1.0, 1.0);
            let level = depth(&a, 1.0, 0.0);
            for (v, l) in [(up.x, level.x), (up.y, level.y), (up.z, level.z)] {
                // Transparent vertically, much denser at grazing incidence.
                assert!(v > 0.005 && v < 0.8, "{body:?}: {v}");
                assert!(l > 8.0 * v && l < 40.0 * v, "{body:?}: {l} {v}");
            }
            assert!(a.top() < 0.07 && a.top() > 0.02, "{body:?}: {}", a.top());
        }
        // The Earth absorbs blue more strongly than red: sunset.
        let level = depth(&air(Body::Earth).unwrap(), 1.0, 0.0);
        assert!(level.z > 3.0 && level.z > 3.0 * level.x, "{level:?}");
    }

    #[test]
    fn ozone_keeps_twilight_blue() {
        let a = air(Body::Earth).unwrap();
        // Vertically one column, at grazing incidence several, mostly in green.
        assert!((ozone_column(&a, 1.0, 1.0) - 1.0).abs() < 1e-5);
        assert!(ozone_column(&a, 1.0, 0.0) > 3.0);
        assert!(a.ozone[1] > a.ozone[0] && a.ozone[0] > a.ozone[2]);
        // Low Sun: the air above the terminator is blue, not green.
        let light = look(&a, 1.0 + f64::from(a.scale), Vec3::new(0.0, 1.0, 0.0), 200).light;
        let dusk = scatter(
            &a,
            Vec3::new(0.0, 0.0, 4.0),
            Vec3::new(0.0, 0.0, -1.0),
            Vec3::new(1.0, 0.0, 0.0),
            200,
        )
        .light;
        assert!(light.z > light.y && dusk.z > 1.2 * dusk.y, "{light:?} {dusk:?}");
    }

    #[test]
    fn mars_is_dusty_by_day_and_blue_towards_the_sun() {
        let a = air(Body::Mars).unwrap();
        let b = 1.0 + f64::from(a.scale);
        let day = look(&a, b, Vec3::new(-1.0, 0.0, 0.0), STEPS).light;
        // Sun 20 degrees beside the view direction, behind the limb.
        let (sin, cos) = 20f64.to_radians().sin_cos();
        let near = look(&a, b, Vec3::new(cos, sin, 0.0), STEPS).light;
        assert!(day.x > 1.3 * day.z && near.z > near.x, "{day:?} {near:?}");
    }

    #[test]
    fn night_side_scatters_nothing() {
        // Sun behind the body, looking at the middle of the night side.
        let sun = Vec3::new(1.0, 0.0, 0.0);
        for (body, a) in airs() {
            for b in [0.0, 0.5, 0.8] {
                assert_eq!(look(&a, b, sun, STEPS).light, Vec3::ZERO, "{body:?} {b}");
            }
            // Against the Sun the limb shines brighter than with the Sun to the side.
            let back = look(&a, 1.0 + f64::from(a.scale), sun, STEPS).light;
            let side = look(&a, 1.0 + f64::from(a.scale), Vec3::Z, STEPS).light;
            assert!(back.x > side.x, "{body:?}: {back:?} {side:?}");
        }
    }

    #[test]
    fn few_steps_are_close_to_many() {
        for (body, a) in airs() {
            for sun in [Vec3::new(-1.0, 0.0, 0.0), Vec3::Z, Vec3::new(0.0, 1.0, 0.0)] {
                for b in [0.0, 0.9, 0.999, 1.001, 1.01, 1.03] {
                    let (few, many) = (look(&a, b, sun, STEPS), look(&a, b, sun, 200));
                    assert!(
                        (few.light - many.light).length() < 0.08 * many.light.length() + 0.004,
                        "{body:?} {b} {sun:?}: {few:?} {many:?}"
                    );
                    assert!((few.through - many.through).length() < 0.03, "{body:?} {b}");
                }
            }
        }
    }

    #[test]
    fn sky_around_an_eye_inside_the_air_is_finite() {
        let a = air(Body::Earth).unwrap();
        let eye = Vec3::new(1.0 + f64::from(a.scale), 0.0, 0.0);
        for dir in [Vec3::new(1.0, 0.0, 0.0), Vec3::Z, Vec3::new(-1.0, 0.0, 0.0)] {
            let s = scatter(&a, eye, dir, Vec3::new(1.0, 0.0, 0.0), STEPS);
            assert!(s.light.length() > 0.0 && s.light.length() < 10.0, "{s:?}");
        }
    }
}
