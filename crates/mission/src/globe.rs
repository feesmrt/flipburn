//! Himmelskörper der Schiffsansicht: Netze mit Kartenkoordinaten, Aussehen je
//! Körper und Ladeschwellen; `game` zeichnet nur.

use crate::{model::MeshData, scene::to_scene};
use sim::{Body, Vec3};
use std::f64::consts::{PI, TAU};

/// Richtung im körperfesten System zu Länge (nach Osten) und Breite in rad.
pub fn surface_direction(lon: f64, lat: f64) -> Vec3 {
    Vec3::new(lat.cos() * lon.cos(), lat.cos() * lon.sin(), lat.sin())
}

/// Einheitskugel für plattkarten: Länge 0 in der Bildmitte, Osten nach rechts,
/// Norden oben. Die Ecken liegen in Szenenachsen, `quat_to_scene(orientation)`
/// dreht die Kugel also richtig. Der 180. Meridian ist doppelt (u = 0 und 1),
/// jede Spalte hat ihre eigene Polecke in der Mitte ihres Dreiecks.
pub fn globe(sectors: u32, stacks: u32) -> MeshData {
    let mut mesh = MeshData::default();
    let n = f64::from(sectors);
    for i in 0..=stacks {
        let v = f64::from(i) / f64::from(stacks);
        let lat = PI * (0.5 - v);
        for j in 0..=sectors {
            // Modulo: beide Ränder der Naht sind bitgleich derselbe Ort.
            let lon = TAU * f64::from(j % sectors) / n - PI;
            let p = to_scene(surface_direction(lon, lat));
            mesh.vertex(p, p);
            let shift = if i == 0 {
                -0.5
            } else if i == stacks {
                0.5
            } else {
                0.0
            };
            mesh.uvs.push([((f64::from(j) + shift) / n) as f32, v as f32]);
        }
    }
    let row = sectors + 1;
    for i in 0..stacks {
        for j in 0..sectors {
            let a = i * row + j;
            // Am Pol ist eines der beiden Dreiecke entartet.
            if i > 0 {
                mesh.indices.extend([a, a + row, a + 1]);
            }
            if i + 1 < stacks {
                mesh.indices.extend([a + 1, a + row, a + row + 1]);
            }
        }
    }
    mesh
}

/// Kartenkoordinaten zu einer Richtung vom Mittelpunkt (körperfest, in
/// Szenenachsen), passend zu [`globe`]. Referenz zu `planet.wgsl`.
pub fn map_uv(local: Vec3) -> [f64; 2] {
    let d = local.normalize();
    [0.5 + (-d.z).atan2(d.x) / TAU, 0.5 - d.y.clamp(-1.0, 1.0).asin() / PI]
}

/// Mindesthöhe des Auges in Körperradien (bei der Erde gut 1 m), damit der
/// Boden auch dann bleibt, wenn die Kamera in ihm steckt.
const LOWEST_EYE: f64 = 2e-7;

/// Richtung und Höhe in Körperradien eines Auges am Ort `from_center`.
pub fn eye_above(from_center: Vec3, radius: f64) -> (Vec3, f64) {
    let distance = from_center.length();
    if distance > 0.0 {
        let height = ((distance - radius) / radius).max(LOWEST_EYE);
        (from_center * (1.0 / distance), height)
    } else {
        (Vec3::new(0.0, 1.0, 0.0), LOWEST_EYE)
    }
}

/// Radien in m am linken und rechten Rand von `saturn_ring.png`. An den Kanten
/// der Karte abgemessen: Außenrand des B-Rings (117.580 km), Enckelücke
/// (133.590 km), Außenrand des A-Rings (136.775 km); Fehler einige 100 km.
pub const RING_INNER: f64 = 69_430e3;
pub const RING_OUTER: f64 = 141_170e3;

/// Ringradien in Saturnradien.
pub fn ring_radii() -> (f64, f64) {
    let r = Body::Saturn.radius();
    (RING_INNER / r, RING_OUTER / r)
}

/// Flacher Ring in der Äquatorebene (Szene: XZ), Norden +Y. `u` läuft von innen
/// (0) nach außen (1).
pub fn ring(inner: f64, outer: f64, segments: u32) -> MeshData {
    let mut mesh = MeshData::default();
    let up = Vec3::new(0.0, 1.0, 0.0);
    for j in 0..=segments {
        let angle = TAU * f64::from(j % segments) / f64::from(segments);
        for (u, r) in [(0.0, inner), (1.0, outer)] {
            mesh.vertex(to_scene(surface_direction(angle, 0.0)) * r, up);
            mesh.uvs.push([u, 0.5]);
        }
    }
    for j in 0..segments {
        let a = 2 * j;
        mesh.indices.extend([a, a + 1, a + 3, a, a + 3, a + 2]);
    }
    mesh
}

/// Lufthülle für die Einfachstreuung (`air` und `game/src/planet.wgsl`).
///
/// Die Stärken sind optische Tiefen senkrecht durch die ganze Lufthülle, je
/// Farbe (R, G, B). Längen zählen in Körperradien.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Air {
    /// Rayleigh-Streuung der Gasmoleküle.
    pub rayleigh: [f32; 3],
    /// Streuung am Dunst oder Staub (Mie).
    pub haze: [f32; 3],
    /// Was der Dunst verschluckt.
    pub absorb: [f32; 3],
    /// Vorwärtsstreuung des Dunstes (Henyey-Greenstein), je Farbe. Die andere
    /// Hälfte streut er gleichmäßig.
    pub g: [f32; 3],
    /// Skalenhöhen von Gas und Dunst, schon überhöht.
    pub scale: f32,
    pub haze_scale: f32,
    /// Ozon: senkrechte optische Tiefe je Farbe und seine Schicht (Unter- und
    /// Oberkante über dem Boden). Es verschluckt nur und hält die Dämmerung blau.
    pub ozone: [f32; 3],
    pub ozone_layer: [f32; 2],
    /// Aufhellung des Dunststreulichts für sehr dichte, helle Wolkenluft, deren
    /// Mehrfachstreuung sonst fehlt; 1 keine.
    pub fill: f32,
    /// Zusätzlicher Hof dicht um die Sonne, je Farbe (Vorwärtskeule des
    /// feinen Staubs); mit der Sonne im Rücken fast unsichtbar.
    pub aureole: [f32; 3],
}

impl Air {
    /// Oberkante über dem Boden; dort ist die Dichte auf 0,25 % gefallen.
    pub fn top(&self) -> f32 {
        6.0 * self.scale.max(self.haze_scale)
    }
}

/// Skalenhöhe in Körperradien: echter Wert in km mal gewählter Überhöhung,
/// damit die Lufthülle im Bild zu sehen ist.
fn scale_height(body: Body, km: f64, exaggeration: f64) -> f32 {
    (km * 1e3 * exaggeration / body.radius()) as f32
}

/// Skalenhöhen nach den NASA Planetary Fact Sheets (Venus 15,9, Erde 8,5,
/// Mars 11,0, Jupiter 27, Saturn 59,5, Uranus 27,7, Neptun 19,1 bis 20,3 km). Die
/// Rayleigh-Tiefen der Erde bei 680/550/440 nm nach Bruneton und Neyret (2008).
/// Alle übrigen Stärken sind nach dem Bild gewählt, nur an Größenordnungen
/// angelehnt (Marsstaub: senkrecht 0,3 bis 1 in klaren bis staubigen Zeiten).
pub fn air(body: Body) -> Option<Air> {
    let of = |rayleigh, haze, absorb, g, km, exaggeration, haze_part: f32| {
        let scale = scale_height(body, km, exaggeration);
        Some(Air {
            rayleigh,
            haze,
            absorb,
            g,
            scale,
            haze_scale: scale * haze_part,
            ozone: [0.0; 3],
            ozone_layer: [0.0; 2],
            fill: 1.0,
            aureole: [0.0; 3],
        })
    };
    let grey = |x: f32| [x; 3];
    match body {
        Body::Sun | Body::Mercury | Body::Moon => None,
        Body::Venus => of(
            [0.001, 0.001, 0.0012],
            [0.76, 0.66, 0.46],
            [0.004, 0.11, 0.34],
            grey(0.75),
            15.9,
            3.0,
            1.0,
        )
        .map(|a| Air { fill: 2.8, ..a }),
        Body::Earth => {
            let a = of(
                [0.046, 0.108, 0.265],
                [0.016, 0.022, 0.032],
                grey(0.003),
                grey(0.76),
                8.5,
                7.0,
                0.5,
            )?;
            // Chappuis-Bande: Absorption 0,650/1,881/0,085e-6 je m in einem
            // Dreieck von 10 bis 40 km (Hillaire 2020, nach Bruneton 2017).
            // Rot von 0,650 auf 1,2 angehoben (gewählt, zum Orange hin, wo die
            // Bande am stärksten ist), sonst wird die Dämmerung violett.
            let ozone = [1.2, 1.881, 0.085].map(|k: f32| k * 1e-6 * 15e3);
            let ozone_layer = [10.0, 40.0].map(|km| scale_height(body, km, 7.0));
            Some(Air { ozone, ozone_layer, ..a })
        }
        Body::Mars => of(
            [0.001, 0.002, 0.004],
            [0.14, 0.085, 0.042],
            [0.004, 0.058, 0.10],
            // Feiner Staub beugt Blau enger nach vorn: bläuliche Dämmerung.
            [0.62, 0.70, 0.82],
            11.0,
            3.0,
            1.0,
        )
        // Gewählt: blauer Hof wie in den Dämmerungsbildern der Marsrover.
        .map(|a| Air { aureole: [0.0, 0.012, 0.05], ..a }),
        Body::Jupiter => of(
            [0.005, 0.01, 0.022],
            [0.11, 0.10, 0.085],
            [0.08, 0.10, 0.13],
            grey(0.75),
            27.0,
            15.0,
            1.0,
        ),
        Body::Saturn => of(
            [0.005, 0.01, 0.02],
            [0.12, 0.105, 0.07],
            [0.07, 0.09, 0.13],
            grey(0.75),
            59.5,
            6.0,
            1.0,
        ),
        Body::Uranus => of(
            [0.015, 0.045, 0.075],
            [0.03, 0.055, 0.065],
            [0.14, 0.04, 0.03],
            grey(0.75),
            27.7,
            6.0,
            1.0,
        ),
        Body::Neptune => of(
            [0.012, 0.04, 0.10],
            [0.02, 0.035, 0.06],
            [0.15, 0.07, 0.025],
            grey(0.75),
            19.7,
            8.0,
            1.0,
        ),
    }
}

/// Aussehen eines Körpers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    /// Karte der Oberfläche in `assets/planets`.
    pub map: &'static str,
    /// Die Karten sind übersättigt: 1 unverändert, 0 grau.
    pub saturation: f32,
    pub brightness: f32,
    /// Randverdunklung der Wolkendecke als Exponent des Blickkosinus, 0 keine:
    /// Gas über den Wolken verschluckt schräg mehr Licht.
    pub limb: f32,
}

/// Leuchtdichte der Sonnenscheibe, linear und weit über 1 für den Bloom.
pub const SUN_GLOW: [f32; 3] = [20.0, 19.0, 17.0];

pub fn look(body: Body) -> Look {
    let of = |map, saturation, brightness, limb| Look { map, saturation, brightness, limb };
    match body {
        Body::Sun => of("sun.jpg", 1.0, 1.0, 0.0),
        Body::Mercury => of("mercury.jpg", 0.9, 0.9, 0.0),
        Body::Venus => of("venus.jpg", 0.85, 1.3, 0.15),
        Body::Earth => of("earth_day.jpg", 0.85, 1.15, 0.0),
        Body::Moon => of("moon.jpg", 1.0, 0.9, 0.0),
        Body::Mars => of("mars.jpg", 0.68, 1.2, 0.0),
        Body::Jupiter => of("jupiter.jpg", 0.85, 0.95, 0.3),
        Body::Saturn => of("saturn.jpg", 0.8, 0.95, 0.3),
        Body::Uranus => of("uranus.jpg", 0.8, 0.9, 0.35),
        Body::Neptune => of("neptune.jpg", 0.65, 0.9, 0.35),
    }
}

/// Ab diesem Bildradius in Pixeln lädt die Karte.
const LOAD_PIXELS: f64 = 8.0;
/// Darunter gilt der Körper als klein; die Lücke verhindert ein Flattern.
const SMALL_PIXELS: f64 = 5.0;
/// So lange klein, dann wird die Karte freigegeben (Sekunden, Echtzeit).
const KEEP_SECONDS: f64 = 30.0;

/// Ob die Karte eines Körpers gebraucht wird. Hängt nur vom Bild ab, nicht vom
/// Zeitraffer.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Demand {
    wanted: bool,
    small: f64,
}

impl Demand {
    /// `radius`: Bildradius in Pixeln, `dt`: Dauer des Bildes in s.
    pub fn update(&mut self, radius: f64, dt: f64) -> bool {
        if radius > LOAD_PIXELS {
            *self = Self { wanted: true, small: 0.0 };
        } else if radius >= SMALL_PIXELS {
            self.small = 0.0;
        } else if self.wanted {
            self.small += dt;
            self.wanted = self.small < KEEP_SECONDS;
        }
        self.wanted
    }
}

/// Standort in `radii` Körperradien vom Mittelpunkt von `body` (Ekliptik, m),
/// für die Bildhilfe. `phase` ist der Winkel Sonne–Körper–Standort (0: volle
/// Scheibe), `elevation` die Höhe über der Ekliptik, beide im Bogenmaß.
pub fn viewpoint(body: Body, t: f64, radii: f64, phase: f64, elevation: f64) -> Vec3 {
    let center = body.position(t);
    let sun = if body == Body::Sun { Vec3::new(1.0, 0.0, 0.0) } else { (-center).normalize() };
    let side = Vec3::Z.cross(sun).normalize();
    let up = sun.cross(side);
    let flat = sun * phase.cos() + side * phase.sin();
    let direction = flat * elevation.cos() + up * elevation.sin();
    center + direction * (radii * body.radius())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::{from_scene, quat_to_scene};
    use sim::{attitude::angle_between, time::from_date};

    const DEG: f64 = PI / 180.0;

    fn v(p: [f32; 3]) -> Vec3 {
        Vec3::new(p[0].into(), p[1].into(), p[2].into())
    }

    /// Kartenkoordinaten, die das Netz in Richtung `dir` (Szene) zeigt: der
    /// Sehstrahl aus der Mitte trifft ein Dreieck, darin wird interpoliert.
    fn uv_toward(mesh: &MeshData, dir: Vec3) -> [f64; 2] {
        for t in mesh.indices.chunks(3) {
            let [a, b, c] = [t[0], t[1], t[2]].map(|i| v(mesh.positions[i as usize]));
            let n = (b - a).cross(c - a);
            let along = n.dot(a) / n.dot(dir);
            if along <= 0.0 {
                continue;
            }
            let p = dir * along;
            let part = |x: Vec3, y: Vec3| (y - x).cross(p - x).dot(n) / n.dot(n);
            let w = [part(b, c), part(c, a), part(a, b)];
            if w.iter().all(|&w| w >= -1e-6) {
                return std::array::from_fn(|k| {
                    (0..3).map(|i| w[i] * f64::from(mesh.uvs[t[i] as usize][k])).sum()
                });
            }
        }
        panic!("kein Dreieck in Richtung {dir:?}")
    }

    #[test]
    fn cities_sit_where_the_map_shows_them() {
        let mesh = globe(128, 96);
        // Länge und Breite in Grad.
        for (name, lon, lat) in [
            ("Greenwich", 0.0, 51.48),
            ("Tokio", 139.69, 35.68),
            ("New York", -74.0, 40.71),
            ("Sydney", 151.21, -33.87),
            ("Nullpunkt", 0.0, 0.0),
        ] {
            let dir = to_scene(surface_direction(lon * DEG, lat * DEG));
            let [u, w] = uv_toward(&mesh, dir);
            let expected = [(lon + 180.0) / 360.0, (90.0 - lat) / 180.0];
            assert!((u - expected[0]).abs() < 2e-3, "{name}: {u} {expected:?}");
            assert!((w - expected[1]).abs() < 2e-3, "{name}: {w} {expected:?}");
        }
    }

    #[test]
    fn shader_map_coordinates_match_the_mesh() {
        let mesh = globe(128, 96);
        for (lon, lat) in [(0.0, 0.0), (37.0, 51.0), (-122.0, -40.0), (170.0, 5.0), (91.0, 80.0)] {
            let dir = to_scene(surface_direction(lon * DEG, lat * DEG));
            let (a, b) = (map_uv(dir), uv_toward(&mesh, dir));
            assert!((a[0] - b[0]).abs() < 2e-3 && (a[1] - b[1]).abs() < 2e-3, "{a:?} {b:?}");
        }
    }

    /// Dieselbe Rechnung wie im Shader, in `f32`: Weg zum Boden in Radien.
    fn ground(up_dot_ray: f32, height: f32) -> Option<f32> {
        let b = (1.0 + height) * up_dot_ray;
        let c = height * (2.0 + height);
        let disc = b * b - c;
        (b < 0.0 && disc >= 0.0).then(|| c / (disc.sqrt() - b))
    }

    #[test]
    fn ground_stays_exact_in_f32() {
        let radius = 6_371e3;
        for metres in [2.0, 100.0, 5e3, 400e3] {
            let (_, height) = eye_above(Vec3::Z * (radius + metres), radius);
            // Senkrecht nach unten trifft man nach genau der Höhe.
            let down = f64::from(ground(-1.0, height as f32).unwrap()) * radius;
            assert!((down - metres).abs() < 1e-4 * metres, "{metres}: {down}");
            // Der Horizont liegt bei der wahren Kimmtiefe.
            let dip = (radius / (radius + metres)).acos();
            let at = |angle: f64| ground(-(angle.sin()) as f32, height as f32);
            assert!(at(dip * 1.001).is_some() && at(dip * 0.999).is_none(), "{metres}");
        }
    }

    #[test]
    fn map_is_not_mirrored() {
        // Von außen auf Länge 0 gesehen, Norden oben: u wächst nach rechts.
        let mesh = globe(128, 96);
        let out = to_scene(surface_direction(0.0, 0.0));
        let up = to_scene(Vec3::Z);
        let right = up.cross(out);
        let at = |d: Vec3| uv_toward(&mesh, (out + d * 0.2).normalize());
        assert!(at(right)[0] > at(-right)[0] + 0.05);
        assert!(at(up)[1] < at(-up)[1] - 0.1);
        // Und die Drehlage aus `sim` setzt Greenwich dorthin, wo es hingehört.
        let q = Body::Earth.orientation(0.0);
        let world = quat_to_scene(q).rotate(to_scene(surface_direction(1.0, 0.5)));
        assert!((from_scene(world) - q.rotate(surface_direction(1.0, 0.5))).length() < 1e-12);
    }

    #[test]
    fn globe_is_closed_without_a_seam_jump() {
        let (sectors, stacks) = (64, 48);
        let mesh = globe(sectors, stacks);
        assert_eq!(mesh.uvs.len(), mesh.positions.len());
        assert_eq!(mesh.indices.len() as u32, 6 * sectors * (stacks - 1));
        for t in mesh.indices.chunks(3) {
            let [a, b, c] = [t[0], t[1], t[2]].map(|i| v(mesh.positions[i as usize]));
            // Keine entarteten Dreiecke, alle nach außen.
            assert!((b - a).cross(c - a).dot(a + b + c) > 1e-6);
            let u = t.iter().map(|&i| mesh.uvs[i as usize][0]);
            let span = u.clone().fold(f32::MIN, f32::max) - u.fold(f32::MAX, f32::min);
            assert!(span <= 1.0 / sectors as f32 + 1e-6, "{span}");
        }
        let row = sectors as usize + 1;
        for i in 0..=stacks as usize {
            assert_eq!(mesh.positions[i * row], mesh.positions[i * row + sectors as usize]);
        }
    }

    #[test]
    fn ring_runs_outwards_from_inner_to_outer_edge() {
        let (inner, outer) = ring_radii();
        assert!(inner > 1.1 && outer > 2.3 && outer < 2.5, "{inner} {outer}");
        // Die Cassinische Teilung (117.580 bis 122.170 km) liegt in der Karte
        // zwischen 67 % und 74 %.
        let u = |km: f64| (km * 1e3 - RING_INNER) / (RING_OUTER - RING_INNER);
        assert!((u(117_580.0) - 0.671).abs() < 0.003 && (u(122_170.0) - 0.735).abs() < 0.003);
        let mesh = ring(inner, outer, 90);
        for (p, uv) in mesh.positions.iter().zip(&mesh.uvs) {
            let r = if uv[0] == 0.0 { inner } else { outer };
            assert!(p[1] == 0.0 && (v(*p).length() - r).abs() < 1e-5);
        }
        for t in mesh.indices.chunks(3) {
            let [a, b, c] = [t[0], t[1], t[2]].map(|i| v(mesh.positions[i as usize]));
            assert!((b - a).cross(c - a).y > 0.0);
        }
    }

    #[test]
    fn only_bodies_with_an_atmosphere_get_one() {
        for body in Body::ALL {
            let airless = matches!(body, Body::Sun | Body::Mercury | Body::Moon);
            assert_eq!(air(body).is_none(), airless, "{body:?}");
        }
    }

    #[test]
    fn maps_load_when_large_and_are_freed_after_a_while() {
        let mut demand = Demand::default();
        assert!(!demand.update(7.9, 1.0));
        assert!(demand.update(8.1, 1.0));
        // Zwischen den Schwellen bleibt sie beliebig lange.
        assert!(demand.update(6.0, 1e6));
        assert!(demand.update(1.0, 20.0));
        assert!(demand.update(9.0, 0.0) && demand.update(1.0, 20.0));
        assert!(!demand.update(1.0, 11.0));
        assert!(!demand.update(6.0, 1.0));
    }

    #[test]
    fn viewpoint_keeps_distance_and_phase() {
        let t = from_date(2035, 9, 10);
        for body in [Body::Earth, Body::Saturn, Body::Moon] {
            let center = body.position(t);
            let d = viewpoint(body, t, 3.0, 1.2, 0.0) - center;
            assert!((d.length() / body.radius() - 3.0).abs() < 1e-6);
            assert!((angle_between(d, -center) - 1.2).abs() < 1e-6);
            let up = viewpoint(body, t, 2.0, 0.0, 0.5) - center;
            assert!(up.z > 0.0 && (angle_between(up, -center) - 0.5).abs() < 1e-6);
        }
    }
}
