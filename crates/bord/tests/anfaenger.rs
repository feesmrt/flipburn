//! Eingaben, wie sie Einsteiger tippen: Jede bekommt eine zutreffende
//! Erklärung, und der genannte Rat übersetzt. Jeweils mit echtem `rustc`.

mod common;

use bord::{Abbruch, Fehler, System, Thema, uebersetze_fuer};
use common::mit_rumpf;

/// Was der Compiler zu diesem Rumpf sagt; `None`: Er übersetzt.
fn probiere(system: System, name: &str, rumpf: &str) -> Option<Fehler> {
    let quelle = mit_rumpf(system.kapitel().vorlage, name, rumpf);
    match uebersetze_fuer(system, &quelle) {
        Ok(_) => None,
        Err(Abbruch::Fehler(f)) => Some(*f),
        Err(e) => panic!("{e:?}"),
    }
}

struct Fall {
    system: System,
    name: &'static str,
    rumpf: &'static str,
    titel: &'static str,
    thema: Thema,
    /// Muss so in der Erklärung stehen.
    nennt: &'static str,
    /// Der Rumpf, nach dem Rat verbessert.
    besser: &'static str,
}

#[allow(clippy::too_many_arguments)]
const fn f(
    system: System,
    name: &'static str,
    rumpf: &'static str,
    titel: &'static str,
    thema: Thema,
    nennt: &'static str,
    besser: &'static str,
) -> Fall {
    Fall { system, name, rumpf, titel, thema, nennt, besser }
}

use System::{Handsteuerung as H, Lageregelung as L, Notstrom as N, Triebwerk as T};
use Thema as Th;

const GANZ: &str = "Ganze Zahl statt Kommazahl";
const GEMISCHT: &str = "Kommazahl und ganze Zahl gemischt";
const NAME: &str = "Unbekannter Name";
const SEMI_ZUVIEL: &str = "Ein Semikolon zu viel";
const BOOL: &str = "Hier wird true oder false gebraucht";
const KEIN_GLEICH: &str = "Die Antwort braucht kein =";
const ZWEI: &str = "Zwei Antworten untereinander";
const TEILEN: &str = "Zum Teilen nimmt man /";
const OHNE_ELSE: &str = "Beim if fehlt das else";
const MEHRERE_IF: &str = "Die if gehören zusammen";
const VERGLEICHEN: &str = "Zum Vergleichen braucht es ==";
const MELDE: &str = "Nachrichten schreibt man mit melde!";

const DREHEN_UND: &str = "if links && !rechts { 1.0 } else { 0.0 }";
const WARNT: &str = "if stunden < 2.0 { true } else { false }";

const FAELLE: &[Fall] = &[
    f(N, "hauptschalter", "True", NAME, Th::WahrFalsch, "klein", "true"),
    f(N, "hauptschalter", "true;", SEMI_ZUVIEL, Th::Semikolon, "Lösche", "true"),
    f(N, "hauptschalter", "an", NAME, Th::WahrFalsch, "true", "true"),
    f(N, "hauptschalter", "1", BOOL, Th::WahrFalsch, "true", "true"),
    f(N, "hauptschalter", "\"true\"", BOOL, Th::WahrFalsch, "Anführungszeichen", "true"),
    f(N, "hauptschalter", "false = true", KEIN_GLEICH, Th::Antwort, "true", "true"),
    f(N, "hauptschalter", "hauptschalter = true", KEIN_GLEICH, Th::Antwort, "true", "true"),
    f(N, "hauptschalter", "false\n    true", ZWEI, Th::Antwort, "eine", "true"),
    f(N, "hauptschalter", "", "Die Funktion ist leer", Th::Antwort, "false", "false"),
    f(N, "restzeit", "ladung : verbrauch", TEILEN, Th::Rechnen, "/", "ladung / verbrauch"),
    f(N, "restzeit", "ladung/verbrauch;", SEMI_ZUVIEL, Th::Semikolon, "Lösche", "ladung/verbrauch"),
    f(N, "restzeit", "Ladung / Verbrauch", NAME, Th::Variable, "ladung", "ladung / verbrauch"),
    f(N, "restzeit", "12 / 3", GANZ, Th::Kommazahl, "12.0 / 3.0", "12.0 / 3.0"),
    f(N, "restzeit", "ladung ÷ verbrauch", TEILEN, Th::Rechnen, "/", "ladung / verbrauch"),
    f(
        N,
        "restzeit",
        "restzeit = ladung / verbrauch",
        KEIN_GLEICH,
        Th::Antwort,
        "ladung / verbrauch",
        "ladung / verbrauch",
    ),
    f(
        N,
        "restzeit",
        "let h = ladung / verbrauch;",
        "Die letzte Zeile fehlt",
        Th::Antwort,
        "h",
        "let h = ladung / verbrauch;\n    h",
    ),
    f(
        N,
        "restzeit",
        "let h = ladung / verbrauch\n    h",
        "Ein Semikolon fehlt",
        Th::Semikolon,
        ";",
        "let h = ladung / verbrauch;\n    h",
    ),
    f(
        N,
        "restzeit",
        "ladung / verbrauch\n    0.0",
        ZWEI,
        Th::Antwort,
        "eine",
        "ladung / verbrauch",
    ),
    f(N, "warnung", "stunden < 2", GANZ, Th::Kommazahl, "2.0", "stunden < 2.0"),
    f(N, "warnung", "stunden < 2,0", "Komma statt Punkt", Th::Kommazahl, "2.0", "stunden < 2.0"),
    f(N, "warnung", "if stunden < 2.0 { true }", OHNE_ELSE, Th::IfElse, "else { false }", WARNT),
    f(
        N,
        "warnung",
        "if stunden < 2.0 then true else false",
        "In Rust gibt es kein then",
        Th::IfElse,
        "{ }",
        WARNT,
    ),
    f(
        N,
        "warnung",
        "if stunden < 2.0 { true; } else { false; }",
        SEMI_ZUVIEL,
        Th::Semikolon,
        "Lösche",
        WARNT,
    ),
    f(
        N,
        "warnung",
        "if stunden < 2.0 \n true\n else\n false",
        "Um die Werte gehören { }",
        Th::IfElse,
        "{ }",
        WARNT,
    ),
    f(
        N,
        "warnung",
        "stunden =< 2.0",
        "Die Zeichen sind vertauscht",
        Th::Vergleich,
        "<=",
        "stunden <= 2.0",
    ),
    f(
        N,
        "warnung",
        "if stunden < 2.0 { println(\"Warnung\") }\n false",
        MELDE,
        Th::Melde,
        "melde!",
        "if stunden < 2.0 { melde!(\"Warnung\") }\n false",
    ),
    f(
        H,
        "drehen",
        "if links = true { 1.0 } else { 0.0 }",
        VERGLEICHEN,
        Th::Vergleich,
        "==",
        "if links == true { 1.0 } else { 0.0 }",
    ),
    f(
        H,
        "drehen",
        "if links { 1.0 }\n    if rechts { -1.0 }\n    0.0",
        MEHRERE_IF,
        Th::ElseIf,
        "else if",
        "if links { 1.0 }\n    else if rechts { -1.0 }\n    else { 0.0 }",
    ),
    f(
        H,
        "drehen",
        "if links { 1 } else if rechts { -1 } else { 0 }",
        GANZ,
        Th::Kommazahl,
        "1.0",
        "if links { 1.0 } else if rechts { -1.0 } else { 0.0 }",
    ),
    f(
        H,
        "drehen",
        "if links and not rechts { 1.0 } else { 0.0 }",
        "„and“ heißt in Rust &&",
        Th::UndOder,
        "&&",
        DREHEN_UND,
    ),
    f(
        H,
        "drehen",
        "if links { 1.0 } elif rechts { -1.0 } else { 0.0 }",
        "„elif“ heißt in Rust else if",
        Th::ElseIf,
        "else if",
        "if links { 1.0 } else if rechts { -1.0 } else { 0.0 }",
    ),
    f(
        H,
        "drehen",
        "if links { 1.0 } else if rechts { -1.0 }",
        OHNE_ELSE,
        Th::ElseIf,
        "else { 0.0 }",
        "if links { 1.0 } else if rechts { -1.0 } else { 0.0 }",
    ),
    f(
        H,
        "drehen",
        "links - rechts",
        "Mit true und false rechnet man nicht",
        Th::IfElse,
        "if",
        "if links { 1.0 } else { 0.0 }",
    ),
    f(
        H,
        "drehen",
        "if Links { 1.0 } else { 0.0 }",
        NAME,
        Th::Variable,
        "links",
        "if links { 1.0 } else { 0.0 }",
    ),
    f(
        H,
        "drehen",
        "if links { 1.0 else { 0.0 }",
        "Eine Klammer passt nicht",
        Th::Klammern,
        "}",
        "if links { 1.0 } else { 0.0 }",
    ),
    f(H, "halten", "drehrate * -1", GEMISCHT, Th::Kommazahl, "1.0", "drehrate * -1.0"),
    f(
        H,
        "halten",
        "if drehrate > 0 { -1.0 } else { 1.0 }",
        GANZ,
        Th::Kommazahl,
        "0.0",
        "if drehrate > 0.0 { -1.0 } else { 1.0 }",
    ),
    f(
        H,
        "schubhebel",
        "if 0.0 < hebel < 1.0 { hebel } else { 0.0 }",
        "Nur ein Vergleich auf einmal",
        Th::UndOder,
        "&&",
        "if 0.0 < hebel && hebel < 1.0 { hebel } else { 0.0 }",
    ),
    f(
        H,
        "schubhebel",
        "if hebel < 0.0 { hebel = 0.0 }\n    hebel",
        "hebel lässt sich nicht ändern",
        Th::Mut,
        "let mut x = hebel;",
        "let mut x = hebel;\n    if x < 0.0 { x = 0.0 }\n    x",
    ),
    f(
        H,
        "schubhebel",
        "if hebel < 0.0 { 0.0 }\n    if hebel > 1.0 { 1.0 }\n    hebel",
        MEHRERE_IF,
        Th::ElseIf,
        "else if",
        "if hebel < 0.0 { 0.0 }\n    else if hebel > 1.0 { 1.0 }\n    else { hebel }",
    ),
    f(
        H,
        "schubhebel",
        "min(max(hebel, 0.0), 1.0)",
        "min steht hinter der Zahl",
        Th::Rechnen,
        "preis.min(9.0)",
        "hebel.min(9.0)",
    ),
    f(L, "ausrichten", "winkel", NAME, Th::Felder, "s.winkel", "s.winkel"),
    f(L, "ausrichten", "1", GANZ, Th::Kommazahl, "1.0", "1.0"),
    f(
        L,
        "ausrichten",
        "if s.winkel > 0 { 1.0 } else { -1.0 }",
        GANZ,
        Th::Kommazahl,
        "0.0",
        "if s.winkel > 0.0 { 1.0 } else { -1.0 }",
    ),
    f(
        L,
        "ausrichten",
        "s.Winkel * 0.1",
        "Unbekanntes Feld",
        Th::Felder,
        "s.winkel",
        "s.winkel * 0.1",
    ),
    f(L, "ausrichten", "s.winkel / 10", GEMISCHT, Th::Kommazahl, "10.0", "s.winkel / 10.0"),
    f(
        L,
        "ausrichten",
        "melde(\"hi\");\n    0.0",
        MELDE,
        Th::Melde,
        "melde!",
        "melde!(\"hi\");\n    0.0",
    ),
    f(
        L,
        "ausrichten",
        "kraft = s.winkel * 0.1;\n    kraft",
        "Beim neuen Namen fehlt let",
        Th::Variable,
        "let kraft = s.winkel * 0.1;",
        "let kraft = s.winkel * 0.1;\n    kraft",
    ),
    f(
        L,
        "ausrichten",
        "let kraft = 0.0;\n    kraft = s.winkel;\n    kraft",
        "Da fehlt ein mut",
        Th::Mut,
        "let mut",
        "let mut kraft = 0.0;\n    kraft = s.winkel;\n    kraft",
    ),
    f(
        T,
        "schub",
        "if tempo < ziel { 1.0 } else { 0.0 }",
        NAME,
        Th::Felder,
        "t.tempo",
        "if t.tempo < t.ziel { 1.0 } else { 0.0 }",
    ),
    f(
        T,
        "schub",
        "if t.tempo < t.ziel { 1.0 }",
        OHNE_ELSE,
        Th::IfElse,
        "else { 0.0 }",
        "if t.tempo < t.ziel { 1.0 } else { 0.0 }",
    ),
    f(
        T,
        "schub",
        "while t.tempo < t.ziel { 1.0 }\n    0.0",
        "Eine Schleife passt hier nicht",
        Th::IfElse,
        "if",
        "if t.tempo < t.ziel { 1.0 } else { 0.0 }",
    ),
    f(
        T,
        "schub",
        "if t.tempo < t.ziel und t.temperatur < 900.0 { 1.0 } else { 0.0 }",
        "„und“ heißt in Rust &&",
        Th::UndOder,
        "&&",
        "if t.tempo < t.ziel && t.temperatur < 900.0 { 1.0 } else { 0.0 }",
    ),
    f(
        T,
        "schub",
        "if t.tempo < t.ziel & t.temperatur < 900.0 { 1.0 } else { 0.0 }",
        "Hier braucht es &&",
        Th::UndOder,
        "&&",
        "if t.tempo < t.ziel && t.temperatur < 900.0 { 1.0 } else { 0.0 }",
    ),
    f(
        T,
        "schub",
        "if t.temperatur < 900 { 1.0 } else { 0.5 }",
        GANZ,
        Th::Kommazahl,
        "900.0",
        "if t.temperatur < 900.0 { 1.0 } else { 0.5 }",
    ),
    // Weitere Schreibweisen derselben Fehler.
    f(
        N,
        "warnung",
        "if stunden < 2.0: true\n    else: false",
        "Um die Werte gehören { }",
        Th::IfElse,
        "{ }",
        WARNT,
    ),
    f(
        N,
        "warnung",
        "stunden < 2.0 ? true : false",
        "Dafür nimmt man if und else",
        Th::IfElse,
        "else",
        WARNT,
    ),
    f(
        H,
        "drehen",
        "if links or rechts { 1.0 } else { 0.0 }",
        "„or“ heißt in Rust ||",
        Th::UndOder,
        "||",
        "if links || rechts { 1.0 } else { 0.0 }",
    ),
    f(
        H,
        "drehen",
        "if links oder rechts { 1.0 } else { 0.0 }",
        "„oder“ heißt in Rust ||",
        Th::UndOder,
        "||",
        "if links || rechts { 1.0 } else { 0.0 }",
    ),
    f(
        H,
        "drehen",
        "if not links { 1.0 } else { 0.0 }",
        "„not“ heißt in Rust !",
        Th::UndOder,
        "!",
        "if !links { 1.0 } else { 0.0 }",
    ),
    f(
        N,
        "warnung",
        "stunden => 2.0",
        "Die Zeichen sind vertauscht",
        Th::Vergleich,
        ">=",
        "stunden >= 2.0",
    ),
    f(
        N,
        "restzeit",
        "// teilen: 2,0 und then\n    ladung : verbrauch // a and b",
        TEILEN,
        Th::Rechnen,
        "/",
        "ladung / verbrauch",
    ),
    f(
        L,
        "ausrichten",
        "melde!(\"and 2,0 ÷ then =< elif\");\n    1",
        GANZ,
        Th::Kommazahl,
        "1.0",
        "1.0",
    ),
];

/// Übersetzen, obwohl sie anders aussehen als gelehrt.
const RICHTIG: &[(System, &str, &str)] = &[
    (N, "hauptschalter", "return true"),
    (N, "restzeit", "12.0 / 3.0"),
    (N, "warnung", "if (stunden < 2.0) { true } else { false }"),
    (N, "warnung", "if stunden < 2.0 { return true; }\n false"),
    (H, "drehen", "if links == true { 1.0 } else if rechts == true { -1.0 } else { 0.0 }"),
    (H, "drehen", "if links & !rechts { 1.0 } else { 0.0 }"),
    (H, "halten", "- drehrate"),
    (H, "halten", "drehrate - drehrate"),
    (
        H,
        "schubhebel",
        "let mut x = hebel;\n    if x < 0.0 { x = 0.0; }\n    if x > 1.0 { x = 1.0; }\n    x",
    ),
    (H, "schubhebel", "f64::max(hebel, 0.0)"),
];

/// Nur Zeichen, die die Schrift im Spiel sicher kennt.
fn lesbar(text: &str) -> bool {
    text.chars().all(|c| c.is_ascii() || "äöüÄÖÜß°×·„“".contains(c))
}

#[test]
fn beginner_mistakes_are_explained() {
    let mut falsch = Vec::new();
    for fall in FAELLE {
        let wo = format!("{} {:?}", fall.name, fall.rumpf);
        let Some(e) = probiere(fall.system, fall.name, fall.rumpf) else {
            falsch.push(format!("{wo}: übersetzt"));
            continue;
        };
        if (e.title.as_str(), e.thema) != (fall.titel, Some(fall.thema)) {
            falsch.push(format!("{wo}: {} {:?} ({})", e.title, e.thema, e.original));
        } else if !e.explanation.contains(fall.nennt) {
            falsch.push(format!("{wo}: ohne {}: {}", fall.nennt, e.explanation));
        }
        // Das ÷ aus der Eingabe darf im Titel und Rat nicht vorkommen.
        if !lesbar(&e.title) || !lesbar(&e.explanation) {
            falsch.push(format!("{wo}: Zeichen in {} {}", e.title, e.explanation));
        }
        if let Some(e) = probiere(fall.system, fall.name, fall.besser) {
            falsch.push(format!("{wo}: Rat übersetzt nicht: {} {}", e.title, e.original));
        }
    }
    assert!(falsch.is_empty(), "{}", falsch.join("\n"));
}

#[test]
fn unusual_but_right_code_compiles() {
    for &(system, name, rumpf) in RICHTIG {
        let e = probiere(system, name, rumpf);
        assert!(e.is_none(), "{name} {rumpf:?}: {e:#?}");
    }
}

#[test]
fn rules_do_not_take_over_other_errors() {
    for (name, rumpf, titel) in [
        // Kommas eines Aufrufs sind keine Dezimalkommas.
        ("restzeit", "let a = f64::max(1,5)\n    a", "Ein Semikolon fehlt"),
        ("restzeit", "f64::max(1.0, 2)", GANZ),
        // Ein Wert mit let wird nicht zur Antwort erklärt.
        ("restzeit", "let a = 1.0\n    let b = a;\n    b", "Ein Semikolon fehlt"),
        ("restzeit", "ladung.wurzel()", "Fehler im Programm"),
    ] {
        let e = probiere(N, name, rumpf).unwrap();
        assert_eq!(e.title, titel, "{rumpf:?}: {e:#?}");
    }
}
