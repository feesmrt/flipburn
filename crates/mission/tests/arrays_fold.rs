//! `mission::arrays` against the samples of `tools/ship/arrays.json`, and the arrays against the
//! rest of the game.

#[allow(dead_code)]
mod common;

use common::Json;
use mission::{
    arrays::{Part, pose},
    scene::{MIN_DISTANCE, SHIP_RADIUS},
};
use sim::{ShipId, Vec3, solar};

fn table() -> Json {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tools/ship/arrays.json");
    Json::parse_bytes(&std::fs::read(path).unwrap())
}

#[test]
fn every_sample_of_the_table() {
    let table = table();
    let mut checked = 0;
    for sample in table.at("samples").list() {
        let share = sample.at("share").number();
        let turn = sample.at("turn_degrees").number().to_radians();
        let Json::Object(nodes) = sample.at("nodes") else { panic!("no nodes") };
        for (name, node) in nodes {
            let (array, part) = Part::of(ShipId::Kestrel, name).unwrap_or_else(|| panic!("{name}"));
            let got = pose(ShipId::Kestrel, array, part, share, turn);
            let numbers =
                |key: &str| -> Vec<f64> { node.at(key).list().iter().map(Json::number).collect() };
            let close = |a: &[f64], b: &[f64]| a.iter().zip(b).all(|(x, y)| (x - y).abs() < 2e-6);
            let q = got.turn;
            let what = format!("{name} at {share}, {turn}");
            assert!(close(&[got.at.x, got.at.y, got.at.z], &numbers("translation")), "{what}");
            assert!(close(&[got.scale.x, got.scale.y, got.scale.z], &numbers("scale")), "{what}");
            let turned = numbers("rotation");
            let negated: Vec<f64> = turned.iter().map(|x| -x).collect();
            let rotation = [q.x, q.y, q.z, q.w];
            assert!(close(&rotation, &turned) || close(&rotation, &negated), "{what}");
            checked += 1;
        }
    }
    assert!(checked >= 60);
}

/// glTF node coordinates into the body frame.
fn body(v: Vec3) -> Vec3 {
    Vec3::new(v.x, -v.z, v.y)
}

#[test]
fn the_cells_face_where_the_physics_says() {
    for (array, mounted) in ShipId::Kestrel.spec().arrays.iter().enumerate() {
        for turn in [0.0, 0.6, -2.0] {
            let q = pose(ShipId::Kestrel, array, Part::Root, 1.0, turn).turn;
            let normal = body(q.rotate(Vec3::new(0.0, 0.0, 1.0)));
            assert!(
                (normal - solar::normal(mounted.azimuth, turn)).length() < 1e-9,
                "{array} {turn}"
            );
            let mast = body(q.rotate(Vec3::new(0.0, 1.0, 0.0)));
            assert!((mast - solar::mast(mounted.azimuth)).length() < 1e-9);
        }
    }
}

/// The open arrays stay inside the sphere of the shadow map and inside the closest camera.
#[test]
fn open_arrays_stay_within_shadows_and_camera() {
    let mut furthest = 0.0_f64;
    for array in 0..ShipId::Kestrel.spec().arrays.len() {
        for step in 0..=20 {
            let share = f64::from(step) / 20.0;
            for turn in [0.0, 0.8, 1.6, 3.1] {
                let root = pose(ShipId::Kestrel, array, Part::Root, share, turn);
                let bar = pose(ShipId::Kestrel, array, Part::Bar, share, turn).at;
                // Corners of the blanket at the end bar, which is 9 m wide and some 0.6 thick.
                for x in [-4.6, 4.6] {
                    for z in [-0.6, 0.6] {
                        let p = root.at + root.turn.rotate(bar + Vec3::new(x, 0.3, z));
                        furthest = furthest.max(p.length());
                    }
                }
            }
        }
    }
    assert!(furthest > 35.0 && furthest < 40.0, "{furthest}");
    assert!(furthest < SHIP_RADIUS.min(MIN_DISTANCE));
}
