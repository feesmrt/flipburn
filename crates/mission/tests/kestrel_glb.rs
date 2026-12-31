//! Does the ship model of the game fit the constants of the logic? Reads the JSON header of the
//! `.glb` and the vertex positions, entirely without the engine.

// Only parts of the shared reader are used here.
#[allow(dead_code)]
mod common;
#[allow(dead_code)]
#[path = "common/ship_model.rs"]
mod ship_model;

use common::Json;
use mission::{
    fleet::design,
    model::{NOSE_X, TAIL_X, plume_shape},
    scene::{MIN_DISTANCE, SHIP_RADIUS, to_scene},
    thrusters::THRUSTERS,
};
use sim::{ShipId, Vec3, docking::HATCH};

/// All vertices of the ship as the file places them, the arrays folded.
fn points() -> Vec<Vec3> {
    ship_model::read("kestrel.glb").into_iter().flat_map(|n| n.points).collect()
}

#[test]
fn model_fits_the_constants() {
    let points = points();
    let min = points.iter().map(|p| p.x).fold(f64::INFINITY, f64::min);
    let max = points.iter().map(|p| p.x).fold(f64::NEG_INFINITY, f64::max);
    assert!((min - TAIL_X).abs() < 1e-3 && (max - NOSE_X).abs() < 1e-3, "{min} {max}");
    // No vertex reaches to the camera.
    assert!(points.iter().all(|p| p.x.abs().max(p.y.abs()).max(p.z.abs()) < MIN_DISTANCE));
    const { assert!(SHIP_RADIUS < MIN_DISTANCE) };
    let farthest = points.iter().map(|p| p.length()).fold(0.0, f64::max);
    assert!(farthest < SHIP_RADIUS, "{farthest}");
}

/// The description of the ship says of the model what is in it: the rim of the nozzle and one
/// node for every pair of panels.
#[test]
fn the_design_fits_the_model() {
    let design = design(ShipId::Kestrel);
    let [nozzle] = design.nozzles else { panic!("one engine") };
    let rim = points()
        .iter()
        .filter(|p| p.x <= nozzle.mouth.x + 0.01)
        .map(|p| p.y.hypot(p.z))
        .fold(0.0, f64::max);
    assert!((rim - nozzle.radius).abs() < 1e-3, "{rim}");
    let nodes = ship_model::read("kestrel.glb");
    let has = |name: &str| nodes.iter().any(|n| n.name == name);
    assert_eq!(design.arrays.len(), ShipId::Kestrel.spec().arrays.len());
    for (array, layout) in design.arrays.iter().enumerate() {
        let panel = |k: usize| format!("Array{}Panel{k}", array + 1);
        assert!(has(&panel(layout.panels)) && !has(&panel(layout.panels + 1)), "{array}");
    }
    assert!(!has(&format!("Array{}", design.arrays.len() + 1)));
}

#[test]
fn plume_leaves_through_the_nozzle() {
    let (root, _, radius) = plume_shape(&design(ShipId::Kestrel).nozzles[0], 1.0).unwrap();
    // Everything up to the root of the plume lies outside the plume.
    let inner = points()
        .iter()
        .filter(|p| p.x <= root.x)
        .map(|p| p.y.hypot(p.z))
        .fold(f64::INFINITY, f64::min);
    assert!(inner.is_finite() && radius < inner, "{radius} {inner}");
}

#[test]
fn every_thruster_sits_in_a_bell() {
    let points = points();
    for t in THRUSTERS {
        let (pos, axis) = (to_scene(t.pos), to_scene(t.exhaust));
        // Vertices of the nozzle rim: in the plane of the mouth, a good half metre around the
        // middle, spread all around.
        let rim: Vec<Vec3> = points
            .iter()
            .map(|&p| p - pos)
            .filter(|d| d.dot(axis).abs() < 0.05 && (0.45..0.65).contains(&d.length()))
            .collect();
        let middle = rim.iter().fold(Vec3::ZERO, |a, &b| a + b) * (1.0 / rim.len().max(1) as f64);
        assert!(rim.len() >= 12 && middle.length() < 0.05, "{t:?}: {} {middle:?}", rim.len());
    }
}

#[test]
fn the_hatch_is_at_the_airlock() {
    let (at, axis) = (to_scene(HATCH.position), to_scene(HATCH.axis));
    let points: Vec<Vec3> = points().iter().map(|&p| p - at).collect();
    let across = |d: Vec3| (d - axis * d.dot(axis)).length();
    // The face of the ring: in the plane of the hatch, all around its middle.
    let rim: Vec<Vec3> = points
        .iter()
        .copied()
        .filter(|d| d.dot(axis).abs() < 0.05 && (1.6..2.5).contains(&across(*d)))
        .collect();
    let middle = rim.iter().fold(Vec3::ZERO, |a, &b| a + b) * (1.0 / rim.len().max(1) as f64);
    assert!(rim.len() >= 48 && across(middle) < 0.05, "{} {middle:?}", rim.len());
    // Nothing sticks out of its middle.
    let out = points.iter().filter(|d| across(**d) < 1.0 && d.dot(axis) < 3.0);
    let out = out.map(|d| d.dot(axis)).fold(f64::NEG_INFINITY, f64::max);
    assert!((-0.2..0.05).contains(&out), "{out}");
}

/// The game folds the arrays by the node names; the file holds them stowed, as the table of the
/// tools says (`tools/ship/arrays.json`, written by `fold.py`).
#[test]
fn the_solar_arrays_are_stowed_as_the_table_says() {
    let nodes = ship_model::read("kestrel.glb");
    let node =
        |name: &str| nodes.iter().find(|n| n.name == name).unwrap_or_else(|| panic!("{name}"));
    // Two meshes of the ship and three arrays of one root, two lids, mast, bar and the panels.
    assert_eq!(nodes.len(), 2 + 3 * (5 + 16));
    for array in 1..=3 {
        let root = format!("Array{array}");
        assert_eq!(node(&root).parent, None);
        let parts = ["DoorA", "DoorB", "Mast", "Bar"].into_iter().map(String::from);
        for part in parts.chain((1..=16).map(|k| format!("Panel{k:02}"))) {
            assert_eq!(node(&format!("{root}{part}")).parent.as_ref(), Some(&root));
        }
    }
    let path = format!("{}/../../tools/ship/arrays.json", env!("CARGO_MANIFEST_DIR"));
    let table = Json::parse_bytes(&std::fs::read(path).unwrap());
    let stowed = &table.at("samples").list()[0];
    assert_eq!((stowed.at("share").number(), stowed.at("turn_degrees").number()), (0.0, 0.0));
    let Json::Object(samples) = stowed.at("nodes") else { panic!() };
    assert_eq!(samples.len(), 10);
    for (name, pose) in samples {
        let local = node(name).local;
        let [x, y, z] = pose.at("translation").triple();
        assert!((local.at - Vec3::new(x, y, z)).length() < 1e-4, "{name}");
        let [x, y, z] = pose.at("scale").triple();
        assert!((local.scale - Vec3::new(x, y, z)).length() < 1e-4, "{name}");
        let q: [f64; 4] = std::array::from_fn(|i| pose.at("rotation").list()[i].number());
        let t = local.turn;
        // A quaternion and its negative are the same turn.
        let dot = q[0] * t.x + q[1] * t.y + q[2] * t.z + q[3] * t.w;
        assert!(dot.abs() > 1.0 - 1e-6, "{name}");
    }
}
