//! Compiler- und Laufzeitfehler, für Einsteiger auf Deutsch erklärt.
//!
//! Die Zuordnung stützt sich auf Fehlercodes und Fundstellen; der Wortlaut der
//! Meldungen ändert sich mit den Versionen von `rustc`.

use crate::{Abbruch, DATEI, Fehlend, uebersetzen::ZIEL};
use serde_json::Value;

#[derive(Clone, Debug, PartialEq)]
pub struct Fehler {
    pub title: String,
    /// Zeile in der Spielerdatei, ab 1.
    pub line: Option<u32>,
    /// Diese Codezeile.
    pub source: Option<String>,
    /// Deutsche Erklärung.
    pub explanation: String,
    /// Meldung des Compilers bzw. des Programms.
    pub original: String,
}

impl Fehler {
    pub(crate) fn new(
        title: &str,
        line: Option<u32>,
        quelle: &str,
        explanation: impl Into<String>,
        original: impl Into<String>,
    ) -> Self {
        let source = line
            .and_then(|l| quelle.lines().nth((l as usize).checked_sub(1)?))
            .map(|l| l.trim_end().to_owned());
        Self {
            title: title.into(),
            line,
            source,
            explanation: explanation.into(),
            original: original.into(),
        }
    }
}

const SIGNATUR: &str = "pub fn ausrichten(s: &Sensoren) -> f64";

fn text<'a>(value: &'a Value, key: &str) -> &'a str {
    value[key].as_str().unwrap_or("")
}

fn list<'a>(value: &'a Value, key: &str) -> &'a [Value] {
    value[key].as_array().map_or(&[], Vec::as_slice)
}

/// Die Stelle in der Spielerdatei, bei Makros auch über die Aufrufstelle.
fn in_datei(span: &Value) -> Option<&Value> {
    if text(span, "file_name").ends_with(DATEI) {
        return Some(span);
    }
    let outer = &span["expansion"]["span"];
    if outer.is_object() { in_datei(outer) } else { None }
}

fn primaer(diagnose: &Value) -> Option<&Value> {
    list(diagnose, "spans").iter().filter(|s| s["is_primary"] == true).find_map(in_datei)
}

fn zeile(span: &Value) -> Option<u32> {
    span["line_start"].as_u64().map(|l| l as u32)
}

/// Markierter Text einer Stelle (erste Zeile).
fn markiert(span: &Value) -> String {
    let Some(line) = list(span, "text").first() else { return String::new() };
    let at = |key: &str| (line[key].as_u64().unwrap_or(1) as usize).saturating_sub(1);
    let (from, to) = (at("highlight_start"), at("highlight_end"));
    text(line, "text").chars().skip(from).take(to.saturating_sub(from)).collect()
}

/// Vorschlag des Compilers in der Spielerdatei, der `alt` durch `neu` ersetzt.
fn vorschlag<'a>(diagnose: &'a Value, alt: &str, neu: &str) -> Option<&'a Value> {
    list(diagnose, "children")
        .iter()
        .flat_map(|c| list(c, "spans"))
        .filter_map(in_datei)
        .find(|s| s["suggested_replacement"].as_str() == Some(neu) && markiert(s) == alt)
}

/// Wertet die JSON-Ausgabe von `rustc` aus. Gezeigt wird der erste Fehler in
/// der Spielerdatei.
pub(crate) fn aus_rustc(ausgabe: &str, quelle: &str) -> Abbruch {
    let fehler: Vec<Value> = ausgabe
        .lines()
        .filter_map(|l| serde_json::from_str::<Value>(l).ok())
        .filter(|d| text(d, "level") == "error" && !text(d, "message").starts_with("aborting"))
        .collect();
    let ohne_std = fehler.iter().any(|d| {
        let message = text(d, "message");
        text(&d["code"], "code") == "E0463"
            && primaer(d).is_none()
            && (message.contains("`std`") || message.contains("`core`"))
    });
    if ohne_std {
        return Abbruch::Fehlt(Fehlend::Ziel, format!("rustup target add {ZIEL}"));
    }
    let erklaert = if let Some((d, span)) = fehler.iter().find_map(|d| Some((d, primaer(d)?))) {
        erklaere(d, span, quelle)
    } else if let Some(d) = fehler
        .iter()
        .find(|d| list(d, "spans").iter().any(|s| text(s, "file_name").ends_with("rahmen.rs")))
    {
        im_rahmen(d, quelle)
    } else {
        let original = fehler.first().map_or(ausgabe, |d| text(d, "message"));
        Fehler::new(
            "Fehler beim Übersetzen",
            None,
            quelle,
            "Der Compiler konnte dein Programm nicht übersetzen. Seine Meldung steht darunter.",
            original,
        )
    };
    Abbruch::Fehler(Box::new(erklaert))
}

/// Der Rahmen kann nur an `ausrichten` scheitern; seine Zeilen sagen dem
/// Spieler nichts.
fn im_rahmen(diagnose: &Value, quelle: &str) -> Fehler {
    let line = quelle.lines().position(|l| l.contains("fn ausrichten")).map(|i| i as u32 + 1);
    let (title, explanation) = match text(&diagnose["code"], "code") {
        "E0425" | "E0423" => (
            "Die Funktion ausrichten fehlt",
            format!(
                "Das Schiff sucht eine Funktion mit genau dem Namen „ausrichten“. Sie muss so \
                 beginnen: {SIGNATUR}"
            ),
        ),
        "E0603" => (
            "Vor ausrichten fehlt pub",
            format!(
                "Ohne „pub“ (öffentlich) darf das Schiff deine Funktion nicht aufrufen. Schreibe: \
                 {SIGNATUR}"
            ),
        ),
        _ => (
            "ausrichten sieht anders aus als erwartet",
            format!(
                "Die erste Zeile deiner Funktion muss genau so lauten: {SIGNATUR}. Sie bekommt \
                 die Sensoren (mit &) und liefert eine Kommazahl (f64)."
            ),
        ),
    };
    let original = format!("{SIGNATUR}: {}", text(diagnose, "message"));
    Fehler::new(title, line, quelle, explanation, original)
}

fn erklaere(diagnose: &Value, span: &Value, quelle: &str) -> Fehler {
    let code = text(&diagnose["code"], "code");
    let message = text(diagnose, "message");
    let label = text(span, "label");
    let name = markiert(span);
    let mut line = zeile(span);
    let original = if label.is_empty() {
        format!("{code} {message}")
    } else {
        format!("{code} {message}: {label}")
    };
    let ganzzahl = label.contains("found integer")
        || label.contains("found `i")
        || label.contains("found `u")
        || message.contains("{integer}")
        || message.contains("`i32`");

    let (title, explanation): (&str, String) = match code {
        "E0308" | "E0317" if vorschlag(diagnose, ";", "").is_some() => {
            line = vorschlag(diagnose, ";", "").and_then(zeile);
            (
                "Ein Semikolon zu viel",
                "Die letzte Zeile ist die Antwort deiner Funktion. Mit „;“ am Ende wird der Wert \
                 weggeworfen und es kommt nichts zurück. Lösche das Semikolon."
                    .into(),
            )
        }
        "E0317" => (
            "Beim if fehlt das else",
            "Wenn ein if einen Wert liefern soll, muss es auch sagen, was sonst gilt. Ergänze: \
             else { 0.0 }"
                .into(),
        ),
        "E0308" if label.contains("expected `()`") && message.contains("mismatched") => {
            if quelle.lines().any(|l| l.contains("fn ausrichten") && !l.contains("->")) {
                (
                    "Der Rückgabetyp fehlt",
                    format!("Hinter der Klammer muss stehen, was die Funktion liefert: {SIGNATUR}"),
                )
            } else {
                (
                    "Hier wird kein Wert erwartet",
                    "An dieser Stelle darf nichts zurückkommen. Oft fehlt vor dem Wert ein \
                     „return“, oder nach einem if fehlt das else."
                        .into(),
                )
            }
        }
        "E0308" if ganzzahl && (label.contains("f64") || label.contains("floating")) => (
            "Ganze Zahl statt Kommazahl",
            format!(
                "Rust unterscheidet ganze Zahlen ({name}) und Kommazahlen ({name}.0). Hier wird \
                 eine Kommazahl gebraucht: Schreibe {name}.0 (mit Punkt, nicht mit Komma)."
            ),
        ),
        "E0308" => (
            "Die Typen passen nicht zusammen",
            "Hier steht ein Wert von anderer Art, als Rust erwartet, zum Beispiel ein Text oder \
             wahr/falsch statt einer Kommazahl (f64)."
                .into(),
        ),
        "E0277" if ganzzahl => (
            "Kommazahl und ganze Zahl gemischt",
            "Rust rechnet und vergleicht Kommazahlen nur mit Kommazahlen. Schreibe zum Beispiel \
             2.0 statt 2 und 0.0 statt 0."
                .into(),
        ),
        "E0425" | "E0423" | "E0433" | "E0412" => {
            let hint = if name == "winkel" || name == "drehrate" {
                format!("Die Sensorwerte erreichst du über s: s.{name}")
            } else {
                "Ist er richtig geschrieben (Groß und klein zählt)? Eigene Namen musst du vorher \
                 mit let anlegen."
                    .into()
            };
            ("Unbekannter Name", format!("Rust kennt „{name}“ nicht. {hint}"))
        }
        "E0609" | "E0610" => (
            "Unbekanntes Feld",
            "Die Sensoren haben genau zwei Werte: s.winkel und s.drehrate. Zahlen selbst haben \
             keine Felder."
                .into(),
        ),
        "E0384" => (
            "Da fehlt ein mut",
            "Ein Wert mit let bleibt fest. Willst du ihn später ändern, schreibe beim Anlegen \
             „let mut“."
                .into(),
        ),
        "unsafe_code" => {
            ("unsafe ist an Bord verboten", "Dein Programm kommt ganz ohne unsafe aus.".into())
        }
        "" if message.contains("delimiter") => (
            "Eine Klammer passt nicht",
            "Zu jeder öffnenden Klammer { ( [ gehört genau eine schließende } ) ]. Hier fehlt \
             eine oder es ist eine zu viel. Zähle von der markierten Zeile aus nach."
                .into(),
        ),
        "" if message.starts_with("expected") && message.contains("`;`") => {
            line = list(diagnose, "children")
                .iter()
                .flat_map(|c| list(c, "spans"))
                .filter_map(in_datei)
                .find(|s| s["suggested_replacement"] == ";")
                .and_then(zeile)
                .or(line);
            ("Ein Semikolon fehlt", "Am Ende dieser Anweisung fehlt ein „;“.".into())
        }
        _ => (
            "Fehler im Programm",
            "Diesen Fehler kann ich noch nicht auf Deutsch erklären. Die Meldung des Compilers \
             steht darunter."
                .into(),
        ),
    };
    Fehler::new(title, line, quelle, explanation, original)
}
