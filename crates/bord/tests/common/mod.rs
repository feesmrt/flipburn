#![allow(dead_code)]

use bord::{Abbruch, Fehler, Programm, System, uebersetze, uebersetze_fuer};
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

/// Der letzte Tipp einer Aufgabe, ohne die Einleitung.
pub fn loesung(system: System, nummer: usize) -> &'static str {
    let tipp = system.kapitel().aufgaben[nummer].tipps[2];
    tipp.split_once("durch: ").map_or(tipp, |(_, code)| code)
}

/// `quelle` mit diesem Rumpf für die Funktion `name`.
pub fn mit_rumpf(quelle: &str, name: &str, rumpf: &str) -> String {
    let start = quelle.find(&format!("pub fn {name}(")).unwrap_or_else(|| panic!("{name}"));
    let auf = start + quelle[start..].find("{\n").unwrap() + 2;
    let zu = auf + quelle[auf..].find("\n}").unwrap();
    format!("{}    {rumpf}{}", &quelle[..auf], &quelle[zu..])
}

pub const FUNKTIONEN: [[&str; 3]; 2] =
    [["hauptschalter", "restzeit", "warnung"], ["drehen", "halten", "schubhebel"]];

/// Die Vorlage eines der ersten beiden Kapitel, die ersten `n` Aufgaben nach
/// dem letzten Tipp gelöst.
pub fn geloest(system: System, n: usize) -> String {
    let mut quelle = system.kapitel().vorlage.to_string();
    for (i, name) in FUNKTIONEN[system.nummer()].iter().enumerate().take(n) {
        quelle = mit_rumpf(&quelle, name, loesung(system, i));
    }
    quelle
}

pub fn lade(system: System, quelle: &str) -> Arc<Programm> {
    let wasm = uebersetze_fuer(system, quelle).unwrap_or_else(|e| panic!("{quelle}\n{e:#?}"));
    Arc::new(Programm::laden_als(system, &wasm, quelle).unwrap())
}
