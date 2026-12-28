//! Netze der Schiffsansicht als reine Zahlenfelder: Schiff, Abgasstrahl,
//! Himmelskörper und Sterne. `game` wandelt sie nur in Bevy-Netze.
//!
//! Alle Angaben in Szenenachsen und m. Dreiecke laufen von außen gesehen gegen
//! den Uhrzeiger.

use crate::scene::{Star, to_scene};
use sim::{Quat, Vec3};
use std::f64::consts::{PI, TAU};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct MeshData {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    /// Leer oder je Ecke eine lineare RGBA-Farbe, auch über 1 für Bloom.
    pub colors: Vec<[f32; 4]>,
    pub indices: Vec<u32>,
}

fn f32s(v: Vec3) -> [f32; 3] {
    [v.x as f32, v.y as f32, v.z as f32]
}

impl MeshData {
    fn vertex(&mut self, position: Vec3, normal: Vec3) -> u32 {
        self.positions.push(f32s(position));
        self.normals.push(f32s(normal));
        self.positions.len() as u32 - 1
    }

    /// Ecken eines ebenen Vierecks, von vorn gesehen gegen den Uhrzeiger.
    fn quad(&mut self, corners: [Vec3; 4], normal: Vec3) {
        let [a, b, c, d] = corners.map(|p| self.vertex(p, normal));
        self.indices.extend([a, b, c, a, c, d]);
    }

    /// Rotationskörper um die X-Achse durch `offset`. `profile` sind Punkte
    /// (x, Radius). Läuft das Profil nach +x, zeigt die Fläche nach außen,
    /// sonst nach innen. Entlang des Profils bleiben die Kanten hart.
    fn lathe(mut self, offset: Vec3, profile: &[(f64, f64)], sides: u32) -> Self {
        for w in profile.windows(2) {
            let [(x0, r0), (x1, r1)] = [w[0], w[1]];
            let slope = Vec3::new(r0 - r1, x1 - x0, 0.0).normalize();
            let base = self.positions.len() as u32;
            for i in 0..=sides {
                let (s, c) = (TAU * f64::from(i % sides) / f64::from(sides)).sin_cos();
                let normal = Vec3::new(slope.x, slope.y * c, slope.y * s);
                for (x, r) in [(x0, r0), (x1, r1)] {
                    self.vertex(offset + Vec3::new(x, r * c, r * s), normal);
                }
            }
            for i in 0..sides {
                let a = base + 2 * i;
                self.indices.extend([a, a + 3, a + 1, a, a + 2, a + 3]);
            }
        }
        self
    }

    /// Quader mit Mitte `center` und halben Kantenlängen `half`.
    fn cuboid(mut self, center: Vec3, half: Vec3) -> Self {
        let axes =
            [Vec3::new(half.x, 0.0, 0.0), Vec3::new(0.0, half.y, 0.0), Vec3::new(0.0, 0.0, half.z)];
        for i in 0..3 {
            let (n, u, v) = (axes[i], axes[(i + 1) % 3], axes[(i + 2) % 3]);
            for sign in [1.0, -1.0] {
                let (n, u) = (n * sign, u * sign);
                let m = center + n;
                self.quad([m - u - v, m + u - v, m + u + v, m - u + v], n.normalize());
            }
        }
        self
    }

    fn paint(mut self, color: impl Fn([f32; 3]) -> [f32; 3]) -> Self {
        self.colors = self
            .positions
            .iter()
            .map(|p| {
                let [r, g, b] = color(*p);
                [r, g, b, 1.0]
            })
            .collect();
        self
    }
}

/// Oberfläche eines Schiffsteils; die Farben dazu wählt `game`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Finish {
    Hull,
    Dark,
    Tank,
    Radiator,
    /// Leuchtet selbst, Farbe liegt im Netz.
    Window,
}

/// Maße des Schiffs in m. Nase auf +X, die Mitte liegt im Ursprung.
pub const NOSE_X: f64 = 50.0;
pub const TAIL_X: f64 = -50.0;
const NOZZLE_RADIUS: f64 = 7.5;
const THROAT_X: f64 = -41.0;
const SHIELD_X: f64 = -34.0;
const SHIELD_RADIUS: f64 = 9.0;
const SPINE_RADIUS: f64 = 1.6;
const TANK_X: f64 = -30.0;
const TANK_LENGTH: f64 = 20.0;
const TANK_RADIUS: f64 = 3.6;
const TANK_OFFSET: f64 = 5.2;
const RADIATOR_X: f64 = 7.0;
const RADIATOR_HALF_LENGTH: f64 = 12.0;
const RADIATOR_SPAN: f64 = 18.0;
const DECKS_X: f64 = 21.0;
const DECKS: u32 = 5;
const DECK_HEIGHT: f64 = 4.2;
const DECK_RADIUS: f64 = 6.0;

/// Ein Fackelschiff: Glockendüse, Schattenschild, vier Tanks um ein Rückgrat,
/// zwei Radiatorflügel und vorn gestapelte Decks quer zum Schub.
pub fn ship_parts() -> Vec<(Finish, MeshData)> {
    let new = MeshData::default;
    let o = Vec3::ZERO;
    let mut parts = Vec::new();

    // Düse außen und innen.
    let bell = [(TAIL_X, NOZZLE_RADIUS), (-47.0, 6.0), (-44.0, 4.2), (THROAT_X, 2.4)];
    let inside: Vec<_> = bell.iter().rev().map(|&(x, r)| (x, r - 0.3)).collect();
    parts.push((Finish::Dark, new().lathe(o, &bell, 32).lathe(o, &inside, 32)));
    let lip = [(TAIL_X, NOZZLE_RADIUS - 0.3), (TAIL_X, NOZZLE_RADIUS)];
    parts.push((Finish::Dark, new().lathe(o, &lip, 32)));
    let engine = [(THROAT_X, 0.0), (THROAT_X, 3.5), (-36.0, 3.5), (SHIELD_X - 1.0, 2.0)];
    parts.push((Finish::Hull, new().lathe(o, &engine, 16)));
    let shield = [
        (SHIELD_X - 1.0, 0.0),
        (SHIELD_X - 1.0, SHIELD_RADIUS - 1.0),
        (SHIELD_X, SHIELD_RADIUS),
        (SHIELD_X + 0.5, 0.0),
    ];
    parts.push((Finish::Dark, new().lathe(o, &shield, 8)));

    let spine = [(SHIELD_X, SPINE_RADIUS), (DECKS_X, SPINE_RADIUS)];
    let mut frame = new().lathe(o, &spine, 8);
    let mut tanks = new();
    for (y, z) in [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)] {
        let axis = Vec3::new(0.0, y, z) * (TANK_OFFSET * std::f64::consts::FRAC_1_SQRT_2);
        let (a, b, r) = (TANK_X, TANK_X + TANK_LENGTH, TANK_RADIUS);
        let shape = [
            (a, 0.0),
            (a + 0.6, 0.6 * r),
            (a + 2.0, r),
            (b - 2.0, r),
            (b - 0.6, 0.6 * r),
            (b, 0.0),
        ];
        tanks = tanks.lathe(axis, &shape, 20);
    }
    // Spanten halten die Tanks.
    for x in [TANK_X + 3.0, TANK_X + TANK_LENGTH - 3.0] {
        for half in [Vec3::new(0.3, 3.8, 0.3), Vec3::new(0.3, 0.3, 3.8)] {
            frame = frame.cuboid(Vec3::new(x, 0.0, 0.0), half);
        }
    }
    parts.push((Finish::Tank, tanks));

    let mut radiators = new();
    let half_span = 0.5 * (RADIATOR_SPAN - 3.0);
    for side in [1.0, -1.0] {
        let center = Vec3::new(RADIATOR_X, side * (3.0 + half_span), 0.0);
        radiators = radiators.cuboid(center, Vec3::new(RADIATOR_HALF_LENGTH, half_span, 0.15));
        for dx in [-RADIATOR_HALF_LENGTH, 0.0, RADIATOR_HALF_LENGTH] {
            let pipe = Vec3::new(RADIATOR_X + dx, side * 0.5 * RADIATOR_SPAN, 0.0);
            frame = frame.cuboid(pipe, Vec3::new(0.25, 0.5 * RADIATOR_SPAN, 0.35));
        }
    }
    parts.push((Finish::Radiator, radiators));
    parts.push((Finish::Dark, frame));

    let mut decks = new();
    let mut windows = new();
    for i in 0..DECKS {
        let a = DECKS_X + DECK_HEIGHT * f64::from(i);
        let b = a + DECK_HEIGHT - 0.5;
        let r = DECK_RADIUS;
        let deck = [(a, 0.0), (a, r - 0.4), (a + 0.4, r), (b - 0.4, r), (b, r - 0.4), (b, 0.0)];
        decks = decks.lathe(o, &deck, 24);
        decks = decks.lathe(o, &[(b, 4.0), (b + 0.5, 4.0)], 24);
        for k in 0..12 {
            let (s, c) = (TAU * (f64::from(k) + 0.5) / 12.0).sin_cos();
            let out = Vec3::new(0.0, c, s);
            let side = Vec3::new(0.0, -s, c) * 0.5;
            // Knapp vor der ebenen Seite des 24-Ecks.
            let m = out * (r + 0.02) + Vec3::new(a + 0.5 * (b - a), 0.0, 0.0);
            let up = Vec3::new(0.35, 0.0, 0.0);
            windows.quad([m - side - up, m + side - up, m + side + up, m - side + up], out);
        }
    }
    let top = DECKS_X + DECK_HEIGHT * f64::from(DECKS);
    let nose = [(top, 5.5), (top + 3.0, 4.0), (NOSE_X - 2.0, 1.8), (NOSE_X - 2.0, 1.2)];
    decks = decks.lathe(o, &[(top, 0.0), (top, 5.5)], 24).lathe(o, &nose, 24);
    parts.push((Finish::Hull, decks));
    parts.push((Finish::Window, windows.paint(|_| [2.5, 1.9, 1.0])));
    let port = [(NOSE_X - 2.0, 1.2), (NOSE_X, 1.2), (NOSE_X, 0.0)];
    let mut fittings = new().lathe(o, &port, 16);
    // Steuerdüsen vorn und hinten.
    for (x, r) in [(DECKS_X + 1.0, DECK_RADIUS), (TANK_X - 2.0, SPINE_RADIUS + 3.0)] {
        for (y, z) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
            let center = Vec3::new(x, y * r, z * r);
            fittings = fittings.cuboid(center, Vec3::new(0.7, 0.7, 0.7));
        }
    }
    parts.push((Finish::Dark, fittings));
    parts
}

/// Abgasstrahl mit Länge 1 nach -X und Radius 1 am Anfang; `game` streckt ihn.
/// Die Farbe verblasst zur Spitze hin.
pub fn plume() -> MeshData {
    let profile = [(-1.0, 0.0), (-0.6, 0.45), (-0.25, 0.8), (0.0, 1.0), (0.0, 0.0)];
    MeshData::default().lathe(Vec3::ZERO, &profile, 24).paint(|p| {
        let near = (1.0 + p[0]).clamp(0.0, 1.0).powi(2);
        [0.15 + 6.0 * near, 0.25 + 9.0 * near, 0.7 + 14.0 * near]
    })
}

/// Ort der Strahlwurzel im Schiff und Maße (Länge, Radius) bei Schub 0 bis 1.
/// `None`: kein Strahl.
pub fn plume_shape(exhaust: f64) -> Option<(Vec3, f64, f64)> {
    let e = exhaust.clamp(0.0, 1.0);
    (e > 0.0).then(|| (Vec3::new(TAIL_X + 1.0, 0.0, 0.0), 30.0 + 250.0 * e, 3.0 + 3.0 * e))
}

/// Licht auf der Nachtseite, damit Körper sichtbar bleiben.
pub const NIGHT: f32 = 0.03;

/// Lambert-Helligkeit zur Normalen bei Licht aus +Y.
pub fn shade(normal: [f32; 3]) -> f32 {
    NIGHT + (1.0 - NIGHT) * normal[1].max(0.0)
}

/// Einheitskugel mit glatten Normalen, Pole auf ±Y. Bei gerader Zahl `stacks`
/// liegt ein Ring genau auf der Tag-Nacht-Grenze.
fn sphere(sectors: u32, stacks: u32) -> MeshData {
    let mut mesh = MeshData::default();
    for i in 0..=stacks {
        let (s, c) = (PI * f64::from(i) / f64::from(stacks)).sin_cos();
        for j in 0..=sectors {
            let (z, x) = (TAU * f64::from(j % sectors) / f64::from(sectors)).sin_cos();
            let p = Vec3::new(s * x, c, s * z);
            mesh.vertex(p, p);
        }
    }
    let row = sectors + 1;
    for i in 0..stacks {
        for j in 0..sectors {
            let a = i * row + j;
            mesh.indices.extend([a, a + 1, a + row, a + 1, a + row + 1, a + row]);
        }
    }
    mesh
}

/// Kugel für Planeten und Mond mit eingerechnetem Licht aus +Y.
pub fn shaded_sphere() -> MeshData {
    let mut mesh = sphere(96, 64);
    mesh.colors = mesh.normals.iter().map(|&n| [shade(n), shade(n), shade(n), 1.0]).collect();
    mesh
}

/// Selbstleuchtende Kugel.
pub fn sun_sphere() -> MeshData {
    sphere(64, 32).paint(|_| [20.0, 16.0, 9.0])
}

/// Drehung in der Szene, die das eingerechnete Licht eines Körpers am Ort
/// `position` (Ekliptik) zur Sonne wendet.
pub fn sun_facing(position: Vec3) -> Quat {
    let up = Vec3::new(0.0, 1.0, 0.0);
    let sun = to_scene(-position).normalize();
    let axis = up.cross(sun);
    let angle = axis.length().atan2(up.dot(sun));
    // Genau gegenüber taugt jede Querachse.
    let axis = if axis.length() > 1e-12 { axis } else { Vec3::new(1.0, 0.0, 0.0) };
    Quat::from_axis_angle(axis, angle)
}

/// Alle Sterne als ein Netz kleiner Quadrate im Abstand `distance` um den
/// Ursprung, der Mitte zugewandt. `pixel_angle` ist der Sehwinkel eines Pixels.
pub fn star_mesh(stars: &[Star], distance: f64, pixel_angle: f64) -> MeshData {
    let mut mesh = MeshData::default();
    for star in stars {
        let n = star.direction;
        let other =
            if n.y.abs() < 0.9 { Vec3::new(0.0, 1.0, 0.0) } else { Vec3::new(1.0, 0.0, 0.0) };
        let u = n.cross(other).normalize();
        let v = u.cross(n);
        let half = distance * pixel_angle * (0.6 + 0.9 * star.brightness.powf(0.25));
        let (c, u, v) = (n * distance, u * half, v * half);
        // (u, v) sind von der Mitte aus gesehen rechts und oben.
        mesh.quad([c - u - v, c + u - v, c + u + v, c - u + v], -n);
        // Schwache Sterne angehoben, sonst sieht man sie nicht.
        let level = (0.08 + 2.0 * star.brightness.powf(0.4)) as f32;
        let [r, g, b] = star.color.map(|x| x * level);
        mesh.colors.extend([[r, g, b, 1.0]; 4]);
    }
    mesh
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::{self, stars};

    fn v(p: [f32; 3]) -> Vec3 {
        Vec3::new(p[0].into(), p[1].into(), p[2].into())
    }

    /// Indizes gültig, Normalen normiert, Drehsinn passt zur Normalen.
    fn check(mesh: &MeshData) {
        assert_eq!(mesh.positions.len(), mesh.normals.len());
        assert!(mesh.colors.is_empty() || mesh.colors.len() == mesh.positions.len());
        assert!(!mesh.indices.is_empty() && mesh.indices.len().is_multiple_of(3));
        assert!(mesh.normals.iter().all(|&n| (v(n).length() - 1.0).abs() < 1e-5));
        for t in mesh.indices.chunks(3) {
            let [a, b, c] = [t[0], t[1], t[2]].map(|i| v(mesh.positions[i as usize]));
            let face = (b - a).cross(c - a);
            let size = (b - a).length() * (c - a).length();
            // Am Pol und an Spitzen entartete Dreiecke zählen nicht.
            if face.length() > 1e-4 * size {
                for &i in t {
                    assert!(face.dot(v(mesh.normals[i as usize])) > 0.0, "{a:?} {b:?} {c:?}");
                }
            }
        }
    }

    #[test]
    fn meshes_face_outwards() {
        for (_, part) in ship_parts() {
            check(&part);
        }
        for mesh in [plume(), shaded_sphere(), sun_sphere()] {
            check(&mesh);
        }
        check(&star_mesh(&stars(500, 3), 2e7, 1.6e-3));
    }

    #[test]
    fn ship_is_about_100_m_and_inside_the_camera_orbit() {
        let parts = ship_parts();
        let all: Vec<Vec3> =
            parts.iter().flat_map(|(_, m)| m.positions.iter().map(|&p| v(p))).collect();
        let min = all.iter().map(|p| p.x).fold(f64::INFINITY, f64::min);
        let max = all.iter().map(|p| p.x).fold(-f64::INFINITY, f64::max);
        assert_eq!((min, max), (TAIL_X, NOSE_X));
        assert!(all.iter().all(|p| p.length() < scene::MIN_DISTANCE));
    }

    #[test]
    fn plume_follows_the_throttle() {
        assert_eq!(plume_shape(0.0), None);
        let (root, short, _) = plume_shape(0.1).unwrap();
        assert!(root.x < THROAT_X && short < plume_shape(1.0).unwrap().1);
        assert_eq!(plume_shape(3.0), plume_shape(1.0));
        let mesh = plume();
        assert!(mesh.positions.iter().all(|p| (-1.0..=0.0).contains(&p[0])));
    }

    #[test]
    fn baked_light_shows_correct_phases() {
        assert_eq!(shade([0.0, 1.0, 0.0]), 1.0);
        assert_eq!(shade([1.0, 0.0, 0.0]), NIGHT);
        assert_eq!(shade([0.0, -1.0, 0.0]), NIGHT);
        assert!((shade([0.0, 0.5, 0.0]) - 0.515).abs() < 1e-6);
        let up = Vec3::new(0.0, 1.0, 0.0);
        for pos in [
            Vec3::new(1.0, 0.0, 0.0),
            Vec3::new(-3.0, 4.0, 0.5),
            Vec3::new(0.0, 0.0, 1.0),
            Vec3::new(0.0, 0.0, -1.0),
        ] {
            let sun = to_scene(-pos).normalize();
            assert!((sun_facing(pos * 1e11).rotate(up) - sun).length() < 1e-12, "{pos:?}");
        }
    }

    #[test]
    fn stars_surround_the_camera() {
        let sky = stars(100, 1);
        let mesh = star_mesh(&sky, 1000.0, 1e-3);
        assert_eq!((mesh.positions.len(), mesh.indices.len()), (400, 600));
        for (quad, star) in mesh.positions.chunks(4).zip(&sky) {
            let mid = quad.iter().fold(Vec3::ZERO, |a, &p| a + v(p)) * 0.25;
            assert!((mid - star.direction * 1000.0).length() < 1e-3);
        }
    }
}
