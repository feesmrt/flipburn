//! The bending of light in the warp mode, computed here and only looked up by the shader
//! (`game/src/warp/lens.wgsl`).
//!
//! Two exact geometries of general relativity, in units where the radius of the thing is 1:
//!
//! - [`schwarzschild`]: a black hole of Schwarzschild radius 1 seen by a static observer at radius
//!   `r`. Null geodesics in Schwarzschild coordinates obey `x'' = -3/2 h² x / |x|⁵` with
//!   `h = |x × x'|`, which is the same as `u'' + u = 3/2 u²` for `u = 1/|x|`.
//! - [`ellis`]: the Ellis (Morris-Thorne) wormhole with throat radius 1,
//!   `ds² = -dt² + dl² + (l² + 1) dΩ²`, seen from the coordinate `l`.
//!
//! A ray is given by the angle `alpha` between it and the direction to the hole (or to the window
//! of the wormhole). It lies in one plane with that direction, so one number, the outgoing polar
//! angle, describes where it ends: `e1` points from the hole to the observer, `e2` is the part of
//! the ray at right angles to it.
//!
//! A [`Table`] holds rays with more of them near the critical angle, where the bending changes
//! fastest.

use std::f64::consts::PI;

/// Rays of a table.
pub const ALPHAS: usize = 384;
/// Samples of `u = 1/r` along each ray, for the disc.
pub const PHIS: usize = 128;
/// Largest polar angle for which `u` is kept: enough for the second image of the disc.
pub const PHI_MAX: f64 = 3.0 * PI;
/// Values per ray in [`Table::texels`]: the outgoing angle, then `u`.
pub const ROW: usize = PHIS + 1;

/// The critical impact parameter of a black hole of Schwarzschild radius 1: `3 sqrt(3) / 2`.
pub const B_CRITICAL: f64 = 2.598_076_211_353_316;

/// The closest the observer may come to the black hole; the photon sphere is at 1.5.
pub const NEAREST: f64 = 1.7;

/// What becomes of one ray.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ray {
    /// Polar angle of the outgoing direction, from `e1` towards `e2`; without gravity it is
    /// `pi - alpha`.
    pub out: f64,
    /// Ends in the hole (black hole) or passes the throat (wormhole).
    pub through: bool,
}

/// Angle from the direction to a black hole inside which every ray of a static observer at `r`
/// ends in it: its shadow. `r` in Schwarzschild radii, outside the photon sphere.
pub fn shadow_angle(r: f64) -> f64 {
    let r = r.max(1.5);
    (B_CRITICAL * (1.0 - 1.0 / r).sqrt() / r).clamp(0.0, 1.0).asin()
}

/// Angle from the middle of the window inside which rays pass the throat, for an observer at `l`
/// (negative: already on the far side, where the window is more than half the sky).
pub fn window_angle(l: f64) -> f64 {
    let a = (1.0 / (l * l + 1.0).sqrt()).asin();
    if l >= 0.0 { a } else { PI - a }
}

/// Position and velocity in the plane of the ray.
type S = [f64; 4];

fn add(a: S, b: S, k: f64) -> S {
    [a[0] + b[0] * k, a[1] + b[1] * k, a[2] + b[2] * k, a[3] + b[3] * k]
}

fn rk4(s: S, h: f64, f: impl Fn(S) -> S) -> S {
    let k1 = f(s);
    let k2 = f(add(s, k1, h / 2.0));
    let k3 = f(add(s, k2, h / 2.0));
    let k4 = f(add(s, k3, h));
    std::array::from_fn(|i| s[i] + h / 6.0 * (k1[i] + 2.0 * k2[i] + 2.0 * k3[i] + k4[i]))
}

/// Beyond this radius the rest of the bending is below 1e-3 rad and added from the weak field.
const FAR: f64 = 1500.0;

/// The ray of angle `alpha` from the direction to the hole, for a static observer at `r`
/// Schwarzschild radii. `step` is the length of a step relative to the radius. `record` gets `u`
/// at the [`PHIS`] polar angles up to [`PHI_MAX`]; beyond the end of the ray it is 0 (gone) or 2
/// (in the hole).
pub fn schwarzschild(r: f64, alpha: f64, step: f64, mut record: Option<&mut [f32]>) -> Ray {
    let u0 = 1.0 / r;
    // In the plane: x along e1, y along e2. The observer is at (r, 0).
    let mut s: S = [r, 0.0, -alpha.cos() * (1.0 - u0).sqrt(), alpha.sin()];
    let h2 = (s[0] * s[3] - s[1] * s[2]).powi(2);
    let pull = |s: S| {
        let d2 = s[0] * s[0] + s[1] * s[1];
        let k = -1.5 * h2 / (d2 * d2 * d2.sqrt());
        [s[2], s[3], k * s[0], k * s[1]]
    };
    let (mut phi, mut radius) = (0.0, r);
    let mut next = 0;
    let dphi = PHI_MAX / (PHIS - 1) as f64;
    let mut through = false;
    for _ in 0..4000 {
        let t = rk4(s, step * radius, pull);
        let new_radius = t[0].hypot(t[1]);
        let turned = (s[0] * t[1] - s[1] * t[0]).atan2(s[0] * t[0] + s[1] * t[1]);
        let new_phi = phi + turned;
        if let Some(record) = record.as_deref_mut() {
            while next < PHIS && next as f64 * dphi <= new_phi {
                let k = ((next as f64 * dphi - phi) / turned.max(1e-12)).clamp(0.0, 1.0);
                record[next] = (1.0 / radius + (1.0 / new_radius - 1.0 / radius) * k) as f32;
                next += 1;
            }
        }
        (s, phi, radius) = (t, new_phi, new_radius);
        let outward = s[0] * s[2] + s[1] * s[3];
        if radius <= 1.0 || (radius < 1.45 && outward < 0.0) {
            through = true;
            break;
        }
        if radius > FAR && outward > 0.0 {
            break;
        }
        // Circling the photon sphere for ever: counts as captured.
        if phi > 4.0 * PI {
            through = true;
            break;
        }
    }
    if let Some(record) = record {
        record[next.min(PHIS)..].fill(if through { 2.0 } else { 0.0 });
    }
    // The direction of flight at the end, unwound like the polar angle.
    let lead = (s[0] * s[3] - s[1] * s[2]).atan2(s[0] * s[2] + s[1] * s[3]);
    Ray { out: phi + lead, through }
}

/// The ray of angle `alpha` from the middle of the window, for an observer at `l` in front of
/// (`l > 0`) or behind the throat. `out` is measured from `e1`, which points away from the window.
pub fn ellis(l: f64, alpha: f64, step: f64) -> Ray {
    let b = (l * l + 1.0).sqrt() * alpha.sin();
    // l, dl/dλ, polar angle.
    let mut s: S = [l, -alpha.cos(), 0.0, 0.0];
    let f = |s: S| {
        let q = s[0] * s[0] + 1.0;
        [s[1], b * b * s[0] / (q * q), b / q, 0.0]
    };
    let limit = (20.0 * l.abs()).max(FAR);
    for _ in 0..4000 {
        s = rk4(s, step * (s[0] * s[0] + 1.0).sqrt(), f);
        if s[0].abs() > limit && s[0] * s[1] > 0.0 {
            break;
        }
    }
    // The rest of the turn on the almost flat way out.
    let tail = (b / s[0].hypot(1.0)).clamp(-1.0, 1.0).asin();
    Ray { out: s[2] + tail, through: s[0] < 0.0 }
}

/// Rays for all angles at one place.
#[derive(Clone, Debug)]
pub struct Table {
    /// The angle that separates the rays that go through from the others.
    pub critical: f64,
    /// [`ALPHAS`] rows of [`ROW`] values: the outgoing angle, then `u` along the ray.
    pub texels: Vec<f32>,
}

/// The angle of row `i`: close together near `critical`.
fn alpha_of(i: usize, critical: f64) -> f64 {
    let x = 2.0 * i as f64 / (ALPHAS - 1) as f64 - 1.0;
    if x < 0.0 { critical * (1.0 - x * x) } else { critical + (PI - critical) * x * x }
}

/// The fractional row of the angle `alpha`, the inverse of the spacing; the shader does the same.
pub fn row_of(alpha: f64, critical: f64) -> f64 {
    let x = if alpha < critical {
        -((critical - alpha) / critical.max(1e-6)).max(0.0).sqrt()
    } else {
        ((alpha - critical) / (PI - critical).max(1e-6)).max(0.0).sqrt()
    };
    (x.clamp(-1.0, 1.0) + 1.0) * 0.5 * (ALPHAS - 1) as f64
}

impl Table {
    fn build(critical: f64, mut ray: impl FnMut(f64, &mut [f32]) -> f64) -> Self {
        let mut texels = vec![0.0; ALPHAS * ROW];
        for (i, row) in texels.chunks_mut(ROW).enumerate() {
            // Exactly at the critical angle a ray never ends.
            let mut alpha = alpha_of(i, critical);
            if (alpha - critical).abs() < 2e-4 {
                alpha = if 2 * i < ALPHAS { critical - 2e-4 } else { critical + 2e-4 };
            }
            let out = ray(alpha.clamp(1e-3, PI - 1e-3), &mut row[1..]);
            row[0] = out as f32;
        }
        // The two ends exactly: straight into the middle and straight away.
        let last = (ALPHAS - 1) * ROW;
        texels[last] = 0.0;
        Self { critical, texels }
    }

    /// The black hole seen from `r` Schwarzschild radii (at least [`NEAREST`]).
    pub fn black_hole(r: f64) -> Self {
        let r = r.max(NEAREST);
        Self::build(shadow_angle(r), |alpha, u| schwarzschild(r, alpha, 0.045, Some(u)).out)
    }

    /// The wormhole seen from `l` throat radii.
    pub fn wormhole(l: f64) -> Self {
        Self::build(window_angle(l), |alpha, _| ellis(l, alpha, 0.045).out)
    }

    /// Outgoing angle of the ray `alpha`, read as the shader reads it.
    pub fn out(&self, alpha: f64) -> f64 {
        let x = row_of(alpha, self.critical);
        let i = (x as usize).min(ALPHAS - 2);
        let k = x - i as f64;
        let at = |i: usize| f64::from(self.texels[i * ROW]);
        at(i) + (at(i + 1) - at(i)) * k
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The same ray from the orbit equation `u'' + u = 3/2 u²`, integrated finely in the polar
    /// angle: a second way to the same result.
    fn orbit_equation(r: f64, alpha: f64) -> Option<f64> {
        let u0: f64 = 1.0 / r;
        let mut s: S = [u0, u0 * (1.0 - u0).sqrt() / alpha.tan(), 0.0, 0.0];
        let (mut phi, h) = (0.0, 2e-4);
        loop {
            let t = rk4(s, h, |s| [s[1], 1.5 * s[0] * s[0] - s[0], 0.0, 0.0]);
            if t[0] <= 0.0 {
                return Some(phi + h * s[0] / (s[0] - t[0]));
            }
            if t[0] >= 1.0 || phi > 4.0 * PI {
                return None;
            }
            s = t;
            phi += h;
        }
    }

    #[test]
    fn matches_the_orbit_equation() {
        for r in [2.0, 3.0, 8.0, 30.0] {
            let shadow = shadow_angle(r);
            for k in 1..40 {
                let alpha = shadow + 0.01 + (3.0 - shadow) * f64::from(k) / 40.0;
                let want = orbit_equation(r, alpha).expect("outside the shadow");
                for step in [0.01, 0.045] {
                    let got = schwarzschild(r, alpha, step, None);
                    assert!(!got.through);
                    assert!(
                        (got.out - want).abs() < 4e-3,
                        "r {r} alpha {alpha}: {}",
                        got.out - want
                    );
                }
            }
        }
    }

    /// The edge of the shadow is where the impact parameter is `3 sqrt(3) / 2`.
    #[test]
    fn the_shadow_has_the_critical_impact_parameter() {
        for r in [1.8, 3.0, 10.0, 200.0] {
            let (mut low, mut high) = (1e-3, 3.1);
            for _ in 0..40 {
                let mid = 0.5 * (low + high);
                if schwarzschild(r, mid, 0.01, None).through { low = mid } else { high = mid }
            }
            // Of a static observer: b = r sin(alpha) / sqrt(1 - 1/r).
            let b = r * f64::sin(low) / (1.0 - 1.0 / r).sqrt();
            let b = if low > PI / 2.0 { f64::NAN } else { b };
            assert!((b - B_CRITICAL).abs() < 2e-3 * B_CRITICAL, "r {r}: {b}");
            assert!((shadow_angle(r) - low).abs() < 3e-3, "r {r}");
        }
    }

    /// Far out the bending is `2 Rs / b`, with the known second order `15 pi / 16 (Rs/b)²`.
    #[test]
    fn weak_bending() {
        let r = 1e4;
        for b in [20.0_f64, 40.0, 100.0] {
            let r: f64 = r;
            // Light from far behind, passing the hole at b, seen from r: half the bending has
            // happened before the closest point, half after it, and r >> b.
            let alpha = (b * (1.0 - 1.0 / r).sqrt() / r).asin();
            let ray = schwarzschild(r, alpha, 0.005, None);
            let bending = ray.out - (PI - alpha);
            let want = 2.0 / b + 15.0 * PI / 16.0 / (b * b);
            assert!((bending - want).abs() < 0.02 * want, "b {b}: {bending} {want}");
        }
    }

    #[test]
    fn straight_far_away_from_the_wormhole() {
        for l in [-60.0, 60.0] {
            for k in 1..30 {
                let alpha = PI * f64::from(k) / 30.0;
                let ray = ellis(l, alpha, 0.02);
                assert_eq!(ray.through, alpha < window_angle(l), "l {l} alpha {alpha}");
                // On the side of the observer the angle counts from the other end.
                let straight = if l < 0.0 { alpha } else { PI - alpha };
                let straight = if ray.through == (l < 0.0) { straight } else { ray.out };
                // A ray with impact parameter b far above the throat radius is bent by
                // pi / (4 b²).
                let b = (l * l + 1.0).sqrt() * alpha.sin();
                let bound = 2e-3 + 1.3 * PI / 4.0 / (b * b);
                assert!((ray.out - straight).abs() < bound, "l {l} alpha {alpha}: {}", ray.out);
            }
        }
    }

    /// The window of the wormhole is the cone of impact parameters below the throat radius.
    #[test]
    fn the_window_has_the_throat_as_edge() {
        for l in [8.0, 2.0, 0.5, -0.5, -3.0] {
            let edge = window_angle(l);
            assert!(ellis(l, edge - 0.02, 0.01).through, "{l}");
            assert!(!ellis(l, edge + 0.02, 0.01).through, "{l}");
        }
        // Same on both sides at the throat itself.
        assert!((window_angle(1e-9) - window_angle(-1e-9)).abs() < 1e-6);
    }

    #[test]
    fn the_tables_read_back() {
        for (table, direct) in [
            (
                Table::black_hole(3.0),
                (&|a| schwarzschild(3.0, a, 0.01, None).out) as &dyn Fn(f64) -> f64,
            ),
            (Table::wormhole(2.0), &|a| ellis(2.0, a, 0.01).out),
        ] {
            assert_eq!(table.texels.len(), ALPHAS * ROW);
            assert!(table.texels.iter().all(|v| v.is_finite()));
            for k in 1..200 {
                let alpha = PI * f64::from(k) / 201.0;
                // Right at the edge the ray winds round and round.
                if (alpha - table.critical).abs() < 0.03 {
                    continue;
                }
                // Captured rays have no outgoing angle.
                if alpha > table.critical {
                    let (got, want) = (table.out(alpha), direct(alpha));
                    assert!((got - want).abs() < 6e-3, "{alpha}: {got} {want}");
                }
            }
        }
    }

    #[test]
    fn rows_and_angles_agree() {
        for critical in [0.02, 0.8, 2.9] {
            for i in 0..ALPHAS {
                let back = row_of(alpha_of(i, critical), critical);
                assert!((back - i as f64).abs() < 1e-6, "{critical} {i} {back}");
            }
        }
    }
}
