//! Typische Einsteigerfehler, jeweils mit echtem `rustc`-Lauf.

mod common;

use common::{datei, fehler};

/// Rumpf, Titel, Zeile in der Datei.
fn check(quelle: &str, title: &str, line: u32) {
    let e = fehler(quelle);
    assert_eq!((e.title.as_str(), e.line), (title, Some(line)), "{quelle}\n{e:#?}");
    let code = quelle.lines().nth(line as usize - 1).map(str::trim_end);
    assert_eq!(e.source.as_deref(), code);
    assert!(!e.explanation.is_empty() && !e.original.is_empty());
    for text in [&e.title, &e.explanation] {
        assert!(readable(text), "{text}");
    }
    assert!(!e.explanation.contains("rahmen") && !e.original.contains("rahmen"), "{e:#?}");
}

/// Nur Zeichen, die die Schrift im Spiel sicher kennt.
fn readable(text: &str) -> bool {
    text.chars().all(|c| c.is_ascii() || "äöüÄÖÜß°×·„“".contains(c))
}

#[test]
fn whole_number_instead_of_decimal() {
    let title = "Ganze Zahl statt Kommazahl";
    check(&datei("    1"), title, 4);
    check(&datei("    if s.winkel > 0 { 1.0 } else { -1.0 }"), title, 4);
    check(
        &datei("    if s.winkel > 0.0 {\n        1\n    } else {\n        -1.0\n    }"),
        title,
        5,
    );
    check(&datei("    let a: f64 = 1;\n    a"), title, 4);
    assert!(fehler(&datei("    1")).explanation.contains("1.0"));
}

#[test]
fn mixed_arithmetic() {
    let title = "Kommazahl und ganze Zahl gemischt";
    check(&datei("    s.winkel * 2"), title, 4);
    check(&datei("    let a = s.winkel - 1;\n    a"), title, 4);
}

#[test]
fn other_type_mismatch() {
    check(&datei("    \"voll\""), "Die Typen passen nicht zusammen", 4);
    check(&datei("    s.winkel > 0.0"), "Die Typen passen nicht zusammen", 4);
}

#[test]
fn semicolon_at_the_end() {
    let title = "Ein Semikolon zu viel";
    check(&datei("    1.0;"), title, 4);
    check(&datei("    let a = s.winkel * 0.1;\n    a;"), title, 5);
    check(
        &datei("    if s.winkel > 0.0 {\n        1.0\n    } else {\n        -1.0\n    };"),
        title,
        8,
    );
}

#[test]
fn missing_semicolon() {
    let title = "Ein Semikolon fehlt";
    check(&datei("    let a = 1.0\n    a"), title, 4);
    check(&datei("    melde!(\"x\")\n    0.0"), title, 4);
    check(&datei("    let a = 1.0\n    let b = a;\n    b"), title, 4);
}

#[test]
fn unknown_names_and_fields() {
    check(&datei("    winkel"), "Unbekannter Name", 4);
    check(&datei("    melde!(\"{}\", drehrate);\n    0.0"), "Unbekannter Name", 4);
    check(&datei("    melde!(\"{drehrate}\");\n    0.0"), "Unbekannter Name", 4);
    check(&datei("    sinus(s.winkel)"), "Unbekannter Name", 4);
    assert!(fehler(&datei("    winkel")).explanation.contains("s.winkel"));
    for body in ["    s.winkle", "    s.winkel.wert"] {
        check(&datei(body), "Unbekanntes Feld", 4);
        let e = fehler(&datei(body));
        assert!(e.explanation.contains("s.winkel") && e.explanation.contains("s.drehrate"));
    }
}

#[test]
fn missing_mut() {
    check(&datei("    let a = 1.0;\n    a = 2.0;\n    a"), "Da fehlt ein mut", 5);
}

#[test]
fn if_without_else() {
    let title = "Beim if fehlt das else";
    check(&datei("    if s.winkel > 0.0 {\n        1.0\n    }"), title, 4);
    check(&datei("    let k = if s.winkel > 0.0 { 1.0 };\n    k"), title, 4);
}

#[test]
fn brackets() {
    let title = "Eine Klammer passt nicht";
    let open = "use crate::*;\npub fn ausrichten(s: &Sensoren) -> f64 {\n    0.0\n";
    check(open, title, 3);
    check("use crate::*;\npub fn ausrichten(s: &Sensoren) -> f64 {\n    0.0\n}\n}\n", title, 5);
    let e = fehler(&datei("    (s.winkel * 2.0"));
    assert_eq!(e.title, title, "{e:#?}");
}

#[test]
fn missing_or_wrong_function() {
    let e = fehler("use crate::*;\n");
    assert_eq!((e.title.as_str(), e.line), ("Die Funktion ausrichten fehlt", None));
    let wrong = "ausrichten sieht anders aus als erwartet";
    check("use crate::*;\npub fn ausrichten(s: Sensoren) -> f64 { 0.0 }\n", wrong, 2);
    check("use crate::*;\npub fn ausrichten() -> f64 { 0.0 }\n", wrong, 2);
    check("use crate::*;\npub fn ausrichten(s: &Sensoren) -> i32 { 0 }\n", wrong, 2);
    check(
        "use crate::*;\nfn ausrichten(s: &Sensoren) -> f64 { 0.0 }\n",
        "Vor ausrichten fehlt pub",
        2,
    );
    check("use crate::*;\npub fn ausrichten(s: &Sensoren) { 0.0 }\n", "Der Rückgabetyp fehlt", 2);
    for quelle in ["use crate::*;\n", "use crate::*;\npub fn ausrichten() {}\n"] {
        let e = fehler(quelle);
        assert!(e.explanation.contains("pub fn ausrichten(s: &Sensoren) -> f64"), "{e:#?}");
    }
}

#[test]
fn unsafe_and_unexplained() {
    check(&datei("    unsafe { 0.0 }"), "unsafe ist an Bord verboten", 4);
    check(&datei("    s.winkel.wurzel()"), "Fehler im Programm", 4);
}
