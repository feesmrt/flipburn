//! The 3D map without the engine: camera, projection, lines, content and texts. [`MapCam`] orbits a
//! focus point, [`Eye`] is the pinhole camera of one frame, [`chart`] turns a voyage into triangles
//! and labels, [`lines`] traces curves, [`info`] writes the panels.
//!
//! All computation is in `f64` in world axes (heliocentric ecliptic J2000, metres, z = ecliptic
//! north), relative to the camera; only finished pixels and scene positions become `f32` in `game`.
//! Screen coordinates are pixels with the origin top left and y down.

pub mod chart;
pub mod info;
pub mod lines;

use crate::{Focus, scene::to_scene};
use sim::{AU, Body, Quat, Vec3};
use std::f64::consts::{FRAC_PI_2, TAU};

/// Vertical field of view in radians, as in the ship view.
pub const FOV_Y: f64 = 0.9;
/// Smallest and largest distance of the camera from the focus in m. At the far end the orbit of
/// Neptune fits into the picture.
pub const MIN_DISTANCE: f64 = 1e5;
/// Largest distance of the camera from the focus in m.
pub const MAX_DISTANCE: f64 = 2e13;
/// When opening: the pitch in radians, obliquely from above, with the inner system out to Mars in
/// the picture.
pub const DEFAULT_PITCH: f64 = 0.95;
/// When opening: the distance from the focus in m.
pub const DEFAULT_DISTANCE: f64 = 3.6 * AU;
/// Just below 90°, so that north stays unambiguously up.
pub const MAX_PITCH: f64 = FRAC_PI_2 - 0.01;
const RAD_PER_PIXEL: f64 = 0.005;
const ZOOM_STEP: f64 = 1.25;
/// Duration of the smooth travel to a new focus in s.
pub const TRAVEL_TIME: f64 = 1.0;
/// How quickly the distance follows the mouse wheel, per second.
const ZOOM_RATE: f64 = 14.0;
/// The camera comes no closer to a surface than this, in body radii.
const CLEARANCE: f64 = 1.05;
/// Smallest distance from the centre of a body, in radii.
const CLOSEST: f64 = 1.5;
const SUN_CLOSEST: f64 = 5.0;

/// What of the camera goes into the save.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    /// Rotation about the vertical axis in radians; 0 means the x axis of the ecliptic points to
    /// the right.
    pub yaw: f64,
    /// Height above the ecliptic in radians.
    pub pitch: f64,
    /// Wanted distance from the focus in m.
    pub distance: f64,
    /// Focus point when nothing is chosen (old saves).
    pub point: Vec3,
}

impl Default for Pose {
    fn default() -> Self {
        Self { yaw: 0.0, pitch: DEFAULT_PITCH, distance: DEFAULT_DISTANCE, point: Vec3::ZERO }
    }
}

impl Pose {
    /// From the view of the old flat map: `metres_per_pixel` applied to a window 720 pixels high.
    pub fn from_flat(center: Vec3, metres_per_pixel: f64) -> Self {
        let distance = metres_per_pixel * 360.0 / (0.5 * FOV_Y).tan();
        let distance = distance.clamp(MIN_DISTANCE, MAX_DISTANCE);
        Self { distance, point: center, ..Self::default() }
    }

    /// All values within their limits.
    pub fn limited(self) -> Self {
        let finite = |x: f64, or: f64| if x.is_finite() { x } else { or };
        Self {
            yaw: finite(self.yaw, 0.0).rem_euclid(TAU),
            pitch: finite(self.pitch, DEFAULT_PITCH).clamp(-MAX_PITCH, MAX_PITCH),
            distance: finite(self.distance, DEFAULT_DISTANCE).clamp(MIN_DISTANCE, MAX_DISTANCE),
            point: self.point,
        }
    }

    /// From the camera back: direction focus → eye in world axes.
    fn back(&self) -> Vec3 {
        let (sy, cy) = self.yaw.sin_cos();
        let (sp, cp) = self.pitch.sin_cos();
        // At yaw 0 the camera stands on -y.
        Vec3::new(sy * cp, -cy * cp, sp)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Travel {
    from: Vec3,
    progress: f64,
}

/// Camera of the map.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MapCam {
    /// Where the user left the camera; this is what gets saved.
    pub pose: Pose,
    /// `None`: fixed point [`Pose::point`].
    pub focus: Option<Focus>,
    /// Distance shown; follows `pose.distance` smoothly.
    shown: f64,
    travel: Option<Travel>,
    /// Focus point shown last.
    center: Vec3,
    /// The map was shown in the last frame.
    open: bool,
}

impl MapCam {
    /// A camera that is at rest at `pose`.
    pub fn new(pose: Pose, focus: Option<Focus>) -> Self {
        let mut pose = pose.limited();
        pose.distance = pose.distance.max(min_distance(focus));
        Self { pose, focus, shown: pose.distance, travel: None, center: pose.point, open: false }
    }

    /// Every frame: whether the map is `shown`, and where the own ship is. Whenever the map is
    /// opened its focus is the ship, there at once; angles and distance stay. Until it is closed
    /// another focus can be chosen.
    pub fn watch(&mut self, shown: bool, ship: Vec3) {
        if shown && !self.open {
            self.focus = Some(Focus::Ship);
            self.pose.distance = self.pose.distance.max(min_distance(self.focus));
            self.settle(Some(ship));
        }
        self.open = shown;
    }

    /// The map counts as open already, so that the focus stays as it is: for pictures that name
    /// their own.
    pub fn keep_focus(&mut self) {
        self.open = true;
    }

    /// Travels smoothly to the new focus.
    pub fn set_focus(&mut self, focus: Focus) {
        if self.focus == Some(focus) {
            return;
        }
        self.travel = Some(Travel { from: self.center, progress: 0.0 });
        self.focus = Some(focus);
        self.pose.distance = self.pose.distance.max(min_distance(self.focus));
    }

    /// Mouse movement in pixels, x to the right, y down.
    pub fn drag(&mut self, dx: f64, dy: f64) {
        if dx.is_finite() && dy.is_finite() {
            self.pose.yaw = (self.pose.yaw - dx * RAD_PER_PIXEL).rem_euclid(TAU);
            self.pose.pitch = (self.pose.pitch + dy * RAD_PER_PIXEL).clamp(-MAX_PITCH, MAX_PITCH);
        }
    }

    /// Positive steps move closer.
    pub fn zoom(&mut self, steps: f64) {
        if steps.is_finite() {
            let d = self.pose.distance * ZOOM_STEP.powf(-steps);
            self.pose.distance = d.clamp(min_distance(self.focus), MAX_DISTANCE);
        }
    }

    /// One frame: advance travel and zoom. `target` is the position of the focus at this moment.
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

    /// Without travel and lag; after loading and for still pictures.
    pub fn settle(&mut self, target: Option<Vec3>) {
        self.travel = None;
        self.shown = self.pose.distance;
        self.center = target.unwrap_or(self.pose.point);
    }

    /// Nothing is moving any more.
    pub fn settled(&self) -> bool {
        self.travel.is_none() && self.shown == self.pose.distance
    }

    /// The distance shown in this frame in m.
    pub fn distance(&self) -> f64 {
        self.shown
    }

    /// The focus point shown in this frame, in world axes.
    pub fn center(&self) -> Vec3 {
        self.center
    }

    /// The eye of this frame. It stays outside all bodies.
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
        // Right stays level; looking straight down, the yaw decides it.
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

/// Smallest distance of the camera from the focus.
pub fn min_distance(focus: Option<Focus>) -> f64 {
    match focus {
        // Any closer to the Sun the picture would be nothing but white.
        Some(Focus::Body(Body::Sun)) => SUN_CLOSEST * Body::Sun.radius(),
        Some(Focus::Body(body)) => (CLOSEST * body.radius()).max(MIN_DISTANCE),
        Some(Focus::Ship | Focus::Station(_) | Focus::Traffic(_)) => MIN_DISTANCE,
        None => 1e7,
    }
}

/// S curve from 0 to 1.
pub fn smooth(x: f64) -> f64 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// Pinhole camera: pixels with the origin top left, y down.
#[derive(Clone, Copy, Debug)]
pub struct Eye {
    /// Position of the camera in world axes.
    pub pos: Vec3,
    /// The focus point it looks at.
    pub center: Vec3,
    /// Distance from the focus in m.
    pub distance: f64,
    /// Unit vector to the right in the picture, in world axes.
    pub right: Vec3,
    /// Unit vector up in the picture.
    pub up: Vec3,
    /// Unit vector of the line of sight.
    pub forward: Vec3,
    /// Focal length in pixels.
    pub focal: f64,
    /// Nothing nearer is drawn, in m.
    pub near: f64,
    /// Window size in pixels.
    pub window: [f64; 2],
}

impl Eye {
    /// Camera coordinates: x right, y up, z forward.
    pub fn view(&self, p: Vec3) -> Vec3 {
        let d = p - self.pos;
        Vec3::new(d.dot(self.right), d.dot(self.up), d.dot(self.forward))
    }

    /// Only for `v.z > 0`.
    pub fn screen(&self, v: Vec3) -> [f64; 2] {
        let k = self.focal / v.z;
        [0.5 * self.window[0] + v.x * k, 0.5 * self.window[1] - v.y * k]
    }

    /// The pixel of a world position; `None` if it is nearer than [`Eye::near`] or behind.
    pub fn project(&self, p: Vec3) -> Option<[f64; 2]> {
        let v = self.view(p);
        (v.z > self.near).then(|| self.screen(v))
    }

    /// Radius on screen of a sphere in pixels, as it would appear in the middle of the picture.
    pub fn radius(&self, center: Vec3, radius: f64) -> f64 {
        let d = (center - self.pos).length();
        if d <= radius {
            return self.window[0].max(self.window[1]);
        }
        self.focal * radius / (d * d - radius * radius).sqrt()
    }

    /// Rotation of the camera in the scene (Y up, looking along -Z).
    pub fn rotation(&self) -> Quat {
        let x = to_scene(self.right);
        let y = to_scene(self.up);
        let z = -to_scene(self.forward);
        from_axes(x, y, z)
    }
}

/// The rotation that maps the axes X, Y, Z onto the right-handed basis `x`, `y`, `z`.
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
        // Yaw 0: x to the right, y up, as on the old map.
        let eye = cam(0.0, 0.95, 1e12).eye(WINDOW, t);
        let px = |p| eye.project(p).unwrap();
        assert!(px(Vec3::new(1e11, 0.0, 0.0))[0] > 640.0);
        assert!(px(Vec3::new(0.0, 1e11, 0.0))[1] < 360.0);
    }

    #[test]
    fn projection_matches_a_pinhole_camera() {
        let t = from_date(2035, 9, 10);
        let eye = cam(0.0, 0.0, 1e12).eye(WINDOW, t);
        // From the side: z up. Half the height corresponds to tan(FOV/2) * distance.
        let edge = Vec3::new(0.0, 0.0, 1e12 * (0.45_f64).tan());
        let px = eye.project(edge).unwrap();
        assert!((px[0] - 640.0).abs() < 1e-9 && px[1].abs() < 1e-9, "{px:?}");
        assert!(eye.project(eye.pos - eye.forward * 1e9).is_none());
        // No jitter: close to a planet at the distance of Neptune.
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
    fn opening_the_map_focuses_the_ship_at_once() {
        let ship = Vec3::new(1e11, 2e10, 0.0);
        let mars = Focus::Body(Body::Mars);
        let mut map = cam(1.0, 0.5, 4e9);
        map.watch(false, ship);
        assert_eq!((map.focus, map.center()), (None, Vec3::ZERO));
        map.watch(true, ship);
        assert_eq!((map.focus, map.center()), (Some(Focus::Ship), ship));
        assert!(map.settled(), "no travel");
        assert_eq!((map.pose.yaw, map.pose.pitch, map.distance()), (1.0, 0.5, 4e9));
        // While it stays open another focus holds.
        map.set_focus(mars);
        map.watch(true, ship);
        assert_eq!(map.focus, Some(mars));
        // Closed and opened again: the ship, even half way to Mars.
        map.watch(false, ship);
        map.watch(true, ship);
        assert_eq!(map.focus, Some(Focus::Ship));
        assert!(map.settled());
        // The closest zoom at the ship still works, also after the Sun held the camera far out.
        map.zoom(1e9);
        assert_eq!(map.pose.distance, MIN_DISTANCE);
        // A picture keeps the focus it names.
        let mut map = MapCam::new(Pose::default(), Some(mars));
        map.keep_focus();
        map.watch(true, ship);
        assert_eq!(map.focus, Some(mars));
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
        // The distance follows the mouse wheel smoothly and arrives.
        map.zoom(4.0);
        map.advance(0.05, Some(goal));
        assert!(map.distance() < 1e12 && map.distance() > map.pose.distance);
        for _ in 0..40 {
            map.advance(0.05, Some(goal));
        }
        assert_eq!(map.distance(), map.pose.distance);
        // Never closer than one and a half radii.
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
        // Without pushing it outwards, the eye would be inside the Earth here.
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
