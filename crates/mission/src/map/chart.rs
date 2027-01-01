//! What the map shows: grid, orbits, route, orbit around the nearby body, bodies, ship, station and
//! names, finished as triangles and labels in pixels. [`draw`] builds a [`Chart`] for one [`Eye`].
//!
//! Positions come in world axes (heliocentric ecliptic J2000, metres); close to a body whose sphere
//! of influence holds the ship, route and trail are shown in the frame of that body. Screen pixels
//! have the origin top left, y down. Colours are sRGB with opacity.

use super::{
    Eye,
    lines::{Color, Occluder, Point, Shapes, covered, faded, trace},
    smooth,
};
use crate::{
    Focus, Voyage, belt, hud,
    orbit::{self, period},
    preview::{NOW, Preview},
    scene::{reference_body, soi_radius},
    screen::{LARGE_DISC, Rect, place_name},
    station::Site,
    traffic::Phase,
};
use lang::t;
use sim::{
    AU, Body, Mode, State, Vec3,
    preview::{self as path, Braking},
};
use std::f64::consts::{PI, TAU};

const ICE: Color = [0.863, 0.922, 0.949, 1.0];
/// Planned and powered flight up to the flip.
pub const TEAL: Color = [0.310, 0.890, 0.757, 1.0];
/// Braking.
pub const AMBER: Color = [1.0, 0.690, 0.341, 1.0];
/// The flip.
pub const FLIP: Color = [0.93, 0.90, 1.0, 1.0];
/// The other ships.
pub const OTHER: Color = [0.74, 0.80, 0.94, 1.0];
/// The ship and its orbit.
pub const SHIP: Color = [0.42, 1.0, 0.56, 1.0];
/// The predicted coasting path.
pub const PREDICTION: Color = [1.0, 0.88, 0.32, 1.0];
/// A station: orbit, dot and name.
pub const HARBOR: Color = [0.98, 0.76, 0.42, 1.0];
const RED: Color = [1.0, 0.30, 0.37, 1.0];

/// From this radius in pixels a body is a disc instead of a dot.
const DISC_PIXELS: f64 = 4.0;
/// Closer than this to the dot of the Earth, the Moon disappears.
const MOON_PIXELS: f64 = 16.0;
/// From this radius on screen of its orbit around the Earth the station appears.
const HARBOR_PIXELS: f64 = 40.0;
/// Closer to the ship than this, the dot of the station cannot be clicked on its own.
const HARBOR_APART: f64 = 4.0;
/// Routes shorter than this on screen get no signs.
const ROUTE_PIXELS: f64 = 50.0;
/// Planets that stick this close to the Sun stay without names.
const CROWD_PIXELS: f64 = 45.0;
/// The points of the belt appear between these distances of the camera from its focus.
const BELT_FROM: f64 = 0.4 * AU;
const BELT_FULL: f64 = 1.2 * AU;
/// Colour of the orbits of the asteroids: a pale violet that no grid line has.
const SMALL_ORBIT: Color = [0.62, 0.58, 0.86, 1.0];
/// Colour of the belt, faint.
const BELT: Color = [0.66, 0.64, 0.60, 0.30];
/// Knots of an orbit; in between [`trace`] subdivides as needed.
const ORBIT_KNOTS: usize = 128;
const SATURN: Option<Focus> = Some(Focus::Body(Body::Saturn));

/// Colour of a body in lines, dots and names.
pub fn body_color(body: Body) -> [f32; 3] {
    match body {
        Body::Sun => [1.0, 0.85, 0.35],
        Body::Mercury => [0.72, 0.66, 0.60],
        Body::Venus => [0.95, 0.80, 0.50],
        Body::Earth => [0.36, 0.62, 1.0],
        Body::Moon => [0.72, 0.72, 0.74],
        Body::Mars => [0.95, 0.46, 0.29],
        Body::Jupiter => [0.87, 0.68, 0.49],
        Body::Saturn => [0.92, 0.82, 0.56],
        Body::Uranus => [0.55, 0.86, 0.90],
        Body::Neptune => [0.42, 0.54, 0.98],
        Body::Ceres => [0.66, 0.66, 0.66],
        Body::Vesta => [0.74, 0.70, 0.64],
        Body::Pallas => [0.60, 0.64, 0.70],
        Body::Hygiea => [0.55, 0.54, 0.53],
    }
}

fn color(body: Body, alpha: f32) -> Color {
    let [r, g, b] = body_color(body);
    [r, g, b, alpha]
}

/// The outline of a sphere on screen; `None` if a part of it is not in front of the camera or it
/// is out of the picture.
fn silhouette(eye: &Eye, center: Vec3, radius: f64) -> Option<Vec<[f64; 2]>> {
    let to = center - eye.pos;
    let d = to.length();
    if d <= radius {
        return None;
    }
    let axis = to * (1.0 / d);
    // The circle in which the lines of sight touch the sphere.
    let k = (radius / d).powi(2);
    let (middle, r) = (eye.pos + to * (1.0 - k), radius * (1.0 - k).sqrt());
    let helper = if axis.dot(eye.up).abs() < 0.9 { eye.up } else { eye.right };
    let x = axis.cross(helper).normalize();
    let y = axis.cross(x);
    let n = (eye.radius(center, radius).sqrt() * 5.0).clamp(16.0, 512.0) as usize;
    let edge: Vec<[f64; 2]> = (0..n)
        .map(|i| {
            let (s, c) = (TAU * i as f64 / n as f64).sin_cos();
            eye.project(middle + x * (r * c) + y * (r * s))
        })
        .collect::<Option<_>>()?;
    let seen = (0..2)
        .all(|i| edge.iter().any(|p| p[i] > 0.0) && edge.iter().any(|p| p[i] < eye.window[i]));
    seen.then_some(edge)
}

/// Name at a place on the map.
#[derive(Clone, Debug, PartialEq)]
pub struct Label {
    /// The words.
    pub text: String,
    /// Top left corner and extent.
    pub area: Rect,
    /// Font size in pixels.
    pub font: f64,
    /// Text colour.
    pub color: Color,
    /// A click on it selects this.
    pub focus: Option<Focus>,
}

/// Clickable spot.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Target {
    /// What a click selects.
    pub focus: Focus,
    /// Centre in pixels.
    pub center: [f64; 2],
    /// Clickable radius in pixels.
    pub radius: f64,
}

/// The finished map of one frame.
#[derive(Clone, Debug, Default)]
pub struct Chart {
    /// Lines and areas.
    pub shapes: Shapes,
    /// Names.
    pub labels: Vec<Label>,
    /// Clickable spots.
    pub targets: Vec<Target>,
}

impl Chart {
    /// What lies under `p`: a name, otherwise the nearest body within reach. Small discs take
    /// precedence over large ones that cover them.
    pub fn hit(&self, p: [f64; 2]) -> Option<Focus> {
        let inside = |r: &Rect| (0..2).all(|i| (r.min[i]..=r.min[i] + r.size[i]).contains(&p[i]));
        if let Some(focus) = self.labels.iter().filter(|l| inside(&l.area)).find_map(|l| l.focus) {
            return Some(focus);
        }
        let distance = |t: &Target| (t.center[0] - p[0]).hypot(t.center[1] - p[1]);
        self.targets
            .iter()
            .filter(|t| distance(t) <= t.radius)
            .min_by(|a, b| {
                (a.radius, distance(a))
                    .partial_cmp(&(b.radius, distance(b)))
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .map(|t| t.focus)
    }
}

/// Settings of the drawing.
#[derive(Clone, Debug, Default)]
pub struct Style {
    /// Scale of font and marks.
    pub scale: f64,
    /// Learning mode: no flight plan.
    pub lesson: bool,
    /// The highlighted focus.
    pub selected: Option<Focus>,
    /// Areas of the displays; names avoid them.
    pub blocked: Vec<Rect>,
    /// No planets behind the lines: they are drawn here as discs.
    pub plain: bool,
    /// The other ships are filtered out.
    pub traffic_hidden: bool,
}

/// The autopilot flies the plan and has not arrived yet.
pub fn en_route(voyage: &Voyage) -> bool {
    voyage.mode() == Mode::Autopilot
        && voyage.crash().is_none()
        && !voyage.vessel().arrived()
        && voyage.clock().time() < voyage.flight().track.end().t
}

/// The body the ship is currently orbiting; `None` around the Sun, under way with the autopilot and
/// after the impact.
pub fn bound(voyage: &Voyage) -> Option<Body> {
    if voyage.crash().is_some() || en_route(voyage) {
        return None;
    }
    let (ship, _) = voyage.render_state();
    let kept = voyage.vessel().orbit_body().filter(|_| voyage.mode() == Mode::Orbit);
    Some(kept.unwrap_or_else(|| reference_body(ship.pos, ship.t))).filter(|&b| b != Body::Sun)
}

/// Conic section around a body.
#[derive(Clone, Copy, Debug)]
pub struct Conic {
    /// Semi-latus rectum in m.
    pub p: f64,
    /// Eccentricity.
    pub e: f64,
    /// To the lowest point, and 90° further in the direction of flight.
    pub x: Vec3,
    /// Unit vector 90° past the lowest point.
    pub y: Vec3,
    /// True anomaly now.
    pub now: f64,
}

impl Conic {
    /// From position and velocity relative to the body. `None` in a vertical fall.
    pub fn new(pos: Vec3, vel: Vec3, mu: f64) -> Option<Self> {
        let r = pos.length();
        let h = pos.cross(vel);
        if h.length() <= 1e-6 * r * vel.length() {
            return None;
        }
        let e_vec = vel.cross(h) * (1.0 / mu) - pos * (1.0 / r);
        let e = e_vec.length();
        let x = if e > 1e-9 { e_vec * (1.0 / e) } else { pos * (1.0 / r) };
        let y = h.normalize().cross(x);
        let now = pos.dot(y).atan2(pos.dot(x));
        Some(Self { p: h.dot(h) / mu, e, x, y, now })
    }

    /// Distance from the centre at true anomaly `nu`.
    pub fn radius(&self, nu: f64) -> f64 {
        self.p / (1.0 + self.e * nu.cos())
    }

    /// Position relative to the body at true anomaly `nu`.
    pub fn point(&self, nu: f64) -> Vec3 {
        let (s, c) = nu.sin_cos();
        (self.x * c + self.y * s) * self.radius(nu)
    }

    /// First anomaly from now on at which the orbit meets `radius` from outside.
    pub fn descends_to(&self, radius: f64) -> Option<f64> {
        let cos = (self.p / radius - 1.0) / self.e;
        if !(-1.0..=1.0).contains(&cos) {
            return None;
        }
        let mut nu = -cos.acos();
        while nu < self.now {
            nu += TAU;
        }
        // On an escape trajectory there is no second revolution.
        (self.e < 1.0 || nu - self.now < PI).then_some(nu)
    }

    /// End of the orbit drawn: one revolution, up to the impact on `floor`, or on an escape
    /// trajectory up to the distance `far`.
    pub fn end(&self, floor: f64, far: f64) -> f64 {
        if let Some(nu) = self.descends_to(floor) {
            return nu;
        }
        if self.e < 1.0 && self.radius(PI) <= far {
            return self.now + TAU;
        }
        let cos = ((self.p / far - 1.0) / self.e).clamp(-1.0, 1.0);
        cos.acos().max(self.now)
    }
}

/// Steps of 1, 2, 5: the largest not above `x` and the next one.
pub fn steps(x: f64) -> (f64, f64) {
    let ten = 10f64.powf(x.log10().floor());
    let m = x / ten;
    if m < 2.0 {
        (ten, 2.0 * ten)
    } else if m < 5.0 {
        (2.0 * ten, 5.0 * ten)
    } else {
        (5.0 * ten, 10.0 * ten)
    }
}

/// Rings of the grid for a camera distance: radius and opacity, and whether it is labelled.
pub fn rings(distance: f64) -> Vec<(f64, f64, bool)> {
    let ideal = 0.2 * distance;
    let unit = if ideal >= 0.03 * AU { AU } else { 1e3 };
    let (low, high) = steps(ideal / unit);
    let weight = smooth((ideal / unit / low).ln() / (high / low).ln());
    let mut out: Vec<(f64, f64, bool)> = Vec::new();
    for (step, strength, named) in
        [(low, 1.0 - weight, weight < 0.5), (high, weight, weight >= 0.5)]
    {
        for k in 1..=8 {
            let radius = f64::from(k) * step * unit;
            let fade = strength * (1.0 - radius / (2.2 * distance)).max(0.0);
            match out.iter_mut().find(|r| (r.0 - radius).abs() < 1e-6 * radius) {
                Some(ring) => {
                    ring.1 += fade;
                    ring.2 |= named;
                }
                None => out.push((radius, fade, named)),
            }
        }
    }
    out.retain(|r| r.1 > 0.02);
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    out
}

/// Label of a ring.
pub fn ring_name(radius: f64) -> String {
    let au = radius / AU;
    if au >= 0.019 {
        let digits = if au >= 0.99 {
            0
        } else if au >= 0.099 {
            1
        } else {
            2
        };
        let number = hud::grouped(au, digits);
        return t!(format!("{number} AE"), format!("{number} AU"));
    }
    let km = radius / 1e3;
    if km >= 999_999.0 {
        let millions = hud::grouped(km / 1e6, 0);
        return t!(format!("{millions} Mio. km"), format!("{millions} million km"));
    }
    format!("{} km", hud::grouped(km, 0))
}

/// Position on the orbit of a body, the Moon around the Earth at its position now.
fn orbit_point(body: Body, t: f64, s: f64) -> Vec3 {
    match body {
        Body::Moon => Body::Earth.position(t) + (body.position(s) - Body::Earth.position(s)),
        _ => body.position(s),
    }
}

/// The place `p` of the time `s` in the frame of a body, as strongly as its weight says, seen from
/// the time `t`.
fn framed(frame: Option<(Body, f64)>, t: f64, p: Vec3, s: f64) -> Vec3 {
    match frame {
        Some((body, weight)) => p - (body.position(s) - body.position(t)) * weight,
        None => p,
    }
}

fn pixels(line: &[Point]) -> Vec<[f64; 2]> {
    line.iter().map(|p| p.px).collect()
}

/// A name still looking for a place.
struct Name {
    text: String,
    center: [f64; 2],
    radius: f64,
    color: Color,
    focus: Option<Focus>,
    font: f64,
    /// Below a large disc instead of beside it.
    below: bool,
}

struct Painter<'a> {
    voyage: &'a Voyage,
    eye: &'a Eye,
    style: &'a Style,
    chart: Chart,
    occluders: Vec<Occluder>,
    names: Vec<(u8, Name)>,
    /// Dots and marks that no name should cover.
    dots: Vec<Rect>,
    /// Current time and ship.
    t: f64,
    ship: State,
    /// How strongly route and trail are shown in the frame of this body.
    frame: Option<(Body, f64)>,
}

impl Painter<'_> {
    fn scale(&self) -> f64 {
        self.style.scale
    }

    fn name(&mut self, priority: u8, text: String, center: [f64; 2], radius: f64, color: Color) {
        let font = 13.0 * self.scale();
        let name = Name { text, center, radius, color, focus: None, font, below: false };
        self.names.push((priority, name));
    }

    /// Visible pixel of a position.
    fn seen(&self, p: Vec3) -> Option<[f64; 2]> {
        let px = self.eye.project(p)?;
        let [w, h] = self.eye.window;
        let inside = (0.0..w).contains(&px[0]) && (0.0..h).contains(&px[1]);
        (inside && !covered(self.eye.pos, p, &self.occluders)).then_some(px)
    }

    fn line(
        &mut self,
        knots: &[f64],
        curve: impl Fn(f64) -> Vec3,
        width: f64,
        color: impl Fn(f64) -> Color,
    ) {
        let width = width * self.scale();
        for line in trace(self.eye, &self.occluders, knots, curve) {
            self.chart.shapes.line(&pixels(&line), width, |i| color(line[i].u));
        }
    }

    fn dashed(
        &mut self,
        knots: &[f64],
        curve: impl Fn(f64) -> Vec3,
        width: f64,
        color: impl Fn(f64) -> Color,
    ) {
        let s = self.scale();
        for line in trace(self.eye, &self.occluders, knots, curve) {
            self.chart
                .shapes
                .dashed(&pixels(&line), width * s, (7.0 * s, 5.0 * s), |i| color(line[i].u));
        }
    }

    fn grid(&mut self) {
        let center = self.eye.center;
        let rings = rings(self.eye.distance);
        let at = |r: f64, angle: f64| center + Vec3::new(angle.cos() * r, angle.sin() * r, 0.0);
        let knots: Vec<f64> = (0..=48).map(|i| f64::from(i) / 48.0 * TAU).collect();
        for &(radius, strength, _) in &rings {
            let tint = faded(ICE, 0.12 * strength.min(1.0));
            self.line(&knots, |a| at(radius, a), 1.0, |_| tint);
        }
        let Some(&(outer, ..)) = rings.last() else { return };
        let inner = rings[0].0;
        for k in 0..12 {
            let angle = f64::from(k) * TAU / 12.0;
            let tint = faded(ICE, 0.05);
            let fade = move |r: f64| faded(tint, 1.0 - (r / outer).powi(2));
            let parts: Vec<f64> =
                (0..=8).map(|i| inner + (outer - inner) * f64::from(i) / 8.0).collect();
            self.line(&parts, |r| at(r, angle), 1.0, fade);
        }
        // Label at the front right.
        let back = Vec3::new(-self.eye.forward.x, -self.eye.forward.y, 0.0);
        let back = if back.length() > 1e-6 { back.normalize() } else { -self.eye.up };
        let toward = (self.eye.right * 0.8 + back).normalize();
        let angle = toward.y.atan2(toward.x);
        let mut last: Option<[f64; 2]> = None;
        for &(radius, strength, _) in rings.iter().filter(|r| r.2 && r.1 > 0.3) {
            let Some(px) = self.seen(at(radius, angle)) else { continue };
            if last.is_some_and(|l| (l[0] - px[0]).hypot(l[1] - px[1]) < 40.0 * self.scale()) {
                continue;
            }
            last = Some(px);
            let font = 11.0 * self.scale();
            let text = ring_name(radius);
            let color = faded(ICE, 0.55 * strength.min(1.0));
            let name =
                Name { text, center: px, radius: 0.0, color, focus: None, font, below: false };
            self.names.push((9, name));
        }
    }

    fn orbits(&mut self) {
        let t = self.t;
        let knots: Vec<f64> = (0..=ORBIT_KNOTS).map(|i| i as f64 / ORBIT_KNOTS as f64).collect();
        for body in Body::ALL {
            let Some(period) = period(body) else { continue };
            if body == Body::Moon
                && self.eye.radius(Body::Earth.position(t), 3.844e8) < 2.0 * MOON_PIXELS
            {
                continue;
            }
            let chosen = self.style.selected == Some(Focus::Body(body));
            // Asteroids thinner and paler than planets.
            let (width, full) = match () {
                () if chosen => (2.2, 1.0),
                () if body.is_small() => (1.1, 0.7),
                () => (1.5, 0.82),
            };
            // Close to the body its orbit around the Sun steps back.
            let size = self.eye.radius(body.position(t), body.radius());
            let full = full * (1.0 - 0.6 * smooth((size - 8.0) / 60.0));
            // Bright behind the body, then fading.
            self.line(
                &knots,
                |u| orbit_point(body, t, t - u * period),
                width,
                |u| {
                    let alpha = full * (0.14 + 0.86 * (1.0 - u).powf(1.8));
                    if body.is_small() {
                        faded(SMALL_ORBIT, alpha)
                    } else {
                        color(body, alpha as f32)
                    }
                },
            );
        }
    }

    /// Offset of a position at time `s` in the frame of the nearby body.
    fn framed(&self, p: Vec3, s: f64) -> Vec3 {
        framed(self.frame, self.t, p, s)
    }

    /// The points of the asteroid belt, one small square each in the mesh of all lines. Only a
    /// picture: nothing to click.
    fn belt(&mut self) {
        let strength = smooth((self.eye.distance - BELT_FROM) / (BELT_FULL - BELT_FROM));
        if strength <= 0.0 {
            return;
        }
        let tint = faded(BELT, strength);
        let half = 0.65 * self.scale();
        let [w, h] = self.eye.window;
        belt::places(self.t, |places| {
            for &p in places {
                let Some([x, y]) = self.eye.project(p) else { continue };
                if !((0.0..w).contains(&x) && (0.0..h).contains(&y))
                    || covered(self.eye.pos, p, &self.occluders)
                {
                    continue;
                }
                let corners = [
                    [x - half, y - half],
                    [x + half, y - half],
                    [x + half, y + half],
                    [x - half, y + half],
                ];
                self.chart.shapes.polygon(&corners, tint);
            }
        });
    }

    fn trail(&mut self) {
        let fade = 1.0 - self.frame.map_or(0.0, |f| f.1);
        if fade <= 0.0 {
            return;
        }
        let points = self.voyage.trail();
        let last = (points.len() - 1) as f64;
        if last < 1.0 {
            return;
        }
        let knots: Vec<f64> = (0..points.len()).map(|i| i as f64).collect();
        self.line(
            &knots,
            |u| {
                let i = (u.floor() as usize).min(points.len() - 2);
                points[i] + (points[i + 1] - points[i]) * (u - i as f64)
            },
            2.0,
            |u| faded(SHIP, fade * (0.2 + 0.65 * u / last)),
        );
    }

    /// The flight the autopilot is on, with flip, arrival and destination. By hand its old plan
    /// means nothing and is not shown.
    fn route(&mut self) {
        if self.style.lesson || !en_route(self.voyage) {
            return;
        }
        let flight = &self.voyage.flight;
        let (track, plan) = (&flight.track, &flight.plan);
        let [(boost, _), (flip, _), (end, _)] = plan.phases();
        let now = self.t;
        let from = now.max(plan.start.t);
        // The ship deviates a little from the plan: the line starts at the ship and runs into the
        // plan.
        let off = self.ship.pos - track.sample(from).pos;
        let blend = 0.05 * (end - from);
        let at = |s: f64| {
            let decay = (1.0 - (s - from) / blend.max(1.0)).max(0.0);
            track.sample(s).pos + off * decay
        };
        let destination = flight.config.destination;
        let dest = destination.body();
        let knots = |a: f64, b: f64| {
            let mut out = vec![a];
            out.extend(track.states().iter().map(|s| s.t).filter(|&s| s > a && s < b));
            out.push(b);
            out
        };
        for (a, b, tint) in [(plan.start.t, boost, TEAL), (boost, flip, FLIP), (flip, end, AMBER)] {
            let a = a.max(from);
            if a >= b {
                continue;
            }
            let curve = |s: f64| self.framed(at(s), s);
            let lines = trace(self.eye, &self.occluders, &knots(a, b), curve);
            let s = self.scale();
            for line in lines {
                let points = pixels(&line);
                // Soft glow under the line.
                self.chart.shapes.line(&points, 7.0 * s, |_| faded(tint, 0.13));
                self.chart.shapes.line(&points, 2.4 * s, |_| tint);
            }
        }

        let s = self.scale();
        let goal = dest.position(end);
        // Zoomed in far on another body, the outline is in the wrong frame.
        let framed = self.frame.is_some_and(|f| f.1 > 0.5);
        let outline = (!framed).then(|| self.seen(goal)).flatten();
        let radius = self.eye.radius(goal, dest.radius()).max(9.0 * s);
        if let Some(px) = outline {
            for piece in 0..24 {
                let arc: Vec<[f64; 2]> = (0..=6)
                    .map(|i| {
                        let a = TAU * (f64::from(piece) + 0.6 * f64::from(i) / 6.0) / 24.0;
                        [px[0] + radius * a.cos(), px[1] + radius * a.sin()]
                    })
                    .collect();
                self.chart.shapes.line(&arc, 1.3 * s, |_| color(dest, 0.9));
            }
        }
        let tint = AMBER;
        let arrival = self.seen(self.framed(track.end().pos, end));
        if let Some(px) = arrival {
            self.diamond(px, 5.0, tint);
        }
        // If the whole route is only a speck, its signs cover everything.
        let start = self.seen(self.framed(at(from), from));
        if let (Some(a), Some(b)) = (start, arrival)
            && (a[0] - b[0]).hypot(a[1] - b[1]) < ROUTE_PIXELS * s
        {
            return;
        }
        let date = hud::date(end);
        let (goal, name) = (destination.name(), hud::body_name(dest));
        match (arrival, outline) {
            (Some(a), Some(o)) if (a[0] - o[0]).hypot(a[1] - o[1]) < radius + 8.0 * s => {
                let text =
                    t!(format!("Ankunft {date} · {goal}"), format!("Arrival {date} · {goal}"));
                self.name(1, text, o, radius, tint);
            }
            (arrival, outline) => {
                if let Some(a) = arrival {
                    let text = t!(format!("Ankunft {date}"), format!("Arrival {date}"));
                    self.name(1, text, a, 6.0 * s, tint);
                }
                if let Some(o) = outline {
                    let text = t!(format!("{name} bei Ankunft"), format!("{name} at arrival"));
                    self.name(3, text, o, radius, color(dest, 0.95));
                }
            }
        }
        // The flip is still ahead of the ship.
        if boost > from
            && let Some(px) = self.seen(self.framed(at(boost), boost))
        {
            let tint = FLIP;
            self.diamond(px, 5.0, tint);
            let date = hud::date(boost);
            let text = t!(format!("Wende {date}"), format!("Flip {date}"));
            self.name(2, text, px, 6.0 * s, tint);
        }
    }

    fn diamond(&mut self, p: [f64; 2], size: f64, tint: Color) {
        let r = size * self.scale();
        let [x, y] = p;
        let points = [[x, y - r], [x + r, y], [x, y + r], [x - r, y]];
        self.chart.shapes.polygon(&points, tint);
        self.dots.push(Rect { min: [x - r, y - r], size: [2.0 * r, 2.0 * r] });
    }

    /// The path without engine: the preview by hand, or else wherever the ship is not on a closed
    /// orbit, also when leaving a planet.
    fn prediction(&mut self) {
        if en_route(self.voyage) || self.voyage.crash().is_some() {
            return;
        }
        if let Some(preview) = self.voyage.preview() {
            return self.preview(preview);
        }
        if bound(self.voyage).is_some() && !self.escaping() {
            return;
        }
        let states = self.voyage.prediction_states();
        if states.len() < 2 {
            return;
        }
        let knots: Vec<f64> = states.iter().map(|s| s.t).collect();
        let (first, last) = (knots[0], knots[knots.len() - 1]);
        let (frame, t) = (self.frame, self.t);
        self.dashed(
            &knots,
            |s| framed(frame, t, path::sample(&states, s).pos, s),
            1.8,
            |s| faded(PREDICTION, 1.0 - 0.7 * (s - first) / (last - first).max(1.0)),
        );
    }

    /// Whether the ship leaves the body of [`bound`] for good, so that its orbit does not close.
    fn escaping(&self) -> bool {
        let Some(body) = bound(self.voyage) else { return false };
        if self.voyage.mode() == Mode::Orbit {
            return false;
        }
        let center = body.state(self.ship.t);
        let extent =
            path::extent(self.ship.pos - center.pos, self.ship.vel - center.vel, body.mu());
        extent.is_none_or(|o| soi_radius(body).is_some_and(|r| o.high >= r))
    }

    /// How far the preview is drawn relative to the destination instead of the Sun: fully while
    /// the camera looks at it, or at a ship close to it, from near enough.
    fn destination_weight(&self, body: Body) -> f64 {
        let Some(soi) = soi_radius(body) else { return 0.0 };
        let away = (self.eye.center - body.position(self.t)).length();
        let close = smooth((40.0 * soi - away) / (10.0 * soi));
        close * smooth((60.0 * soi - self.eye.distance) / (30.0 * soi))
    }

    /// The preview by hand: the coast past the closest approach, the braking burn and the orbit
    /// after it, or in red why there is none.
    fn preview(&mut self, preview: &Preview) {
        let s = self.scale();
        let (body, t, frame) = (preview.body, self.t, self.frame);
        let weight = self.destination_weight(body);
        let here = body.position(t);
        // Relative to the destination where one looks at it, otherwise as the other lines.
        let place = move |p: Vec3, at: f64| {
            let around = p - (body.position(at) - here) * weight;
            framed(frame, t, p, at) * (1.0 - weight) + around * weight
        };
        let now = self.ship.t;
        let knots = |states: &[State], a: f64, b: f64| {
            let mut out = vec![a];
            out.extend(states.iter().map(|s| s.t).filter(|&s| s > a && s < b));
            out.push(b);
            out
        };
        let coast = &preview.coast;
        let end = coast[coast.len() - 1].t;
        let braking = preview.plan.as_ref().ok();
        let split = braking.map_or(end, |b| b.burns[0].start).clamp(now, end.max(now));
        let on_coast = |at: f64| place(path::sample(coast, at).pos, at);
        if split > now {
            let fade = (split - now).max(1.0);
            let tint = |at: f64| faded(PREDICTION, 1.0 - 0.3 * (at - now) / fade);
            self.dashed(&knots(coast, now, split), on_coast, 1.8, tint);
        }
        if end > split {
            // Without braking; faint beside the burn.
            let strength = if braking.is_some() { 0.3 } else { 0.8 };
            let fade = (end - split).max(1.0);
            let tint = |at: f64| faded(PREDICTION, strength * (1.0 - 0.7 * (at - split) / fade));
            self.dashed(&knots(coast, split, end), on_coast, 1.4, tint);
        }

        let red = preview.plan.is_err();
        let approach = preview.approach;
        let ahead = !approach.receding && approach.t > now;
        // Where the body will be then, while the lines are around the Sun.
        let then = braking.map_or(approach.t, |b| b.end().t);
        if ahead && weight < 0.5 {
            let goal = framed(frame, t, body.position(then), then);
            self.outline(body, goal);
        }
        if ahead && let Some(px) = self.seen(place(approach.state.pos, approach.t)) {
            let tint = if red { RED } else { PREDICTION };
            self.diamond(px, 5.0, tint);
            self.name(2, preview.approach_text(now), px, 6.0 * s, tint);
        }
        let ship = self.seen(self.ship.pos);
        if let Some(why) = preview.refusal_text() {
            let at = ahead.then(|| self.seen(place(approach.state.pos, approach.t))).flatten();
            if let Some(px) = at.or(ship) {
                self.name(1, why, px, 8.0 * s, RED);
            }
        }
        let Some(braking) = braking else { return };
        let burn = braking.burns[0];
        let on_burn = |at: f64| place(path::sample(&braking.path, at).pos, at);
        let from = now.max(burn.start);
        if burn.end > from {
            let width = 3.2;
            self.line(&knots(&braking.path, from, burn.end), on_burn, width, |_| AMBER);
        }
        self.resulting_orbit(preview, braking, place);
        let text = preview.burn_text(t).unwrap_or_default();
        // A burn that is due or being flown is marked at the ship.
        let due = burn.start <= now + NOW;
        let at = if due { ship } else { self.seen(on_burn(burn.start)) };
        if let Some(px) = at {
            if !due {
                self.diamond(px, 6.0, AMBER);
            }
            self.name(0, text, px, 9.0 * s, AMBER);
        }
    }

    /// The dashed outline of the destination where it will be.
    fn outline(&mut self, body: Body, center: Vec3) {
        let Some(px) = self.seen(center) else { return };
        let s = self.scale();
        let radius = self.eye.radius(center, body.radius()).max(9.0 * s);
        for piece in 0..24 {
            let arc: Vec<[f64; 2]> = (0..=6)
                .map(|i| {
                    let a = TAU * (f64::from(piece) + 0.6 * f64::from(i) / 6.0) / 24.0;
                    [px[0] + radius * a.cos(), px[1] + radius * a.sin()]
                })
                .collect();
            self.chart.shapes.line(&arc, 1.3 * s, |_| color(body, 0.9));
        }
        let name = hud::body_name(body);
        let text = t!(format!("{name} bei Ankunft"), format!("{name} at arrival"));
        self.name(4, text, px, radius, color(body, 0.95));
    }

    /// The orbit after the braking burn with its lowest and highest point.
    fn resulting_orbit(
        &mut self,
        preview: &Preview,
        braking: &Braking,
        place: impl Fn(Vec3, f64) -> Vec3,
    ) {
        let body = preview.body;
        let end = braking.end();
        let center = body.state(end.t);
        let Some(conic) = Conic::new(end.pos - center.pos, end.vel - center.vel, body.mu()) else {
            return;
        };
        let middle = place(center.pos, end.t);
        let s = self.scale();
        // Smaller on screen it would only be clutter.
        if self.eye.radius(middle, braking.orbit.high) < 8.0 * s {
            return;
        }
        let knots: Vec<f64> = (0..=96).map(|i| TAU * f64::from(i) / 96.0).collect();
        let at = |nu: f64| middle + conic.point(nu);
        self.dashed(&knots, at, 1.8, |_| SHIP);
        let Some([low, high]) = preview.heights() else { return };
        let marks = [
            (0.0, t!(format!("tief {low}"), format!("low {low}"))),
            (PI, t!(format!("hoch {high}"), format!("high {high}"))),
        ];
        for (nu, text) in marks {
            if let Some(px) = self.seen(at(nu)) {
                self.diamond(px, 4.0, SHIP);
                self.name(2, text, px, 5.0 * s, SHIP);
            }
        }
    }

    /// Orbit around the nearby body with its lowest and highest point.
    fn conic(&mut self) {
        let Some(body) = bound(self.voyage) else { return };
        let center = body.state(self.ship.t);
        let (pos, vel) = (self.ship.pos - center.pos, self.ship.vel - center.vel);
        let Some(conic) = Conic::new(pos, vel, body.mu()) else { return };
        let radius = body.radius();
        // Too small on screen: nothing but clutter at the body. Do not measure at the lowest point,
        // which lies inside the body during a crash.
        let size = self.eye.radius(center.pos, pos.length().max(conic.p));
        let s = self.scale();
        if size < 14.0 * s {
            return;
        }
        let far = soi_radius(body).unwrap_or(f64::INFINITY).max(2.0 * pos.length());
        let end = conic.end(radius, far);
        let span = end - conic.now;
        let knots: Vec<f64> = (0..=96).map(|i| conic.now + span * f64::from(i) / 96.0).collect();
        let doomed = conic.descends_to(radius).is_some();
        let tint = if doomed { RED } else { SHIP };
        let at = |nu: f64| center.pos + conic.point(nu);
        // An escape is drawn by the path, which goes on beyond the sphere of influence.
        if !self.escaping() {
            let fade = |nu: f64| faded(tint, 1.0 - 0.6 * (nu - conic.now) / span.max(1e-6));
            self.line(&knots, at, 2.0, fade);
        }

        let data = orbit::around(body, self.ship);
        let height = |m: f64| hud::distance(m);
        if conic.e < 3e-3 {
            // Circular orbit: no point is special.
            if let Some(mut px) = self.seen(at(conic.now + 0.6 * PI)) {
                // At top and bottom the line would run through the writing.
                if let Some(middle) = self.eye.project(center.pos) {
                    let [dx, dy] = [px[0] - middle[0], px[1] - middle[1]];
                    if dy.abs() > dx.abs() {
                        px[1] += 13.0 * s * dy.signum();
                    }
                }
                let h = height(data.altitude);
                let text = t!(format!("Kreisbahn {h}"), format!("Circular orbit {h}"));
                self.name(2, text, px, 2.0, tint);
            }
            return;
        }
        let low = (conic.radius(0.0) > radius).then(|| {
            let h = height(data.periapsis);
            (0.0, t!(format!("tief {h}"), format!("low {h}")))
        });
        let high = data.apoapsis.map(|a| {
            let h = height(a);
            (PI, t!(format!("hoch {h}"), format!("high {h}")))
        });
        for (nu, text) in low.into_iter().chain(high) {
            let ahead = if conic.e < 1.0 {
                (nu - conic.now).rem_euclid(TAU) <= span + 1e-9
            } else {
                nu >= conic.now && nu <= end
            };
            if !ahead {
                continue;
            }
            if let Some(px) = self.seen(at(nu)) {
                self.diamond(px, 4.0, tint);
                self.name(2, text, px, 5.0 * s, tint);
            }
        }
    }

    /// Predicted or past impact.
    fn impact(&mut self) {
        let (obstacle, normal, text) = match (self.voyage.crash(), self.voyage.expected_impact()) {
            (Some(c), _) => (c.obstacle, c.normal, t!("Aufschlag", "Impact")),
            (None, Some(hit)) => (hit.obstacle, hit.normal, t!("Aufschlag hier", "Impact here")),
            (None, None) => return,
        };
        // A crash at the station has the station's own mark.
        let Some(body) = obstacle.body() else { return };
        // The point lies on the sphere: the sphere must not hide it itself.
        let p = body.position(self.t) + normal * (body.radius() * 1.002);
        let Some(px) = self.eye.project(p) else { return };
        // On the far side the mark is pale, but it is there.
        let tint = if covered(self.eye.pos, p, &self.occluders) { faded(RED, 0.45) } else { RED };
        if self.eye.radius(body.position(self.t), body.radius()) < 8.0 {
            return;
        }
        let r = 7.0 * self.scale();
        for k in [-1.0, 1.0] {
            let cross = [[px[0] - r, px[1] - k * r], [px[0] + r, px[1] + k * r]];
            self.chart.shapes.line(&cross, 2.6 * self.scale(), |_| tint);
        }
        self.name(1, text.into(), px, r, tint);
    }

    /// The bodies as plain discs with a bright rim, the farthest first. They come before all
    /// lines: what lies behind a body is already cut out of those.
    fn discs(&mut self) {
        let mut bodies: Vec<(f64, Body)> = Body::ALL
            .into_iter()
            .map(|b| ((b.position(self.t) - self.eye.pos).length(), b))
            .collect();
        bodies.sort_by(|a, b| b.0.total_cmp(&a.0));
        for (_, body) in bodies {
            let center = body.position(self.t);
            if self.eye.radius(center, body.radius()) < 1.5 {
                continue;
            }
            let Some(edge) = silhouette(self.eye, center, body.radius()) else { continue };
            let [r, g, b, _] = color(body, 1.0);
            let k = if body == Body::Sun { 1.0 } else { 0.42 };
            self.chart.shapes.polygon(&edge, [k * r, k * g, k * b, 1.0]);
            let mut rim = edge;
            rim.extend(rim.first().copied());
            self.chart.shapes.line(&rim, 1.4 * self.scale(), |_| [r, g, b, 1.0]);
        }
    }

    fn bodies(&mut self) {
        let t = self.t;
        let s = self.scale();
        let earth = self.eye.project(Body::Earth.position(t));
        for body in Body::ALL {
            let p = body.position(t);
            let Some(px) = self.eye.project(p) else { continue };
            let size = self.eye.radius(p, body.radius());
            let others: Vec<Occluder> =
                self.occluders.iter().copied().filter(|o| (o.center - p).length() > 1.0).collect();
            if covered(self.eye.pos, p, &others) {
                continue;
            }
            let [w, h] = self.eye.window;
            let margin = size.max(30.0);
            if px[0] < -margin || px[1] < -margin || px[0] > w + margin || px[1] > h + margin {
                continue;
            }
            let near_earth = body == Body::Moon
                && earth.is_some_and(|e| (e[0] - px[0]).hypot(e[1] - px[1]) < MOON_PIXELS * s);
            if near_earth && size < DISC_PIXELS * s {
                continue;
            }
            let dot = smooth((2.0 * DISC_PIXELS * s - size) / (DISC_PIXELS * s));
            if body == Body::Sun {
                let glow = (5.0 * size).max(26.0 * s);
                let inner = color(body, (0.45 * dot) as f32);
                self.chart.shapes.glow(px, glow, inner, color(body, 0.0));
            }
            let core = match body {
                Body::Sun => 5.0,
                _ if body.is_small() => 2.0,
                _ => 3.0,
            } * s;
            if dot > 0.0 {
                let tint = color(body, dot as f32);
                self.chart.shapes.disc(px, core.max(size), tint);
                let r = core + 3.5 * s;
                // Asteroids without the ring around the dot: paler than planets.
                if !body.is_small() {
                    self.chart.shapes.ring(px, r, 1.2 * s, faded(tint, 0.6));
                    self.dots.push(Rect { min: [px[0] - r, px[1] - r], size: [2.0 * r, 2.0 * r] });
                }
            }
            let shown = size.max(core + 3.5 * s);
            let focus = Focus::Body(body);
            self.chart.targets.push(Target {
                focus,
                center: px,
                radius: (size + 3.0 * s).max(11.0 * s),
            });
            if self.style.selected == Some(focus) {
                self.brackets(px, shown + 5.0 * s);
            }
            let crowded = !matches!(body, Body::Sun | Body::Moon)
                && self.style.selected != Some(focus)
                && self.eye.project(Body::Sun.position(t)).is_some_and(|sun| {
                    // The names of asteroids give way sooner.
                    let room = if body.is_small() { 3.0 } else { 1.0 };
                    (sun[0] - px[0]).hypot(sun[1] - px[1]) < room * CROWD_PIXELS * s
                });
            let inside = (0.0..w).contains(&px[0]) && (0.0..h).contains(&px[1]);
            // Under the camera the large disc needs no name.
            if inside && !crowded && size < 0.3 * h {
                let priority = if self.style.selected == Some(focus) {
                    0
                } else {
                    match body {
                        Body::Sun => 4,
                        Body::Moon => 7,
                        Body::Mercury | Body::Venus | Body::Earth | Body::Mars => 5,
                        _ if body.is_small() => 8,
                        _ => 6,
                    }
                };
                let tint = color(body, 1.0);
                let font = 13.0 * s;
                let text = hud::body_name(body).to_string();
                let name = Name {
                    text,
                    center: px,
                    radius: shown,
                    color: tint,
                    focus: Some(focus),
                    font,
                    below: size > 30.0 * s,
                };
                self.names.push((priority, name));
            }
        }
    }

    fn brackets(&mut self, p: [f64; 2], r: f64) {
        let [x, y] = p;
        let arm = (0.45 * r).clamp(4.0, 14.0);
        for (sx, sy) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            let corner = [x + sx * r, y + sy * r];
            let points =
                [[corner[0] - sx * arm, corner[1]], corner, [corner[0], corner[1] - sy * arm]];
            self.chart.shapes.line(&points, 1.6 * self.scale(), |_| ICE);
        }
    }

    fn ship(&mut self) {
        if self.voyage.crash().is_some() {
            return;
        }
        let s = self.scale();
        let p = self.ship.pos;
        let Some(px) = self.eye.project(p) else { return };
        let [w, h] = self.eye.window;
        if !((0.0..w).contains(&px[0]) && (0.0..h).contains(&px[1])) {
            return;
        }
        let hidden = covered(self.eye.pos, p, &self.occluders);
        let alpha = if hidden { 0.35 } else { 1.0 };
        let reach = 0.02 * (p - self.eye.pos).length();
        let ahead = self.eye.project(p + self.voyage.nose() * reach);
        let along = ahead.map(|a| [a[0] - px[0], a[1] - px[1]]).unwrap_or([0.0, -1.0]);
        let length = along[0].hypot(along[1]);
        let d = if length > 1e-9 { [along[0] / length, along[1] / length] } else { [0.0, -1.0] };
        let at = |forward: f64, side: f64| {
            [px[0] + (d[0] * forward - d[1] * side) * s, px[1] + (d[1] * forward + d[0] * side) * s]
        };
        let exhaust = self.voyage.exhaust();
        if exhaust > 0.0 {
            let flame = [at(-4.0, 0.0), at(-8.0 - 16.0 * exhaust, 0.0)];
            self.chart
                .shapes
                .line(&flame, 4.0 * s, |i| faded(AMBER, if i == 0 { alpha } else { 0.1 }));
        }
        let tint = faded(SHIP, alpha);
        self.chart.shapes.ring(px, 13.0 * s, 1.0 * s, faded(tint, 0.4));
        self.chart.shapes.polygon(&[at(10.0, 0.0), at(-7.0, -6.5), at(-3.0, 0.0)], tint);
        self.chart.shapes.polygon(&[at(10.0, 0.0), at(-3.0, 0.0), at(-7.0, 6.5)], tint);
        let r = 13.0 * s;
        self.dots.push(Rect { min: [px[0] - r, px[1] - r], size: [2.0 * r, 2.0 * r] });
        self.chart.targets.push(Target { focus: Focus::Ship, center: px, radius: 14.0 * s });
        if self.style.selected == Some(Focus::Ship) {
            self.brackets(px, 17.0 * s);
        }
        let font = 13.0 * s;
        let name = Name {
            text: t!("Schiff", "Ship").into(),
            center: px,
            radius: r,
            color: tint,
            focus: Some(Focus::Ship),
            font,
            below: false,
        };
        self.names.push((0, name));
    }

    /// A station with its orbit, as soon as one is close enough to its body. Near the ship (at
    /// the start of a flight, at its end) its dot and name lie almost on the ship; the ship takes
    /// precedence.
    fn station(&mut self, site: Site) {
        let s = self.scale();
        let t = self.t;
        let harbor = self.voyage.station(site);
        let body = site.body().position(t);
        if self.eye.radius(body, harbor.radius()) < HARBOR_PIXELS * s {
            return;
        }
        let chosen = self.style.selected == Some(Focus::Station(site));
        let (width, strength) = if chosen { (1.8, 0.85) } else { (1.0, 0.45) };
        let period = TAU / harbor.mean_motion();
        let knots: Vec<f64> = (0..=ORBIT_KNOTS).map(|i| i as f64 / ORBIT_KNOTS as f64).collect();
        let at = |u: f64| body + harbor.relative(t - u * period).0;
        self.line(&knots, at, width, |_| faded(HARBOR, strength));

        let p = at(0.0);
        let Some(px) = self.eye.project(p) else { return };
        let [w, h] = self.eye.window;
        if !((0.0..w).contains(&px[0]) && (0.0..h).contains(&px[1])) {
            return;
        }
        let alpha = if covered(self.eye.pos, p, &self.occluders) { 0.35 } else { 1.0 };
        let tint = faded(HARBOR, alpha);
        let r = 4.0 * s;
        let [x, y] = px;
        let square = [[x - r, y - r], [x + r, y - r], [x + r, y + r], [x - r, y + r]];
        self.chart.shapes.polygon(&square, tint);
        self.dots.push(Rect { min: [x - r, y - r], size: [2.0 * r, 2.0 * r] });
        let apart = self
            .eye
            .project(self.ship.pos)
            .is_none_or(|ship| (ship[0] - x).hypot(ship[1] - y) >= HARBOR_APART * s);
        if apart {
            let target = Target { focus: Focus::Station(site), center: px, radius: 14.0 * s };
            self.chart.targets.push(target);
        }
        if chosen {
            self.brackets(px, 9.0 * s);
        }
        let name = Name {
            text: site.name().into(),
            center: px,
            radius: 13.0 * s,
            color: tint,
            focus: Some(Focus::Station(site)),
            font: 13.0 * s,
            below: false,
        };
        self.names.push((3, name));
    }

    /// The other ships as small arrows along their way; the chosen one with its name and a
    /// line to where it goes. A docked ship is shown only when chosen.
    fn traffic(&mut self) {
        if self.style.traffic_hidden {
            return;
        }
        let s = self.scale();
        let [w, h] = self.eye.window;
        for sail in self.voyage.sails() {
            let chosen = self.style.selected == Some(Focus::Traffic(sail.ship));
            if sail.phase == Phase::Docked && !chosen {
                continue;
            }
            if chosen {
                let there = self.voyage.station(sail.to.site).state(self.t).pos;
                let from = sail.pos;
                let knots = [0.0, 0.25, 0.5, 0.75, 1.0];
                let at = |u: f64| from + (there - from) * u;
                self.line(&knots, at, 1.0, |_| faded(OTHER, 0.6));
            }
            let Some(px) = self.eye.project(sail.pos) else { continue };
            if !((0.0..w).contains(&px[0]) && (0.0..h).contains(&px[1])) {
                continue;
            }
            let hidden = covered(self.eye.pos, sail.pos, &self.occluders);
            let tint = faded(OTHER, if hidden { 0.3 } else { 0.9 });
            // Along the velocity against the station it goes to, as the screen shows it.
            let way = sail.vel - self.voyage.station(sail.to.site).state(self.t).vel;
            let reach = 0.02 * (sail.pos - self.eye.pos).length();
            let ahead = self.eye.project(sail.pos + way.normalize() * reach);
            let along = ahead.map_or([0.0, -1.0], |a| [a[0] - px[0], a[1] - px[1]]);
            let length = along[0].hypot(along[1]);
            let d =
                if length > 1e-9 { [along[0] / length, along[1] / length] } else { [0.0, -1.0] };
            let size = if chosen { 1.3 * s } else { s };
            let at = |forward: f64, side: f64| {
                [
                    px[0] + (d[0] * forward - d[1] * side) * size,
                    px[1] + (d[1] * forward + d[0] * side) * size,
                ]
            };
            self.chart.shapes.polygon(&[at(7.0, 0.0), at(-5.0, -4.5), at(-2.0, 0.0)], tint);
            self.chart.shapes.polygon(&[at(7.0, 0.0), at(-2.0, 0.0), at(-5.0, 4.5)], tint);
            let focus = Focus::Traffic(sail.ship);
            self.chart.targets.push(Target { focus, center: px, radius: 10.0 * s });
            if chosen {
                self.brackets(px, 12.0 * s);
                let name = Name {
                    text: sail.name().into(),
                    center: px,
                    radius: 10.0 * s,
                    color: tint,
                    focus: Some(focus),
                    font: 13.0 * s,
                    below: false,
                };
                self.names.push((1, name));
            }
        }
    }

    /// Distributes the names to free places by rank.
    fn place(&mut self) {
        let mut names = std::mem::take(&mut self.names);
        names.sort_by_key(|n| n.0);
        let mut blocked = self.style.blocked.clone();
        blocked.extend(&self.dots);
        for (priority, name) in names {
            // A cell of Fira Mono is 0.6 of the font size wide.
            let size = [0.6 * name.font * name.text.chars().count() as f64 + 2.0, 1.25 * name.font];
            // Important names move further out if necessary and then get a line to their dot.
            let reaches: &[f64] = if priority <= 5 { &[0.0, 16.0, 36.0] } else { &[0.0] };
            let under = name.below.then(|| {
                // Saturn's rings reach further than the sphere.
                let reach = name.radius * if name.focus == SATURN { 1.45 } else { 1.0 };
                let [x, y] = name.center;
                let min = [x - 0.5 * size[0], y + reach + 8.0];
                let area = Rect { min, size };
                let inside = min[1] + size[1] < self.eye.window[1];
                (inside && blocked.iter().all(|b| !b.overlaps(&area))).then_some((min, 0.0))
            });
            let found = under.flatten().or_else(|| {
                reaches.iter().find_map(|&extra| {
                    let radius = (name.radius + extra * self.scale()).min(LARGE_DISC);
                    let radius = if name.radius > LARGE_DISC { name.radius } else { radius };
                    let at = place_name(name.center, radius, size, self.eye.window, &blocked)?;
                    Some((at, extra))
                })
            });
            let Some((min, extra)) = found else { continue };
            let area = Rect { min, size };
            blocked.push(area);
            if extra > 0.0 && priority <= 3 {
                let to: [f64; 2] = [0, 1].map(|i| name.center[i].clamp(min[i], min[i] + size[i]));
                let leader = [name.center, to];
                self.chart.shapes.line(&leader, 1.0, |_| faded(name.color, 0.45));
            }
            let Name { text, color, focus, font, .. } = name;
            self.chart.labels.push(Label { text, area, font, color, focus });
        }
    }
}

/// The whole map for this eye.
pub fn draw(voyage: &Voyage, eye: &Eye, style: &Style) -> Chart {
    let t = voyage.clock().time();
    let (ship, _) = voyage.render_state();
    let occluders = Body::ALL
        .into_iter()
        .map(|b| Occluder { center: b.position(t), radius: b.radius() })
        .filter(|o| eye.radius(o.center, o.radius) > 1.5)
        .collect();
    // Close to the body whose sphere holds the ship, its frame applies: otherwise its orbit around
    // the Sun would drag all lines along.
    let body = reference_body(ship.pos, ship.t);
    let frame = soi_radius(body).and_then(|soi| {
        let from_body = (eye.center - body.position(t)).length();
        let weight = smooth((3.0 * soi - eye.distance.max(from_body)) / (2.0 * soi));
        (weight > 0.0).then_some((body, weight))
    });
    let mut painter = Painter {
        voyage,
        eye,
        style,
        chart: Chart::default(),
        occluders,
        names: Vec::new(),
        dots: Vec::new(),
        t,
        ship,
        frame,
    };
    if style.plain {
        painter.discs();
    }
    painter.grid();
    painter.belt();
    painter.orbits();
    painter.prediction();
    painter.trail();
    painter.route();
    painter.conic();
    painter.bodies();
    painter.impact();
    for site in Site::ALL {
        painter.station(site);
    }
    painter.traffic();
    painter.ship();
    painter.place();
    painter.chart
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Destination, Flight, FlightConfig,
        map::{MapCam, Pose},
    };
    use sim::{
        integrator::{Tolerance, dopri5},
        time::from_date,
    };

    const WINDOW: [f64; 2] = [1280.0, 720.0];
    const MU: f64 = 3.986_004_418e14;

    fn voyage() -> Voyage {
        let config = FlightConfig {
            date: from_date(2035, 9, 10),
            g: 0.3,
            destination: Destination::usual(Body::Mars),
        };
        Voyage::new(Flight::new(config).unwrap())
    }

    fn look(voyage: &Voyage, focus: Focus, distance: f64) -> Chart {
        let t = voyage.clock().time();
        let mut cam = MapCam::new(Pose { distance, ..Pose::default() }, Some(focus));
        cam.settle(Some(match focus {
            Focus::Ship => voyage.render_state().0.pos,
            Focus::Station(site) => voyage.station(site).state(t).pos,
            Focus::Traffic(k) => voyage.sails().iter().find(|s| s.ship == k).unwrap().pos,
            Focus::Body(b) => b.position(t),
        }));
        let style = Style { scale: 1.0, selected: Some(focus), ..Style::default() };
        draw(voyage, &cam.eye(WINDOW, t), &style)
    }

    fn texts(chart: &Chart) -> Vec<&str> {
        chart.labels.iter().map(|l| l.text.as_str()).collect()
    }

    #[test]
    fn conic_matches_kepler_and_the_integrator() {
        let pos = Vec3::new(7_000e3, 1_000e3, 500e3);
        let vel = Vec3::new(-500.0, 8_200.0, 1_500.0);
        let conic = Conic::new(pos, vel, MU).unwrap();
        assert!((conic.point(conic.now) - pos).length() < 1e-3);
        // Independent check: energy and angular momentum.
        let a = 1.0 / (2.0 / pos.length() - vel.dot(vel) / MU);
        assert!((conic.radius(0.0) - a * (1.0 - conic.e)).abs() < 1e-3);
        assert!((conic.radius(PI) - a * (1.0 + conic.e)).abs() < 1e-2);
        let data = orbit::osculating(pos, vel, MU, 6_371e3);
        assert!((conic.radius(0.0) - 6_371e3 - data.periapsis).abs() < 1e-3);
        assert!((conic.radius(PI) - 6_371e3 - data.apoapsis.unwrap()).abs() < 1e-2);
        // Flown: every point lies on the ellipse.
        let pull = |_: f64, p: Vec3| p * (-MU / p.length().powi(3));
        let mut s = State { t: 0.0, pos, vel };
        for i in 1..=200 {
            s = dopri5(s, f64::from(i) * 60.0, Tolerance::default(), pull, |_| {});
            let nu = s.pos.dot(conic.y).atan2(s.pos.dot(conic.x));
            assert!((conic.point(nu) - s.pos).length() < 50.0, "{i}");
        }
        // A vertical fall has no orbit to draw.
        assert!(Conic::new(pos, pos * 1e-3, MU).is_none());
    }

    #[test]
    fn conic_ends_at_the_ground_or_after_one_turn() {
        let r = 10_000e3;
        let circular = (MU / r).sqrt();
        let pos = Vec3::new(r, 0.0, 0.0);
        let orbit = Conic::new(pos, Vec3::new(0.0, circular * 1.1, 0.0), MU).unwrap();
        assert!((orbit.end(6_371e3, 1e9) - orbit.now - TAU).abs() < 1e-9);
        let low = Conic::new(pos, Vec3::new(0.0, circular * 0.6, 0.0), MU).unwrap();
        let end = low.end(6_371e3, 1e9);
        assert!((low.radius(end) - 6_371e3).abs() < 1e-3 && end - low.now < PI);
        // Flown, the ship reaches the surface there.
        let pull = |_: f64, p: Vec3| p * (-MU / p.length().powi(3));
        let mut s = State { t: 0.0, pos, vel: Vec3::new(0.0, circular * 0.6, 0.0) };
        while s.pos.length() > 6_371e3 {
            s = dopri5(s, s.t + 1.0, Tolerance::default(), pull, |_| {});
        }
        assert!((s.pos - low.point(end)).length() < 10e3);
        let away = Conic::new(pos, Vec3::new(0.0, circular * 1.6, 0.0), MU).unwrap();
        let end = away.end(6_371e3, 5e8);
        assert!(away.e > 1.0 && (away.radius(end) - 5e8).abs() < 1.0);
    }

    #[test]
    fn grid_steps_follow_the_zoom() {
        assert_eq!(steps(1.5), (1.0, 2.0));
        assert_eq!(steps(3.0), (2.0, 5.0));
        assert_eq!(steps(700.0), (500.0, 1000.0));
        for i in 0..200 {
            let distance = 1e5 * 1.1f64.powi(i);
            let rings = rings(distance);
            let named = rings.iter().filter(|r| r.2 && r.1 > 0.3).count();
            assert!((2..=12).contains(&named), "{distance:e}: {rings:?}");
        }
        assert_eq!(ring_name(AU), "1 AE");
        assert_eq!(ring_name(0.5 * AU), "0,5 AE");
        assert_eq!(ring_name(50_000e3), "50.000 km");
        assert_eq!(ring_name(2e9), "2 Mio. km");
    }

    #[test]
    fn route_markers_follow_the_plan() {
        let voyage = voyage();
        let chart = look(&voyage, Focus::Body(Body::Sun), 3.6 * AU);
        let [(boost, _), _, (end, _)] = voyage.flight().plan.phases();
        let all = texts(&chart).join("\n");
        assert!(all.contains(&format!("Wende {}", hud::date(boost))), "{all}");
        assert!(all.contains(&format!("Ankunft {}", hud::date(end))), "{all}");
        assert!(all.contains("Mars"), "{all}");
        // Names do not overlap.
        for (i, a) in chart.labels.iter().enumerate() {
            assert!(chart.labels[i + 1..].iter().all(|b| !a.area.overlaps(&b.area)), "{a:?}");
        }
        assert!(chart.shapes.indices.len().is_multiple_of(3) && !chart.shapes.indices.is_empty());
        assert!(chart.shapes.positions.iter().flatten().all(|v| v.is_finite()));
    }

    #[test]
    fn far_out_the_crowd_around_the_sun_stays_quiet() {
        let chart = look(&voyage(), Focus::Body(Body::Sun), 60.0 * AU);
        let all = texts(&chart).join("\n");
        assert!(all.contains("Neptun") && all.contains("Sonne"), "{all}");
        assert!(!all.contains("Wende") && !all.contains("Ankunft"), "{all}");
        assert!(!all.contains("Venus"), "{all}");
    }

    #[test]
    fn the_end_of_the_orbit_data_still_draws() {
        let config = FlightConfig {
            date: from_date(2049, 12, 1),
            g: 0.3,
            destination: Destination::usual(Body::Mars),
        };
        let mut voyage = Voyage::new(Flight::new(config).unwrap());
        for _ in 0..10 {
            voyage.faster();
        }
        for _ in 0..600 {
            voyage.advance(1.0);
        }
        for distance in [1e8, 3.6 * AU, 1e13] {
            let chart = look(&voyage, Focus::Body(Body::Neptune), distance);
            assert!(chart.shapes.positions.iter().flatten().all(|v| v.is_finite()));
            assert!(!chart.shapes.indices.is_empty());
        }
    }

    #[test]
    fn the_lesson_shows_no_flight_plan() {
        let mut voyage = voyage();
        voyage.start_outage();
        let t = voyage.clock().time();
        let mut cam = MapCam::new(Pose::default(), Some(Focus::Body(Body::Sun)));
        cam.settle(Some(Vec3::ZERO));
        let style = Style { scale: 1.0, lesson: true, ..Style::default() };
        let chart = draw(&voyage, &cam.eye(WINDOW, t), &style);
        let all = texts(&chart).join("\n");
        assert!(!all.contains("Wende") && !all.contains("Ankunft"), "{all}");
    }

    #[test]
    fn a_plain_map_draws_the_bodies_itself() {
        let voyage = voyage();
        let t = voyage.clock().time();
        let mut cam =
            MapCam::new(Pose { distance: 4e7, ..Pose::default() }, Some(Focus::Body(Body::Earth)));
        cam.settle(Some(Body::Earth.position(t)));
        let eye = cam.eye(WINDOW, t);
        let edge = silhouette(&eye, Body::Earth.position(t), Body::Earth.radius()).unwrap();
        // In the middle of the picture the outline is the circle everything else reckons with.
        let r = eye.radius(Body::Earth.position(t), Body::Earth.radius());
        for p in &edge {
            assert!(((p[0] - 640.0).hypot(p[1] - 360.0) - r).abs() < 0.01 * r, "{p:?} {r}");
        }
        let normal = Style { scale: 1.0, ..Style::default() };
        let plain = Style { plain: true, ..normal.clone() };
        let (normal, plain) = (draw(&voyage, &eye, &normal), draw(&voyage, &eye, &plain));
        assert!(plain.shapes.indices.len() > normal.shapes.indices.len());
        // Names and places to click are the same.
        assert_eq!((plain.labels, plain.targets), (normal.labels, normal.targets));
        // Behind the camera or around it there is no outline.
        let behind = eye.pos - eye.forward * 1e9;
        assert_eq!(silhouette(&eye, behind, 1e6), None);
        assert_eq!(silhouette(&eye, eye.pos, 1e6), None);
    }

    #[test]
    fn clicks_find_bodies_and_names() {
        let voyage = voyage();
        let chart = look(&voyage, Focus::Body(Body::Sun), 8.0 * AU);
        for body in [Body::Sun, Body::Jupiter] {
            let target = chart.targets.iter().find(|t| t.focus == Focus::Body(body)).unwrap();
            assert_eq!(chart.hit(target.center), Some(Focus::Body(body)), "{body:?}");
            let label = chart.labels.iter().find(|l| l.focus == Some(Focus::Body(body))).unwrap();
            let middle = [0, 1].map(|i| label.area.min[i] + 0.5 * label.area.size[i]);
            assert_eq!(chart.hit(middle), Some(Focus::Body(body)), "{body:?}");
        }
        assert_eq!(chart.hit([3.0, 700.0]), None);
    }

    #[test]
    fn orbit_shows_apsides_and_impact() {
        let mut voyage = voyage();
        voyage.coast();
        // Geostationary: a circular orbit.
        let chart = look(&voyage, Focus::Body(Body::Earth), 1.5e8);
        assert_eq!(bound(&voyage), Some(Body::Earth));
        let ship = voyage.render_state().0;
        let c = Body::Earth.state(ship.t);
        assert!(Conic::new(ship.pos - c.pos, ship.vel - c.vel, Body::Earth.mu()).is_some());
        assert!(
            texts(&chart).iter().any(|t| t.starts_with("Kreisbahn 35.")),
            "{:?}",
            texts(&chart)
        );
        // Against the orbit, not the station beside the start.
        voyage.toggle_reference();
        voyage.aim(sim::Aim::Retrograde);
        for _ in 0..100 {
            voyage.advance(0.25);
        }
        voyage.set_throttle(1.0);
        while voyage.collision().is_none() {
            assert!(voyage.clock().elapsed() < 2000.0);
            voyage.advance(0.25);
            voyage.faster();
        }
        voyage.set_throttle(0.0);
        voyage.advance(0.3);
        let chart = look(&voyage, Focus::Body(Body::Earth), 1.5e8);
        let all = texts(&chart);
        // The highest point is behind the ship, the lowest in the ground.
        assert!(all.contains(&"Aufschlag hier"), "{all:?}");
        assert!(!all.iter().any(|t| t.starts_with("tief ")), "{all:?}");

        // Steeper still: the lowest point is almost at the centre, so tiny on screen. The path from
        // the ship to the ground must be visible anyway.
        voyage.set_throttle(1.0);
        let steep = |v: &Voyage| {
            let (ship, c) = (v.render_state().0, Body::Earth.state(v.clock().time()));
            Conic::new(ship.pos - c.pos, ship.vel - c.vel, Body::Earth.mu()).unwrap()
        };
        while steep(&voyage).radius(0.0) > 1.5e6 {
            assert!(voyage.clock().elapsed() < 4000.0);
            voyage.advance(0.25);
        }
        voyage.set_throttle(0.0);
        voyage.advance(0.3);
        let chart = look(&voyage, Focus::Body(Body::Earth), 1.5e8);
        let red = |c: &Color| c[0] > 0.9 && c[1] < 0.4 && c[2] < 0.5;
        let marks: Vec<_> = std::iter::zip(&chart.shapes.positions, &chart.shapes.colors)
            .filter(|(_, c)| red(c))
            .map(|(p, _)| *p)
            .collect();
        let ship = chart.targets.iter().find(|t| t.focus == Focus::Ship).unwrap().center;
        let near =
            |p: &[f32; 2]| (f64::from(p[0]) - ship[0]).hypot(f64::from(p[1]) - ship[1]) < 20.0;
        assert!(marks.iter().any(near), "no crash path at the ship");
    }

    #[test]
    fn the_depot_shows_near_mars_only() {
        let voyage = voyage();
        let depot = Focus::Station(Site::Depot2);
        let find = |chart: &Chart| chart.labels.iter().any(|l| l.focus == Some(depot));
        for far in [
            look(&voyage, Focus::Body(Body::Sun), 3.6 * AU),
            look(&voyage, Focus::Body(Body::Earth), 1.5e8),
        ] {
            assert!(!find(&far) && !far.targets.iter().any(|t| t.focus == depot));
        }
        let near = look(&voyage, Focus::Body(Body::Mars), 1e8);
        let label = near.labels.iter().find(|l| l.focus == Some(depot)).unwrap();
        assert_eq!(label.text, "Depot 2");
        let middle = [0, 1].map(|i| label.area.min[i] + 0.5 * label.area.size[i]);
        assert_eq!(near.hit(middle), Some(depot));
    }

    #[test]
    fn the_harbor_shows_near_the_earth_and_never_hides_the_ship() {
        let voyage = voyage();
        let find =
            |chart: &Chart, focus| chart.labels.iter().find(|l| l.focus == Some(focus)).cloned();
        // Far out nothing of the orbit can be seen.
        let far = look(&voyage, Focus::Body(Body::Sun), 3.6 * AU);
        let at_earth = Focus::Station(Site::Harbor1);
        assert!(find(&far, at_earth).is_none());
        for distance in [1.5e8, 3e7, 1e5] {
            let chart = look(&voyage, Focus::Ship, distance);
            let harbor = find(&chart, at_earth).unwrap();
            let ship = find(&chart, Focus::Ship).unwrap();
            assert_eq!(harbor.text, "Hafen 1");
            assert!(!harbor.area.overlaps(&ship.area), "{distance}");
            let middle = [0, 1].map(|i| harbor.area.min[i] + 0.5 * harbor.area.size[i]);
            assert_eq!(chart.hit(middle), Some(at_earth));
            let at = chart.targets.iter().find(|t| t.focus == Focus::Ship).unwrap().center;
            assert_eq!(chart.hit(at), Some(Focus::Ship), "{distance}");
        }
        // Close up the two lie apart, the dot itself can be clicked.
        let near = look(&voyage, at_earth, 1e5);
        assert!(near.targets.iter().any(|t| t.focus == at_earth));
    }
}
