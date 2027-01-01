//! The close-range display on the map: the ship in the middle, the rocks around it. The distance
//! from the middle stands for the real distance (nearer ones spread further apart), the direction
//! is the one seen from the map camera. A rock on its way to the ship therefore always runs to the
//! middle, from wherever it comes.

use super::{Display, fire::RANGE};
use crate::{
    map::{
        Eye,
        chart::{AMBER, HARBOR, Label, SHIP, TEAL},
        lines::{Color, Shapes, faded},
    },
    screen::Rect,
    station,
};
use lang::t;
use sim::Vec3;

/// Distance at the rim, m. What is farther sits on the rim.
const FAR: f64 = 12_000.0;
/// Room for the heading above the dial, in font sizes.
const HEAD: f64 = 1.7;
/// Font size before zoom.
const FONT: f64 = 11.0;
/// Seconds of flight that the line behind a rock on course points ahead.
const LEAD: f64 = 3.0;
/// The panel below the lines.
const GROUND: Color = [0.012, 0.020, 0.032, 0.94];
const RED: Color = [1.0, 0.30, 0.37, 1.0];
const PALE: Color = [0.62, 0.68, 0.72, 1.0];

/// The display of one frame.
#[derive(Clone, Debug, Default)]
pub struct Radar {
    /// Panel, rings, ship and rocks, to be drawn over the map.
    pub shapes: Shapes,
    /// Heading and distances.
    pub labels: Vec<Label>,
    /// Rock and its place in pixels.
    pub rocks: Vec<(u32, [f64; 2])>,
}

impl Radar {
    /// The rock under a click at `p`.
    pub fn hit(&self, p: [f64; 2], scale: f64) -> Option<u32> {
        let away = |q: [f64; 2]| (q[0] - p[0]).hypot(q[1] - p[1]);
        self.rocks
            .iter()
            .filter(|r| away(r.1) <= (12.0 * scale).max(10.0))
            .min_by(|a, b| away(a.1).total_cmp(&away(b.1)))
            .map(|r| r.0)
    }
}

/// Share of the dial's radius for a distance in m.
fn reach(distance: f64) -> f64 {
    (distance / FAR).clamp(0.0, 1.0).sqrt()
}

/// Draws the display into `area`. `nose` is where the bow points, in the axes of the rocks.
pub fn radar(display: &Display, eye: &Eye, nose: Vec3, area: Rect, scale: f64) -> Radar {
    let mut out = Radar::default();
    let font = (FONT * scale).max(9.5);
    let head = HEAD * font;
    let [w, h] = area.size;
    let radius = 0.5 * w.min(h - head) - 5.0 * scale;
    if radius < 10.0 {
        return out;
    }
    let center = [area.min[0] + 0.5 * w, area.min[1] + head + 0.5 * (h - head)];
    let corner = |i: usize, j: usize| [area.min[0] + w * i as f64, area.min[1] + h * j as f64];
    let shapes = &mut out.shapes;
    let frame = [corner(0, 0), corner(1, 0), corner(1, 1), corner(0, 1)];
    shapes.polygon(&frame, GROUND);
    let border = [frame[0], frame[1], frame[2], frame[3], frame[0]];
    shapes.line(&border, 1.0, |_| faded(PALE, 0.35));

    // Direction as the map camera sees it; straight at the camera there is none.
    let flat = |v: Vec3| {
        let (x, y) = (v.dot(eye.right), -v.dot(eye.up));
        let l = x.hypot(y);
        if l > 1e-6 * v.length() { [x / l, y / l] } else { [1.0, 0.0] }
    };
    let place = |v: Vec3| {
        let (d, r) = (flat(v), radius * reach(v.length()));
        [center[0] + d[0] * r, center[1] + d[1] * r]
    };
    let range = radius * reach(RANGE);
    shapes.ring(center, radius, 1.0, faded(TEAL, 0.35));
    shapes.ring(center, range, 1.2, faded(AMBER, 0.55));
    // The bow, shorter the more it points along the line of sight.
    let bow = [nose.dot(eye.right), -nose.dot(eye.up)].map(|v| v * 13.0 * scale);
    let tip = [center[0] + bow[0], center[1] + bow[1]];
    shapes.line(&[center, tip], 2.0 * scale, |_| SHIP);
    shapes.disc(center, 3.2 * scale, SHIP);

    let mut text = |text: String, min: [f64; 2], color: Color| {
        // A cell of Fira Mono is 0.6 of the font size wide.
        let size = [0.6 * font * text.chars().count() as f64 + 2.0, 1.25 * font];
        let x = min[0].min(area.min[0] + w - size[0] - 3.0).max(area.min[0] + 3.0);
        out.labels.push(Label {
            text,
            area: Rect { min: [x, min[1]], size },
            font,
            color,
            focus: None,
        });
    };
    let pad = 6.0 * scale;
    let title = t!("NAHBEREICH", "CLOSE RANGE").to_string();
    text(title, [area.min[0] + pad, area.min[1] + 0.25 * font], TEAL);
    let note = station::distance_text(RANGE);
    text(note, [center[0] + 0.72 * range, center[1] + 0.72 * range], faded(AMBER, 0.8));

    // Passing rocks first, so that the dangerous ones lie on top.
    let mut marks: Vec<_> = display.marks.iter().collect();
    marks.sort_by_key(|m| std::cmp::Reverse(m.urgency.unwrap_or(usize::MAX)));
    for mark in marks {
        let at = place(mark.position);
        let color = match mark.urgency {
            Some(0) => RED,
            Some(_) => HARBOR,
            None if mark.piece => TEAL,
            None => PALE,
        };
        let size = if mark.on_course { 3.6 } else { 2.2 } * scale;
        if mark.on_course {
            let ahead = place(mark.position + mark.velocity * LEAD);
            out.shapes.line(&[at, ahead], 1.2 * scale, |_| faded(color, 0.6));
        }
        out.shapes.disc(at, size, color);
        if mark.selected {
            out.shapes.ring(at, size + 4.0 * scale, 1.6 * scale, TEAL);
        }
        if mark.selected || mark.urgency == Some(0) {
            text(mark.distance.clone(), [at[0] + size + 5.0 * scale, at[1] - 0.6 * font], color);
        }
        out.rocks.push((mark.rock, at));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        defence::Mark,
        map::{MapCam, Pose},
    };

    const AREA: Rect = Rect { min: [1000.0, 200.0], size: [240.0, 260.0] };

    fn eye() -> Eye {
        MapCam::new(Pose::default(), None).eye([1280.0, 720.0], 0.0)
    }

    fn mark(rock: u32, position: Vec3, urgency: Option<usize>) -> Mark {
        Mark {
            rock,
            position,
            radius: 1.0,
            on_course: urgency.is_some(),
            urgency,
            selected: rock == 2,
            distance: format!("{rock}"),
            label: String::new(),
            piece: false,
            velocity: position * -0.05,
        }
    }

    fn display(marks: Vec<Mark>) -> Display {
        Display {
            alarm: None,
            hull: String::new(),
            hull_share: 1.0,
            rounds: String::new(),
            rounds_share: 1.0,
            mode: String::new(),
            automatic: true,
            armed: true,
            marks,
        }
    }

    #[test]
    fn a_rock_on_course_runs_to_the_middle_from_anywhere() {
        let eye = eye();
        // Also from straight ahead of the map camera, where a flat picture would show it at the
        // ship all the time.
        let up = eye.up;
        for way in [eye.right, up, eye.forward, eye.forward + up * 0.3] {
            let away = |d: f64| {
                let marks = vec![mark(1, way.normalize() * d, Some(0))];
                let r = radar(&display(marks), &eye, Vec3::Z, AREA, 1.0);
                let ([x, y], [cx, cy]) = (r.rocks[0].1, [1120.0, 339.35]);
                (x - cx).hypot(y - cy)
            };
            let (far, near) = (away(8_000.0), away(500.0));
            assert!(far > 2.0 * near && near > 10.0, "{far} {near}");
        }
    }

    #[test]
    fn everything_stays_inside_the_panel_and_can_be_clicked() {
        let eye = eye();
        let marks = vec![
            mark(1, eye.right * 90_000.0, Some(0)),
            mark(2, eye.up * -2_000.0, None),
            mark(3, eye.up * 700.0, Some(1)),
        ];
        let r = radar(&display(marks), &eye, eye.right, AREA, 1.0);
        let inside =
            |[x, y]: [f64; 2]| (999.0..=1241.0).contains(&x) && (199.0..=461.0).contains(&y);
        assert!(r.shapes.positions.iter().all(|&[x, y]| inside([x.into(), y.into()])));
        for l in &r.labels {
            assert!(inside(l.area.min) && l.area.min[0] + l.area.size[0] <= 1241.0, "{l:?}");
        }
        assert_eq!(r.rocks.len(), 3);
        for &(rock, at) in &r.rocks {
            assert_eq!(r.hit([at[0] + 3.0, at[1]], 1.0), Some(rock));
        }
        assert_eq!(r.hit([1005.0, 455.0], 1.0), None);
        // The distance of the most urgent and of the chosen one stands beside them.
        let texts: Vec<_> = r.labels.iter().map(|l| l.text.as_str()).collect();
        assert_eq!(texts, ["NAHBEREICH", "3,0 km", "2", "1"]);
    }

    #[test]
    fn no_room_no_display() {
        let tiny = Rect { min: [0.0; 2], size: [240.0, 20.0] };
        let r = radar(&display(Vec::new()), &eye(), Vec3::Z, tiny, 1.0);
        assert!(r.shapes.indices.is_empty() && r.labels.is_empty());
    }
}
