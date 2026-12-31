//! Controls and screen geometry of the two views, ship and map: which one is shown, where marks and
//! names go, and how small bodies stay visible. Screen coordinates are logical pixels from the top
//! left corner with y down; NDC (normalised device coordinates) run from -1 to 1 with y up.

use crate::scene::Marker;
use sim::{Body, Vec3};

/// Which of the two views.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ViewKind {
    /// The 3D view of the ship, shown at the start.
    #[default]
    Ship,
    /// The map.
    Map,
}

/// Which view is shown.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Screen {
    /// The view currently shown.
    pub view: ViewKind,
}

impl Screen {
    /// Switches between ship view and map.
    pub fn toggle_view(&mut self) {
        self.view = match self.view {
            ViewKind::Ship => ViewKind::Map,
            ViewKind::Map => ViewKind::Ship,
        };
    }
}

/// Zoom steps from the mouse wheel: one notch is one step, touchpads deliver pixels (90 pixels are
/// one step).
pub fn zoom_steps(delta: f64, pixels: bool) -> f64 {
    if pixels { delta / 90.0 } else { delta }
}

/// A press that moves further than this, in logical pixels, is a drag and not a click.
pub const DRAG: f64 = 5.0;

/// A held left button that may still turn out to be a click.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Click {
    start: [f64; 2],
    dragged: bool,
}

impl Click {
    /// Pressed at `at`.
    pub fn at(at: [f64; 2]) -> Self {
        Self { start: at, dragged: false }
    }

    /// The cursor is at `at` while the button is held.
    pub fn moved(&mut self, at: [f64; 2]) {
        self.dragged |= (at[0] - self.start[0]).hypot(at[1] - self.start[1]) > DRAG;
    }

    /// Where the click was, when the button is released at `at`; `None`: it was a drag.
    pub fn released(mut self, at: [f64; 2]) -> Option<[f64; 2]> {
        self.moved(at);
        (!self.dragged).then_some(at)
    }
}

/// Distance of the marks from the edge of the window in logical pixels.
const MARGIN: f64 = 8.0;
/// Distance between a mark that gives way and the obstacle.
const GAP: f64 = 4.0;
/// From this pixel radius on a disc carries its name in the middle.
pub const LARGE_DISC: f64 = 40.0;

/// Rectangle in logical pixels, y down.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    /// Top left corner.
    pub min: [f64; 2],
    /// Width and height.
    pub size: [f64; 2],
}

impl Rect {
    /// Touching edges do not count.
    pub fn overlaps(&self, other: &Rect) -> bool {
        (0..2).all(|i| {
            self.min[i] < other.min[i] + other.size[i] && other.min[i] < self.min[i] + self.size[i]
        })
    }
}

fn free(min: [f64; 2], size: [f64; 2], blocked: &[Rect]) -> bool {
    !blocked.iter().any(|b| b.overlaps(&Rect { min, size }))
}

/// Normalised device coordinates (y up) to logical pixels (y down).
pub fn ndc_to_pixel(ndc: [f64; 2], window: [f64; 2]) -> [f64; 2] {
    [(ndc[0] + 1.0) * 0.5 * window[0], (1.0 - ndc[1]) * 0.5 * window[1]]
}

/// Top left corner of a direction mark: as close to `wanted` as possible, inside the window and
/// clear of all obstacles. If there is no room anywhere, only the window counts.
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
    // Per axis: unmoved, or just before or just after an obstacle.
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

/// Top left corner for the name of a body next to its dot; `None` if there is no room. A large disc
/// (radius above [`LARGE_DISC`]) takes the name in the middle only, otherwise right, left, above
/// and below are tried in this order.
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

/// Smallest pixel radius, so that no body disappears.
pub fn min_pixels(body: Body) -> f64 {
    match body {
        Body::Sun => 3.0,
        // Too faint to be seen from afar.
        _ if body.is_small() => 0.0,
        _ => 1.0,
    }
}

/// An arrow that shows at the edge which way to turn; empty if the marker is on screen.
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

/// Whether `body` lies behind another body as seen from `eye` (heliocentric ecliptic, m) at time
/// `t`.
pub fn hidden(body: Body, eye: Vec3, t: f64) -> bool {
    let to = body.position(t) - eye;
    Body::ALL.into_iter().filter(|&b| b != body).any(|b| {
        let other = b.position(t) - eye;
        let (d, r) = (other.length(), b.radius());
        d < to.length() && d > r && sim::attitude::angle_between(other, to) < (r / d).asin()
    })
}

/// Drawing radius that gives a body at least `min_pixels` of radius. Only the radius grows, the
/// position stays.
pub fn min_radius(radius: f64, distance: f64, pixel_angle: f64, min_pixels: f64) -> f64 {
    radius.max(distance * pixel_angle * min_pixels)
}

/// Visual angle of one pixel in the middle of the picture, in radians; `fov_y` is the vertical
/// field of view in radians.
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
        assert_eq!(screen.view, ViewKind::Ship);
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
        // Tiny window: no free spot, but no panic either.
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
        // At the right edge it moves to the left.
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
        // The Earth is between the eye and the Sun.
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
