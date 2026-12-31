//! Does the model of the point defence gun have the node tree the game turns? Reads the JSON
//! header of `pdc.glb`, without the engine. The model is built by `tools/pdc`.

// Only the header is read here, not the binary block.
#[allow(dead_code)]
mod common;

use common::Json;
use sim::Vec3;

/// Height of the trunnion axis above the mounting surface in m.
const TRUNNION: f64 = 1.75;
/// From the trunnion to the muzzle in m, along the barrels.
const MUZZLE: f64 = 4.3;

/// One node: name, position under its parent, the bounds of its own mesh and its children.
struct Node {
    name: String,
    at: Vec3,
    bounds: Option<(Vec3, Vec3)>,
    children: Vec<usize>,
}

struct Model {
    nodes: Vec<Node>,
    triangles: usize,
    bytes: u64,
}

fn vector([x, y, z]: [f64; 3]) -> Vec3 {
    Vec3::new(x, y, z)
}

fn read() -> Model {
    let glb = common::open("pdc.glb");
    let bytes = glb.file.metadata().unwrap().len();
    let accessors = glb.json.at("accessors").list();
    let meshes = glb.json.at("meshes").list();
    let mut triangles = 0;
    let nodes = glb.json.at("nodes").list().iter().map(|node| {
        // The game sets the rotations itself; the file must not bring any.
        for key in ["rotation", "scale", "matrix"] {
            assert!(node.get(key).is_none(), "node with {key}");
        }
        let bounds = node.get("mesh").map(|mesh| {
            let mut low = [f64::INFINITY; 3];
            let mut high = [f64::NEG_INFINITY; 3];
            for part in meshes[mesh.number() as usize].at("primitives").list() {
                triangles += accessors[part.at("indices").number() as usize].at("count").number()
                    as usize
                    / 3;
                let index = part.at("attributes").at("POSITION").number() as usize;
                let (min, max) =
                    (accessors[index].at("min").triple(), accessors[index].at("max").triple());
                low = std::array::from_fn(|i| low[i].min(min[i]));
                high = std::array::from_fn(|i| high[i].max(max[i]));
            }
            (vector(low), vector(high))
        });
        let Some(Json::Text(name)) = node.get("name") else { panic!("node without a name") };
        Node {
            name: name.clone(),
            at: node.get("translation").map_or(Vec3::ZERO, |t| vector(t.triple())),
            bounds,
            children: node
                .get("children")
                .map_or(&[][..], Json::list)
                .iter()
                .map(|c| c.number() as usize)
                .collect(),
        }
    });
    let nodes = nodes.collect();
    Model { nodes, triangles, bytes }
}

impl Model {
    fn node(&self, name: &str) -> &Node {
        self.nodes.iter().find(|n| n.name == name).unwrap_or_else(|| panic!("{name}"))
    }

    fn children(&self, name: &str) -> Vec<&str> {
        let mut names: Vec<&str> =
            self.node(name).children.iter().map(|&c| self.nodes[c].name.as_str()).collect();
        names.sort_unstable();
        names
    }

    /// Bounds of the mesh of `name` seen from the mounting point, at rest.
    fn bounds(&self, path: &[&str]) -> (Vec3, Vec3) {
        let at = path.iter().fold(Vec3::ZERO, |sum, name| sum + self.node(name).at);
        let (low, high) = self.node(path[path.len() - 1]).bounds.expect("a mesh");
        (low + at, high + at)
    }
}

fn close(a: Vec3, b: Vec3) {
    assert!((a - b).length() < 1e-4, "{:?} {:?}", [a.x, a.y, a.z], [b.x, b.y, b.z]);
}

#[test]
fn node_tree_and_pivots() {
    let model = read();
    assert_eq!(model.nodes.len(), 5);
    assert_eq!(model.children("Base"), ["Turret"]);
    assert_eq!(model.children("Turret"), ["Cradle"]);
    assert_eq!(model.children("Cradle"), ["Barrels", "Muzzle"]);
    assert!(model.children("Barrels").is_empty() && model.children("Muzzle").is_empty());
    // Y is up in the file: the turret turns about Y, the cradle raises about Z.
    close(model.node("Base").at, Vec3::ZERO);
    close(model.node("Turret").at, Vec3::new(0.0, 0.38, 0.0));
    close(model.node("Cradle").at, Vec3::new(0.0, TRUNNION - 0.38, 0.0));
    close(model.node("Barrels").at, Vec3::new(1.5, 0.0, 0.0));
}

#[test]
fn barrels_point_along_x_and_end_at_the_muzzle() {
    let model = read();
    // Level with the trunnion and straight ahead of it.
    close(model.node("Muzzle").at, Vec3::new(MUZZLE, 0.0, 0.0));
    let (low, high) = model.bounds(&["Base", "Turret", "Cradle", "Barrels"]);
    assert!((high.x - MUZZLE).abs() < 1e-3, "{}", high.x);
    // The barrel cluster is centred on its spin axis (six barrels: exact along Z and Y alike
    // only to the height of a hexagon).
    assert!((low.y + high.y - 2.0 * TRUNNION).abs() < 1e-3, "{} {}", low.y, high.y);
    assert!((low.z + high.z).abs() < 1e-3, "{} {}", low.z, high.z);
    assert!(high.x - low.x > 3.0 && high.y - low.y < 1.0);
}

#[test]
fn size_and_budget() {
    let model = read();
    let (low, high) = model.bounds(&["Base"]);
    // A plug reaches below the surface to close the gap on curved armour.
    assert!(low.y > -0.7 && low.y <= 0.0, "{}", low.y);
    assert!((high.x - low.x - 3.44).abs() < 0.05 && high.y < TRUNNION);
    // About 4 m across: ammunition drum on one side, sensor head on the other.
    let left = model.bounds(&["Base", "Turret"]).1.z;
    let right = model.bounds(&["Base", "Turret", "Cradle"]).0.z;
    assert!((3.5..4.5).contains(&(left - right)), "{left} {right}");
    assert!(model.triangles <= 25_000, "{}", model.triangles);
    assert!(model.bytes <= 6_000_000, "{}", model.bytes);
}
