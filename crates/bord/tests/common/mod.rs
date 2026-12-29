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
    let tip = system.chapter().tasks[number].tips[2].get();
    let lead = lang::t!("durch: ", "with: ");
    tip.split_once(lead).map_or(tip, |(_, code)| code)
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
    let mut source = system.chapter().template.get().to_string();
    for (i, name) in FUNCTIONS[system.number()].iter().enumerate().take(n) {
        source = with_body_of(&source, name, solution(system, i));
    }
    source
}

pub fn load(system: System, source: &str) -> Arc<Program> {
    let wasm = compile_for(system, source).unwrap_or_else(|e| panic!("{source}\n{e:#?}"));
    Arc::new(Program::load(system, &wasm, source).unwrap())
}

/// Deutsche Wörter, die in keinem englischen Text stehen dürfen. „die“, „war“,
/// „man“, „so“ und „in“ fehlen: Die gibt es auch englisch.
const GERMAN: &[&str] = &[
    "der",
    "das",
    "den",
    "dem",
    "und",
    "ist",
    "nicht",
    "du",
    "dein",
    "deine",
    "ein",
    "eine",
    "einen",
    "mit",
    "wird",
    "auf",
    "zu",
    "oder",
    "wenn",
    "noch",
    "nur",
    "bei",
    "von",
    "ich",
    "kein",
    "keine",
    "zeile",
    "fehler",
    "aufgabe",
    "tipp",
    "kapitel",
    "schreibe",
    "schreib",
    "erde",
    "mond",
    "sonde",
    "komet",
    "schub",
    "triebwerk",
    "programm",
    "punkt",
    "komma",
    "zahl",
    "wert",
    "liste",
    "schleife",
    "klammer",
    "heisst",
    "fuer",
    "ueber",
    "achtung",
    "fertig",
    "geschafft",
    "kniff",
    "vor",
    "tagen",
    "gerade",
    "eben",
    "strg",
    "lage",
    "sollte",
    "liefert",
    "nach",
    "erst",
    "danach",
    "jetzt",
    "hier",
    "dann",
    "auch",
    "wie",
    "was",
    "wo",
    "beim",
    "braucht",
    "fehlt",
    "antwort",
    "datei",
    "speichern",
];

/// Das erste deutsche Wort oder Sonderzeichen, falls der Text eines enthält.
/// „was“ und „wo“ zählen nur groß am Satzanfang nicht: „was“ ist englisch.
pub fn german_leftover(text: &str) -> Option<String> {
    if let Some(c) = text.chars().find(|&c| "äöüÄÖÜß„“".contains(c)) {
        return Some(c.to_string());
    }
    let words = text.split(|c: char| !c.is_alphanumeric() && c != '_');
    words
        .map(str::to_lowercase)
        .find(|w| !["was"].contains(&w.as_str()) && GERMAN.contains(&w.as_str()))
}
