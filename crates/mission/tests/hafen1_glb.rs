//! Does the model of Hafen 1 fit the constants in `mission::station`?

mod common;

use common::Json;
use mission::{
    scene::{from_scene, to_scene},
    station::{DOCKS, RADIUS, RING_CENTER},
};
use sim::{Quat, Vec3};
use std::io::{Read, Seek, SeekFrom};

const DOCK_NODES: [&str; 4] = ["hub.dock_1", "hub.dock_2", "hub.dock_3", "hub.dock_4"];

/// Placement of a node in scene axes (those of the model).
#[derive(Clone, Copy)]
struct Pose {
    at: Vec3,
    turn: Quat,
}

fn vector(v: Vec3) -> [f64; 3] {
    [v.x, v.y, v.z]
}

fn pose(node: &Json) -> Pose {
    assert!(node.get("scale").is_none() && node.get("matrix").is_none());
    let at = node.get("translation").map_or([0.0; 3], Json::triple);
    let turn = node
        .get("rotation")
        .map_or([0.0, 0.0, 0.0, 1.0], |r| std::array::from_fn(|i| r.list()[i].number()));
    let [x, y, z, w] = turn;
    Pose { at: Vec3::new(at[0], at[1], at[2]), turn: Quat { w, x, y, z } }
}

struct Model {
    json: Json,
    /// For each vertex its position in the model and whether it turns with the ring.
    points: Vec<(Vec3, bool)>,
    triangles: usize,
    bytes: u64,
}

fn read() -> Model {
    let mut glb = common::open("hafen1.glb");
    let bytes = glb.file.metadata().unwrap().len();
    let nodes = glb.json.at("nodes").list();
    let accessors = glb.json.at("accessors").list();
    let views = glb.json.at("bufferViews").list();
    let mut points = Vec::new();
    let mut triangles = 0;
    let mut pending: Vec<(usize, Pose, bool)> =
        vec![(0, Pose { at: Vec3::ZERO, turn: Quat::identity() }, false)];
    while let Some((index, parent, turning)) = pending.pop() {
        let node = &nodes[index];
        let own = pose(node);
        let world =
            Pose { at: parent.at + parent.turn.rotate(own.at), turn: parent.turn * own.turn };
        let turning = turning || name(node) == "hub.ring";
        for child in node.get("children").map_or(&[][..], Json::list) {
            pending.push((child.number() as usize, world, turning));
        }
        let Some(mesh) = node.get("mesh") else { continue };
        for part in glb.json.at("meshes").list()[mesh.number() as usize].at("primitives").list() {
            let count = accessors[part.at("indices").number() as usize].at("count").number();
            triangles += count as usize / 3;
            let index = part.at("attributes").at("POSITION").number() as usize;
            let accessor = &accessors[index];
            let view = &views[accessor.at("bufferView").number() as usize];
            let stride = view.get("byteStride").map_or(12.0, Json::number) as usize;
            let offset = view.get("byteOffset").map_or(0.0, Json::number)
                + accessor.get("byteOffset").map_or(0.0, Json::number);
            let count = accessor.at("count").number() as usize;
            let mut data = vec![0; (count - 1) * stride + 12];
            glb.file.seek(SeekFrom::Start(glb.binary + offset as u64)).unwrap();
            glb.file.read_exact(&mut data).unwrap();
            points.extend((0..count).map(|i| {
                let p: [f64; 3] = std::array::from_fn(|k| {
                    let at = i * stride + 4 * k;
                    f64::from(f32::from_le_bytes(data[at..at + 4].try_into().unwrap()))
                });
                (world.at + world.turn.rotate(Vec3::new(p[0], p[1], p[2])), turning)
            }));
        }
    }
    Model { json: glb.json, points, triangles, bytes }
}

fn name(node: &Json) -> &str {
    match node.get("name") {
        Some(Json::Text(name)) => name,
        _ => "",
    }
}

/// The node of this name, directly under the unshifted root.
fn part<'a>(json: &'a Json, wanted: &str) -> &'a Json {
    let nodes = json.at("nodes").list();
    let index = nodes.iter().position(|n| name(n) == wanted).unwrap_or_else(|| panic!("{wanted}"));
    let root = &nodes[0];
    assert_eq!(name(root), "hub");
    assert!(["translation", "rotation"].iter().all(|k| root.get(k).is_none()));
    assert!(root.at("children").list().iter().any(|c| c.number() as usize == index), "{wanted}");
    &nodes[index]
}

#[test]
fn docks_sit_where_the_game_says() {
    let model = read();
    for (dock, node) in DOCKS.iter().zip(DOCK_NODES) {
        let pose = pose(part(&model.json, node));
        let close = |a: Vec3, b: Vec3, limit| {
            assert!((a - b).length() < limit, "{node}: {:?} {:?}", vector(a), vector(b));
        };
        close(from_scene(pose.at), dock.position, 1e-3);
        close(from_scene(pose.turn.rotate(Vec3::new(1.0, 0.0, 0.0))), dock.axis, 1e-5);
        close(from_scene(pose.turn.rotate(Vec3::new(0.0, 1.0, 0.0))), dock.nose, 1e-5);
    }
}

#[test]
fn the_ring_turns_about_its_own_node() {
    let model = read();
    let ring = pose(part(&model.json, "hub.ring"));
    assert!((from_scene(ring.at) - RING_CENTER).length() < 1e-3);
    assert_eq!(ring.turn, Quat::identity());
    // It lies all around its axis: equally far in every direction.
    let reach = |dir: Vec3| {
        let points = model.points.iter().filter(|p| p.1);
        points.map(|p| (p.0 - to_scene(RING_CENTER)).dot(to_scene(dir))).fold(0.0, f64::max)
    };
    let all = [Vec3::Z, -Vec3::Z, Vec3::new(0.0, 1.0, 0.0), Vec3::new(0.0, -1.0, 0.0)].map(reach);
    assert!(all.iter().all(|r| (90.0..120.0).contains(r)), "{all:?}");
}

#[test]
fn hull_radius_and_budget() {
    let model = read();
    let center = to_scene(RING_CENTER);
    let farthest = model
        .points
        .iter()
        .map(|&(p, turning)| {
            if !turning {
                return p.length();
            }
            // Least favourable angle of rotation of the ring.
            let off = p - center;
            (center.x + off.x).hypot(center.y.hypot(center.z) + off.y.hypot(off.z))
        })
        .fold(0.0, f64::max);
    assert!(farthest <= RADIUS && farthest > RADIUS - 3.0, "{farthest}");
    assert!(model.triangles <= 300_000, "{}", model.triangles);
    assert!(model.bytes <= 40_000_000, "{}", model.bytes);
}
