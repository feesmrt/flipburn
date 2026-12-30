//! Does the model of Depot 2 fit the constants in `mission::station`?

mod common;
#[path = "common/station_model.rs"]
mod station_model;

use mission::{scene::from_scene, station::Site};
use sim::Vec3;
use station_model::{name, part, pose, read, vector};

const DOCK_NODES: [&str; 2] = ["depot.dock_1", "depot.dock_2"];
/// Radius of the docking flange of the ship in m.
const FLANGE: f64 = 3.9;

#[test]
fn docks_sit_where_the_game_says() {
    let model = read("depot2.glb", "no ring");
    assert_eq!(Site::Depot2.ports().len(), DOCK_NODES.len());
    for (dock, node) in Site::Depot2.ports().iter().zip(DOCK_NODES) {
        let pose = pose(part(&model.json, "depot", node));
        let close = |a: Vec3, b: Vec3, limit| {
            assert!((a - b).length() < limit, "{node}: {:?} {:?}", vector(a), vector(b));
        };
        close(from_scene(pose.at), dock.position, 1e-3);
        close(from_scene(pose.turn.rotate(Vec3::new(1.0, 0.0, 0.0))), dock.axis, 1e-5);
        close(from_scene(pose.turn.rotate(Vec3::new(0.0, 1.0, 0.0))), dock.nose, 1e-5);
    }
}

#[test]
fn nothing_stands_before_a_dock() {
    let model = read("depot2.glb", "no ring");
    for dock in Site::Depot2.ports() {
        let blocking = model.points.iter().filter(|p| {
            let off = from_scene(p.0) - dock.position;
            let along = off.dot(dock.axis);
            along > 0.5 && (off - dock.axis * along).length() < FLANGE
        });
        assert_eq!(blocking.count(), 0, "{:?}", vector(dock.position));
    }
}

#[test]
fn no_ring_hull_radius_and_budget() {
    let model = read("depot2.glb", "no ring");
    assert_eq!(Site::Depot2.ring(), None);
    assert!(model.json.at("nodes").list().iter().all(|n| !name(n).ends_with(".ring")));
    let radius = Site::Depot2.radius();
    let farthest = model.points.iter().map(|p| p.0.length()).fold(0.0, f64::max);
    assert!(farthest <= radius && farthest > radius - 3.0, "{farthest}");
    assert!(model.triangles <= 300_000, "{}", model.triangles);
    // No larger than the model of Harbor 1.
    let hub = read("hafen1.glb", "hub.ring").bytes;
    assert!(model.bytes <= hub, "{} {hub}", model.bytes);
}
