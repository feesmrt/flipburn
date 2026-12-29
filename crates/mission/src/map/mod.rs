//! Die 3D-Karte ohne Engine: Kamera, Projektion, Linien, Inhalt und Texte.
//!
//! Gerechnet wird in `f64` in Weltachsen (Ekliptik) relativ zur Kamera; erst
//! fertige Bildpunkte und Szenenorte werden in `game` zu `f32`.

pub mod chart;
pub mod info;
pub mod lines;

use crate::{Focus, scene::to_scene};
use sim::{AU, Body, Quat, Vec3};
use std::f64::consts::{FRAC_PI_2, TAU};

/// Senkrechter Öffnungswinkel, wie in der Schiffsansicht.
pub const FOV_Y: f64 = 0.9;
/// Abstand der Kamera vom Fokus in m. Außen passt die Neptunbahn ins Bild.
pub const MIN_DISTANCE: f64 = 1e5;
pub const MAX_DISTANCE: f64 = 2e13;
/// Beim Öffnen: schräg von oben, das innere System bis zum Mars im Bild.
pub const DEFAULT_PITCH: f64 = 0.95;
pub const DEFAULT_DISTANCE: f64 = 3.6 * AU;
/// Knapp unter 90°, damit Norden oben eindeutig bleibt.
pub const MAX_PITCH: f64 = FRAC_PI_2 - 0.01;
const RAD_PER_PIXEL: f64 = 0.005;
const ZOOM_STEP: f64 = 1.25;
/// Dauer der weichen Fahrt zu einem neuen Fokus in s.
pub const TRAVEL_TIME: f64 = 1.0;
/// So rasch folgt der Abstand dem Mausrad, je s.
const ZOOM_RATE: f64 = 14.0;
/// Näher an eine Oberfläche kommt die Kamera nicht, in Körperradien.
const CLEARANCE: f64 = 1.05;
/// Nächster Abstand zum Mittelpunkt eines Körpers, in Radien.
const CLOSEST: f64 = 1.5;
const SUN_CLOSEST: f64 = 5.0;

/// Was von der Kamera in den Spielstand kommt.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    /// Drehung um die Hochachse; 0 heißt, x der Ekliptik zeigt nach rechts.
    pub yaw: f64,
    /// Höhe über der Ekliptik.
    pub pitch: f64,
    /// Gewünschter Abstand zum Fokus in m.
    pub distance: f64,
    /// Fokuspunkt, wenn kein Körper gewählt ist (alte Spielstände).
    pub point: Vec3,
}

impl Default for Pose {
    fn default() -> Self {
        Self { yaw: 0.0, pitch: DEFAULT_PITCH, distance: DEFAULT_DISTANCE, point: Vec3::ZERO }
    }
}

impl Pose {
    /// Aus dem Ausschnitt der alten flachen Karte: `metres_per_pixel` galt für
    /// ein 720 Pixel hohes Fenster.
    pub fn from_flat(center: Vec3, metres_per_pixel: f64) -> Self {
        let distance = metres_per_pixel * 360.0 / (0.5 * FOV_Y).tan();
        let distance = distance.clamp(MIN_DISTANCE, MAX_DISTANCE);
        Self { distance, point: center, ..Self::default() }
    }

    /// Alle Werte in ihren Grenzen.
    pub fn limited(self) -> Self {
        let finite = |x: f64, or: f64| if x.is_finite() { x } else { or };
        Self {
            yaw: finite(self.yaw, 0.0).rem_euclid(TAU),
            pitch: finite(self.pitch, DEFAULT_PITCH).clamp(-MAX_PITCH, MAX_PITCH),
            distance: finite(self.distance, DEFAULT_DISTANCE).clamp(MIN_DISTANCE, MAX_DISTANCE),
            point: self.point,
        }
    }

    /// Von der Kamera zum Fokus zurück: Richtung Fokus → Auge in Weltachsen.
    fn back(&self) -> Vec3 {
        let (sy, cy) = self.yaw.sin_cos();
        let (sp, cp) = self.pitch.sin_cos();
        // Bei Gierwinkel 0 steht die Kamera auf -y.
        Vec3::new(sy * cp, -cy * cp, sp)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Travel {
    from: Vec3,
    progress: f64,
}

/// Kamera der Karte.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MapCam {
    pub pose: Pose,
    /// `None`: fester Punkt [`Pose::point`].
    pub focus: Option<Focus>,
    /// Gezeigter Abstand; folgt `pose.distance` weich.
    shown: f64,
    travel: Option<Travel>,
    /// Zuletzt gezeigter Fokuspunkt.
    center: Vec3,
}

impl MapCam {
    pub fn new(pose: Pose, focus: Option<Focus>) -> Self {
        let mut pose = pose.limited();
        pose.distance = pose.distance.max(min_distance(focus));
        Self { pose, focus, shown: pose.distance, travel: None, center: pose.point }
    }

    /// Fährt weich zum neuen Fokus.
    pub fn set_focus(&mut self, focus: Focus) {
        if self.focus == Some(focus) {
            return;
        }
        self.travel = Some(Travel { from: self.center, progress: 0.0 });
        self.focus = Some(focus);
        self.pose.distance = self.pose.distance.max(min_distance(self.focus));
    }

    /// Mausweg in Pixeln, x nach rechts, y nach unten.
    pub fn drag(&mut self, dx: f64, dy: f64) {
        if dx.is_finite() && dy.is_finite() {
            self.pose.yaw = (self.pose.yaw - dx * RAD_PER_PIXEL).rem_euclid(TAU);
            self.pose.pitch = (self.pose.pitch + dy * RAD_PER_PIXEL).clamp(-MAX_PITCH, MAX_PITCH);
        }
    }

    /// Positive Schritte gehen näher heran.
    pub fn zoom(&mut self, steps: f64) {
        if steps.is_finite() {
            let d = self.pose.distance * ZOOM_STEP.powf(-steps);
            self.pose.distance = d.clamp(min_distance(self.focus), MAX_DISTANCE);
        }
    }

    /// Ein Bild: Fahrt und Zoom nachführen. `target` ist der Ort des Fokus in
    /// diesem Augenblick.
    pub fn advance(&mut self, dt: f64, target: Option<Vec3>) {
        let dt = if dt.is_finite() { dt.clamp(0.0, 0.25) } else { 0.0 };
        let target = target.unwrap_or(self.pose.point);
        self.center = match &mut self.travel {
            Some(travel) => {
                travel.progress += dt / TRAVEL_TIME;
                let s = smooth(travel.progress);
                travel.from + (target - travel.from) * s
            }
            None => target,
        };
        if self.travel.is_some_and(|t| t.progress >= 1.0) {
            self.travel = None;
        }
        let ratio = self.pose.distance / self.shown;
        self.shown *= ratio.powf(1.0 - (-ZOOM_RATE * dt).exp());
        if (self.shown / self.pose.distance - 1.0).abs() < 1e-4 {
            self.shown = self.pose.distance;
        }
    }

    /// Ohne Fahrt und Nachlauf; nach dem Laden und für Bilder.
    pub fn settle(&mut self, target: Option<Vec3>) {
        self.travel = None;
        self.shown = self.pose.distance;
        self.center = target.unwrap_or(self.pose.point);
    }

    /// Nichts fährt mehr.
    pub fn settled(&self) -> bool {
        self.travel.is_none() && self.shown == self.pose.distance
    }

    pub fn distance(&self) -> f64 {
        self.shown
    }

    pub fn center(&self) -> Vec3 {
        self.center
    }

    /// Das Auge in diesem Bild. Es bleibt außerhalb aller Körper.
    pub fn eye(&self, window: [f64; 2], t: f64) -> Eye {
        let mut pos = self.center + self.pose.back() * self.shown;
        for body in Body::ALL {
            let at = body.position(t);
            let off = pos - at;
            let limit = CLEARANCE * body.radius();
            if off.length() < limit {
                let out = if off.length() > 0.0 { off.normalize() } else { self.pose.back() };
                pos = at + out * limit;
            }
        }
        let forward = if (self.center - pos).length() > 0.0 {
            (self.center - pos).normalize()
        } else {
            -self.pose.back()
        };
        // Rechts bleibt waagrecht; senkrecht von oben bestimmt es der
        // Gierwinkel.
        let flat = Vec3::new(self.pose.yaw.cos(), self.pose.yaw.sin(), 0.0);
        let mut right = forward.cross(Vec3::Z);
        right = if right.length() > 1e-6 { right.normalize() } else { flat };
        let up = right.cross(forward);
        let height = window[1].max(1.0);
        Eye {
            pos,
            center: self.center,
            distance: self.shown,
            right,
            up,
            forward,
            focal: 0.5 * height / (0.5 * FOV_Y).tan(),
            near: 1e-3 * self.shown,
            window,
        }
    }
}

/// Kleinster Abstand der Kamera zum Fokus.
pub fn min_distance(focus: Option<Focus>) -> f64 {
    match focus {
        // Näher an der Sonne wäre das Bild nur noch weiß.
        Some(Focus::Body(Body::Sun)) => SUN_CLOSEST * Body::Sun.radius(),
        Some(Focus::Body(body)) => (CLOSEST * body.radius()).max(MIN_DISTANCE),
        Some(Focus::Ship | Focus::Station) => MIN_DISTANCE,
        None => 1e7,
    }
}

/// S-Kurve von 0 nach 1.
pub fn smooth(x: f64) -> f64 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// Lochkamera: Bildpunkte mit Ursprung links oben, y nach unten.
#[derive(Clone, Copy, Debug)]
pub struct Eye {
    pub pos: Vec3,
    pub center: Vec3,
    /// Abstand zum Fokus in m.
    pub distance: f64,
    pub right: Vec3,
    pub up: Vec3,
    pub forward: Vec3,
    /// Brennweite in Pixeln.
    pub focal: f64,
    /// Näher wird nichts gezeichnet, in m.
    pub near: f64,
    pub window: [f64; 2],
}

impl Eye {
    /// Kamerakoordinaten: x rechts, y oben, z nach vorn.
    pub fn view(&self, p: Vec3) -> Vec3 {
        let d = p - self.pos;
        Vec3::new(d.dot(self.right), d.dot(self.up), d.dot(self.forward))
    }

    /// Nur für `v.z > 0`.
    pub fn screen(&self, v: Vec3) -> [f64; 2] {
        let k = self.focal / v.z;
        [0.5 * self.window[0] + v.x * k, 0.5 * self.window[1] - v.y * k]
    }

    pub fn project(&self, p: Vec3) -> Option<[f64; 2]> {
        let v = self.view(p);
        (v.z > self.near).then(|| self.screen(v))
    }

    /// Bildradius einer Kugel in Pixeln, so wie sie in der Bildmitte erschiene.
    pub fn radius(&self, center: Vec3, radius: f64) -> f64 {
        let d = (center - self.pos).length();
        if d <= radius {
            return self.window[0].max(self.window[1]);
        }
        self.focal * radius / (d * d - radius * radius).sqrt()
    }

    /// Drehung der Kamera in der Szene (Y nach oben, Blick entlang -Z).
    pub fn rotation(&self) -> Quat {
        let x = to_scene(self.right);
        let y = to_scene(self.up);
        let z = -to_scene(self.forward);
        from_axes(x, y, z)
    }
}

/// Drehung, die die Achsen X, Y, Z auf die rechtshändige Basis `x`, `y`, `z`
/// abbildet.
fn from_axes(x: Vec3, y: Vec3, z: Vec3) -> Quat {
    let trace = x.x + y.y + z.z;
    if trace > 0.0 {
        let s = 2.0 * (trace + 1.0).sqrt();
        Quat { w: 0.25 * s, x: (y.z - z.y) / s, y: (z.x - x.z) / s, z: (x.y - y.x) / s }
    } else if x.x > y.y && x.x > z.z {
        let s = 2.0 * (1.0 + x.x - y.y - z.z).sqrt();
        Quat { w: (y.z - z.y) / s, x: 0.25 * s, y: (y.x + x.y) / s, z: (z.x + x.z) / s }
    } else if y.y > z.z {
        let s = 2.0 * (1.0 + y.y - x.x - z.z).sqrt();
        Quat { w: (z.x - x.z) / s, x: (y.x + x.y) / s, y: 0.25 * s, z: (z.y + y.z) / s }
    } else {
        let s = 2.0 * (1.0 + z.z - x.x - y.y).sqrt();
        Quat { w: (x.y - y.x) / s, x: (z.x + x.z) / s, y: (z.y + y.z) / s, z: 0.25 * s }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim::time::from_date;

    const WINDOW: [f64; 2] = [1280.0, 720.0];

    fn cam(yaw: f64, pitch: f64, distance: f64) -> MapCam {
        MapCam::new(Pose { yaw, pitch, distance, point: Vec3::ZERO }, None)
    }

    #[test]
    fn north_stays_up_and_the_focus_in_the_middle() {
        let t = from_date(2035, 9, 10);
        for (yaw, pitch) in [(0.0, 0.95), (2.0, 0.1), (4.0, -0.8), (1.0, MAX_PITCH)] {
            let eye = cam(yaw, pitch, 1e12).eye(WINDOW, t);
            let px = eye.project(Vec3::ZERO).unwrap();
            assert!((px[0] - 640.0).hypot(px[1] - 360.0) < 1e-6, "{px:?}");
            assert!(eye.right.z.abs() < 1e-12 && eye.up.z > 0.0, "{yaw} {pitch}");
            for v in [eye.right, eye.up, eye.forward] {
                assert!((v.length() - 1.0).abs() < 1e-12);
            }
            assert!(eye.right.dot(eye.up).abs() < 1e-12);
            assert!(((eye.pos.z / 1e12) - pitch.sin()).abs() < 1e-12);
        }
        // Gierwinkel 0: x nach rechts, y nach oben, wie auf der alten Karte.
        let eye = cam(0.0, 0.95, 1e12).eye(WINDOW, t);
        let px = |p| eye.project(p).unwrap();
        assert!(px(Vec3::new(1e11, 0.0, 0.0))[0] > 640.0);
        assert!(px(Vec3::new(0.0, 1e11, 0.0))[1] < 360.0);
    }

    #[test]
    fn projection_matches_a_pinhole_camera() {
        let t = from_date(2035, 9, 10);
        let eye = cam(0.0, 0.0, 1e12).eye(WINDOW, t);
        // Von der Seite: z oben. Halbe Höhe entspricht tan(FOV/2) * Abstand.
        let edge = Vec3::new(0.0, 0.0, 1e12 * (0.45_f64).tan());
        let px = eye.project(edge).unwrap();
        assert!((px[0] - 640.0).abs() < 1e-9 && px[1].abs() < 1e-9, "{px:?}");
        assert!(eye.project(eye.pos - eye.forward * 1e9).is_none());
        // Kein Zittern: nah am Planeten in Neptunentfernung.
        let neptune = Body::Neptune.position(t);
        let mut near = MapCam::new(Pose { distance: 1e8, point: neptune, ..Pose::default() }, None);
        near.settle(None);
        let eye = near.eye(WINDOW, t);
        let side = eye.project(neptune + eye.right * 1000.0).unwrap();
        assert!((side[0] - 640.0 - eye.focal * 1e-5).abs() < 1e-6, "{side:?}");
    }

    #[test]
    fn rotation_matches_the_basis() {
        for (yaw, pitch) in [(0.0, 0.95), (3.0, -1.2), (1.6, 0.0), (5.5, MAX_PITCH)] {
            let eye = cam(yaw, pitch, 1e9).eye(WINDOW, 0.0);
            let q = eye.rotation();
            let x = q.rotate(Vec3::new(1.0, 0.0, 0.0));
            let z = q.rotate(Vec3::new(0.0, 0.0, -1.0));
            assert!((x - to_scene(eye.right)).length() < 1e-9, "{yaw} {pitch}");
            assert!((z - to_scene(eye.forward)).length() < 1e-9, "{yaw} {pitch}");
        }
    }

    #[test]
    fn zoom_drag_and_travel() {
        let mut map = cam(0.0, DEFAULT_PITCH, 1e12);
        map.zoom(1e9);
        assert_eq!(map.pose.distance, min_distance(None));
        map.zoom(-1e9);
        assert_eq!(map.pose.distance, MAX_DISTANCE);
        map.drag(0.0, 1e9);
        assert_eq!(map.pose.pitch, MAX_PITCH);
        map.drag(f64::NAN, 0.0);
        assert!(map.pose.yaw.is_finite());

        let mut map = cam(0.0, 1.0, 1e12);
        let goal = Vec3::new(1e11, 0.0, 0.0);
        map.set_focus(Focus::Body(Body::Mars));
        let mut last = 0.0;
        for _ in 0..20 {
            map.advance(0.05, Some(goal));
            assert!(map.center().x >= last);
            last = map.center().x;
        }
        map.advance(0.05, Some(goal));
        assert_eq!(map.center(), goal);
        assert!(map.settled());
        // Der Abstand folgt dem Mausrad weich und kommt an.
        map.zoom(4.0);
        map.advance(0.05, Some(goal));
        assert!(map.distance() < 1e12 && map.distance() > map.pose.distance);
        for _ in 0..40 {
            map.advance(0.05, Some(goal));
        }
        assert_eq!(map.distance(), map.pose.distance);
        // Nie näher als anderthalb Radien.
        map.zoom(1e9);
        assert_eq!(map.pose.distance, 1.5 * Body::Mars.radius());
    }

    #[test]
    fn the_eye_stays_outside_bodies() {
        let t = from_date(2035, 9, 10);
        let earth = Body::Earth.position(t);
        let near = earth + Vec3::new(0.0, -Body::Earth.radius() * 1.1, 0.0);
        let mut map =
            MapCam::new(Pose { distance: 1e6, pitch: 0.0, point: near, ..Pose::default() }, None);
        // Ohne Abstand nach außen läge das Auge hier in der Erde.
        map.pose.yaw = std::f64::consts::PI;
        map.settle(None);
        let eye = map.eye(WINDOW, t);
        assert!((eye.pos - earth).length() >= 1.049 * Body::Earth.radius());
    }

    #[test]
    fn old_flat_views_convert() {
        let pose = Pose::from_flat(Vec3::new(1.0, 2.0, 3.0), 1.7 * AU / 360.0);
        assert!((pose.distance * (0.45_f64).tan() - 1.7 * AU).abs() < 1.0);
        assert_eq!(pose.point, Vec3::new(1.0, 2.0, 3.0));
        assert_eq!(Pose::from_flat(Vec3::ZERO, 1e99).distance, MAX_DISTANCE);
    }
}
