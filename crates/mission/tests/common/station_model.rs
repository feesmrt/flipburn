//! Reads the model of a station: vertices, nodes and budget.

use super::common::{self, Json};
use sim::{Quat, Vec3};
use std::io::{Read, Seek, SeekFrom};

/// Placement of a node in scene axes (those of the model).
#[derive(Clone, Copy)]
pub struct Pose {
    pub at: Vec3,
    pub turn: Quat,
}

pub fn vector(v: Vec3) -> [f64; 3] {
    [v.x, v.y, v.z]
}

pub fn pose(node: &Json) -> Pose {
    assert!(node.get("scale").is_none() && node.get("matrix").is_none());
    let at = node.get("translation").map_or([0.0; 3], Json::triple);
    let turn = node
        .get("rotation")
        .map_or([0.0, 0.0, 0.0, 1.0], |r| std::array::from_fn(|i| r.list()[i].number()));
    let [x, y, z, w] = turn;
    Pose { at: Vec3::new(at[0], at[1], at[2]), turn: Quat { w, x, y, z } }
}

pub struct Model {
    pub json: Json,
    /// For each vertex its position in the model and whether it turns with the ring.
    pub points: Vec<(Vec3, bool)>,
    pub triangles: usize,
    pub bytes: u64,
}

/// Reads the model `file`; the vertices under the node `ring` count as turning.
pub fn read(file: &str, ring: &str) -> Model {
    let mut glb = common::open(file);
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
        let turning = turning || name(node) == ring;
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

pub fn name(node: &Json) -> &str {
    match node.get("name") {
        Some(Json::Text(name)) => name,
        _ => "",
    }
}

/// The node of this name, directly under the unshifted root `top`.
pub fn part<'a>(json: &'a Json, top: &str, wanted: &str) -> &'a Json {
    let nodes = json.at("nodes").list();
    let index = nodes.iter().position(|n| name(n) == wanted).unwrap_or_else(|| panic!("{wanted}"));
    let root = &nodes[0];
    assert_eq!(name(root), top);
    assert!(["translation", "rotation"].iter().all(|k| root.get(k).is_none()));
    assert!(root.at("children").list().iter().any(|c| c.number() as usize == index), "{wanted}");
    &nodes[index]
}
