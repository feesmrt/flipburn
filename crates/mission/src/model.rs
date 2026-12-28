//! Netze der Schiffsansicht als reine Zahlenfelder: Abgasstrahl und Sterne
//! (Himmelskörper: `globe`); `game` wandelt sie nur in Bevy-Netze. Das Schiff selbst kommt aus
//! `kestrel.glb`.
//!
//! Alle Angaben in Szenenachsen und m. Dreiecke laufen von außen gesehen gegen
//! den Uhrzeiger.

use crate::scene::Star;
use sim::Vec3;
use std::f64::consts::TAU;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct MeshData {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    /// Leer oder je Ecke eine lineare RGBA-Farbe, auch über 1 für Bloom.
    pub colors: Vec<[f32; 4]>,
    /// Leer oder je Ecke Kartenkoordinaten.
    pub uvs: Vec<[f32; 2]>,
    pub indices: Vec<u32>,
}

fn f32s(v: Vec3) -> [f32; 3] {
    [v.x as f32, v.y as f32, v.z as f32]
}

impl MeshData {
    pub(crate) fn vertex(&mut self, position: Vec3, normal: Vec3) -> u32 {
        self.positions.push(f32s(position));
        self.normals.push(f32s(normal));
        self.positions.len() as u32 - 1
    }

    fn append(&mut self, other: MeshData) {
        let base = self.positions.len() as u32;
        self.positions.extend(other.positions);
        self.normals.extend(other.normals);
        self.colors.extend(other.colors);
        self.uvs.extend(other.uvs);
        self.indices.extend(other.indices.into_iter().map(|i| base + i));
    }

    /// Rotationskörper um die X-Achse. `profile` sind Punkte
    /// (x, Radius). Läuft das Profil nach +x, zeigt die Fläche nach außen,
    /// sonst nach innen. Entlang des Profils bleiben die Kanten hart.
    fn lathe(mut self, profile: &[(f64, f64)], sides: u32) -> Self {
        for w in profile.windows(2) {
            let [(x0, r0), (x1, r1)] = [w[0], w[1]];
            let slope = Vec3::new(r0 - r1, x1 - x0, 0.0).normalize();
            let base = self.positions.len() as u32;
            for i in 0..=sides {
                let (s, c) = (TAU * f64::from(i % sides) / f64::from(sides)).sin_cos();
                let normal = Vec3::new(slope.x, slope.y * c, slope.y * s);
                for (x, r) in [(x0, r0), (x1, r1)] {
                    self.vertex(Vec3::new(x, r * c, r * s), normal);
                }
            }
            for i in 0..sides {
                let a = base + 2 * i;
                self.indices.extend([a, a + 3, a + 1, a, a + 2, a + 3]);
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

/// Maße des Schiffsmodells (`kestrel.glb`) in m. Nase auf +X, die Mitte liegt
/// im Ursprung, der Düsenmund bei `TAIL_X`.
pub const NOSE_X: f64 = 50.0;
pub const TAIL_X: f64 = -50.0;

/// Farbe des Strahls an der Wurzel in der Mitte, linear und über 1 für Bloom.
const PLUME_PEAK: [f64; 3] = [8.0, 9.5, 12.0];
/// Farbfaktor der äußersten Hülle; nach innen geht er gegen Weiß.
const PLUME_RIM: [f64; 3] = [0.3, 0.55, 1.0];
const PLUME_SHELLS: u32 = 32;
/// Kaltes Gas: heller als der Lack in der Sonne, aber kaum mit Streulicht.
const PUFF_PEAK: [f64; 3] = [2.2, 2.6, 3.2];
const PUFF_RIM: [f64; 3] = [0.6, 0.8, 1.0];
const PUFF_SHELLS: u32 = 12;
const PLUME_RINGS: u32 = 14;
const PLUME_SIDES: u32 = 24;

/// Abgasstrahl mit Länge 1 nach -X und Radius 1 am Anfang; `game` streckt ihn
/// und zeichnet additiv. Ineinanderliegende Hüllen ohne Deckel: Bei
/// Querabstand b trifft ein Sehstrahl jede mit Radius über b einmal, die Summe
/// folgt (1-b²)³. Die Farbe verblasst zur Spitze bis auf Schwarz.
pub fn plume() -> MeshData {
    beam(PLUME_SHELLS, PLUME_PEAK, PLUME_RIM, |u| (1.0 - u).powf(0.75))
}

/// Gasstoß einer Steuerdüse: wie [`plume`], aber schwächer und zur Spitze hin
/// aufgeweitet, Radius 1 am Ende.
pub fn puff() -> MeshData {
    beam(PUFF_SHELLS, PUFF_PEAK, PUFF_RIM, |u| 0.3 + 0.7 * u)
}

/// `width` ist der Radius beim Anteil u der Länge, von 0 an der Wurzel bis 1.
fn beam(count: u32, peak: [f64; 3], rim: [f64; 3], width: impl Fn(f64) -> f64) -> MeshData {
    let falloff = |b: f64| (1.0 - b * b).powi(3);
    let shells: Vec<(f64, [f64; 3])> = (1..=count)
        .map(|k| {
            let [inner, s] = [k - 1, k].map(|i| f64::from(i) / f64::from(count));
            let weight = falloff(inner) - falloff(s);
            (s, rim.map(|rim| weight * (1.0 + (rim - 1.0) * s)))
        })
        .collect();
    // Die Tönung nimmt Licht weg; so bleibt die Mitte trotzdem beim Spitzenwert.
    let total: [f64; 3] = std::array::from_fn(|c| shells.iter().map(|(_, w)| w[c]).sum());

    let mut mesh = MeshData::default();
    for (s, weight) in shells {
        let profile: Vec<(f64, f64)> = (0..PLUME_RINGS)
            .map(|i| {
                let u = 1.0 - f64::from(i) / f64::from(PLUME_RINGS - 1);
                (-u, s * width(u))
            })
            .collect();
        let color: [f64; 3] = std::array::from_fn(|c| peak[c] * weight[c] / total[c]);
        mesh.append(MeshData::default().lathe(&profile, PLUME_SIDES).paint(|p| {
            let fade = (1.0 + f64::from(p[0])).clamp(0.0, 1.0).powi(2);
            color.map(|x| (x * fade) as f32)
        }));
    }
    mesh
}

/// Ort der Strahlwurzel im Schiff und Maße (Länge, Radius) bei Schub 0 bis 1.
/// `None`: kein Strahl.
pub fn plume_shape(exhaust: f64) -> Option<(Vec3, f64, f64)> {
    let e = exhaust.clamp(0.0, 1.0);
    (e > 0.0).then(|| (Vec3::new(TAIL_X + 1.0, 0.0, 0.0), 30.0 + 250.0 * e, 3.0 + 3.0 * e))
}

/// Licht auf der Nachtseite, damit Körper sichtbar bleiben.
pub const NIGHT: f32 = 0.03;

/// Ecken am Rand eines Sterns.
const STAR_RIM: u32 = 8;

/// Alle Sterne als ein Netz kleiner runder Fächer im Abstand `distance` um den
/// Ursprung, der Mitte zugewandt. Die Farbe fällt zum Rand auf Schwarz, `game`
/// zeichnet additiv. `pixel_angle` ist der Sehwinkel eines Pixels.
pub fn star_mesh(stars: &[Star], distance: f64, pixel_angle: f64) -> MeshData {
    let mut mesh = MeshData::default();
    for star in stars {
        let n = star.direction;
        let other =
            if n.y.abs() < 0.9 { Vec3::new(0.0, 1.0, 0.0) } else { Vec3::new(1.0, 0.0, 0.0) };
        // (u, v) sind von der Mitte aus gesehen rechts und oben.
        let u = n.cross(other).normalize();
        let v = u.cross(n);
        let radius = distance * pixel_angle * (0.8 + 1.4 * star.brightness.powf(0.3));
        let center = mesh.vertex(n * distance, -n);
        let level = (10.0 * star.brightness.powf(0.6)) as f32;
        let [r, g, b] = star.color.map(|x| x * level);
        mesh.colors.push([r, g, b, 1.0]);
        for k in 0..STAR_RIM {
            let (s, c) = (TAU * f64::from(k) / f64::from(STAR_RIM)).sin_cos();
            mesh.vertex(n * distance + (u * c + v * s) * radius, -n);
            mesh.colors.push([0.0, 0.0, 0.0, 1.0]);
            let next = (k + 1) % STAR_RIM;
            mesh.indices.extend([center, center + 1 + k, center + 1 + next]);
        }
    }
    mesh
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::stars;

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
        check(&plume());
        check(&puff());
        check(&star_mesh(&stars(500, 3), 2e7, 1.6e-3));
    }

    #[test]
    fn plume_follows_the_throttle() {
        assert_eq!(plume_shape(0.0), None);
        let (root, short, _) = plume_shape(0.1).unwrap();
        // Kurz hinter dem Düsenmund, noch in der offenen Düse.
        assert!(root.x > TAIL_X && root.x < TAIL_X + 8.0 && short < plume_shape(1.0).unwrap().1);
        assert_eq!(plume_shape(3.0), plume_shape(1.0));
        let mesh = plume();
        assert!(mesh.positions.iter().all(|p| (-1.0..=0.0).contains(&p[0])));
    }

    #[test]
    fn plume_shells_add_up_to_a_soft_beam() {
        let mesh = plume();
        let shell = mesh.positions.len() / PLUME_SHELLS as usize;
        // Je Hülle eine Ecke am Anfang bei x = 0.
        let roots: Vec<[f32; 4]> = mesh
            .positions
            .chunks(shell)
            .zip(mesh.colors.chunks(shell))
            .map(|(p, c)| c[p.iter().position(|p| p[0] == 0.0).unwrap()])
            .collect();
        assert_eq!(roots.len(), PLUME_SHELLS as usize);
        for (c, peak) in PLUME_PEAK.into_iter().enumerate() {
            let sum: f64 = roots.iter().map(|r| f64::from(r[c])).sum();
            assert!((sum - peak).abs() < 1e-5, "{sum} {peak}");
            assert!(f64::from(roots.last().unwrap()[c]) < 0.02 * peak);
        }
        for (p, color) in mesh.positions.iter().zip(&mesh.colors) {
            if p[0] == -1.0 {
                assert_eq!(color[..3], [0.0; 3]);
            }
        }
    }

    #[test]
    fn stars_surround_the_camera() {
        let sky = stars(100, 1);
        let mesh = star_mesh(&sky, 1000.0, 1e-3);
        assert_eq!((mesh.positions.len(), mesh.indices.len()), (900, 2400));
        for (fan, star) in mesh.positions.chunks(9).zip(&sky) {
            assert!((v(fan[0]) - star.direction * 1000.0).length() < 1e-3);
        }
    }

    #[test]
    fn bright_stars_stand_out() {
        let mesh = star_mesh(&stars(6000, 1), 1000.0, 1e-3);
        let centers = mesh.colors.iter().step_by(9);
        let levels: Vec<f32> = centers.map(|c| c[0] + c[1] + c[2]).collect();
        let max = levels.iter().copied().fold(0.0, f32::max);
        let min = levels.iter().copied().fold(f32::INFINITY, f32::min);
        assert!(max > 50.0 * min, "{max} {min}");
    }
}
