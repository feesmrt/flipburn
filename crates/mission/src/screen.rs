//! Bedienung und Bildschirmgeometrie beider Ansichten.

use crate::scene::Marker;
use sim::{Body, Vec3};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ViewKind {
    #[default]
    Ship,
    Map,
}

/// Welche Ansicht zu sehen ist und ob die Hilfe offen ist.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Screen {
    pub view: ViewKind,
    pub help: bool,
}

impl Screen {
    pub fn toggle_view(&mut self) {
        self.view = match self.view {
            ViewKind::Ship => ViewKind::Map,
            ViewKind::Map => ViewKind::Ship,
        };
    }
}

/// Zoomschritte aus dem Mausrad: eine Raste ist ein Schritt, Touchpads liefern
/// Pixel.
pub fn zoom_steps(delta: f64, pixels: bool) -> f64 {
    if pixels { delta / 90.0 } else { delta }
}

/// Abstand der Marken vom Fensterrand in logischen Pixeln.
const MARGIN: f64 = 8.0;

/// Linke obere Ecke einer Textmarke in logischen Pixeln (y nach unten), mittig
/// auf der Marke und ganz im Fenster.
pub fn label_position(ndc: [f64; 2], window: [f64; 2], size: [f64; 2]) -> [f64; 2] {
    let center = [(ndc[0] + 1.0) * 0.5 * window[0], (1.0 - ndc[1]) * 0.5 * window[1]];
    std::array::from_fn(|i| {
        let max = (window[i] - size[i] - MARGIN).max(MARGIN);
        (center[i] - 0.5 * size[i]).clamp(MARGIN, max)
    })
}

/// Zeigt am Rand, wohin man drehen muss.
pub fn edge_arrow(marker: Marker) -> &'static str {
    let [x, y] = marker.ndc;
    match (marker.on_screen, x.abs() >= y.abs()) {
        (true, _) => "",
        (false, true) if x < 0.0 => "<",
        (false, true) => ">",
        (false, false) if y < 0.0 => "v",
        (false, false) => "^",
    }
}

/// Ob `body` von `eye` aus (Ekliptik) hinter einem anderen Körper liegt.
pub fn hidden(body: Body, eye: Vec3, t: f64) -> bool {
    let to = body.position(t) - eye;
    Body::ALL.into_iter().filter(|&b| b != body).any(|b| {
        let other = b.position(t) - eye;
        let (d, r) = (other.length(), b.radius());
        d < to.length() && d > r && sim::attitude::angle_between(other, to) < (r / d).asin()
    })
}

/// Zeichenradius, damit ein Körper mindestens `min_pixels` Radius hat. Nur der
/// Radius wächst, der Ort bleibt.
pub fn min_radius(radius: f64, distance: f64, pixel_angle: f64, min_pixels: f64) -> f64 {
    radius.max(distance * pixel_angle * min_pixels)
}

/// Sehwinkel eines Pixels in der Bildmitte.
pub fn pixel_angle(fov_y: f64, height_px: f64) -> f64 {
    2.0 * (0.5 * fov_y).tan() / height_px.max(1.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim::time::from_date;

    #[test]
    fn views_toggle_and_zoom() {
        let mut screen = Screen::default();
        assert_eq!((screen.view, screen.help), (ViewKind::Ship, false));
        screen.toggle_view();
        assert_eq!(screen.view, ViewKind::Map);
        screen.toggle_view();
        assert_eq!(screen.view, ViewKind::Ship);
        assert_eq!(zoom_steps(-2.0, false), -2.0);
        assert_eq!(zoom_steps(45.0, true), 0.5);
    }

    #[test]
    fn labels_stay_inside_the_window() {
        let window = [800.0, 600.0];
        let size = [100.0, 20.0];
        assert_eq!(label_position([0.0, 0.0], window, size), [350.0, 290.0]);
        assert_eq!(label_position([-1.0, 1.0], window, size), [8.0, 8.0]);
        assert_eq!(label_position([1.0, -1.0], window, size), [692.0, 572.0]);
        assert_eq!(label_position([0.0, 0.0], [10.0, 10.0], size), [8.0, 8.0]);
        let arrow = |x, y, on_screen| edge_arrow(Marker { ndc: [x, y], on_screen });
        assert_eq!(arrow(-1.0, 0.2, false), "<");
        assert_eq!(arrow(1.0, -0.2, false), ">");
        assert_eq!(arrow(0.3, 1.0, false), "^");
        assert_eq!(arrow(0.0, -1.0, false), "v");
        assert_eq!(arrow(0.5, 0.5, true), "");
    }

    #[test]
    fn bodies_behind_others_are_hidden() {
        let t = from_date(2035, 9, 10);
        let earth = Body::Earth.position(t);
        // Die Erde steht zwischen Auge und Sonne.
        let eye = earth + earth.normalize() * 1e7;
        assert!(hidden(Body::Sun, eye, t));
        assert!(!hidden(Body::Earth, eye, t));
        let eye = earth - earth.normalize() * 1e7;
        assert!(!hidden(Body::Sun, eye, t));
    }

    #[test]
    fn small_bodies_keep_a_minimum_size() {
        let angle = pixel_angle(1.0, 720.0);
        assert_eq!(min_radius(1000.0, 1e3, angle, 1.0), 1000.0);
        let r = min_radius(1.0, 1e6, angle, 1.5);
        assert!((r / 1e6 / angle - 1.5).abs() < 1e-12);
        assert!(pixel_angle(1.0, 0.0).is_finite());
    }
}
