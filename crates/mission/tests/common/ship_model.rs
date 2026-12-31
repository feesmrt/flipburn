//! Reads the model of a ship: every mesh placed by its node, in the axes of the scene (+Y up). The
//! solar arrays are node trees, so translation, rotation and scale all count.

use super::common::{self, Json};
use sim::{Quat, Vec3};
use std::io::{Read, Seek, SeekFrom};

/// Placement of a node under its parent.
#[derive(Clone, Copy)]
pub struct Local {
    pub at: Vec3,
    pub turn: Quat,
    pub scale: Vec3,
}

/// One node of the file, with its mesh as seen from the ship.
pub struct Node {
    pub name: String,
    pub parent: Option<String>,
    pub local: Local,
    /// Vertices in scene axes; empty without a mesh.
    pub points: Vec<Vec3>,
    pub triangles: Vec<[usize; 3]>,
}

fn local(node: &Json) -> Local {
    assert!(node.get("matrix").is_none(), "node with a matrix");
    let triple = |key, default| node.get(key).map_or(default, Json::triple);
    let [x, y, z] = triple("translation", [0.0; 3]);
    let [a, b, c] = triple("scale", [1.0; 3]);
    let [i, j, k, w] = node
        .get("rotation")
        .map_or([0.0, 0.0, 0.0, 1.0], |r| std::array::from_fn(|i| r.list()[i].number()));
    Local { at: Vec3::new(x, y, z), turn: Quat { w, x: i, y: j, z: k }, scale: Vec3::new(a, b, c) }
}

/// All nodes of the model.
pub fn read(file_name: &str) -> Vec<Node> {
    let mut glb = common::open(file_name);
    let (json, binary, file) = (&glb.json, glb.binary, &mut glb.file);
    let mut bytes = |index: f64, size: usize| {
        let accessor = &json.at("accessors").list()[index as usize];
        let view = &json.at("bufferViews").list()[accessor.at("bufferView").number() as usize];
        assert!(view.get("byteStride").is_none() && accessor.get("byteOffset").is_none());
        let offset = view.get("byteOffset").map_or(0.0, Json::number) as u64;
        // 5123: u16, 5125: u32, 5126: f32.
        let width = if accessor.at("componentType").number() as u32 == 5123 { 2 } else { 4 };
        let mut data = vec![0; accessor.at("count").number() as usize * size * width];
        file.seek(SeekFrom::Start(binary + offset)).unwrap();
        file.read_exact(&mut data).unwrap();
        (data, width)
    };
    let nodes = json.at("nodes").list();
    let name = |node: &Json| match node.get("name") {
        Some(Json::Text(name)) => name.clone(),
        _ => panic!("node without a name"),
    };
    let mut parents = vec![None; nodes.len()];
    for (index, node) in nodes.iter().enumerate() {
        for child in node.get("children").map_or(&[][..], Json::list) {
            parents[child.number() as usize] = Some(index);
        }
    }
    let mut out = Vec::new();
    for (index, node) in nodes.iter().enumerate() {
        let (mut points, mut triangles) = (Vec::new(), Vec::new());
        if let Some(mesh) = node.get("mesh") {
            let mesh = &json.at("meshes").list()[mesh.number() as usize];
            for part in mesh.at("primitives").list() {
                let base = points.len();
                let (data, _) = bytes(part.at("attributes").at("POSITION").number(), 3);
                points.extend(data.chunks(12).map(|p| {
                    let [x, y, z]: [f64; 3] = std::array::from_fn(|i| {
                        f64::from(f32::from_le_bytes(p[4 * i..4 * i + 4].try_into().unwrap()))
                    });
                    Vec3::new(x, y, z)
                }));
                let (data, width) = bytes(part.at("indices").number(), 1);
                let corners: Vec<usize> = data
                    .chunks(width)
                    .map(|b| b.iter().rev().fold(0, |n, &b| n << 8 | usize::from(b)) + base)
                    .collect();
                triangles.extend(corners.chunks(3).map(|t| [t[0], t[1], t[2]]));
            }
        }
        // Up through the parents to the scene.
        let mut at = Some(index);
        while let Some(i) = at {
            let l = local(&nodes[i]);
            for p in &mut points {
                let scaled = Vec3::new(p.x * l.scale.x, p.y * l.scale.y, p.z * l.scale.z);
                *p = l.at + l.turn.rotate(scaled);
            }
            at = parents[i];
        }
        out.push(Node {
            name: name(node),
            parent: parents[index].map(|i| name(&nodes[i])),
            local: local(node),
            points,
            triangles,
        });
    }
    out
}
