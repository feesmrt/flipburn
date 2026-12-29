//! Passt das Schiffsmodell des Spiels zu den Konstanten der Logik? Liest den
//! JSON-Kopf der `.glb` und die Eckenorte, ganz ohne Engine.

mod common;

use common::Json;
use mission::{
    model::{NOSE_X, TAIL_X, plume_shape},
    scene::{MIN_DISTANCE, SHIP_RADIUS, to_scene},
    thrusters::THRUSTERS,
};
use sim::Vec3;
use std::io::{Read, Seek, SeekFrom};

struct Positions {
    /// `min` und `max` aus dem Kopf, je Netzteil.
    bounds: Vec<([f64; 3], [f64; 3])>,
    points: Vec<[f64; 3]>,
}

fn read() -> Positions {
    let mut glb = common::open("kestrel.glb");
    let (json, binary, file) = (&glb.json, glb.binary, &mut glb.file);
    // Verschobene oder gedrehte Knoten machten die Werte der Netze falsch.
    for node in json.at("nodes").list() {
        for key in ["translation", "rotation", "scale", "matrix", "children"] {
            assert!(node.get(key).is_none(), "Knoten mit {key}");
        }
    }
    let mut out = Positions { bounds: Vec::new(), points: Vec::new() };
    for mesh in json.at("meshes").list() {
        for part in mesh.at("primitives").list() {
            let index = part.at("attributes").at("POSITION").number() as usize;
            let accessor = &json.at("accessors").list()[index];
            out.bounds.push((accessor.at("min").triple(), accessor.at("max").triple()));
            let view = &json.at("bufferViews").list()[accessor.at("bufferView").number() as usize];
            assert!(view.get("byteStride").is_none() && accessor.get("byteOffset").is_none());
            let offset = view.get("byteOffset").map_or(0.0, Json::number) as u64;
            let mut data = vec![0; accessor.at("count").number() as usize * 12];
            file.seek(SeekFrom::Start(binary + offset)).unwrap();
            file.read_exact(&mut data).unwrap();
            out.points.extend(data.chunks(12).map(|p| {
                std::array::from_fn(|i| {
                    f64::from(f32::from_le_bytes(p[4 * i..4 * i + 4].try_into().unwrap()))
                })
            }));
        }
    }
    out
}

#[test]
fn model_fits_the_constants() {
    let model = read();
    let min = model.bounds.iter().map(|b| b.0[0]).fold(f64::INFINITY, f64::min);
    let max = model.bounds.iter().map(|b| b.1[0]).fold(f64::NEG_INFINITY, f64::max);
    assert!((min - TAIL_X).abs() < 1e-3 && (max - NOSE_X).abs() < 1e-3, "{min} {max}");
    // Kein Wert aus dem Kopf reicht bis zur Kamera. Die Ecken des Quaders
    // lägen weiter außen als die wirklichen Ecken, daher zählen diese selbst.
    for (low, high) in &model.bounds {
        assert!(low.iter().chain(high).all(|x| x.abs() < MIN_DISTANCE));
    }
    const { assert!(SHIP_RADIUS < MIN_DISTANCE) };
    let farthest = model.points.iter().map(|p| p[0].hypot(p[1]).hypot(p[2])).fold(0.0, f64::max);
    assert!(farthest < SHIP_RADIUS, "{farthest}");
}

#[test]
fn plume_leaves_through_the_nozzle() {
    let (root, _, radius) = plume_shape(1.0).unwrap();
    // Alles bis zur Strahlwurzel liegt außerhalb des Strahls.
    let inner = read()
        .points
        .iter()
        .filter(|p| p[0] <= root.x)
        .map(|p| p[1].hypot(p[2]))
        .fold(f64::INFINITY, f64::min);
    assert!(inner.is_finite() && radius < inner, "{radius} {inner}");
}

#[test]
fn every_thruster_sits_in_a_bell() {
    let points: Vec<Vec3> = read().points.iter().map(|p| Vec3::new(p[0], p[1], p[2])).collect();
    for t in THRUSTERS {
        let (pos, axis) = (to_scene(t.pos), to_scene(t.exhaust));
        // Ecken des Düsenrands: in der Ebene des Munds, gut einen halben Meter
        // um die Mitte, rundherum verteilt.
        let rim: Vec<Vec3> = points
            .iter()
            .map(|&p| p - pos)
            .filter(|d| d.dot(axis).abs() < 0.05 && (0.45..0.65).contains(&d.length()))
            .collect();
        let middle = rim.iter().fold(Vec3::ZERO, |a, &b| a + b) * (1.0 / rim.len().max(1) as f64);
        assert!(rim.len() >= 12 && middle.length() < 0.05, "{t:?}: {} {middle:?}", rim.len());
    }
}
