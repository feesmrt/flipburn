//! What the model of every station without a ring has to keep: the docks of `mission::station`,
//! free space in front of them, hull radius and budget.

use super::station_model::{self, Model, name, part, pose, vector};
use mission::{scene::from_scene, station::Site};
use sim::Vec3;

/// Radius of the docking flange of the ship in m.
const FLANGE: f64 = 3.9;

fn read(site: Site) -> Model {
    station_model::read(site.file(), "no ring")
}

/// The nodes `<root>.dock_1`, `.dock_2`, … are the ports of the site.
pub fn docks_sit_where_the_game_says(site: Site, root: &str) {
    let model = read(site);
    let nodes = model.json.at("nodes").list();
    // The meshes of the arms and numbers start alike, but only a port ends in its number.
    let prefix = format!("{root}.dock_");
    let numbered = |n: &&str| n.parse::<usize>().is_ok();
    let docks = nodes.iter().filter_map(|n| name(n).strip_prefix(&prefix)).filter(numbered).count();
    assert_eq!(site.ports().len(), docks);
    for (number, dock) in site.ports().iter().enumerate() {
        let node = format!("{root}.dock_{}", number + 1);
        let pose = pose(part(&model.json, root, &node));
        let close = |a: Vec3, b: Vec3, limit| {
            assert!((a - b).length() < limit, "{node}: {:?} {:?}", vector(a), vector(b));
        };
        close(from_scene(pose.at), dock.position, 1e-3);
        close(from_scene(pose.turn.rotate(Vec3::new(1.0, 0.0, 0.0))), dock.axis, 1e-5);
        close(from_scene(pose.turn.rotate(Vec3::new(0.0, 1.0, 0.0))), dock.nose, 1e-5);
    }
}

pub fn nothing_stands_before_a_dock(site: Site) {
    let model = read(site);
    for dock in site.ports() {
        let blocking = model.points.iter().filter(|p| {
            let off = from_scene(p.0) - dock.position;
            let along = off.dot(dock.axis);
            along > 0.5 && (off - dock.axis * along).length() < FLANGE
        });
        assert_eq!(blocking.count(), 0, "{:?}", vector(dock.position));
    }
}

pub fn no_ring_hull_radius_and_budget(site: Site) {
    let model = read(site);
    assert_eq!(site.ring(), None);
    assert!(model.json.at("nodes").list().iter().all(|n| !name(n).ends_with(".ring")));
    let radius = site.radius();
    let farthest = model.points.iter().map(|p| p.0.length()).fold(0.0, f64::max);
    assert!(farthest <= radius && farthest > radius - 3.0, "{farthest}");
    assert!(model.triangles <= 300_000, "{}", model.triangles);
    // No larger than the model of Harbor 1.
    let hub = station_model::read("hafen1.glb", "hub.ring").bytes;
    assert!(model.bytes <= hub, "{} {hub}", model.bytes);
}
