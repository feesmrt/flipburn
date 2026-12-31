//! The guns against the real ship: the table of mounting places against `tools/pdc/mounts.json`,
//! the shapes of `sim::hull` against the mesh of `kestrel.glb`, and no round through that mesh.

// Only parts of the shared reader are used here.
#[allow(dead_code)]
mod common;

use common::Json;
use mission::defence::{
    Defence, Env,
    mounts::{ELEVATION, MOUNTS, MUZZLE, PIVOT_HEIGHT},
};
use sim::{Quat, Vec3, attitude::NOSE, debris::Rng, hull};
use std::{
    collections::HashMap,
    io::{Read, Seek, SeekFrom},
};

struct Mesh {
    points: Vec<Vec3>,
    triangles: Vec<[usize; 3]>,
}

/// The mesh of the ship in the body frame.
fn ship() -> Mesh {
    let mut glb = common::open("kestrel.glb");
    let (json, binary, file) = (&glb.json, glb.binary, &mut glb.file);
    let mut bytes = |index: f64, size: usize| {
        let accessor = &json.at("accessors").list()[index as usize];
        let view = &json.at("bufferViews").list()[accessor.at("bufferView").number() as usize];
        let offset = view.get("byteOffset").map_or(0.0, Json::number) as u64;
        let kind = accessor.at("componentType").number() as u32;
        // 5123: u16, 5125: u32, 5126: f32.
        let width = if kind == 5123 { 2 } else { 4 };
        let mut data = vec![0; accessor.at("count").number() as usize * size * width];
        file.seek(SeekFrom::Start(binary + offset)).unwrap();
        file.read_exact(&mut data).unwrap();
        (data, width)
    };
    let mut mesh = Mesh { points: Vec::new(), triangles: Vec::new() };
    for part in json.at("meshes").list().iter().flat_map(|m| m.at("primitives").list()) {
        let base = mesh.points.len();
        let (data, _) = bytes(part.at("attributes").at("POSITION").number(), 3);
        mesh.points.extend(data.chunks(12).map(|p| {
            let [x, y, z]: [f64; 3] = std::array::from_fn(|i| {
                f64::from(f32::from_le_bytes(p[4 * i..4 * i + 4].try_into().unwrap()))
            });
            // From the axes of the scene to the body frame.
            Vec3::new(x, -z, y)
        }));
        let (data, width) = bytes(part.at("indices").number(), 1);
        let index: Vec<usize> = data
            .chunks(width)
            .map(|b| b.iter().rev().fold(0, |n, &b| n << 8 | usize::from(b)) + base)
            .collect();
        mesh.triangles.extend(index.chunks(3).map(|t| [t[0], t[1], t[2]]));
    }
    mesh
}

#[test]
fn the_table_of_mounts_is_that_of_the_tools() {
    let path = format!("{}/../../tools/pdc/mounts.json", env!("CARGO_MANIFEST_DIR"));
    let text = std::fs::read(path).unwrap();
    let json = Json::parse_bytes(&text);
    assert_eq!(json.at("pivot_height").number(), PIVOT_HEIGHT);
    let elevation = json.at("elevation_degrees").list();
    assert_eq!((elevation[0].number(), elevation[1].number()), ELEVATION);
    let mounts = json.at("mounts").list();
    assert_eq!(mounts.len(), MOUNTS.len());
    let vector = |v: &Json| {
        let [x, y, z] = v.triple();
        Vec3::new(x, y, z)
    };
    for (saved, mount) in mounts.iter().zip(MOUNTS) {
        let Json::Text(name) = saved.at("name") else { panic!() };
        assert_eq!(name, mount.name);
        assert_eq!(vector(saved.at("position")), mount.position);
        assert_eq!(vector(saved.at("up")), mount.up);
        assert!((vector(saved.at("pivot")) - mount.pivot()).length() < 1e-3);
    }
}

#[test]
fn the_frame_of_a_mount_turns_the_model_into_place() {
    for mount in MOUNTS {
        let frame = mount.frame();
        assert!((frame.rotate(Vec3::Z) - mount.up.normalize()).length() < 1e-9);
        assert!((frame.rotate(NOSE) - mount.forward()).length() < 1e-9);
        for (yaw, elevation) in [(0.3, 0.2), (-2.5, 1.2), (3.0, -0.1)] {
            let (y, e) = mount.angles(mount.direction(yaw, elevation));
            assert!((y - yaw).abs() < 1e-9 && (e - elevation).abs() < 1e-9);
        }
    }
}

#[test]
fn the_shapes_enclose_the_ship() {
    let mesh = ship();
    let mut outside = Vec::new();
    for t in &mesh.triangles {
        let [a, b, c] = t.map(|i| mesh.points[i]);
        let longest = (a - b).length().max((b - c).length()).max((c - a).length());
        // Points no further apart than half a metre.
        let n = (longest / 0.5).ceil().max(1.0) as u32;
        for i in 0..=n {
            for k in 0..=n - i {
                let p = a
                    + (b - a) * f64::from(i) * (1.0 / f64::from(n))
                    + (c - a) * f64::from(k) * (1.0 / f64::from(n));
                if !hull::contains(p) {
                    outside.push((p.x, p.y, p.z));
                }
            }
        }
    }
    assert!(outside.is_empty(), "{} outside, e.g. {:?}", outside.len(), &outside[..1]);
}

#[test]
fn the_guns_together_see_almost_everywhere_and_rest_free() {
    let count = 4000;
    let seen: Vec<usize> = (0..count)
        .map(|i| {
            let z = 1.0 - 2.0 * (f64::from(i) + 0.5) / f64::from(count);
            let turn = f64::from(i) * 2.399_963_229_728_653;
            let r = (1.0 - z * z).sqrt();
            let d = Vec3::new(r * turn.cos(), r * turn.sin(), z);
            MOUNTS.iter().filter(|m| m.reaches(d)).count()
        })
        .collect();
    let share = |least| seen.iter().filter(|&&n| n >= least).count() as f64 / f64::from(count);
    println!("at least one gun: {:.4}, two: {:.4}", share(1), share(2));
    assert!(share(1) > 0.99, "{}", share(1));
    assert!(share(2) > 0.90, "{}", share(2));
    for mount in MOUNTS {
        assert!(!hull::contains(mount.pivot()), "{}", mount.name);
        // At rest the barrels lie along the hull, pointing aft, and do not touch it.
        let muzzle = mount.pivot() + mount.direction(std::f64::consts::PI, 0.0) * MUZZLE;
        assert_eq!(hull::sweep(mount.pivot(), muzzle, 0.3), None, "{}", mount.name);
    }
}

/// Triangles by the cells of a grid they touch.
struct Grid {
    mesh: Mesh,
    cells: HashMap<[i32; 3], Vec<u32>>,
}

const CELL: f64 = 3.0;

fn cell(p: Vec3) -> [i32; 3] {
    [p.x, p.y, p.z].map(|x| (x / CELL).floor() as i32)
}

impl Grid {
    fn new(mesh: Mesh) -> Self {
        let mut cells: HashMap<[i32; 3], Vec<u32>> = HashMap::new();
        for (index, t) in mesh.triangles.iter().enumerate() {
            let [a, b, c] = t.map(|i| cell(mesh.points[i]));
            for x in a[0].min(b[0]).min(c[0])..=a[0].max(b[0]).max(c[0]) {
                for y in a[1].min(b[1]).min(c[1])..=a[1].max(b[1]).max(c[1]) {
                    for z in a[2].min(b[2]).min(c[2])..=a[2].max(b[2]).max(c[2]) {
                        cells.entry([x, y, z]).or_default().push(index as u32);
                    }
                }
            }
        }
        Self { mesh, cells }
    }

    /// Whether the segment passes through a triangle.
    fn crosses(&self, from: Vec3, to: Vec3) -> bool {
        let way = to - from;
        let steps = (way.length() / (CELL * 0.25)).ceil().max(1.0) as u32;
        let mut seen = Vec::new();
        (0..=steps).any(|i| {
            let at = cell(from + way * (f64::from(i) / f64::from(steps)));
            if seen.contains(&at) {
                return false;
            }
            seen.push(at);
            self.cells.get(&at).is_some_and(|list| {
                list.iter().any(|&t| {
                    let [a, b, c] = self.mesh.triangles[t as usize].map(|i| self.mesh.points[i]);
                    // Möller and Trumbore.
                    let (e1, e2) = (b - a, c - a);
                    let p = way.cross(e2);
                    let det = e1.dot(p);
                    if det.abs() < 1e-12 {
                        return false;
                    }
                    let s = from - a;
                    let u = s.dot(p) / det;
                    let q = s.cross(e1);
                    let v = way.dot(q) / det;
                    let along = e2.dot(q) / det;
                    u >= 0.0 && v >= 0.0 && u + v <= 1.0 && (0.0..=1.0).contains(&along)
                })
            })
        })
    }
}

#[test]
fn no_round_passes_through_the_ship() {
    let grid = Grid::new(ship());
    // A segment through the hull is found.
    assert!(grid.crosses(Vec3::new(-27.0, 0.0, 30.0), Vec3::new(-27.0, 0.0, -30.0)));
    let (mut rounds, mut rng) = (0_u32, Rng(5));
    for run in 0..60 {
        let mut d = Defence::default();
        d.start_swarm(run, 0, Vec3::ZERO, Quat::identity());
        // The ship turns at its full rate while the guns fire.
        let axis = rng.direction();
        let turned =
            |tick: u32| Quat::from_axis_angle(axis, f64::from(tick) * 10_f64.to_radians() / 64.0);
        // Where each round was in the body frame, by its velocity, which never changes.
        let mut before: HashMap<[u64; 3], Vec3> = HashMap::new();
        for tick in 0..90 * 64 {
            if !d.running() {
                break;
            }
            let (from, to) = (turned(tick), turned(tick + 1));
            d.tick(Env { thrust: Vec3::ZERO, from, to });
            let mut now = HashMap::new();
            for r in d.rounds() {
                let key = [r.vel.x, r.vel.y, r.vel.z].map(f64::to_bits);
                let at = to.inverse().rotate(r.pos);
                if at.length() > 120.0 {
                    continue;
                }
                let was = before.get(&key).copied().unwrap_or_else(|| {
                    rounds += 1;
                    // From the trunnion through the barrel.
                    MOUNTS[usize::from(r.gun)].pivot()
                });
                assert!(!grid.crosses(was, at), "run {run} tick {tick} gun {}", r.gun);
                now.insert(key, at);
            }
            before = now;
        }
    }
    assert!(rounds > 5000, "{rounds}");
}
