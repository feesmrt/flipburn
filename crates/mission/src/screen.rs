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
/// Abstand einer ausweichenden Marke zum Hindernis.
const GAP: f64 = 4.0;
/// Ab diesem Pixelradius trägt eine Scheibe ihren Namen in der Mitte.
pub const LARGE_DISC: f64 = 40.0;

/// Rechteck in logischen Pixeln, y nach unten.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub min: [f64; 2],
    pub size: [f64; 2],
}

impl Rect {
    /// Berührende Kanten zählen nicht.
    pub fn overlaps(&self, other: &Rect) -> bool {
        (0..2).all(|i| {
            self.min[i] < other.min[i] + other.size[i] && other.min[i] < self.min[i] + self.size[i]
        })
    }
}

fn free(min: [f64; 2], size: [f64; 2], blocked: &[Rect]) -> bool {
    !blocked.iter().any(|b| b.overlaps(&Rect { min, size }))
}

/// Normierte Gerätekoordinaten (y nach oben) in logische Pixel (y nach unten).
pub fn ndc_to_pixel(ndc: [f64; 2], window: [f64; 2]) -> [f64; 2] {
    [(ndc[0] + 1.0) * 0.5 * window[0], (1.0 - ndc[1]) * 0.5 * window[1]]
}

/// Linke obere Ecke einer Richtungsmarke: möglichst nah an `wanted`, im Fenster
/// und neben allen Hindernissen. Ist nirgends Platz, gilt nur das Fenster.
pub fn place_mark(
    wanted: [f64; 2],
    size: [f64; 2],
    window: [f64; 2],
    blocked: &[Rect],
) -> [f64; 2] {
    let max: [f64; 2] = std::array::from_fn(|i| (window[i] - size[i] - MARGIN).max(MARGIN));
    let start: [f64; 2] = std::array::from_fn(|i| wanted[i].clamp(MARGIN, max[i]));
    if free(start, size, blocked) {
        return start;
    }
    // Je Achse: unverschoben oder knapp vor bzw. hinter einem Hindernis.
    let [xs, ys]: [Vec<f64>; 2] = std::array::from_fn(|i| {
        let beside =
            blocked.iter().flat_map(|b| [b.min[i] - GAP - size[i], b.min[i] + b.size[i] + GAP]);
        std::iter::once(start[i])
            .chain(beside)
            .filter(|&v| v >= MARGIN && v <= window[i] - size[i] - MARGIN)
            .collect()
    });
    let shift = |p: &[f64; 2]| (p[0] - start[0]).hypot(p[1] - start[1]);
    xs.iter()
        .flat_map(|&x| ys.iter().map(move |&y| [x, y]))
        .filter(|&p| free(p, size, blocked))
        .min_by(|a, b| shift(a).total_cmp(&shift(b)))
        .unwrap_or(start)
}

/// Linke obere Ecke für den Namen eines Körpers neben dessen Punkt; `None`,
/// wenn kein Platz ist.
pub fn place_name(
    center: [f64; 2],
    radius: f64,
    size: [f64; 2],
    window: [f64; 2],
    blocked: &[Rect],
) -> Option<[f64; 2]> {
    let [x, y] = center;
    let [w, h] = size;
    let middle = [x - 0.5 * w, y - 0.5 * h];
    let d = radius + GAP;
    let beside =
        [[x + d, middle[1]], [x - d - w, middle[1]], [middle[0], y - d - h], [middle[0], y + d]];
    let candidates = if radius > LARGE_DISC { vec![middle] } else { beside.to_vec() };
    candidates.into_iter().find(|&p| {
        (0..2).all(|i| p[i] >= 0.0 && p[i] + size[i] <= window[i]) && free(p, size, blocked)
    })
}

/// Kleinster Pixelradius, damit kein Körper verschwindet.
pub fn min_pixels(body: Body) -> f64 {
    if body == Body::Sun { 3.0 } else { 1.0 }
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

    const WINDOW: [f64; 2] = [800.0, 600.0];
    const SIZE: [f64; 2] = [100.0, 20.0];

    fn rect(min: [f64; 2], size: [f64; 2]) -> Rect {
        Rect { min, size }
    }

    #[test]
    fn marks_avoid_obstacles_and_stay_inside() {
        let hud = [rect([10.0, 10.0], [300.0, 200.0])];
        assert_eq!(place_mark([400.0, 300.0], SIZE, WINDOW, &hud), [400.0, 300.0]);
        let p = place_mark([250.0, 100.0], SIZE, WINDOW, &hud);
        assert_eq!(p, [314.0, 100.0]);
        assert!(!rect(p, SIZE).overlaps(&hud[0]));
        let edge = |ndc| place_mark(ndc_to_pixel(ndc, WINDOW), SIZE, WINDOW, &[]);
        assert_eq!(edge([-1.0, 1.0]), [8.0, 8.0]);
        assert_eq!(edge([1.0, -1.0]), [692.0, 572.0]);
        // Winziges Fenster: keine freie Stelle, aber auch keine Panik.
        assert_eq!(place_mark([5.0, 5.0], SIZE, [10.0, 10.0], &hud), [8.0, 8.0]);
        assert_eq!(place_name([5.0, 5.0], 1.0, SIZE, [10.0, 10.0], &[]), None);
    }

    #[test]
    fn names_find_free_places() {
        let center = [400.0, 300.0];
        let dot = rect([399.0, 299.0], [2.0, 2.0]);
        let mut blocked = vec![dot, dot];
        let first = place_name(center, 1.0, SIZE, WINDOW, &blocked).unwrap();
        assert_eq!(first, [405.0, 290.0]);
        blocked.push(rect(first, SIZE));
        let second = place_name(center, 1.0, SIZE, WINDOW, &blocked).unwrap();
        assert!(blocked.iter().all(|b| !b.overlaps(&rect(second, SIZE))));
        // Am rechten Rand nach links.
        let p = place_name([780.0, 300.0], 1.0, SIZE, WINDOW, &[]).unwrap();
        assert_eq!(p, [675.0, 290.0]);
        let all = [rect([0.0, 0.0], WINDOW)];
        assert_eq!(place_name(center, 1.0, SIZE, WINDOW, &all), None);
        assert_eq!(place_name(center, 100.0, SIZE, WINDOW, &[]), Some([350.0, 290.0]));
    }

    #[test]
    fn edge_arrows_point_the_way() {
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
