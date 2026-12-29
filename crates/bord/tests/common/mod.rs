#![allow(dead_code)]

use bord::{Abbruch, Fehler, Programm, uebersetze};
use std::sync::Arc;

/// Eine Spielerdatei mit diesem Funktionsrumpf.
pub fn datei(rumpf: &str) -> String {
    format!("use crate::*;\n\npub fn ausrichten(s: &Sensoren) -> f64 {{\n{rumpf}\n}}\n")
}

pub fn programm(quelle: &str) -> Arc<Programm> {
    let wasm = uebersetze(quelle).unwrap_or_else(|e| panic!("{quelle}\n{e:#?}"));
    Arc::new(Programm::laden(&wasm, quelle).unwrap())
}

pub fn fehler(quelle: &str) -> Fehler {
    match uebersetze(quelle) {
        Err(Abbruch::Fehler(fehler)) => *fehler,
        other => panic!("{quelle}\n{:?}", other.map(|w| w.len())),
    }
}
