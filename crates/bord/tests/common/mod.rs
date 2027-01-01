#![allow(dead_code)]

use bord::{Abort, Problem, Program, System, compile, compile_for};
use std::sync::Arc;

/// The body of the sabotaged function of chapter 8 with both places put right.
pub const WORTH_FIX: &str = "if p.mass > hold.free {
    return false;
}
let nearly_full = hold.free < 10.0;
!nearly_full || p.value() >= 80.0 * p.mass";

/// The corrected functions of the two debugging tasks.
pub const COMPASS_FIX: &str = "if degrees > 180.0 { degrees - 360.0 } else { degrees }";
pub const SENSOR_FIX: &str = "(a + b + c) / 3.0";

/// A player file with this function body and a corrected compass.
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

/// The body of the sabotaged function of chapter 6 with both places put right; its last hint
/// names only the two lines.
pub const URGENT_FIX: &str = "let mut best = None;
let mut soonest = f64::INFINITY;
for index in 0..rocks.len() {
    let r = &rocks[index];
    if on_course(r) && r.time < soonest {
        best = Some(index);
        soonest = r.time;
    }
}
best";

/// The body of `aim` of chapter 6; its last hint shows the lines for `t` and `x`.
pub const AIM_BODY: &str = "let t = r.distance / SHOT_SPEED;
Vector {
    x: r.position.x + r.velocity.x * t,
    y: r.position.y + r.velocity.y * t,
    z: r.position.z + r.velocity.z * t,
}";

/// The last hint of a task, without the lead-in; for a sabotaged function the whole body.
pub fn solution(system: System, number: usize) -> &'static str {
    match (system, number) {
        (System::Defence, 1) => return URGENT_FIX,
        (System::Defence, 2) => return AIM_BODY,
        (System::Tractor, 2) => return WORTH_FIX,
        _ => {}
    }
    let tip = system.chapter().tasks[number].tips[2].get();
    let lead = lang::t!("durch: ", "with: ");
    tip.split_once(lead).map_or(tip, |(_, code)| code)
}

/// The template of chapter 7 (either language) with the place of task `n` replaced by `body`:
/// a match or value, the line of a method, or the loop.
pub fn solar_task(source: &str, n: usize, body: &str) -> String {
    let loop_at = ["    // Your loop goes here.\n", "    // Hier kommt deine Schleife hin.\n"];
    let place = match n {
        0 => "    false\n}",
        1 => "        0.0\n",
        _ => loop_at.into_iter().find(|p| source.contains(p)).expect("loop"),
    };
    assert!(source.contains(place), "{n}");
    let new = if n == 0 { format!("    {body}\n}}") } else { format!("{body}\n") };
    source.replacen(place, &new, 1)
}

/// `source` with this body for the function `name`.
pub fn with_body_of(source: &str, name: &str, body: &str) -> String {
    let start = source.find(&format!("pub fn {name}(")).unwrap_or_else(|| panic!("{name}"));
    let open = start + source[start..].find("{\n").unwrap() + 2;
    let close = open + source[open..].find("\n}").unwrap();
    format!("{}    {body}{}", &source[..open], &source[close..])
}

pub const FUNCTIONS: [[&str; 3]; 2] =
    [["main_switch", "time_left", "warning"], ["turn", "hold", "throttle"]];

/// The template of one of the first two chapters, with the first `n` tasks
/// solved according to the last hint.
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

/// German words that must not appear in any English text. "die", "war", "man",
/// "so" and "in" are missing: they exist in English too.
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

/// The first German word or special character, if the text contains one. "was"
/// is left out: it is also English.
pub fn german_leftover(text: &str) -> Option<String> {
    if let Some(c) = text.chars().find(|&c| "äöüÄÖÜß„“".contains(c)) {
        return Some(c.to_string());
    }
    let words = text.split(|c: char| !c.is_alphanumeric() && c != '_');
    words
        .map(str::to_lowercase)
        .find(|w| !["was"].contains(&w.as_str()) && GERMAN.contains(&w.as_str()))
}
