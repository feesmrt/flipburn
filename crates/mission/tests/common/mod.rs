//! Reads the JSON header of a `.glb` from the assets of the game, without the engine.

use std::{fs::File, io::Read};

pub struct Glb {
    pub json: Json,
    /// Start of the binary block in the file.
    pub binary: u64,
    pub file: File,
}

pub fn open(name: &str) -> Glb {
    let path = format!("{}/../game/assets/{name}", env!("CARGO_MANIFEST_DIR"));
    let mut file = File::open(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let mut head = [0; 20];
    file.read_exact(&mut head).unwrap();
    assert_eq!((&head[..4], &head[16..]), (&b"glTF"[..], &b"JSON"[..]));
    let length = u32::from_le_bytes(head[12..16].try_into().unwrap());
    let mut text = vec![0; length as usize];
    file.read_exact(&mut text).unwrap();
    let json = Json::parse(&mut text.as_slice());
    // Length and type of the binary block follow the JSON.
    let binary = 20 + u64::from(length) + 8;
    Glb { json, binary, file }
}

/// Only as much JSON as glTF needs.
#[derive(Debug)]
pub enum Json {
    Object(Vec<(String, Json)>),
    Array(Vec<Json>),
    Text(String),
    Number(f64),
    Other,
}

impl Json {
    /// The whole of a JSON text.
    #[allow(dead_code)]
    pub fn parse_bytes(mut text: &[u8]) -> Json {
        Json::parse(&mut text)
    }

    fn parse(s: &mut &[u8]) -> Json {
        let mut next = || {
            while matches!(s.first(), Some(b' ' | b'\n' | b'\r' | b'\t' | b',' | b':')) {
                *s = &s[1..];
            }
            s.first().copied().expect("JSON ends early")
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

    pub fn get(&self, key: &str) -> Option<&Json> {
        match self {
            Json::Object(pairs) => pairs.iter().find(|p| p.0 == key).map(|p| &p.1),
            _ => None,
        }
    }

    pub fn at(&self, key: &str) -> &Json {
        self.get(key).unwrap_or_else(|| panic!("{key} is missing"))
    }

    pub fn list(&self) -> &[Json] {
        match self {
            Json::Array(items) => items,
            _ => panic!("not a list: {self:?}"),
        }
    }

    pub fn number(&self) -> f64 {
        match self {
            Json::Number(x) => *x,
            _ => panic!("not a number: {self:?}"),
        }
    }

    pub fn triple(&self) -> [f64; 3] {
        std::array::from_fn(|i| self.list()[i].number())
    }
}
