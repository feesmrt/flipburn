//! Meshes of the ship view as plain arrays of numbers: tube of the exhaust plume, gas puff of the thrusters and
//! stars (celestial bodies: [`crate::globe`]); `game` only turns them into Bevy meshes. The ship
//! itself comes from `kestrel.glb`.
//!
//! Everything is given in the axes of the 3D scene (or the ship model: nose along +X) and in
//! metres. Seen from outside, triangles run counter-clockwise.

use crate::fleet::{NOZZLE_RADIUS, Nozzle};
use crate::scene::Star;
use sim::Vec3;
use std::f64::consts::TAU;

/// A triangle mesh as parallel arrays, one entry per vertex.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MeshData {
    /// Vertex positions in m.
    pub positions: Vec<[f32; 3]>,
    /// Unit normals.
    pub normals: Vec<[f32; 3]>,
    /// Empty, or one linear RGBA colour per vertex, also above 1 for bloom.
    pub colors: Vec<[f32; 4]>,
    /// Empty, or texture coordinates per vertex.
    pub uvs: Vec<[f32; 2]>,
    /// Three vertex indices per triangle.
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

    /// Body of revolution around the X axis. `profile` is a list of points (x, radius). If the
    /// profile runs towards +x the surface faces outwards, otherwise inwards. The edges along the
    /// profile stay hard.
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

/// Dimensions of the model of the Kestrel (`kestrel.glb`) in m. The nose is on +X, the centre is at the
/// origin, the nozzle mouth at `TAIL_X`.
pub const NOSE_X: f64 = 50.0;
/// x of the nozzle mouth of the ship model in m, see [`NOSE_X`].
pub const TAIL_X: f64 = -50.0;

/// Radius of the tube in which the plume is drawn, in radii of the plume at its root: outside it
/// the gas no longer glows.
pub const PLUME_TUBE: f64 = 2.4;
/// Length of the plume of the Kestrel in m with the engine barely on, and what full thrust adds.
const PLUME_LENGTH: (f64, f64) = (30.0, 80.0);
/// Cold gas: brighter than the paint in sunlight, but with hardly any glare. Linear colour at the
/// root in the middle.
const PUFF_PEAK: [f64; 3] = [2.2, 2.6, 3.2];
/// Colour factor of the outermost shell; towards the inside it approaches white.
const PUFF_RIM: [f64; 3] = [0.6, 0.8, 1.0];
const PUFF_SHELLS: u32 = 12;
const PUFF_RINGS: u32 = 14;
const PUFF_SIDES: u32 = 24;

/// Closed tube of length 1 towards -X and radius 1 around the exhaust plume. `game` stretches it
/// and its shader draws the gas inside.
pub fn plume_tube() -> MeshData {
    MeshData::default().lathe(&[(-1.0, 0.0), (-1.0, 1.0), (0.0, 1.0), (0.0, 0.0)], 32)
}

/// Gas puff of a control thruster with length 1 towards -X, widening to radius 1 at the end; `game`
/// draws it additively. Nested shells without caps: at a lateral distance b a line of sight
/// crosses every shell with a radius above b once, and the sum follows (1-b²)³. The colour fades
/// to black towards the tip.
pub fn puff() -> MeshData {
    beam(PUFF_SHELLS, PUFF_PEAK, PUFF_RIM, |u| 0.3 + 0.7 * u)
}

/// `width` is the radius at the fraction u of the length, from 0 at the root to 1.
fn beam(count: u32, peak: [f64; 3], rim: [f64; 3], width: impl Fn(f64) -> f64) -> MeshData {
    let falloff = |b: f64| (1.0 - b * b).powi(3);
    let shells: Vec<(f64, [f64; 3])> = (1..=count)
        .map(|k| {
            let [inner, s] = [k - 1, k].map(|i| f64::from(i) / f64::from(count));
            let weight = falloff(inner) - falloff(s);
            (s, rim.map(|rim| weight * (1.0 + (rim - 1.0) * s)))
        })
        .collect();
    // The tint takes light away; this keeps the middle at the peak value nevertheless.
    let total: [f64; 3] = std::array::from_fn(|c| shells.iter().map(|(_, w)| w[c]).sum());

    let mut mesh = MeshData::default();
    for (s, weight) in shells {
        let profile: Vec<(f64, f64)> = (0..PUFF_RINGS)
            .map(|i| {
                let u = 1.0 - f64::from(i) / f64::from(PUFF_RINGS - 1);
                (-u, s * width(u))
            })
            .collect();
        let color: [f64; 3] = std::array::from_fn(|c| peak[c] * weight[c] / total[c]);
        mesh.append(MeshData::default().lathe(&profile, PUFF_SIDES).paint(|p| {
            let fade = (1.0 + f64::from(p[0])).clamp(0.0, 1.0).powi(2);
            color.map(|x| (x * fade) as f32)
        }));
    }
    mesh
}

/// Position of the plume's root in the ship frame and its size (length, radius) in m for one
/// engine at a power of 0 to 1 ([`crate::Voyage::jet`]). `None`: no plume.
pub fn plume_shape(nozzle: &Nozzle, power: f64) -> Option<(Vec3, f64, f64)> {
    let e = power.clamp(0.0, 1.0);
    let size = nozzle.radius / NOZZLE_RADIUS;
    let root = nozzle.mouth + Vec3::new(size, 0.0, 0.0);
    (e > 0.0).then_some((
        root,
        (PLUME_LENGTH.0 + PLUME_LENGTH.1 * e) * size,
        (4.5 + 1.5 * e) * size,
    ))
}

/// Light on the night side, so that bodies stay visible.
pub const NIGHT: f32 = 0.03;

/// Corners on the rim of a star.
const STAR_RIM: u32 = 8;

/// All stars as one mesh of small round fans at `distance` around the origin, facing the centre.
/// The colour falls to black at the rim; `game` draws additively. `pixel_angle` is the visual angle
/// of one pixel in radians.
pub fn star_mesh(stars: &[Star], distance: f64, pixel_angle: f64) -> MeshData {
    let mut mesh = MeshData::default();
    for star in stars {
        let n = star.direction;
        let other =
            if n.y.abs() < 0.9 { Vec3::new(0.0, 1.0, 0.0) } else { Vec3::new(1.0, 0.0, 0.0) };
        // (u, v) are right and up as seen from the centre.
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

    /// Indices valid, normals of unit length, winding matches the normal.
    fn check(mesh: &MeshData) {
        assert_eq!(mesh.positions.len(), mesh.normals.len());
        assert!(mesh.colors.is_empty() || mesh.colors.len() == mesh.positions.len());
        assert!(!mesh.indices.is_empty() && mesh.indices.len().is_multiple_of(3));
        assert!(mesh.normals.iter().all(|&n| (v(n).length() - 1.0).abs() < 1e-5));
        for t in mesh.indices.chunks(3) {
            let [a, b, c] = [t[0], t[1], t[2]].map(|i| v(mesh.positions[i as usize]));
            let face = (b - a).cross(c - a);
            let size = (b - a).length() * (c - a).length();
            // Triangles that degenerate at poles and tips do not count.
            if face.length() > 1e-4 * size {
                for &i in t {
                    assert!(face.dot(v(mesh.normals[i as usize])) > 0.0, "{a:?} {b:?} {c:?}");
                }
            }
        }
    }

    #[test]
    fn meshes_face_outwards() {
        check(&plume_tube());
        check(&puff());
        check(&star_mesh(&stars(500, 3), 2e7, 1.6e-3));
    }

    #[test]
    fn plume_follows_the_throttle() {
        let nozzle = &crate::fleet::design(sim::ShipId::Kestrel).nozzles[0];
        let plume_shape = |e| plume_shape(nozzle, e);
        assert_eq!(plume_shape(0.0), None);
        let (root, short, _) = plume_shape(0.1).unwrap();
        // Just behind the nozzle mouth, still inside the open nozzle.
        assert!(root.x > TAIL_X && root.x < TAIL_X + 8.0 && short < plume_shape(1.0).unwrap().1);
        assert_eq!(plume_shape(3.0), plume_shape(1.0));
        // Never much longer than the ship.
        assert!(plume_shape(1.0).unwrap().1 < 1.2 * (NOSE_X - TAIL_X));
        let mesh = plume_tube();
        assert!(mesh.positions.iter().all(|p| (-1.0..=0.0).contains(&p[0])));
    }

    #[test]
    fn puff_shells_add_up_to_a_soft_beam() {
        let mesh = puff();
        let shell = mesh.positions.len() / PUFF_SHELLS as usize;
        // One vertex per shell at the start, x = 0.
        let roots: Vec<[f32; 4]> = mesh
            .positions
            .chunks(shell)
            .zip(mesh.colors.chunks(shell))
            .map(|(p, c)| c[p.iter().position(|p| p[0] == 0.0).unwrap()])
            .collect();
        assert_eq!(roots.len(), PUFF_SHELLS as usize);
        for (c, peak) in PUFF_PEAK.into_iter().enumerate() {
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
