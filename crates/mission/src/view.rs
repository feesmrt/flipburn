//! Kartenprojektion: Ekliptik von Norden gesehen.
//!
//! Alles wird in `f64` gerechnet. Erst die Engine wandelt fertige, beschnittene
//! Pixelkoordinaten in `f32` um.

use sim::{AU, Vec3};

pub const MIN_METRES_PER_PIXEL: f64 = 1e3;
pub const MAX_METRES_PER_PIXEL: f64 = 0.2 * AU;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MapView {
    /// Weltpunkt in der Fenstermitte in m.
    pub center: Vec3,
    pub metres_per_pixel: f64,
}

impl MapView {
    /// Pixel relativ zur Fenstermitte, x nach rechts, y nach oben.
    pub fn project(&self, p: Vec3) -> [f64; 2] {
        let d = p - self.center;
        [d.x / self.metres_per_pixel, d.y / self.metres_per_pixel]
    }

    /// Vergrößert um `factor` (> 1 heißt näher). Der Weltpunkt unter
    /// `cursor_px` bleibt stehen.
    pub fn zoom_at(&mut self, cursor_px: [f64; 2], factor: f64) {
        if !(factor.is_finite() && factor > 0.0) {
            return;
        }
        let old = self.metres_per_pixel;
        let new = (old / factor).clamp(MIN_METRES_PER_PIXEL, MAX_METRES_PER_PIXEL);
        self.center.x += cursor_px[0] * (old - new);
        self.center.y += cursor_px[1] * (old - new);
        self.metres_per_pixel = new;
    }

    /// Zieht die Karte um `px` mit (y nach oben).
    pub fn pan(&mut self, px: [f64; 2]) {
        self.center.x -= px[0] * self.metres_per_pixel;
        self.center.y -= px[1] * self.metres_per_pixel;
    }
}

/// Beschneidet die Strecke `a`–`b` auf das Rechteck `±half_size`
/// (Liang-Barsky). `None`, wenn nichts davon sichtbar ist.
pub fn clip_segment(a: [f64; 2], b: [f64; 2], half_size: [f64; 2]) -> Option<([f64; 2], [f64; 2])> {
    if !a.iter().chain(&b).all(|v| v.is_finite()) {
        return None;
    }
    let d = [b[0] - a[0], b[1] - a[1]];
    let (mut from, mut to) = (0.0_f64, 1.0_f64);
    for i in 0..2 {
        // Je Kante gilt `p * u <= q`.
        for (p, q) in [(-d[i], a[i] + half_size[i]), (d[i], half_size[i] - a[i])] {
            if p == 0.0 {
                if q < 0.0 {
                    return None;
                }
            } else if p < 0.0 {
                from = from.max(q / p);
            } else {
                to = to.min(q / p);
            }
        }
    }
    let at = |u: f64| std::array::from_fn(|i| (a[i] + d[i] * u).clamp(-half_size[i], half_size[i]));
    (from <= to).then(|| (at(from), at(to)))
}

/// Geschlossener Kreis als Linienzug. Die Zahl der Ecken wächst mit dem
/// Radius, damit auch riesige Scheiben rund bleiben.
pub fn circle_points(center: [f64; 2], radius: f64) -> Vec<[f64; 2]> {
    let n = (radius.sqrt() * 4.0).clamp(12.0, 4096.0) as usize;
    (0..=n)
        .map(|i| {
            let (s, c) = (std::f64::consts::TAU * (i % n) as f64 / n as f64).sin_cos();
            [center[0] + radius * c, center[1] + radius * s]
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim::{Body, time::from_date};

    const BOX: [f64; 2] = [100.0, 50.0];

    #[test]
    fn projection_keeps_precision_at_neptune() {
        let p = Body::Neptune.position(from_date(2035, 9, 10));
        let view = MapView { center: p, metres_per_pixel: 1e3 };
        let px = view.project(p + Vec3::new(12_345.0, -500.0, 7e9));
        assert!((px[0] - 12.345).abs() < 1e-5 && (px[1] + 0.5).abs() < 1e-5, "{px:?}");
    }

    #[test]
    fn zoom_keeps_point_under_cursor() {
        let mut view = MapView { center: Vec3::new(AU, -AU, 0.0), metres_per_pixel: 1e8 };
        let cursor = [321.0, -123.0];
        let world = view.center + Vec3::new(cursor[0], cursor[1], 0.0) * view.metres_per_pixel;
        for factor in [1.3, 7.0, 0.2, 1e12, 1e-12] {
            view.zoom_at(cursor, factor);
            let px = view.project(world);
            let tol = 1e-3;
            assert!((px[0] - cursor[0]).abs() < tol && (px[1] - cursor[1]).abs() < tol, "{px:?}");
        }
        assert_eq!(view.metres_per_pixel, MAX_METRES_PER_PIXEL);
        view.zoom_at(cursor, f64::INFINITY);
        view.zoom_at(cursor, -1.0);
        assert_eq!(view.metres_per_pixel, MAX_METRES_PER_PIXEL);
        view.zoom_at(cursor, 1e30);
        assert_eq!(view.metres_per_pixel, MIN_METRES_PER_PIXEL);
    }

    #[test]
    fn pan_moves_content_with_the_mouse() {
        let mut view = MapView { center: Vec3::ZERO, metres_per_pixel: 1e6 };
        let p = Vec3::new(5e6, 5e6, 0.0);
        view.pan([10.0, -20.0]);
        assert_eq!(view.project(p), [15.0, -15.0]);
    }

    #[test]
    fn clipping() {
        let clip = |a, b| clip_segment(a, b, BOX);
        // ganz innen
        assert_eq!(clip([-1.0, 2.0], [3.0, 4.0]), Some(([-1.0, 2.0], [3.0, 4.0])));
        // ganz außen, auch parallel und schräg an der Ecke vorbei
        assert_eq!(clip([200.0, 0.0], [300.0, 0.0]), None);
        assert_eq!(clip([-500.0, 60.0], [500.0, 60.0]), None);
        assert_eq!(clip([90.0, 70.0], [130.0, 30.0]), None);
        // durch beide Ecken
        assert_eq!(clip([-200.0, -100.0], [200.0, 100.0]), Some(([-100.0, -50.0], [100.0, 50.0])));
        // nur eine Ecke berührt
        assert_eq!(clip([90.0, 60.0], [110.0, 40.0]), Some(([100.0, 50.0], [100.0, 50.0])));
        // weit außerhalb
        assert_eq!(clip([-1e9, 10.0], [1e9, 10.0]), Some(([-100.0, 10.0], [100.0, 10.0])));
        assert_eq!(clip([0.0, 0.0], [0.0, 1e12]), Some(([0.0, 0.0], [0.0, 50.0])));
        // Punkt und ungültige Werte
        assert_eq!(clip([1.0, 1.0], [1.0, 1.0]), Some(([1.0, 1.0], [1.0, 1.0])));
        assert_eq!(clip([f64::NAN, 0.0], [1.0, 1.0]), None);
    }

    #[test]
    fn circles_are_closed_and_fine_enough() {
        for r in [3.0, 1e3, 7e5] {
            let pts = circle_points([1.0, 2.0], r);
            assert_eq!(pts.first(), pts.last());
            let sagitta = r * (1.0 - (std::f64::consts::PI / (pts.len() - 1) as f64).cos());
            assert!(sagitta < 1.0, "{r}: {sagitta}");
        }
    }
}
