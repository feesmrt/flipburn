#![allow(dead_code)]

use bord::{Abort, Problem, Program, System, compile, compile_for};
use std::sync::Arc;

/// Die berichtigten Funktionen der beiden Fehlersuchen.
pub const COMPASS_FIX: &str = "if degrees > 180.0 { degrees - 360.0 } else { degrees }";
pub const SENSOR_FIX: &str = "(a + b + c) / 3.0";

/// Eine Spielerdatei mit diesem Funktionsrumpf und berichtigtem Kompass.
pub fn attitude_file(body: &str) -> String {
    format!(
        "use crate::*;\n\npub fn align(s: &Sensors) -> f64 {{\n{body}\n}}\n\n\
         pub fn shortest_way(degrees: f64) -> f64 {{\n    {COMPASS_FIX}\n}}\n"
    )
}

pub fn program(source: &str) -> Arc<Program> {
    let wasm = compile(source).unwrap_or_else(|e| panic!("{source}\n{e:#?}"));
    Arc::new(Program::take_external(&wasm, source).unwrap())
}

pub fn problem(source: &str) -> Problem {
    match compile(source) {
        Err(Abort::Problem(problem)) => *problem,
        other => panic!("{source}\n{:?}", other.map(|w| w.len())),
    }
}

pub fn problem_in(system: System, source: &str) -> Problem {
    match compile_for(system, source) {
        Err(Abort::Problem(problem)) => *problem,
        other => panic!("{source}\n{:?}", other.map(|w| w.len())),
    }
}

/// Der letzte Tipp einer Aufgabe, ohne die Einleitung.
pub fn solution(system: System, number: usize) -> &'static str {
    let tip = system.chapter().tasks[number].tips[2];
    tip.split_once("durch: ").map_or(tip, |(_, code)| code)
}

/// `source` mit diesem Rumpf für die Funktion `name`.
pub fn with_body_of(source: &str, name: &str, body: &str) -> String {
    let start = source.find(&format!("pub fn {name}(")).unwrap_or_else(|| panic!("{name}"));
    let open = start + source[start..].find("{\n").unwrap() + 2;
    let close = open + source[open..].find("\n}").unwrap();
    format!("{}    {body}{}", &source[..open], &source[close..])
}

pub const FUNCTIONS: [[&str; 3]; 2] =
    [["main_switch", "time_left", "warning"], ["turn", "hold", "throttle"]];

/// Die Vorlage eines der ersten beiden Kapitel, die ersten `n` Aufgaben nach
/// dem letzten Tipp gelöst.
pub fn solved(system: System, n: usize) -> String {
    let mut source = system.chapter().template.to_string();
    for (i, name) in FUNCTIONS[system.number()].iter().enumerate().take(n) {
        source = with_body_of(&source, name, solution(system, i));
    }
    source
}

pub fn load(system: System, source: &str) -> Arc<Program> {
    let wasm = compile_for(system, source).unwrap_or_else(|e| panic!("{source}\n{e:#?}"));
    Arc::new(Program::load(system, &wasm, source).unwrap())
}
