//! Mathematik der 3D-Schiffsansicht.
//!
//! Die Szene ist rechtshändig mit Y nach oben (Norden der Ekliptik), die
//! Kamera blickt entlang ihrer -Z-Achse, 1 Einheit = 1 m, und das Schiff steht
//! immer im Ursprung. Alles wird in `f64` gerechnet, erst die Engine wandelt in
//! `f32` um.
//!
//! Das Schiffsmodell hat in der Szene die Nase auf +X, oben auf +Y und
//! Steuerbord auf +Z. Damit ist `quat_to_scene(attitude)` direkt seine Drehung.

use crate::galaxy::{self, Frame};
use sim::{AU, Aim, Body, Quat, State, Vec3};
use std::f64::consts::{FRAC_PI_2, TAU};

/// Ekliptik -> Szene: (x, y, z) -> (x, z, -y).
pub fn to_scene(v: Vec3) -> Vec3 {
    Vec3::new(v.x, v.z, -v.y)
}

pub fn from_scene(v: Vec3) -> Vec3 {
    Vec3::new(v.x, -v.z, v.y)
}

/// Dieselbe Drehung in Szenenachsen: `quat_to_scene(q).rotate(to_scene(v))`
/// ist `to_scene(q.rotate(v))`.
pub fn quat_to_scene(q: Quat) -> Quat {
    let a = to_scene(Vec3::new(q.x, q.y, q.z));
    Quat { w: q.w, x: a.x, y: a.y, z: a.z }
}

pub fn quat_from_scene(q: Quat) -> Quat {
    let a = from_scene(Vec3::new(q.x, q.y, q.z));
    Quat { w: q.w, x: a.x, y: a.y, z: a.z }
}

/// Grenzen des Kameraabstands in m, für ein Schiff von etwa 100 m Länge.
pub const MIN_DISTANCE: f64 = 60.0;
pub const MAX_DISTANCE: f64 = 20e3;
/// Knapp unter 90°, damit oben eindeutig bleibt.
pub const MAX_PITCH: f64 = FRAC_PI_2 - 0.01;
const RAD_PER_PIXEL: f64 = 0.005;
const ZOOM_STEP: f64 = 1.2;

/// Sitz im Körpersystem des Schiffs in m: nahe der Nase, etwas über der Achse.
pub const COCKPIT: Vec3 = Vec3::new(40.0, 0.0, 3.0);

/// Winkel zwischen Sonne und Anfangsblick um die Hochachse.
const SUNLIT_YAW: f64 = -0.9;

/// Umkreist das Schiff im Inertialsystem, Norden bleibt oben. Die Lage des
/// Schiffs spielt keine Rolle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OrbitCamera {
    /// Winkel um die Hochachse; 0 heißt, die Kamera steht auf +Z der Szene.
    pub yaw: f64,
    /// Höhe über der Ekliptik.
    pub pitch: f64,
    /// Abstand zum Schiff in m.
    pub distance: f64,
}

impl Default for OrbitCamera {
    fn default() -> Self {
        Self { yaw: 0.6, pitch: 0.35, distance: 300.0 }
    }
}

impl OrbitCamera {
    /// Anfangsblick auf die Sonnenseite des Schiffs, schräg zum Licht, damit
    /// Schatten die Form zeigen. `sun` zeigt vom Schiff zur Sonne (Szene).
    pub fn sunlit(sun: Vec3) -> Self {
        let yaw = (sun.x.atan2(sun.z) + SUNLIT_YAW).rem_euclid(TAU);
        Self { yaw, ..Self::default() }
    }

    /// Mausweg in Pixeln, x nach rechts, y nach unten. Das Schiff dreht sich
    /// scheinbar mit der Maus, als würde man es anfassen.
    pub fn drag(&mut self, dx_px: f64, dy_px: f64) {
        if dx_px.is_finite() && dy_px.is_finite() {
            self.yaw = (self.yaw - dx_px * RAD_PER_PIXEL).rem_euclid(TAU);
            self.pitch = (self.pitch + dy_px * RAD_PER_PIXEL).clamp(-MAX_PITCH, MAX_PITCH);
        }
    }

    /// Positive Schritte gehen näher heran.
    pub fn zoom(&mut self, steps: f64) {
        if steps.is_finite() {
            let d = self.distance * ZOOM_STEP.powf(-steps);
            self.distance = d.clamp(MIN_DISTANCE, MAX_DISTANCE);
        }
    }

    /// Stellt die Kamera so, dass sie in Richtung `toward` (vom Schiff aus,
    /// Szenenachsen) steht.
    pub fn look_from(&mut self, toward: Vec3) {
        let d = toward.normalize();
        self.yaw = d.x.atan2(d.z).rem_euclid(TAU);
        self.pitch = d.y.asin().clamp(-MAX_PITCH, MAX_PITCH);
    }

    pub fn eye(&self) -> Vec3 {
        self.rotation().rotate(Vec3::new(0.0, 0.0, self.distance))
    }

    pub fn rotation(&self) -> Quat {
        let yaw = Quat::from_axis_angle(Vec3::new(0.0, 1.0, 0.0), self.yaw);
        yaw * Quat::from_axis_angle(Vec3::new(1.0, 0.0, 0.0), -self.pitch)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CameraMode {
    #[default]
    Orbit,
    Cockpit,
}

impl CameraMode {
    /// Ort und Drehung der Kamera in der Szene. `ship_attitude` ist die Lage
    /// aus `sim` (Körper -> Ekliptik).
    pub fn pose(self, orbit: &OrbitCamera, ship_attitude: Quat) -> (Vec3, Quat) {
        match self {
            Self::Orbit => (orbit.eye(), orbit.rotation()),
            Self::Cockpit => {
                // Dreht den Blick -Z auf die Nase +X, oben bleibt +Y.
                let ahead = Quat::from_axis_angle(Vec3::new(0.0, 1.0, 0.0), -FRAC_PI_2);
                let ship = quat_to_scene(ship_attitude);
                (ship.rotate(to_scene(COCKPIT)), ship * ahead)
            }
        }
    }
}

/// Keine Ecke des Schiffs liegt weiter vom Ursprung.
pub const SHIP_RADIUS: f64 = 58.0;
/// Weiter weg ist das Schiff zu klein, als dass Schatten darauf zählten.
const SHADOW_LIMIT: f64 = 3e3;

/// Tiefenbereich (nah, fern) vor der Kamera, den die Schattenkarte abdecken
/// muss: eng um das Schiff. `None`: ohne Schatten.
pub fn shadow_range(distance: f64) -> Option<(f64, f64)> {
    let margin = SHIP_RADIUS + 2.0;
    (distance <= SHADOW_LIMIT).then(|| ((distance - margin).max(0.5), distance + margin))
}

/// Kaskaden der Schattenkarte der Sonne: Beginn und ferne Grenzen, als Tiefe
/// vor der Kamera.
#[derive(Clone, Debug, PartialEq)]
pub struct Cascades {
    pub near: f64,
    pub bounds: Vec<f64>,
}

/// Die Kaskade des Schiffs bleibt genau [`shadow_range`], eine Station bekommt
/// eigene davor und dahinter. `station`: Tiefe ihrer Mitte entlang des Blicks
/// und Hüllradius, `None`, wenn sie keine Schatten braucht. `None`: ohne
/// Schatten.
pub fn shadow_cascades(distance: f64, station: Option<(f64, f64)>) -> Option<Cascades> {
    let ship = shadow_range(distance);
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
                // Ganz davor: Die Lücke ist eine eigene Kaskade, sonst würde
                // die des Schiffs größer und gröber.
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

/// Bis zu diesem Abstand bleibt alles unverändert.
const FAR_START: f64 = 5e4;
/// Näher an die Kamera rückt keine entfernte Oberfläche. Liegt hinter dem
/// Schiff auch beim größten Kameraabstand.
const NEAR_LIMIT: f64 = 3e4;

/// Ort und Radius, mit denen ein Körper gezeichnet wird.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placement {
    pub position: Vec3,
    pub radius: f64,
}

/// Holt einen fernen Körper heran, ohne dass sich sein Bild ändert.
///
/// Die ganze Kugel wird mit dem Auge als Zentrum gestreckt. Richtung,
/// Winkelgröße, Form und Horizont bleiben damit exakt, auch dicht über der
/// Oberfläche. Der Faktor richtet sich nach dem Abstand zum Horizont
/// `T = sqrt(d² - r²)`: Bis 50 km unverändert, danach logarithmisch. Nach `T`
/// sind Kugeln, die sich nicht schneiden, auf jedem Sehstrahl richtig sortiert,
/// nach dem Abstand zur Mitte oder Oberfläche wären sie es nicht (Sonne hinter
/// dem Erdrand). Die Oberfläche rückt dabei nie näher als 30 km heran.
///
/// Grenzen:
/// - Die Position gilt nur für dieses `eye`, also je Bild neu rechnen.
/// - Sehr dicht über einem Körper (unter etwa 1/500 seines Radius) hält die
///   30-km-Grenze den Faktor hoch: Der Horizont liegt dann über 1000 km weit
///   und kann ferne Körper falsch verdecken.
/// - Dicht über großen Körpern liegen Mitte und Rückseite weit über 1000 km.
///   Sichtbar ist nur die Kappe bis zum Horizont.
/// - Liegt ein Körper fast im Horizontabstand eines anderen, dessen Oberfläche
///   viel näher ist, kann die Stauchung die Reihenfolge vertauschen. Zwischen
///   Sonne, Planeten und Mond kommt das nicht vor.
/// - Licht muss je Körper aus der wahren Sonnenrichtung kommen; die gestauchten
///   Orte geben keine richtigen Phasen.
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

/// Stern des erfundenen Himmels, unendlich weit weg.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Star {
    /// Einheitsvektor in der Szene.
    pub direction: Vec3,
    /// Linearer Strahlungsstrom, 1 entspricht dem hellsten möglichen Stern.
    pub brightness: f64,
    /// Lineare RGB-Farbe.
    pub color: [f32; 3],
}

/// Scheinbare Helligkeiten in Größenklassen. Bis 6,5 sieht das Auge am echten
/// Himmel rund 9000 Sterne.
const BRIGHTEST: f64 = -1.5;
const FAINTEST: f64 = 6.5;

/// SplitMix64: klein, gut verteilt, auf allen Rechnern gleich.
fn random(state: &mut u64) -> f64 {
    *state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    ((z ^ (z >> 31)) >> 11) as f64 / (1_u64 << 53) as f64
}

/// Erfundener Sternhimmel, kein Katalog und ohne Sternbilder: zur Milchstraße
/// hin dichter ([`galaxy::star_density`]). Die Zahl der Sterne heller als `m` wächst wie
/// `10^(0,5 m)`, ungefähr wie in Wirklichkeit. Gleicher `seed`, gleicher Himmel.
pub fn stars(n: usize, seed: u64) -> Vec<Star> {
    const WHITE: [f64; 3] = [1.0, 1.0, 1.0];
    const BLUE: [f64; 3] = [0.75, 0.84, 1.0];
    const ORANGE: [f64; 3] = [1.0, 0.82, 0.65];
    let floor = 10f64.powf(0.5 * (BRIGHTEST - FAINTEST));
    let frame = Frame::new();
    let mut state = seed;
    (0..n)
        .map(|_| {
            // Gleichverteiltes z gibt eine gleichverteilte Kugelfläche; davon
            // bleibt jede Richtung mit ihrer relativen Dichte.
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

/// Richtungsmarke in normierten Gerätekoordinaten: -1 bis 1, y nach oben.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Marker {
    pub ndc: [f64; 2],
    /// Sonst liegt die Marke am Bildrand auf der Seite, zu der man drehen muss.
    pub on_screen: bool,
}

/// Projiziert eine Richtung (Szenenachsen, Länge beliebig). `camera` ist das
/// Ergebnis von [`CameraMode::pose`], `fov_y` im Bogenmaß, `aspect` Breite
/// durch Höhe. Genau hinter der Kamera landet die Marke unten in der Mitte.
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

/// Große Halbachse in m.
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
    }
}

/// Radius der Einflusssphäre nach Laplace, `a·(m/M)^0,4`, beim Mond um die
/// Erde. `None` für die Sonne.
pub fn soi_radius(body: Body) -> Option<f64> {
    let parent = match body {
        Body::Sun => return None,
        Body::Moon => Body::Earth,
        _ => Body::Sun,
    };
    Some(semi_major_axis(body) * (body.mu() / parent.mu()).powf(0.4))
}

/// Körper, in dessen Einflusssphäre `pos` (Ekliptik) zur Zeit `t` liegt.
pub fn reference_body(pos: Vec3, t: f64) -> Body {
    // Der Mond zuerst, seine Sphäre liegt in der der Erde.
    std::iter::once(Body::Moon)
        .chain(Body::ALL)
        .find(|&b| soi_radius(b).is_some_and(|r| (pos - b.position(t)).length() < r))
        .unwrap_or(Body::Sun)
}

/// Bezugskörper und Flugrichtung relativ zu ihm als Einheitsvektor der Szene.
/// Retrograd ist die Gegenrichtung.
pub fn prograde(ship: State) -> (Body, Vec3) {
    let body = reference_body(ship.pos, ship.t);
    let dir = Aim::Prograde.direction(ship, body).unwrap_or_default();
    (body, to_scene(dir))
}

/// Richtung von der Kamera zum Ziel für [`project_marker`].
pub fn target_direction(ship: State, target: Body, eye: Vec3) -> Vec3 {
    (to_scene(target.position(ship.t) - ship.pos) - eye).normalize()
}

/// Körper, dessen Oberfläche `pos` (Ekliptik) zur Zeit `t` am nächsten ist.
pub fn nearest_body(pos: Vec3, t: f64) -> Body {
    let height = |b: Body| (pos - b.position(t)).length() - b.radius();
    Body::ALL.into_iter().min_by(|&a, &b| height(a).total_cmp(&height(b))).unwrap_or(Body::Sun)
}

/// Hält die Kamera mindestens `margin` m über der Kugel mit Mitte `center`
/// (Szene, vom Schiff aus) und Radius `radius`. Sie schwenkt dafür um das Schiff
/// nach oben: Abstand und Blick auf das Schiff bleiben.
pub fn above_ground(pose: (Vec3, Quat), center: Vec3, radius: f64, margin: f64) -> (Vec3, Quat) {
    let (eye, rotation) = pose;
    let distance = eye.length();
    let ship = center.length();
    if distance <= 0.0 || ship <= 0.0 || (eye - center).length() >= radius + margin {
        return pose;
    }
    let up = center * (-1.0 / ship);
    let toward = eye * (1.0 / distance);
    // |Schiff + Abstand * Richtung| = Radius + Rand, nach dem Kosinus zur
    // Senkrechten aufgelöst; so ohne Auslöschung bei großen Radien.
    let height = ship - radius;
    let cos = (((margin - height) * (2.0 * radius + margin + height) - distance * distance)
        / (2.0 * distance * ship))
        .clamp(-1.0, 1.0);
    let mut flat = toward - up * toward.dot(up);
    if flat.length() < 1e-9 {
        // Genau von unten: zur Unterkante des Bildes hin ausweichen.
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

/// Rollt die Kamera um ihre Blickrichtung, bis `up` im Bild nach oben zeigt,
/// zum Anteil `amount`. Blickt sie fast entlang `up`, bleibt sie, wie sie ist.
pub fn level(rotation: Quat, up: Vec3, amount: f64) -> Quat {
    let seen = rotation.inverse().rotate(up.normalize());
    let tilt = seen.x.hypot(seen.y);
    if tilt.is_nan() || tilt < 1e-9 {
        return rotation;
    }
    // Stetig auch senkrecht von oben: Dort wirkt das Rollen immer weniger.
    let weight = amount * ((tilt - 0.05) / 0.25).clamp(0.0, 1.0);
    rotation * Quat::from_axis_angle(Vec3::Z, (-seen.x).atan2(seen.y) * weight)
}

/// Beleuchtungsstärke der Sonne, 1 bei 1 AE.
pub fn sun_light(pos: Vec3) -> f64 {
    (AU * AU) / pos.dot(pos)
}

/// Gestaucht für feste Belichtung: vierte Wurzel, begrenzt auf 0,2 bis 2.
/// Merkur erhält etwa 1,6, Jupiter 0,44.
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
        let ship = shadow_range(300.0).unwrap();
        let alone = shadow_cascades(300.0, None).unwrap();
        assert_eq!((alone.near, alone.bounds), (ship.0, vec![ship.1]));
        // Die Kaskade, die mit der Tiefe des Schiffs endet und beginnt.
        let has_ship = |c: &Cascades| {
            let near = std::iter::once(c.near).chain(c.bounds.iter().copied());
            near.zip(&c.bounds).any(|(a, &b)| (a, b) == ship)
        };
        for station in [(1300.0, 214.0), (100.0, 50.0), (200.0, 214.0), (800.0, 600.0)] {
            let c = shadow_cascades(300.0, Some(station)).unwrap();
            assert!(has_ship(&c), "{station:?}: {c:?}");
            assert!(c.bounds.len() <= 3, "{c:?}");
            assert!(c.near < c.bounds[0] && c.bounds.windows(2).all(|w| w[0] < w[1]), "{c:?}");
            // Die ganze Station ist abgedeckt.
            assert!(c.near <= (station.0 - station.1).max(0.5), "{c:?}");
            assert!(*c.bounds.last().unwrap() >= station.0 + station.1, "{c:?}");
        }
        // Hinter der Kamera: nichts dazu.
        assert_eq!(shadow_cascades(300.0, Some((-900.0, 214.0))), shadow_cascades(300.0, None));
        // Weit vom Schiff weg zählt nur die Station.
        let far = shadow_cascades(MAX_DISTANCE, Some((500.0, 214.0))).unwrap();
        assert_eq!((far.near, far.bounds), (286.0, vec![714.0]));
        assert_eq!(shadow_cascades(MAX_DISTANCE, None), None);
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
        // Händigkeit bleibt.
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
            // Kein Rollen: rechts bleibt waagrecht, oben zeigt nach oben.
            assert!(q.rotate(X).y.abs() < 1e-12 && q.rotate(Y).y > 0.0);
        }
        let mut cam = OrbitCamera { yaw: 0.0, pitch: 0.0, distance: 100.0 };
        assert!(close(cam.eye() * 0.01, Z));
        cam.drag(10.0, 10.0);
        assert!(cam.eye().x < 0.0 && cam.eye().y > 0.0);
        let d = cam.distance;
        cam.zoom(2.0);
        assert!((cam.distance - d / 1.44).abs() < 1e-9);
        cam.zoom(-1e4);
        assert_eq!(cam.distance, MAX_DISTANCE);
        cam.zoom(1e4);
        assert_eq!(cam.distance, MIN_DISTANCE);
        let before = cam;
        cam.zoom(f64::NAN);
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
            let (near, far) = shadow_range(distance).unwrap();
            assert!(near > 0.0 && near <= distance - SHIP_RADIUS);
            assert!(far >= distance + SHIP_RADIUS && far <= distance + 80.0);
        }
        assert_eq!(shadow_range(MAX_DISTANCE), None);
    }

    #[test]
    fn model_axes_match_the_ship() {
        // Das Modell hat Nase +X, oben +Y, Steuerbord +Z. Im Körpersystem von
        // `sim` ist die Nase +X und oben +Z, Steuerbord also -Y.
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
            let (eye, q) = CameraMode::Cockpit.pose(&orbit, attitude);
            assert!(close(q.rotate(-Z), to_scene(attitude.rotate(NOSE))));
            assert!(close(q.rotate(Y), to_scene(attitude.rotate(Z))));
            assert!((eye - to_scene(attitude.rotate(COCKPIT))).length() < 1e-9);
            assert_eq!(CameraMode::Orbit.pose(&orbit, attitude).0, orbit.eye());
        }
    }

    /// Schiffsorte über den Körpern mit Höhe in m, dazu zwei im freien Raum.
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
                    // Hinter dem Schiff (halbe Länge 50 m).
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

    /// Abstand zum ersten Treffer des Strahls vom Ursprung.
    fn hit(ray: Vec3, p: Placement) -> Option<f64> {
        let along = ray.dot(p.position);
        let inside = p.radius * p.radius - (p.position.dot(p.position) - along * along);
        (inside > 0.0 && along > 0.0).then(|| along - inside.sqrt())
    }

    #[test]
    fn nearer_bodies_still_cover_farther_ones() {
        // Sonne und Mond knapp hinter dem Erdrand, aus 400 km Höhe.
        let r = Body::Earth.radius();
        let earth = Vec3::new(0.0, -(r + 400e3), 0.0);
        let limb = (r / (r + 400e3)).asin();
        // Winkel unter dem Waagrechten, bei dem der Erdrand liegt.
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
        // Punktförmig: unverändert bis 50 km, danach streng wachsend.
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
        // Bis auf die festgelegte Dichte zum Band gleichmäßig: Jeden Stern mit
        // 1/Dichte gewichtet, gelten dieselben Grenzen wie für eine gleichmäßig
        // besetzte Kugel.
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
        // Gleiche Flächen: die Polkappen |y| > 0,5 halten die Hälfte.
        assert!((share(&|d| d.y.abs() > 0.5) - 0.5).abs() < 0.01);
        // Ungewichtet drängen sie zum Band und dort zum Zentrum.
        let pole = |s: &Star| frame.local(s.direction).z.abs();
        let near = count(&|s| pole(s) < 0.25);
        // Gleichmäßig wären es je 25 % der Kugel.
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
        // Je Größenklasse etwa 10^0,5-mal so viele Sterne.
        let brighter = |m: f64| count(&|s| s.brightness >= 10f64.powf(-0.4 * (m - BRIGHTEST)));
        for m in [3.5, 4.5, 5.5] {
            let ratio = brighter(m + 1.0) / brighter(m);
            assert!((2.6..3.8).contains(&ratio), "{m}: {ratio}");
        }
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
                    // Nur angehoben, wenn nötig, und dann nur bis zum Rand.
                    if (pose.0 - center).length() - radius >= 30.0 {
                        assert_eq!((eye, q), pose);
                    } else {
                        assert!(above < 30.0 + 1e-3 && eye.dot(up) > pose.0.dot(up));
                    }
                }
            }
        }
        // Genau von unten und weit weg.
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
        // Die Blickrichtung bleibt.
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
        // Gedrehte Kamera: links ist dann +Z.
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
