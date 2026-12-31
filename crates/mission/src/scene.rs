//! Maths of the 3D ship view: the change of axes from the ecliptic to the scene, the cameras,
//! shadow cascades, the compression of distances, the invented stars, direction markers and
//! sunlight.
//!
//! The scene is right-handed with Y up (ecliptic north), the camera looks along its -Z axis, 1 unit
//! = 1 m, and the ship is always at the origin. Everything is computed in `f64`, only the engine
//! converts to `f32`. In the scene the ship model has its nose on +X, up on +Y and starboard on +Z,
//! so `quat_to_scene(attitude)` is directly its rotation; in the body frame of `sim` the nose is +X
//! and up is +Z. Screen positions are normalised device coordinates (x right, y up, -1 to 1).

use crate::fleet::design;
use crate::galaxy::{self, Frame};
use sim::{AU, Aim, Body, Quat, ShipId, State, Vec3};
use std::f64::consts::{FRAC_PI_2, PI, TAU};

/// Ecliptic -> scene: (x, y, z) -> (x, z, -y).
pub fn to_scene(v: Vec3) -> Vec3 {
    Vec3::new(v.x, v.z, -v.y)
}

/// Scene -> ecliptic, the inverse of [`to_scene`].
pub fn from_scene(v: Vec3) -> Vec3 {
    Vec3::new(v.x, -v.z, v.y)
}

/// The same rotation in scene axes: `quat_to_scene(q).rotate(to_scene(v))` is
/// `to_scene(q.rotate(v))`.
pub fn quat_to_scene(q: Quat) -> Quat {
    let a = to_scene(Vec3::new(q.x, q.y, q.z));
    Quat { w: q.w, x: a.x, y: a.y, z: a.z }
}

/// The inverse of [`quat_to_scene`].
pub fn quat_from_scene(q: Quat) -> Quat {
    let a = from_scene(Vec3::new(q.x, q.y, q.z));
    Quat { w: q.w, x: a.x, y: a.y, z: a.z }
}

/// Smallest camera distance in m for the Kestrel; see [`crate::fleet::Cameras`].
pub const MIN_DISTANCE: f64 = 60.0;
/// Largest camera distance in m.
pub const MAX_DISTANCE: f64 = 20e3;
/// Just below 90°, so that "up" stays unambiguous.
pub const MAX_PITCH: f64 = FRAC_PI_2 - 0.01;
const RAD_PER_PIXEL: f64 = 0.005;
const ZOOM_STEP: f64 = 1.2;

/// The eye of the hatch camera is this far outside the hatch, in m; less right in front of a port
/// ([`crate::docking::view::hatch_eye`]).
pub const HATCH_EYE: f64 = 0.5;

/// Angle between the Sun and the first view about the vertical axis.
const SUNLIT_YAW: f64 = -0.9;

/// Circles the ship in the inertial frame, north stays up. The attitude of the ship does not
/// matter.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OrbitCamera {
    /// Angle about the vertical axis in radians; 0 means the camera is on +Z of the scene.
    pub yaw: f64,
    /// Elevation above the ecliptic in radians.
    pub pitch: f64,
    /// Distance to the ship in m.
    pub distance: f64,
}

impl Default for OrbitCamera {
    fn default() -> Self {
        Self { yaw: 0.6, pitch: 0.35, distance: 300.0 }
    }
}

impl OrbitCamera {
    /// The first view, on the sunlit side of the ship and at an angle to the light, so that shadows
    /// show the shape. `sun` points from the ship to the Sun (scene).
    pub fn sunlit(sun: Vec3) -> Self {
        let yaw = (sun.x.atan2(sun.z) + SUNLIT_YAW).rem_euclid(TAU);
        Self { yaw, ..Self::default() }
    }

    /// Mouse movement in pixels, x to the right, y down. The ship seems to turn with the mouse, as
    /// if one had hold of it.
    pub fn drag(&mut self, dx_px: f64, dy_px: f64) {
        if dx_px.is_finite() && dy_px.is_finite() {
            self.yaw = (self.yaw - dx_px * RAD_PER_PIXEL).rem_euclid(TAU);
            self.pitch = (self.pitch + dy_px * RAD_PER_PIXEL).clamp(-MAX_PITCH, MAX_PITCH);
        }
    }

    /// Positive steps move closer, at most to `closest` m
    /// ([`crate::fleet::Cameras::min_distance`]).
    pub fn zoom(&mut self, steps: f64, closest: f64) {
        if steps.is_finite() {
            let d = self.distance * ZOOM_STEP.powf(-steps);
            self.distance = d.clamp(closest, MAX_DISTANCE);
        }
    }

    /// Places the camera so that it stands in direction `toward` (from the ship, scene axes).
    pub fn look_from(&mut self, toward: Vec3) {
        let d = toward.normalize();
        self.yaw = d.x.atan2(d.z).rem_euclid(TAU);
        self.pitch = d.y.asin().clamp(-MAX_PITCH, MAX_PITCH);
    }

    /// Position of the camera in the scene, m.
    pub fn eye(&self) -> Vec3 {
        self.rotation().rotate(Vec3::new(0.0, 0.0, self.distance))
    }

    /// Rotation of the camera: it takes -Z to the direction of view.
    pub fn rotation(&self) -> Quat {
        let yaw = Quat::from_axis_angle(Vec3::new(0.0, 1.0, 0.0), self.yaw);
        yaw * Quat::from_axis_angle(Vec3::new(1.0, 0.0, 0.0), -self.pitch)
    }
}

/// Time the camera takes to swing to the docking view and back, in s of real time.
pub const SWING_TIME: f64 = 0.8;

/// Where the camera of the docking view starts: to the side of the hatch axis, raised, in m.
pub const DOCK_VIEW: OrbitCamera =
    OrbitCamera { yaw: 28.0 * PI / 180.0, pitch: 38.0 * PI / 180.0, distance: 150.0 };

/// Turns the view -Z of a camera in the frame of the ship model onto the hatch axis -Y of the
/// body frame, which is +Z of the scene; up stays +Y.
fn out_of_hatch() -> Quat {
    Quat::from_axis_angle(Vec3::new(0.0, 1.0, 0.0), PI)
}

/// The camera `orbit` circling the ship in the frame of the ship: at yaw and pitch 0 it looks at
/// the ship along the hatch axis, so that the nose is on the left and +Z of the ship is up.
pub fn ship_orbit_pose(orbit: &OrbitCamera, ship_attitude: Quat) -> (Vec3, Quat) {
    let frame = quat_to_scene(ship_attitude) * out_of_hatch();
    (frame.rotate(orbit.eye()), frame * orbit.rotation())
}

/// Between two rotations on the shortest way, `share` from 0 to 1.
pub(crate) fn slerp(a: Quat, b: Quat, share: f64) -> Quat {
    let turn = b * a.inverse();
    let sign = if turn.w < 0.0 { -1.0 } else { 1.0 };
    let axis = Vec3::new(turn.x, turn.y, turn.z) * sign;
    let sine = axis.length();
    if sine < 1e-12 {
        return a;
    }
    let angle = 2.0 * sine.atan2(turn.w * sign);
    Quat::from_axis_angle(axis * (1.0 / sine), angle * share) * a
}

/// Between two camera poses that look at the ship, `share` from 0 to 1. The camera turns around
/// the ship and its distance changes evenly, so it keeps looking at the ship and never passes
/// through it.
pub fn blend(from: (Vec3, Quat), to: (Vec3, Quat), share: f64) -> (Vec3, Quat) {
    if share <= 0.0 {
        return from;
    }
    if share >= 1.0 {
        return to;
    }
    let (a, b) = (from.0.length(), to.0.length());
    let distance = a * (b / a.max(1e-9)).powf(share);
    let rotation = slerp(from.1, to.1, share);
    (rotation.rotate(Vec3::new(0.0, 0.0, distance)), rotation)
}

/// The outside camera of docking mode, which hangs on the frame of the ship, and the swing between
/// it and the free [`OrbitCamera`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DockCamera {
    /// Mouse drag and wheel move this one in docking mode, relative to the ship.
    pub orbit: OrbitCamera,
    /// Docking mode as last seen; `None` before the first frame.
    on: Option<bool>,
    /// 0 free camera, 1 docking view.
    progress: f64,
    /// Distance at which the docking view starts, m ([`crate::fleet::Cameras::dock_distance`]).
    pub start: f64,
}

impl Default for DockCamera {
    fn default() -> Self {
        Self { orbit: DOCK_VIEW, on: None, progress: 0.0, start: DOCK_VIEW.distance }
    }
}

impl DockCamera {
    /// Once per frame: `on` in docking mode, `real_dt` in s. The first call and `jump` go there at
    /// once. Each entry into the mode starts from [`DOCK_VIEW`].
    pub fn step(&mut self, on: bool, jump: bool, real_dt: f64) {
        let end = f64::from(u8::from(on));
        if on && self.on != Some(true) && self.progress == 0.0 {
            self.orbit = OrbitCamera { distance: self.start, ..DOCK_VIEW };
        }
        if jump || self.on.is_none() {
            self.progress = end;
        } else if real_dt > 0.0 && real_dt.is_finite() {
            let step = real_dt / SWING_TIME;
            self.progress =
                if on { (self.progress + step).min(1.0) } else { (self.progress - step).max(0.0) };
        }
        self.on = Some(on);
    }

    /// Whether drag and wheel belong to [`DockCamera::orbit`].
    pub fn active(&self) -> bool {
        self.on == Some(true)
    }

    /// The pose of this frame from the pose `free` of the free camera.
    pub fn pose(&self, free: (Vec3, Quat), ship_attitude: Quat) -> (Vec3, Quat) {
        if self.progress <= 0.0 {
            return free;
        }
        // Starts and ends gently.
        let share = self.progress * self.progress * (3.0 - 2.0 * self.progress);
        blend(free, ship_orbit_pose(&self.orbit, ship_attitude), share)
    }
}

/// Which camera looks at the ship.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CameraMode {
    /// Outside, circling the ship ([`OrbitCamera`]).
    #[default]
    Orbit,
    /// In the pilot's seat ([`crate::fleet::Cameras::cockpit`]), looking along the nose.
    Cockpit,
    /// Just outside the hatch, looking out of it: nose to the left, +Z of the ship up, as in the
    /// docking display. Only while docking ([`crate::docking::view`]).
    Hatch,
}

impl CameraMode {
    /// Position and rotation of the camera in the scene. `ship_attitude` is the attitude from `sim`
    /// (body -> ecliptic).
    pub fn pose(self, id: ShipId, orbit: &OrbitCamera, ship_attitude: Quat) -> (Vec3, Quat) {
        match self {
            Self::Orbit => (orbit.eye(), orbit.rotation()),
            Self::Cockpit => {
                // Turns the view -Z onto the nose +X, up stays +Y.
                let ahead = Quat::from_axis_angle(Vec3::new(0.0, 1.0, 0.0), -FRAC_PI_2);
                let ship = quat_to_scene(ship_attitude);
                (ship.rotate(to_scene(design(id).cameras.cockpit)), ship * ahead)
            }
            Self::Hatch => hatch_pose(id, ship_attitude, HATCH_EYE),
        }
    }
}

/// Position and rotation of the hatch camera with the eye `out` m outside the hatch of the ship.
pub fn hatch_pose(id: ShipId, ship_attitude: Quat, out: f64) -> (Vec3, Quat) {
    let turned = out_of_hatch();
    let ship = quat_to_scene(ship_attitude);
    let hatch = id.spec().hatch;
    let eye = hatch.position + hatch.axis * out;
    (ship.rotate(to_scene(eye)), ship * turned)
}

/// No corner of the Kestrel lies further from the origin; see [`crate::fleet::Design::radius`].
pub const SHIP_RADIUS: f64 = 58.0;
/// Further away the ship is too small for shadows on it to matter.
const SHADOW_LIMIT: f64 = 3e3;

/// Depth range (near, far) in front of the camera that the shadow map has to cover: tight around
/// the ship of this radius. `None`: no shadows.
pub fn shadow_range(distance: f64, radius: f64) -> Option<(f64, f64)> {
    let margin = radius + 2.0;
    (distance <= SHADOW_LIMIT).then(|| ((distance - margin).max(0.5), distance + margin))
}

/// Cascades of the Sun's shadow map: start and far bounds, as depth in front of the camera.
#[derive(Clone, Debug, PartialEq)]
pub struct Cascades {
    /// Depth in m at which the first cascade starts.
    pub near: f64,
    /// Far end of each cascade in m, ascending.
    pub bounds: Vec<f64>,
}

/// The cascade of the ship stays exactly [`shadow_range`], a station gets its own before and behind
/// it. `station`: depth of its middle along the view and bounding radius, `None` if it needs no
/// shadows. Result `None`: no shadows.
pub fn shadow_cascades(
    distance: f64,
    ship_radius: f64,
    station: Option<(f64, f64)>,
) -> Option<Cascades> {
    let ship = shadow_range(distance, ship_radius);
    let station = station
        .map(|(depth, radius)| ((depth - radius).max(0.5), depth + radius))
        .filter(|(near, far)| far > near);
    let (near, bounds) = match (ship, station) {
        (None, None) => return None,
        (Some((near, far)), None) => (near, vec![far]),
        (None, Some((near, far))) => (near, vec![far]),
        (Some((a, b)), Some((near, far))) => {
            let mut bounds = Vec::with_capacity(3);
            let mut first = a;
            if near < a {
                first = near;
                // Entirely in front: the gap is a cascade of its own, otherwise that of the ship
                // would become larger and coarser.
                if far < a {
                    bounds.push(far);
                }
                bounds.push(a);
            }
            bounds.push(b);
            if far > b {
                bounds.push(far);
            }
            (first, bounds)
        }
    };
    Some(Cascades { near, bounds })
}

/// Up to this distance everything stays unchanged.
const FAR_START: f64 = 5e4;
/// No distant surface comes closer to the camera than this. It lies behind the ship even at the
/// largest camera distance.
const NEAR_LIMIT: f64 = 3e4;

/// Position and radius with which a body is drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placement {
    /// Centre relative to the ship, scene, m.
    pub position: Vec3,
    /// Drawing radius in m.
    pub radius: f64,
}

/// Brings a distant body closer without changing its picture.
///
/// The whole sphere is scaled with the eye as the centre. Direction, angular size, shape and
/// horizon stay exact, even just above the surface. The factor follows the distance to the horizon
/// `T = sqrt(d² - r²)`: unchanged up to 50 km, logarithmic after that. By `T`, spheres that do not
/// intersect are correctly sorted on every view ray; by the distance to the centre or the surface
/// they would not be (Sun behind the limb of the Earth). The surface never comes closer than 30 km.
///
/// Limits:
/// - The position holds only for this `eye`, so compute it again every frame.
/// - Very close above a body (below about 1/500 of its radius) the 30 km bound keeps the factor
///   high: the horizon is then more than 1000 km away and can hide distant bodies wrongly.
/// - Close above large bodies the centre and far side lie far beyond 1000 km. Only the cap up to
///   the horizon is visible.
/// - If a body lies almost at the horizon distance of another whose surface is much closer, the
///   compression can swap their order. This does not occur among Sun, planets and Moon.
/// - Light has to come from the true direction of the Sun for each body; the compressed positions
///   give no correct phases.
pub fn apparent(relative_to_ship: Vec3, radius: f64, eye: Vec3) -> Placement {
    let d = relative_to_ship - eye;
    let distance = d.length();
    let altitude = distance - radius;
    if altitude <= 0.0 || !altitude.is_finite() {
        return Placement { position: relative_to_ship, radius };
    }
    let horizon = (altitude * (distance + radius)).sqrt();
    let compressed =
        if horizon > FAR_START { FAR_START * (1.0 + (horizon / FAR_START).ln()) } else { horizon };
    let k = (compressed / horizon).max((NEAR_LIMIT / altitude).min(1.0));
    Placement { position: eye + d * k, radius: radius * k }
}

/// A star of the invented sky, infinitely far away.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Star {
    /// Unit vector in the scene.
    pub direction: Vec3,
    /// Linear radiant flux, 1 corresponds to the brightest possible star.
    pub brightness: f64,
    /// Linear RGB colour.
    pub color: [f32; 3],
}

/// Apparent brightnesses in magnitudes. Down to 6.5 the eye sees about 9000 stars in the real sky.
const BRIGHTEST: f64 = -1.5;
const FAINTEST: f64 = 6.5;

/// SplitMix64: small, well distributed, the same on all machines.
fn random(state: &mut u64) -> f64 {
    *state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    ((z ^ (z >> 31)) >> 11) as f64 / (1_u64 << 53) as f64
}

/// Invented starry sky, no catalogue and no constellations: denser towards the Milky Way
/// ([`galaxy::star_density`]). The number of stars brighter than `m` grows as `10^(0.5 m)`, roughly
/// as in reality. Same `seed`, same sky.
pub fn stars(n: usize, seed: u64) -> Vec<Star> {
    const WHITE: [f64; 3] = [1.0, 1.0, 1.0];
    const BLUE: [f64; 3] = [0.75, 0.84, 1.0];
    const ORANGE: [f64; 3] = [1.0, 0.82, 0.65];
    let floor = 10f64.powf(0.5 * (BRIGHTEST - FAINTEST));
    let frame = Frame::new();
    let mut state = seed;
    (0..n)
        .map(|_| {
            // Uniform z gives a uniformly covered sphere; of that each direction is kept with its
            // relative density.
            let direction = loop {
                let z = 2.0 * random(&mut state) - 1.0;
                let (s, c) = (TAU * random(&mut state)).sin_cos();
                let ring = (1.0 - z * z).sqrt();
                let d = Vec3::new(ring * c, z, ring * s);
                if random(&mut state) * galaxy::MAX_DENSITY <= galaxy::star_density(frame.local(d))
                {
                    break d;
                }
            };
            let u = floor + (1.0 - floor) * random(&mut state);
            let magnitude = FAINTEST + 2.0 * u.log10();
            let tint = 2.0 * random(&mut state) - 1.0;
            let end = if tint < 0.0 { BLUE } else { ORANGE };
            let mix = tint * tint;
            Star {
                direction,
                brightness: 10f64.powf(-0.4 * (magnitude - BRIGHTEST)),
                color: std::array::from_fn(|i| (WHITE[i] + (end[i] - WHITE[i]) * mix) as f32),
            }
        })
        .collect()
}

/// Direction marker in normalised device coordinates: -1 to 1, y up.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Marker {
    /// Position in the picture.
    pub ndc: [f64; 2],
    /// Otherwise the marker lies at the edge of the picture on the side to which one has to turn.
    pub on_screen: bool,
}

/// Projects a direction (scene axes, any length). `camera` is the result of [`CameraMode::pose`],
/// `fov_y` in radians, `aspect` width divided by height. Exactly behind the camera the marker lands
/// at the bottom centre.
pub fn project_marker(direction: Vec3, camera: (Vec3, Quat), fov_y: f64, aspect: f64) -> Marker {
    let v = camera.1.inverse().rotate(direction.normalize());
    let tan = (0.5 * fov_y).tan();
    let [x, y] = [v.x / (tan * aspect), v.y / tan];
    if v.z < 0.0 {
        let ndc = [x / -v.z, y / -v.z];
        if ndc[0].abs() <= 1.0 && ndc[1].abs() <= 1.0 {
            return Marker { ndc, on_screen: true };
        }
    }
    let largest = x.abs().max(y.abs());
    let ndc = if v.x.hypot(v.y) > 1e-9 { [x / largest, y / largest] } else { [0.0, -1.0] };
    Marker { ndc, on_screen: false }
}

/// Semi-major axis in m.
fn semi_major_axis(body: Body) -> f64 {
    AU * match body {
        Body::Sun => 0.0,
        Body::Mercury => 0.387_099,
        Body::Venus => 0.723_336,
        Body::Earth => 1.000_003,
        Body::Moon => 384_400e3 / AU,
        Body::Mars => 1.523_710,
        Body::Jupiter => 5.202_887,
        Body::Saturn => 9.536_676,
        Body::Uranus => 19.189_165,
        Body::Neptune => 30.069_923,
        Body::Ceres => 2.767,
        Body::Vesta => 2.362,
        Body::Pallas => 2.770,
        Body::Hygiea => 3.151,
    }
}

/// Radius of the sphere of influence after Laplace, `a·(m/M)^0.4`, for the Moon around the Earth.
/// `None` for the Sun.
pub fn soi_radius(body: Body) -> Option<f64> {
    let parent = match body {
        Body::Sun => return None,
        Body::Moon => Body::Earth,
        _ => Body::Sun,
    };
    Some(semi_major_axis(body) * (body.mu() / parent.mu()).powf(0.4))
}

/// The body in whose sphere of influence `pos` (ecliptic) lies at time `t`.
pub fn reference_body(pos: Vec3, t: f64) -> Body {
    // The Moon first, its sphere lies inside that of the Earth.
    std::iter::once(Body::Moon)
        .chain(Body::ALL)
        .find(|&b| soi_radius(b).is_some_and(|r| (pos - b.position(t)).length() < r))
        .unwrap_or(Body::Sun)
}

/// Reference body and direction of flight relative to it as a unit vector of the scene. Retrograde
/// is the opposite direction.
pub fn prograde(ship: State) -> (Body, Vec3) {
    let body = reference_body(ship.pos, ship.t);
    let dir = Aim::Prograde.direction(ship, body).unwrap_or_default();
    (body, to_scene(dir))
}

/// Direction from the camera to the destination for [`project_marker`].
pub fn target_direction(ship: State, target: Body, eye: Vec3) -> Vec3 {
    (to_scene(target.position(ship.t) - ship.pos) - eye).normalize()
}

/// The body whose surface is closest to `pos` (ecliptic) at time `t`.
pub fn nearest_body(pos: Vec3, t: f64) -> Body {
    let height = |b: Body| (pos - b.position(t)).length() - b.radius();
    Body::ALL.into_iter().min_by(|&a, &b| height(a).total_cmp(&height(b))).unwrap_or(Body::Sun)
}

/// Keeps the camera at least `margin` m above the sphere with centre `center` (scene, from the
/// ship) and radius `radius`. For this it swings upwards around the ship: distance and view onto
/// the ship stay.
pub fn above_ground(pose: (Vec3, Quat), center: Vec3, radius: f64, margin: f64) -> (Vec3, Quat) {
    let (eye, rotation) = pose;
    let distance = eye.length();
    let ship = center.length();
    if distance <= 0.0 || ship <= 0.0 || (eye - center).length() >= radius + margin {
        return pose;
    }
    let up = center * (-1.0 / ship);
    let toward = eye * (1.0 / distance);
    // |ship + distance * direction| = radius + margin, solved for the cosine to the vertical; this
    // way without cancellation at large radii.
    let height = ship - radius;
    let cos = (((margin - height) * (2.0 * radius + margin + height) - distance * distance)
        / (2.0 * distance * ship))
        .clamp(-1.0, 1.0);
    let mut flat = toward - up * toward.dot(up);
    if flat.length() < 1e-9 {
        // Exactly from below: give way towards the lower edge of the picture.
        let back = rotation.rotate(Vec3::new(0.0, -1.0, 0.0));
        flat = back - up * back.dot(up);
    }
    let new = up * cos + flat.normalize() * (1.0 - cos * cos).sqrt();
    let axis = toward.cross(new);
    if axis.length() < 1e-12 {
        return (new * distance, rotation);
    }
    let turn = Quat::from_axis_angle(axis, axis.length().atan2(toward.dot(new)));
    (new * distance, turn * rotation)
}

/// Rolls the camera about its view direction until `up` points upwards in the picture, to the share
/// `amount`. If it looks almost along `up`, it stays as it is.
pub fn level(rotation: Quat, up: Vec3, amount: f64) -> Quat {
    let seen = rotation.inverse().rotate(up.normalize());
    let tilt = seen.x.hypot(seen.y);
    if tilt.is_nan() || tilt < 1e-9 {
        return rotation;
    }
    // Continuous even straight from above: there the roll has less and less effect.
    let weight = amount * ((tilt - 0.05) / 0.25).clamp(0.0, 1.0);
    rotation * Quat::from_axis_angle(Vec3::Z, (-seen.x).atan2(seen.y) * weight)
}

/// Illuminance of the Sun, 1 at 1 AU.
pub fn sun_light(pos: Vec3) -> f64 {
    (AU * AU) / pos.dot(pos)
}

/// Compressed for a fixed exposure: fourth root, limited to 0.2 to 2. Mercury gets about 1.6,
/// Jupiter 0.44.
pub fn render_light(pos: Vec3) -> f64 {
    sun_light(pos).sqrt().sqrt().clamp(0.2, 2.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::galaxy::{Frame, star_density};
    use sim::{
        attitude::{NOSE, angle_between},
        time::from_date,
    };
    use std::f64::consts::PI;

    const DEG: f64 = PI / 180.0;
    const X: Vec3 = Vec3::new(1.0, 0.0, 0.0);
    const Y: Vec3 = Vec3::new(0.0, 1.0, 0.0);
    const Z: Vec3 = Vec3::Z;

    fn close(a: Vec3, b: Vec3) -> bool {
        (a - b).length() < 1e-12
    }

    #[test]
    fn station_shadows_leave_the_ship_cascade_alone() {
        let ship = shadow_range(300.0, SHIP_RADIUS).unwrap();
        let alone = shadow_cascades(300.0, SHIP_RADIUS, None).unwrap();
        assert_eq!((alone.near, alone.bounds), (ship.0, vec![ship.1]));
        // The cascade that ends and begins with the depth of the ship.
        let has_ship = |c: &Cascades| {
            let near = std::iter::once(c.near).chain(c.bounds.iter().copied());
            near.zip(&c.bounds).any(|(a, &b)| (a, b) == ship)
        };
        for station in [(1300.0, 214.0), (100.0, 50.0), (200.0, 214.0), (800.0, 600.0)] {
            let c = shadow_cascades(300.0, SHIP_RADIUS, Some(station)).unwrap();
            assert!(has_ship(&c), "{station:?}: {c:?}");
            assert!(c.bounds.len() <= 3, "{c:?}");
            assert!(c.near < c.bounds[0] && c.bounds.windows(2).all(|w| w[0] < w[1]), "{c:?}");
            // The whole station is covered.
            assert!(c.near <= (station.0 - station.1).max(0.5), "{c:?}");
            assert!(*c.bounds.last().unwrap() >= station.0 + station.1, "{c:?}");
        }
        // Behind the camera: nothing added.
        assert_eq!(
            shadow_cascades(300.0, SHIP_RADIUS, Some((-900.0, 214.0))),
            shadow_cascades(300.0, SHIP_RADIUS, None)
        );
        // Far from the ship only the station counts.
        let far = shadow_cascades(MAX_DISTANCE, SHIP_RADIUS, Some((500.0, 214.0))).unwrap();
        assert_eq!((far.near, far.bounds), (286.0, vec![714.0]));
        assert_eq!(shadow_cascades(MAX_DISTANCE, SHIP_RADIUS, None), None);
    }

    #[test]
    fn first_view_shows_the_sunlit_side() {
        for k in 0..12 {
            let angle = f64::from(k) * TAU / 12.0;
            let sun = Vec3::new(angle.sin(), 0.0, angle.cos());
            let cos = OrbitCamera::sunlit(sun).eye().normalize().dot(sun);
            assert!((0.5..0.8).contains(&cos), "{k}: {cos}");
        }
    }

    #[test]
    fn axis_change_is_a_proper_rotation() {
        assert_eq!(to_scene(Vec3::new(1.0, 2.0, 3.0)), Vec3::new(1.0, 3.0, -2.0));
        assert_eq!(to_scene(Z), Y);
        // Handedness is kept.
        assert_eq!(to_scene(X).cross(to_scene(Y)), to_scene(Z));
        let q = Quat::from_axis_angle(Vec3::new(0.3, -0.8, 0.5), 2.1);
        for v in [X, Y, Z, Vec3::new(-3.0, 2.0, 7.0)] {
            assert_eq!(from_scene(to_scene(v)), v);
            assert_eq!(to_scene(v).length(), v.length());
            let a = quat_to_scene(q).rotate(to_scene(v));
            assert!((a - to_scene(q.rotate(v))).length() < 1e-12);
        }
        assert_eq!(quat_from_scene(quat_to_scene(q)), q);
    }

    #[test]
    fn orbit_camera_looks_at_the_ship() {
        let mut cam = OrbitCamera::default();
        for (dx, dy) in [(0.0, 0.0), (137.0, -55.0), (-900.0, 1e6), (2000.0, -1e6)] {
            cam.drag(dx, dy);
            assert!(cam.pitch.abs() <= MAX_PITCH && MAX_PITCH < 90.0 * DEG);
            let (eye, q) = (cam.eye(), cam.rotation());
            assert!((eye.length() - cam.distance).abs() < 1e-9);
            assert!(close(q.rotate(-Z), -eye.normalize()));
            // No roll: "right" stays level, "up" points upwards.
            assert!(q.rotate(X).y.abs() < 1e-12 && q.rotate(Y).y > 0.0);
        }
        let mut cam = OrbitCamera { yaw: 0.0, pitch: 0.0, distance: 100.0 };
        assert!(close(cam.eye() * 0.01, Z));
        cam.drag(10.0, 10.0);
        assert!(cam.eye().x < 0.0 && cam.eye().y > 0.0);
        let d = cam.distance;
        cam.zoom(2.0, MIN_DISTANCE);
        assert!((cam.distance - d / 1.44).abs() < 1e-9);
        cam.zoom(-1e4, MIN_DISTANCE);
        assert_eq!(cam.distance, MAX_DISTANCE);
        cam.zoom(1e4, MIN_DISTANCE);
        assert_eq!(cam.distance, MIN_DISTANCE);
        let before = cam;
        cam.zoom(f64::NAN, MIN_DISTANCE);
        cam.drag(f64::INFINITY, 0.0);
        assert_eq!(cam, before);
    }

    #[test]
    fn camera_can_be_placed_in_a_direction() {
        let mut cam = OrbitCamera::default();
        for d in [Vec3::new(1.0, 0.0, 0.0), Vec3::new(-1.0, 2.0, -3.0), Vec3::new(0.2, -0.5, 0.1)] {
            cam.look_from(d);
            assert!(close(cam.eye() * (1.0 / cam.distance), d.normalize()), "{d:?}");
        }
        cam.look_from(Vec3::new(0.0, 5.0, 0.0));
        assert_eq!(cam.pitch, MAX_PITCH);
    }

    #[test]
    fn shadows_enclose_the_ship() {
        for distance in [MIN_DISTANCE, 150.0, 2e3] {
            let (near, far) = shadow_range(distance, SHIP_RADIUS).unwrap();
            assert!(near > 0.0 && near <= distance - SHIP_RADIUS);
            assert!(far >= distance + SHIP_RADIUS && far <= distance + 80.0);
        }
        assert_eq!(shadow_range(MAX_DISTANCE, SHIP_RADIUS), None);
    }

    #[test]
    fn model_axes_match_the_ship() {
        // The model has nose +X, up +Y, starboard +Z. In the body frame of `sim` the nose is +X and
        // up is +Z, so starboard is -Y.
        let up = Vec3::Z;
        let starboard = NOSE.cross(up);
        for attitude in [Quat::identity(), Quat::from_axis_angle(Vec3::new(1.0, -2.0, 0.5), 2.0)] {
            let q = quat_to_scene(attitude);
            for (model, body) in [(X, NOSE), (Y, up), (Z, starboard)] {
                assert!(close(q.rotate(model), to_scene(attitude.rotate(body))));
            }
        }
    }

    #[test]
    fn cockpit_looks_along_the_nose() {
        let orbit = OrbitCamera::default();
        for attitude in [
            Quat::identity(),
            Quat::look_along(Vec3::new(0.2, -0.5, 0.7), Z),
            Quat::from_axis_angle(Vec3::new(1.0, 1.0, -1.0), 2.5),
        ] {
            let (eye, q) = CameraMode::Cockpit.pose(ShipId::Kestrel, &orbit, attitude);
            assert!(close(q.rotate(-Z), to_scene(attitude.rotate(NOSE))));
            assert!(close(q.rotate(Y), to_scene(attitude.rotate(Z))));
            assert!(
                (eye - to_scene(attitude.rotate(design(ShipId::Kestrel).cameras.cockpit))).length()
                    < 1e-9
            );
            assert_eq!(CameraMode::Orbit.pose(ShipId::Kestrel, &orbit, attitude).0, orbit.eye());
        }
    }

    /// Ship positions above the bodies with height in m, plus two in open space.
    fn positions(t: f64) -> Vec<Vec3> {
        let above = |b: Body, h: f64| {
            b.position(t) + Vec3::new(0.6, -0.7, 0.2).normalize() * (b.radius() + h)
        };
        vec![
            above(Body::Earth, 400e3),
            above(Body::Earth, 35_793e3),
            above(Body::Moon, 100e3),
            above(Body::Mars, 17_000e3),
            above(Body::Venus, 34_000e3),
            above(Body::Mercury, 300e3),
            above(Body::Jupiter, 1_812_800e3),
            above(Body::Jupiter, 400e3),
            above(Body::Saturn, 200_000e3),
            Vec3::new(1.2 * AU, 0.3 * AU, 0.01 * AU),
            Vec3::new(-30.0 * AU, 0.0, 0.0),
        ]
    }

    #[test]
    fn apparent_keeps_the_picture() {
        let t = from_date(2035, 9, 10);
        for ship in positions(t) {
            for (yaw, pitch, distance) in
                [(0.0, 0.0, MIN_DISTANCE), (2.0, 1.2, 800.0), (4.0, -1.5, MAX_DISTANCE)]
            {
                let eye = OrbitCamera { yaw, pitch, distance }.eye();
                let mut horizons = Vec::new();
                for body in Body::ALL {
                    let rel = to_scene(body.position(t) - ship);
                    let p = apparent(rel, body.radius(), eye);
                    let (real, seen) = (rel - eye, p.position - eye);
                    assert!(angle_between(real, seen) < 1e-9, "{body:?}");
                    let size = |r: f64, d: Vec3| (r / d.length()).asin();
                    let (a, b) = (size(body.radius(), real), size(p.radius, seen));
                    assert!((a - b).abs() <= 1e-9 * a, "{body:?}: {a} {b}");

                    let altitude = real.length() - body.radius();
                    let surface = seen.length() - p.radius;
                    assert!(surface <= altitude * (1.0 + 1e-9), "{body:?}");
                    assert!(surface >= altitude.min(NEAR_LIMIT) * (1.0 - 1e-9), "{body:?}");
                    // Behind the ship (half length 50 m).
                    assert!(surface > distance + 50.0, "{body:?}: {surface}");
                    let horizon = |d: Vec3, r: f64| (d.length().powi(2) - r * r).sqrt();
                    let visible = horizon(seen, p.radius);
                    assert!(visible < 1e6, "{body:?}: {visible:e}");
                    if altitude > body.radius() {
                        assert!(seen.length() < 1e6, "{body:?}: {:e}", seen.length());
                    }
                    horizons.push((horizon(real, body.radius()), visible));
                }
                horizons.sort_by(|a, b| a.0.total_cmp(&b.0));
                assert!(horizons.windows(2).all(|w| w[0].1 < w[1].1), "{horizons:?}");
            }
        }
    }

    /// Distance to the first hit of the ray from the origin.
    fn hit(ray: Vec3, p: Placement) -> Option<f64> {
        let along = ray.dot(p.position);
        let inside = p.radius * p.radius - (p.position.dot(p.position) - along * along);
        (inside > 0.0 && along > 0.0).then(|| along - inside.sqrt())
    }

    #[test]
    fn nearer_bodies_still_cover_farther_ones() {
        // Sun and Moon just behind the limb of the Earth, from 400 km up.
        let r = Body::Earth.radius();
        let earth = Vec3::new(0.0, -(r + 400e3), 0.0);
        let limb = (r / (r + 400e3)).asin();
        // Angle below the horizontal at which the limb of the Earth lies.
        let dip = FRAC_PI_2 - limb;
        let placed = apparent(earth, r, Vec3::ZERO);
        for (body, distance) in [(Body::Sun, AU), (Body::Moon, 384e6)] {
            for below in [1e-4, 0.01, 0.3] {
                let ray = Vec3::new((dip + below).cos(), -(dip + below).sin(), 0.0);
                let other = apparent(ray * distance, body.radius(), Vec3::ZERO);
                let (a, b) = (hit(ray, placed).unwrap(), hit(ray, other).unwrap());
                assert!(a < b, "{body:?} {below}: {a} {b}");
            }
        }
        // Point-like: unchanged up to 50 km, strictly increasing after that.
        let mut last = 0.0;
        for i in 0..200 {
            let d = 1e3 * 1.12f64.powi(i);
            let seen = apparent(X * d, 0.0, Vec3::ZERO).position.x;
            assert!(seen > last && (d > FAR_START || seen == d), "{d}: {seen}");
            last = seen;
        }
        let inside = apparent(X, 10.0, Vec3::ZERO);
        assert_eq!(inside, Placement { position: X, radius: 10.0 });
    }

    #[test]
    fn star_statistics() {
        let n = 20_000;
        let sky = stars(n, 7);
        assert_eq!(sky, stars(n, 7));
        assert_ne!(sky, stars(n, 8));
        let count = |f: &dyn Fn(&Star) -> bool| sky.iter().filter(|s| f(s)).count() as f64;
        // Uniform towards the band except for the prescribed density: weighting each star with
        // 1/density, the same bounds hold as for a uniformly covered sphere.
        let frame = Frame::new();
        let weight = |s: &Star| 1.0 / star_density(frame.local(s.direction));
        let total: f64 = sky.iter().map(weight).sum();
        let share = |f: &dyn Fn(Vec3) -> bool| {
            sky.iter().filter(|s| f(s.direction)).map(weight).sum::<f64>() / total
        };
        let mean = sky.iter().fold(Vec3::ZERO, |a, s| a + s.direction * weight(s)) * (1.0 / total);
        assert!(mean.length() < 0.02, "{mean:?}");
        for octant in 0..8 {
            let found = share(&|d| {
                usize::from(d.x > 0.0) + 2 * usize::from(d.y > 0.0) + 4 * usize::from(d.z > 0.0)
                    == octant
            });
            assert!((found - 0.125).abs() < 0.01);
        }
        // Equal areas: the polar caps |y| > 0.5 hold half.
        assert!((share(&|d| d.y.abs() > 0.5) - 0.5).abs() < 0.01);
        // Unweighted they crowd towards the band, and there towards the centre.
        let pole = |s: &Star| frame.local(s.direction).z.abs();
        let near = count(&|s| pole(s) < 0.25);
        // Uniformly it would be 25 % of the sphere each.
        let far = count(&|s| pole(s) > 0.75);
        assert!(near > 1.8 * far, "{near} {far}");
        let toward = |s: &Star| frame.local(s.direction).x;
        assert!(
            count(&|s| pole(s) < 0.25 && toward(s) > 0.7)
                > 1.15 * count(&|s| pole(s) < 0.25 && toward(s) < -0.7)
        );
        assert!(sky.iter().all(|s| (s.direction.length() - 1.0).abs() < 1e-12));
        assert!(sky.iter().all(|s| s.brightness > 0.0 && s.brightness <= 1.0));
        assert!(sky.iter().all(|s| s.color.iter().all(|c| (0.6..=1.0).contains(c))));
        assert!(count(&|s| s.color[0] < 0.99) > 0.1 * n as f64);
        assert!(count(&|s| s.color[2] < 0.99) > 0.1 * n as f64);
        // Per magnitude about 10^0.5 times as many stars.
        let brighter = |m: f64| count(&|s| s.brightness >= 10f64.powf(-0.4 * (m - BRIGHTEST)));
        for m in [3.5, 4.5, 5.5] {
            let ratio = brighter(m + 1.0) / brighter(m);
            assert!((2.6..3.8).contains(&ratio), "{m}: {ratio}");
        }
    }

    fn attitudes() -> [Quat; 4] {
        [
            Quat::identity(),
            Quat::look_along(Vec3::new(0.2, -0.5, 0.7), Z),
            Quat::from_axis_angle(Vec3::new(1.0, 1.0, -1.0), 2.5),
            Quat::from_axis_angle(X, PI),
        ]
    }

    /// The nose is on the left and +Z of the ship up, whatever the attitude.
    #[test]
    fn docking_view_has_the_nose_on_the_left() {
        for attitude in attitudes() {
            let pose = ship_orbit_pose(&DOCK_VIEW, attitude);
            assert!(close(pose.1.rotate(-Z), -pose.0.normalize()));
            let seen = |body: Vec3| {
                let p = to_scene(attitude.rotate(body)) - pose.0;
                project_marker(p, pose, 0.9, 16.0 / 9.0).ndc
            };
            let middle = seen(Vec3::ZERO);
            assert!(middle[0].abs() < 1e-9 && middle[1].abs() < 1e-9);
            let nose = seen(X * 20.0);
            assert!(nose[0] < -0.1 && nose[1].abs() < 0.1, "{nose:?}");
            let up = seen(Z * 20.0);
            assert!(up[1] > 0.1 && up[0].abs() < 0.05, "{up:?}");
            // Behind the ship as seen from the hatch, and above it.
            let eye = attitude.inverse().rotate(from_scene(pose.0));
            assert!(eye.y > 0.0 && eye.z > 0.0, "{eye:?}");
            // "Closer" does not lie on "up".
            let closer = seen(Vec3::new(0.0, -20.0, 0.0));
            assert!(closer[1] > 0.0 && closer[0].abs() > 0.05, "{closer:?}");
        }
    }

    #[test]
    fn blend_goes_around_the_ship() {
        let free = OrbitCamera { yaw: 4.0, pitch: -1.2, distance: 900.0 };
        let free = (free.eye(), free.rotation());
        for attitude in attitudes() {
            let dock = ship_orbit_pose(&DOCK_VIEW, attitude);
            assert_eq!(blend(free, dock, 0.0), free);
            assert_eq!(blend(free, dock, 1.0), dock);
            for i in 0..=100 {
                let (eye, q) = blend(free, dock, f64::from(i) / 100.0);
                assert!((150.0 - 1e-9..=900.0 + 1e-9).contains(&eye.length()), "{eye:?}");
                assert!(close(q.rotate(-Z), -eye.normalize()));
            }
            // No jump at either end.
            for (share, pose) in [(1e-9, free), (1.0 - 1e-9, dock)] {
                let near = blend(free, dock, share);
                assert!((near.0 - pose.0).length() < 1e-3);
                assert!((near.1.rotate(Y) - pose.1.rotate(Y)).length() < 1e-6);
            }
        }
        // Exactly opposite: still around the ship.
        let there = OrbitCamera { yaw: 0.0, pitch: 0.0, distance: 100.0 };
        let back = OrbitCamera { yaw: PI, ..there };
        let half = blend((there.eye(), there.rotation()), (back.eye(), back.rotation()), 0.5);
        assert!((half.0.length() - 100.0).abs() < 1e-9);
    }

    #[test]
    fn swing_takes_its_time_at_any_frame_rate() {
        let free = OrbitCamera::default();
        let free = (free.eye(), free.rotation());
        let attitude = attitudes()[2];
        let at = |frames: u32, seconds: f64| {
            let mut camera = DockCamera::default();
            camera.step(false, false, 0.0);
            for _ in 0..frames {
                camera.step(true, false, seconds / f64::from(frames));
            }
            camera.pose(free, attitude)
        };
        for seconds in [0.2, 0.4, 0.7] {
            let (a, b) = (at(3, seconds), at(144, seconds));
            assert!((a.0 - b.0).length() < 1e-6, "{seconds}");
        }
        let dock = ship_orbit_pose(&DOCK_VIEW, attitude);
        assert_eq!(at(10, SWING_TIME * 1.001), dock);
        assert_ne!(at(10, SWING_TIME * 0.9), dock);

        // A voyage that starts in docking mode is there at once, and so is a jump back.
        let mut camera = DockCamera::default();
        camera.step(true, false, 0.0);
        assert_eq!(camera.pose(free, attitude), dock);
        camera.orbit.drag(50.0, 20.0);
        camera.step(true, false, 0.1);
        assert!(camera.active() && camera.orbit != DOCK_VIEW);
        camera.step(false, true, 0.1);
        assert!(!camera.active());
        assert_eq!(camera.pose(free, attitude), free);
        // The next entry starts from the default again.
        camera.step(true, false, 0.1);
        assert_eq!(camera.orbit, DOCK_VIEW);
    }

    #[test]
    fn camera_stays_above_the_ground() {
        for radius in [1.7e6, 6.4e6, 7e8] {
            for height in [0.0, 12.0, 80.0] {
                let center = Vec3::new(0.3, -1.0, 0.2).normalize() * (radius + height);
                let up = -center.normalize();
                for (yaw, pitch, distance) in
                    [(0.0, -1.5, 60.0), (2.0, -0.4, 640.0), (4.0, 0.9, 300.0), (1.0, 0.0, 2e3)]
                {
                    let orbit = OrbitCamera { yaw, pitch, distance };
                    let pose = (orbit.eye(), orbit.rotation());
                    let (eye, q) = above_ground(pose, center, radius, 30.0);
                    let above = (eye - center).length() - radius;
                    assert!(above >= 30.0 - 1e-3, "{radius} {height} {distance}: {above}");
                    assert!((eye.length() - distance).abs() < 1e-6);
                    assert!(close(q.rotate(-Z), -eye.normalize()));
                    // Raised only if necessary, and then only up to the margin.
                    if (pose.0 - center).length() - radius >= 30.0 {
                        assert_eq!((eye, q), pose);
                    } else {
                        assert!(above < 30.0 + 1e-3 && eye.dot(up) > pose.0.dot(up));
                    }
                }
            }
        }
        // Exactly from below and far away.
        let center = Vec3::new(0.0, -6.4e6, 0.0);
        let below = (Y * -100.0, Quat::from_axis_angle(X, FRAC_PI_2));
        let (eye, _) = above_ground(below, center, 6.4e6, 30.0);
        assert!((eye - center).length() - 6.4e6 >= 30.0 - 1e-3);
        let far = (Z * 300.0, Quat::identity());
        assert_eq!(above_ground(far, center * 2.0, 6.4e6, 30.0), far);
    }

    #[test]
    fn horizon_can_be_levelled() {
        let pose = OrbitCamera { yaw: 1.0, pitch: -0.3, distance: 100.0 }.rotation();
        let up = Vec3::new(1.0, 0.2, -0.4).normalize();
        let level_pose = level(pose, up, 1.0);
        let seen = level_pose.inverse().rotate(up);
        assert!(seen.x.abs() < 1e-9 && seen.y > 0.0, "{seen:?}");
        // The direction of view stays.
        assert!(close(level_pose.rotate(-Z), pose.rotate(-Z)));
        assert_eq!(level(pose, up, 0.0), pose);
        assert_eq!(level(pose, pose.rotate(Z), 1.0), pose);
    }

    #[test]
    fn nearest_surface() {
        let t = from_date(2035, 9, 10);
        for body in Body::ALL {
            let pos = body.position(t) + Vec3::Z * (body.radius() + 100.0);
            assert_eq!(nearest_body(pos, t), body);
        }
    }

    #[test]
    fn markers() {
        let cam = (Vec3::ZERO, Quat::identity());
        let mark = |d: Vec3| project_marker(d, cam, 60.0 * DEG, 2.0);
        let ahead = mark(-Z);
        assert!(ahead.on_screen && ahead.ndc == [0.0, 0.0]);
        let corner = mark(Vec3::new(2.0 * (30.0 * DEG).tan(), (30.0 * DEG).tan(), -1.0001));
        assert!(corner.on_screen && corner.ndc[0] > 0.999 && corner.ndc[1] > 0.999);
        for (dir, edge) in [
            (-X, [-1.0, 0.0]),
            (X, [1.0, 0.0]),
            (Y, [0.0, 1.0]),
            (-Y, [0.0, -1.0]),
            (Vec3::new(-0.1, 0.0, 1.0), [-1.0, 0.0]),
            (Vec3::new(0.0, 0.1, 1.0), [0.0, 1.0]),
            (Z, [0.0, -1.0]),
            (Vec3::new(1e-12, -1e-12, 1.0), [0.0, -1.0]),
            (Vec3::ZERO, [0.0, -1.0]),
        ] {
            let m = mark(dir);
            assert!(!m.on_screen, "{dir:?}");
            assert!((m.ndc[0] - edge[0]).abs() < 1e-12, "{dir:?} {m:?}");
            assert!((m.ndc[1] - edge[1]).abs() < 1e-12, "{dir:?} {m:?}");
        }
        // Turned camera: left is then +Z.
        let turned = (Vec3::ZERO, Quat::from_axis_angle(Y, -90.0 * DEG));
        assert!(project_marker(X, turned, 1.0, 1.0).on_screen);
        assert_eq!(project_marker(-Z, turned, 1.0, 1.0).ndc, [-1.0, 0.0]);
    }

    #[test]
    fn spheres_of_influence() {
        let t = from_date(2035, 9, 10);
        let near = |b: Body, d: f64| reference_body(b.position(t) + Vec3::new(0.0, 0.0, d), t);
        assert_eq!(near(Body::Earth, 42_164e3), Body::Earth);
        assert_eq!(near(Body::Moon, 10_000e3), Body::Moon);
        assert_eq!(near(Body::Moon, 80_000e3), Body::Earth);
        assert_eq!(near(Body::Earth, 2e9), Body::Sun);
        assert_eq!(near(Body::Mars, 20_428e3), Body::Mars);
        assert_eq!(near(Body::Jupiter, 1_882_700e3), Body::Jupiter);
        assert_eq!(reference_body(Vec3::new(1.2 * AU, 0.3 * AU, 0.0), t), Body::Sun);
        assert!((soi_radius(Body::Earth).unwrap() - 9.25e8).abs() < 1e7);
        assert!((soi_radius(Body::Moon).unwrap() - 6.6e7).abs() < 1e6);

        let mars = Body::Mars.state(t);
        let ship =
            State { t, pos: mars.pos + X * 20_428e3, vel: mars.vel + Vec3::new(0.0, 1448.0, 0.0) };
        let (body, dir) = prograde(ship);
        assert!(body == Body::Mars && (dir - -Z).length() < 1e-9);
        let eye = Vec3::new(0.0, 0.0, 300.0);
        let to_mars = target_direction(ship, Body::Mars, eye);
        assert!(angle_between(to_mars, -X) < 1e-4);
    }

    #[test]
    fn light() {
        let at = |au: f64| Vec3::new(0.0, au * AU, 0.0);
        assert!((sun_light(at(1.0)) - 1.0).abs() < 1e-12);
        assert!((sun_light(at(2.0)) - 0.25).abs() < 1e-12);
        assert!((render_light(at(1.0)) - 1.0).abs() < 1e-12);
        assert!(render_light(at(0.387)) < 1.7 && render_light(at(5.2)) > 0.4);
        assert_eq!(render_light(at(0.01)), 2.0);
        assert_eq!(render_light(at(100.0)), 0.2);
        assert_eq!(render_light(Vec3::ZERO), 2.0);
    }
}
