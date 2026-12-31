//! The looks of the rocks: a few meshes made by code from noise on an icosphere. Each is about
//! 1 m in radius; `game` scales it with the size of the rock and turns it with its spin.

use crate::{
    model::MeshData,
    noise::{fbm, ridged},
};
use sim::Vec3;

/// Number of different shapes.
pub const SHAPES: usize = 4;
/// How often the faces of the icosahedron are split.
const LEVELS: u32 = 3;
const SEED: u64 = 0x726f_636b;

/// Corners and triangles of the icosphere.
fn icosphere() -> (Vec<Vec3>, Vec<[usize; 3]>) {
    let t = (1.0 + 5.0_f64.sqrt()) / 2.0;
    let mut points: Vec<Vec3> = [
        [-1.0, t, 0.0],
        [1.0, t, 0.0],
        [-1.0, -t, 0.0],
        [1.0, -t, 0.0],
        [0.0, -1.0, t],
        [0.0, 1.0, t],
        [0.0, -1.0, -t],
        [0.0, 1.0, -t],
        [t, 0.0, -1.0],
        [t, 0.0, 1.0],
        [-t, 0.0, -1.0],
        [-t, 0.0, 1.0],
    ]
    .map(|[x, y, z]| Vec3::new(x, y, z).normalize())
    .to_vec();
    let mut faces: Vec<[usize; 3]> = vec![
        [0, 11, 5],
        [0, 5, 1],
        [0, 1, 7],
        [0, 7, 10],
        [0, 10, 11],
        [1, 5, 9],
        [5, 11, 4],
        [11, 10, 2],
        [10, 7, 6],
        [7, 1, 8],
        [3, 9, 4],
        [3, 4, 2],
        [3, 2, 6],
        [3, 6, 8],
        [3, 8, 9],
        [4, 9, 5],
        [2, 4, 11],
        [6, 2, 10],
        [8, 6, 7],
        [9, 8, 1],
    ];
    for _ in 0..LEVELS {
        let mut middles = std::collections::HashMap::new();
        let mut finer = Vec::with_capacity(faces.len() * 4);
        for [a, b, c] in faces {
            let mut middle = |i: usize, j: usize| {
                *middles.entry((i.min(j), i.max(j))).or_insert_with(|| {
                    points.push(((points[i] + points[j]) * 0.5).normalize());
                    points.len() - 1
                })
            };
            let (ab, bc, ca) = (middle(a, b), middle(b, c), middle(c, a));
            finer.extend([[a, ab, ca], [b, bc, ab], [c, ca, bc], [ab, bc, ca]]);
        }
        faces = finer;
    }
    (points, faces)
}

/// The mesh of one shape: lumpy, with flat faces that catch the light and a mottled dark
/// grey-brown in the vertex colours (linear).
pub fn rock_mesh(shape: usize) -> MeshData {
    let shape = shape % SHAPES;
    let seed = SEED + 17 * shape as u64;
    let stretch = [[1.2, 0.9, 0.85], [1.0, 1.05, 0.8], [1.3, 0.8, 0.9], [0.95, 0.95, 1.0]][shape];
    let (points, faces) = icosphere();
    let shaped: Vec<Vec3> = points
        .iter()
        .map(|&u| {
            let lumps = 0.45 * fbm(u * 1.4, 3, seed);
            let edges = 0.22 * ridged(u * 2.3, 3, seed + 5);
            let r = 0.9 + lumps + edges;
            Vec3::new(u.x * stretch[0], u.y * stretch[1], u.z * stretch[2]) * r
        })
        .collect();
    // To a mean radius of 1.
    let mean = shaped.iter().map(|p| p.length()).sum::<f64>() / shaped.len() as f64;
    let mut mesh = MeshData::default();
    for face in faces {
        let [a, b, c] = face.map(|i| shaped[i] * (1.0 / mean));
        let flat = (b - a).cross(c - a).normalize();
        for (i, p) in face.into_iter().zip([a, b, c]) {
            // Mostly the face, a little rounded.
            let normal = (flat * 0.75 + p.normalize() * 0.25).normalize();
            let index = mesh.vertex(p, normal);
            mesh.indices.push(index);
            let u = points[i];
            let shade = 1.0 + 0.9 * fbm(u * 3.1, 3, seed + 9);
            let warm = fbm(u * 1.7, 2, seed + 11).clamp(-0.5, 0.5);
            let level = 0.105 * shade.clamp(0.45, 1.7);
            let color = [level * (1.08 + 0.35 * warm), level, level * (0.9 - 0.25 * warm)];
            mesh.colors.push([color[0] as f32, color[1] as f32, color[2] as f32, 1.0]);
        }
    }
    mesh
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shapes_are_closed_lumps_of_about_one_metre() {
        for shape in 0..SHAPES {
            let mesh = rock_mesh(shape);
            assert_eq!(mesh.indices.len(), 3 * 20 * 4_usize.pow(LEVELS));
            assert_eq!(mesh.positions.len(), mesh.colors.len());
            let radii: Vec<f32> = mesh
                .positions
                .iter()
                .map(|p| p.iter().map(|x| x * x).sum::<f32>().sqrt())
                .collect();
            assert!(radii.iter().all(|&r| (0.45..1.9).contains(&r)), "{shape}: {radii:?}");
            let mean = radii.iter().sum::<f32>() / radii.len() as f32;
            assert!((mean - 1.0).abs() < 0.05, "{shape}: {mean}");
            // Faces look outwards.
            for t in mesh.indices.chunks(3) {
                let p = mesh.positions[t[0] as usize];
                let n = mesh.normals[t[0] as usize];
                assert!(p[0] * n[0] + p[1] * n[1] + p[2] * n[2] > 0.0, "{shape}");
            }
            assert_eq!(mesh, rock_mesh(shape));
        }
        assert_ne!(rock_mesh(0).positions, rock_mesh(1).positions);
    }
}
