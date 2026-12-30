//! Does the model of Hafen 1 fit the constants in `mission::station`?

mod common;
#[path = "common/station_model.rs"]
mod station_model;

use mission::{
    scene::{from_scene, to_scene},
    station::Site,
};
use sim::{Quat, Vec3};
use station_model::{part, pose, read, vector};

fn center() -> Vec3 {
    Site::Harbor1.ring().unwrap()
}

const DOCK_NODES: [&str; 4] = ["hub.dock_1", "hub.dock_2", "hub.dock_3", "hub.dock_4"];

#[test]
fn docks_sit_where_the_game_says() {
    let model = read("hafen1.glb", "hub.ring");
    for (dock, node) in Site::Harbor1.ports().iter().zip(DOCK_NODES) {
        let pose = pose(part(&model.json, "hub", node));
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
    let model = read("hafen1.glb", "hub.ring");
    let ring = pose(part(&model.json, "hub", "hub.ring"));
    assert!((from_scene(ring.at) - center()).length() < 1e-3);
    assert_eq!(ring.turn, Quat::identity());
    // It lies all around its axis: equally far in every direction.
    let reach = |dir: Vec3| {
        let points = model.points.iter().filter(|p| p.1);
        points.map(|p| (p.0 - to_scene(center())).dot(to_scene(dir))).fold(0.0, f64::max)
    };
    let all = [Vec3::Z, -Vec3::Z, Vec3::new(0.0, 1.0, 0.0), Vec3::new(0.0, -1.0, 0.0)].map(reach);
    assert!(all.iter().all(|r| (90.0..120.0).contains(r)), "{all:?}");
}

#[test]
fn hull_radius_and_budget() {
    let model = read("hafen1.glb", "hub.ring");
    let center = to_scene(center());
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
    let radius = Site::Harbor1.radius();
    assert!(farthest <= radius && farthest > radius - 3.0, "{farthest}");
    assert!(model.triangles <= 300_000, "{}", model.triangles);
    assert!(model.bytes <= 40_000_000, "{}", model.bytes);
}
