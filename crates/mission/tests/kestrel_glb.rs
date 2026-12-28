//! Passt das Schiffsmodell des Spiels zu den Konstanten der Logik? Liest den
//! JSON-Kopf der `.glb` und die Eckenorte, ganz ohne Engine.

use mission::{
    model::{NOSE_X, TAIL_X, plume_shape},
    scene::{MIN_DISTANCE, SHIP_RADIUS, to_scene},
    thrusters::THRUSTERS,
};
use sim::Vec3;
use std::{
    fs::File,
    io::{Read, Seek, SeekFrom},
};

/// Nur so viel JSON, wie glTF braucht.
#[derive(Debug)]
enum Json {
    Object(Vec<(String, Json)>),
    Array(Vec<Json>),
    Text(String),
    Number(f64),
    Other,
}

impl Json {
    fn parse(s: &mut &[u8]) -> Json {
        let mut next = || {
            while matches!(s.first(), Some(b' ' | b'\n' | b'\r' | b'\t' | b',' | b':')) {
                *s = &s[1..];
            }
            s.first().copied().expect("JSON bricht ab")
        };
        match next() {
            open @ (b'{' | b'[') => {
                *s = &s[1..];
                let mut items = Vec::new();
                loop {
                    while matches!(s.first(), Some(b' ' | b'\n' | b'\r' | b'\t' | b',' | b':')) {
                        *s = &s[1..];
                    }
                    if matches!(s.first(), Some(b'}' | b']')) {
                        *s = &s[1..];
                        break;
                    }
                    items.push(Json::parse(s));
                }
                if open == b'[' {
                    return Json::Array(items);
                }
                let mut items = items.into_iter();
                let mut pairs = Vec::new();
                while let (Some(Json::Text(key)), Some(value)) = (items.next(), items.next()) {
                    pairs.push((key, value));
                }
                Json::Object(pairs)
            }
            b'"' => {
                let mut end = 1;
                while s[end] != b'"' {
                    end += if s[end] == b'\\' { 2 } else { 1 };
                }
                let text = String::from_utf8_lossy(&s[1..end]).into_owned();
                *s = &s[end + 1..];
                Json::Text(text)
            }
            _ => {
                let end = s.iter().position(|c| b",}] \n\r\t".contains(c)).unwrap_or(s.len());
                let word = std::str::from_utf8(&s[..end]).unwrap();
                let value = word.parse().map_or(Json::Other, Json::Number);
                *s = &s[end..];
                value
            }
        }
    }

    fn get(&self, key: &str) -> Option<&Json> {
        match self {
            Json::Object(pairs) => pairs.iter().find(|p| p.0 == key).map(|p| &p.1),
            _ => None,
        }
    }

    fn at(&self, key: &str) -> &Json {
        self.get(key).unwrap_or_else(|| panic!("{key} fehlt"))
    }

    fn list(&self) -> &[Json] {
        match self {
            Json::Array(items) => items,
            _ => panic!("keine Liste: {self:?}"),
        }
    }

    fn number(&self) -> f64 {
        match self {
            Json::Number(x) => *x,
            _ => panic!("keine Zahl: {self:?}"),
        }
    }

    fn triple(&self) -> [f64; 3] {
        std::array::from_fn(|i| self.list()[i].number())
    }
}

struct Positions {
    /// `min` und `max` aus dem Kopf, je Netzteil.
    bounds: Vec<([f64; 3], [f64; 3])>,
    points: Vec<[f64; 3]>,
}

fn read() -> Positions {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../game/assets/kestrel.glb");
    let mut file = File::open(path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let mut head = [0; 20];
    file.read_exact(&mut head).unwrap();
    assert_eq!((&head[..4], &head[16..]), (&b"glTF"[..], &b"JSON"[..]));
    let length = u32::from_le_bytes(head[12..16].try_into().unwrap());
    let mut text = vec![0; length as usize];
    file.read_exact(&mut text).unwrap();
    let json = Json::parse(&mut text.as_slice());
    // Verschobene oder gedrehte Knoten machten die Werte der Netze falsch.
    for node in json.at("nodes").list() {
        for key in ["translation", "rotation", "scale", "matrix", "children"] {
            assert!(node.get(key).is_none(), "Knoten mit {key}");
        }
    }
    // Hinter dem JSON folgen Länge und Art des Binärblocks.
    let binary = 20 + u64::from(length) + 8;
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
