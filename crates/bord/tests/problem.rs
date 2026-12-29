//! Typical beginner mistakes, each with a real `rustc` run.

mod common;

use common::{attitude_file, problem};

/// Body, title, line in the file.
fn check(source: &str, title: &str, line: u32) {
    let e = problem(source);
    assert_eq!((e.title.as_str(), e.line), (title, Some(line)), "{source}\n{e:#?}");
    let code = source.lines().nth(line as usize - 1).map(str::trim_end);
    assert_eq!(e.source.as_deref(), code);
    assert!(!e.explanation.is_empty() && !e.original.is_empty());
    for text in [&e.title, &e.explanation] {
        assert!(readable(text), "{text}");
    }
    assert!(!e.explanation.contains("rahmen") && !e.original.contains("rahmen"), "{e:#?}");
}

/// Only characters that the font in the game certainly knows.
fn readable(text: &str) -> bool {
    text.chars().all(|c| c.is_ascii() || "äöüÄÖÜß°×·„“".contains(c))
}

#[test]
fn whole_number_instead_of_decimal() {
    let title = "Ganze Zahl statt Kommazahl";
    check(&attitude_file("    1"), title, 4);
    check(&attitude_file("    if s.angle > 0 { 1.0 } else { -1.0 }"), title, 4);
    check(
        &attitude_file("    if s.angle > 0.0 {\n        1\n    } else {\n        -1.0\n    }"),
        title,
        5,
    );
    check(&attitude_file("    let a: f64 = 1;\n    a"), title, 4);
    assert!(problem(&attitude_file("    1")).explanation.contains("1.0"));
}

#[test]
fn mixed_arithmetic() {
    let title = "Kommazahl und ganze Zahl gemischt";
    check(&attitude_file("    s.angle * 2"), title, 4);
    check(&attitude_file("    let a = s.angle - 1;\n    a"), title, 4);
}

#[test]
fn other_type_mismatch() {
    check(&attitude_file("    \"voll\""), "Die Typen passen nicht zusammen", 4);
    check(&attitude_file("    s.angle > 0.0"), "Die Typen passen nicht zusammen", 4);
}

#[test]
fn semicolon_at_the_end() {
    let title = "Ein Semikolon zu viel";
    check(&attitude_file("    1.0;"), title, 4);
    check(&attitude_file("    let a = s.angle * 0.1;\n    a;"), title, 5);
    check(
        &attitude_file("    if s.angle > 0.0 {\n        1.0\n    } else {\n        -1.0\n    };"),
        title,
        8,
    );
}

#[test]
fn missing_semicolon() {
    let title = "Ein Semikolon fehlt";
    check(&attitude_file("    let a = 1.0\n    a"), title, 4);
    check(&attitude_file("    report!(\"x\")\n    0.0"), title, 4);
    check(&attitude_file("    let a = 1.0\n    let b = a;\n    b"), title, 4);
}

#[test]
fn unknown_names_and_fields() {
    check(&attitude_file("    angle"), "Unbekannter Name", 4);
    check(&attitude_file("    report!(\"{}\", turn_rate);\n    0.0"), "Unbekannter Name", 4);
    check(&attitude_file("    report!(\"{turn_rate}\");\n    0.0"), "Unbekannter Name", 4);
    check(&attitude_file("    sinus(s.angle)"), "Unbekannter Name", 4);
    assert!(problem(&attitude_file("    angle")).explanation.contains("s.angle"));
    for body in ["    s.winkle", "    s.angle.wert"] {
        check(&attitude_file(body), "Unbekanntes Feld", 4);
        let e = problem(&attitude_file(body));
        assert!(e.explanation.contains("s.angle") && e.explanation.contains("s.turn_rate"));
    }
}

#[test]
fn missing_mut() {
    check(&attitude_file("    let a = 1.0;\n    a = 2.0;\n    a"), "Da fehlt ein mut", 5);
}

#[test]
fn if_without_else() {
    let title = "Beim if fehlt das else";
    check(&attitude_file("    if s.angle > 0.0 {\n        1.0\n    }"), title, 4);
    check(&attitude_file("    let k = if s.angle > 0.0 { 1.0 };\n    k"), title, 4);
}

#[test]
fn brackets() {
    let title = "Eine Klammer passt nicht";
    let open = "use crate::*;\npub fn align(s: &Sensors) -> f64 {\n    0.0\n";
    check(open, title, 3);
    check("use crate::*;\npub fn align(s: &Sensors) -> f64 {\n    0.0\n}\n}\n", title, 5);
    let e = problem(&attitude_file("    (s.angle * 2.0"));
    assert_eq!(e.title, title, "{e:#?}");
}

#[test]
fn missing_or_wrong_function() {
    let e = problem("use crate::*;\n");
    assert_eq!((e.title.as_str(), e.line), ("Die Funktion align fehlt", None));
    // The compass is below it, otherwise it would be missed first.
    let check = |source: &str, title: &str, line: u32| {
        let compass = "pub fn shortest_way(degrees: f64) -> f64 {\n    degrees\n}\n";
        check(&format!("{source}{compass}"), title, line);
    };
    let wrong = "align sieht anders aus als erwartet";
    check("use crate::*;\npub fn align(s: Sensors) -> f64 { 0.0 }\n", wrong, 2);
    check("use crate::*;\npub fn align() -> f64 { 0.0 }\n", wrong, 2);
    check("use crate::*;\npub fn align(s: &Sensors) -> i32 { 0 }\n", wrong, 2);
    check("use crate::*;\nfn align(s: &Sensors) -> f64 { 0.0 }\n", "Vor align fehlt pub", 2);
    check("use crate::*;\npub fn align(s: &Sensors) { 0.0 }\n", "Der Rückgabetyp fehlt", 2);
    for source in ["use crate::*;\n", "use crate::*;\npub fn align() {}\n"] {
        let compass = "pub fn shortest_way(degrees: f64) -> f64 {\n    degrees\n}\n";
        let e = problem(&format!("{source}{compass}"));
        assert!(e.explanation.contains("pub fn align(s: &Sensors) -> f64"), "{e:#?}");
    }
}

#[test]
fn unsafe_and_unexplained() {
    check(&attitude_file("    unsafe { 0.0 }"), "unsafe ist an Bord verboten", 4);
    check(&attitude_file("    s.angle.wurzel()"), "Fehler im Programm", 4);
}
