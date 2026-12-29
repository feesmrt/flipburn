//! Compiler- und Laufzeitfehler, für Einsteiger auf Deutsch erklärt.
//!
//! Die Zuordnung stützt sich auf Fehlercodes und Fundstellen; der Wortlaut der
//! Meldungen ändert sich mit den Versionen von `rustc`.

use crate::{
    Abbruch, Fehlend, System, Thema, quelltext::Quelltext, regeln, systeme::Funktion,
    uebersetzen::ZIEL,
};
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
    /// Der Baustein, um den es geht.
    pub thema: Option<Thema>,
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
            thema: None,
        }
    }

    pub(crate) fn mit_thema(mut self, thema: impl Into<Option<Thema>>) -> Self {
        self.thema = thema.into();
        self
    }
}

fn text<'a>(value: &'a Value, key: &str) -> &'a str {
    value[key].as_str().unwrap_or("")
}

fn list<'a>(value: &'a Value, key: &str) -> &'a [Value] {
    value[key].as_array().map_or(&[], Vec::as_slice)
}

/// Die Stelle in der Spielerdatei, bei Makros auch über die Aufrufstelle. Die
/// Spielerdatei ist jede außer dem Rahmen und der Standardbibliothek.
fn in_datei(span: &Value) -> Option<&Value> {
    let name = text(span, "file_name");
    if SPIELER.iter().any(|d| name.ends_with(d)) {
        return Some(span);
    }
    let outer = &span["expansion"]["span"];
    if outer.is_object() { in_datei(outer) } else { None }
}

/// Die Dateien aller Systeme; je Lauf liegt nur eine davon im Ordner.
const SPIELER: [&str; System::ANZAHL] =
    ["notstrom.rs", "handsteuerung.rs", "lageregelung.rs", "triebwerk.rs"];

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
pub(crate) fn aus_rustc(ausgabe: &str, quelle: &str, system: System) -> Abbruch {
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
        erklaere(d, span, quelle, system)
    } else if let Some(d) =
        fehler.iter().find(|d| list(d, "spans").iter().any(|s| text(s, "file_name") == "rahmen.rs"))
    {
        im_rahmen(d, quelle, system)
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

/// Die Funktion, an der der Rahmen scheitert: Er nennt sie als
/// `programm::name`.
fn gesucht(diagnose: &Value, system: System) -> &'static Funktion {
    let funktionen = system.kapitel().funktionen;
    list(diagnose, "spans")
        .iter()
        .filter(|s| s["is_primary"] == true)
        .flat_map(|s| list(s, "text"))
        .find_map(|zeile| {
            let zeile = text(zeile, "text");
            funktionen.iter().find(|f| zeile.contains(&format!("programm::{};", f.name)))
        })
        .unwrap_or(&funktionen[0])
}

/// Der Rahmen kann nur an den Funktionen des Spielers scheitern; seine Zeilen
/// sagen ihm nichts.
fn im_rahmen(diagnose: &Value, quelle: &str, system: System) -> Fehler {
    let Funktion { name, signatur, .. } = gesucht(diagnose, system);
    let line = funktionszeile(quelle, name).map(|i| i as u32 + 1);
    let (title, explanation) = match text(&diagnose["code"], "code") {
        "E0425" | "E0423" => (
            format!("Die Funktion {name} fehlt"),
            format!(
                "Das Schiff sucht eine Funktion mit genau dem Namen „{name}“. Sie muss so \
                 beginnen: {signatur}"
            ),
        ),
        "E0603" => (
            format!("Vor {name} fehlt pub"),
            format!(
                "Ohne „pub“ (öffentlich) darf das Schiff deine Funktion nicht aufrufen. Schreibe: \
                 {signatur}"
            ),
        ),
        _ => (
            format!("{name} sieht anders aus als erwartet"),
            format!(
                "Die erste Zeile deiner Funktion muss genau so lauten: {signatur}. Die Namen in \
                 der Klammer, die Arten dahinter und die Art hinter dem Pfeil müssen stimmen."
            ),
        ),
    };
    let original = format!("{signatur}: {}", text(diagnose, "message"));
    Fehler::new(&title, line, quelle, explanation, original).mit_thema(Thema::Funktion)
}

/// Die Zeile (ab 0), in der `fn name(` steht.
fn funktionszeile(quelle: &str, name: &str) -> Option<usize> {
    let kopf = format!("fn {name}(");
    quelle.lines().position(|l| l.contains(&kopf))
}

fn erklaere(diagnose: &Value, span: &Value, quelle: &str, system: System) -> Fehler {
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
    let code_quelle = Quelltext::neu(quelle);
    let spalte = span["column_start"].as_u64().unwrap_or(1) as usize;
    let stelle = code_quelle.stelle(line.unwrap_or(1) as usize, spalte);
    let klammer = code.is_empty() && message.contains("delimiter");
    // Der Vorschlag, ein „;“ zu löschen, trifft immer.
    let semikolon_zu_viel =
        matches!(code, "E0308" | "E0317") && vorschlag(diagnose, ";", "").is_some();
    if !klammer && !semikolon_zu_viel {
        let fund = regeln::Fund { code, label, message, name: &name, stelle };
        if let Some(r) = regeln::regel_fuer(&code_quelle, &fund, system) {
            line = r.zeile.or(line);
            return Fehler::new(&r.titel, line, quelle, r.erklaerung, original).mit_thema(r.thema);
        }
    }

    let ganzzahl = label.contains("found integer")
        || label.contains("found `i")
        || label.contains("found `u")
        || message.contains("{integer}")
        || message.contains("`i32`");

    let mut thema = None;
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
            format!(
                "Wenn ein if einen Wert liefern soll, muss es auch sagen, was sonst gilt. \
                 Ergänze: else {{ {} }}",
                if label.contains("`bool`") { "false" } else { "0.0" }
            ),
        ),
        "E0308" if label.contains("expected `()`") && message.contains("mismatched") => {
            let ohne_pfeil = system.kapitel().funktionen.iter().find(|f| {
                funktionszeile(quelle, f.name)
                    .and_then(|i| quelle.lines().nth(i))
                    .is_some_and(|l| !l.contains("->"))
            });
            if let Some(Funktion { signatur, .. }) = ohne_pfeil {
                (
                    "Der Rückgabetyp fehlt",
                    format!("Hinter der Klammer muss stehen, was die Funktion liefert: {signatur}"),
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
                "Rust unterscheidet ganze Zahlen und Kommazahlen. Hier wird eine Kommazahl \
                 gebraucht: Schreibe {} statt {name} (mit Punkt, nicht mit Komma).",
                mit_punkt(&name)
            ),
        ),
        "E0308" if label.contains("expected `bool`") => (
            "Hier wird true oder false gebraucht",
            if name.starts_with('"') {
                "Ohne Anführungszeichen: true oder false. Mit Anführungszeichen ist es nur ein \
                 Text."
                    .into()
            } else {
                "An dieser Stelle erwartet Rust wahr oder falsch: true, false oder einen Vergleich \
                 wie grad > 30.0."
                    .into()
            },
        ),
        "E0308" => (
            "Die Typen passen nicht zusammen",
            "Hier steht ein Wert von anderer Art, als Rust erwartet, zum Beispiel ein Text oder \
             wahr/falsch statt einer Kommazahl (f64)."
                .into(),
        ),
        "E0277" if ganzzahl => ("Kommazahl und ganze Zahl gemischt", {
            let zahl = code_quelle
                .in_zeile(line.unwrap_or(1) as usize)
                .map(|i| &code_quelle.stuecke[i])
                .find(|s| ganze_zahl(&s.text))
                .map_or("2", |s| s.text.as_str());
            format!(
                "Rust rechnet und vergleicht Kommazahlen nur mit Kommazahlen. Schreibe \
                     {zahl}.0 statt {zahl}."
            )
        }),
        "E0425" | "E0423" | "E0433" | "E0412" => {
            let sensoren = system == System::Lageregelung;
            let triebwerk = system == System::Triebwerk;
            let klein = name.to_lowercase();
            let bekannt = code_quelle
                .funktion(line.unwrap_or(1) as usize)
                .map(|f| code_quelle.namen(f))
                .and_then(|namen| namen.into_iter().find(|n| n.to_lowercase() == klein));
            let hint = if sensoren && (name == "winkel" || name == "drehrate") {
                thema = Some(Thema::Felder);
                format!("Die Sensorwerte erreichst du über s: s.{name}")
            } else if triebwerk && ["tempo", "ziel", "temperatur"].contains(&name.as_str()) {
                thema = Some(Thema::Felder);
                format!("Die Werte des Triebwerks erreichst du über t: t.{name}")
            } else if name == "True" || name == "False" {
                thema = Some(Thema::WahrFalsch);
                "true und false schreibt man klein.".into()
            } else if ["an", "aus", "ja", "nein", "wahr", "falsch"].contains(&klein.as_str()) {
                thema = Some(Thema::WahrFalsch);
                "Für an und aus, ja und nein kennt Rust nur die Wörter true und false.".into()
            } else if let Some(richtig) = bekannt {
                format!("Groß und klein zählt: Schreibe {richtig}")
            } else {
                "Ist er richtig geschrieben (Groß und klein zählt)? Eigene Namen musst du vorher \
                 mit let anlegen."
                    .into()
            };
            thema = thema.or(Some(Thema::Variable));
            ("Unbekannter Name", format!("Rust kennt „{name}“ nicht. {hint}"))
        }
        "E0609" | "E0610" if falsch_geschrieben(&name, system).is_some() => (
            "Unbekanntes Feld",
            format!(
                "Groß und klein zählt: Schreibe {}",
                falsch_geschrieben(&name, system).unwrap_or_default()
            ),
        ),
        "E0609" | "E0610" if system == System::Triebwerk => (
            "Unbekanntes Feld",
            "Das Triebwerk hat genau drei Werte: t.tempo, t.ziel und t.temperatur. Zahlen selbst \
             haben keine Felder."
                .into(),
        ),
        "E0609" | "E0610" if system != System::Lageregelung => (
            "Unbekanntes Feld",
            "Zahlen sowie true und false haben keine Felder: Schreibe den Namen ohne Punkt \
             dahinter."
                .into(),
        ),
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
            if let Some(r) = line.and_then(|l| regeln::zwei_antworten(&code_quelle, l as usize)) {
                return Fehler::new(&r.titel, line, quelle, r.erklaerung, original)
                    .mit_thema(r.thema);
            }
            ("Ein Semikolon fehlt", "Am Ende dieser Anweisung fehlt ein „;“.".into())
        }
        _ => (
            "Fehler im Programm",
            "Diesen Fehler kann ich noch nicht auf Deutsch erklären. Die Meldung des Compilers \
             steht darunter."
                .into(),
        ),
    };
    let thema = thema.or_else(|| match title {
        "Ein Semikolon zu viel" | "Ein Semikolon fehlt" => Some(Thema::Semikolon),
        "Beim if fehlt das else" => {
            let kette = line
                .and_then(|l| quelle.lines().nth((l as usize).checked_sub(1)?))
                .is_some_and(|l| l.contains("else if"));
            Some(if kette { Thema::ElseIf } else { Thema::IfElse })
        }
        "Der Rückgabetyp fehlt" => Some(Thema::Funktion),
        "Hier wird kein Wert erwartet" => Some(Thema::IfElse),
        "Ganze Zahl statt Kommazahl" | "Kommazahl und ganze Zahl gemischt" => {
            Some(Thema::Kommazahl)
        }
        "Hier wird true oder false gebraucht" => Some(Thema::WahrFalsch),
        "Unbekanntes Feld" => Some(Thema::Felder),
        "Da fehlt ein mut" => Some(Thema::Mut),
        "Eine Klammer passt nicht" => Some(Thema::Klammern),
        _ => None,
    });
    Fehler::new(title, line, quelle, explanation, original).mit_thema(thema)
}

fn ganze_zahl(text: &str) -> bool {
    text.starts_with(|c: char| c.is_ascii_digit()) && text.chars().all(|c| c.is_ascii_digit())
}

/// Jede ganze Zahl im Ausdruck mit `.0`.
fn mit_punkt(ausdruck: &str) -> String {
    let mut out = String::new();
    let mut wort = String::new();
    for c in ausdruck.chars().chain(['\0']) {
        if c.is_alphanumeric() || c == '_' || c == '.' {
            wort.push(c);
            continue;
        }
        out.push_str(&wort);
        if ganze_zahl(&wort) {
            out.push_str(".0");
        }
        wort.clear();
        if c != '\0' {
            out.push(c);
        }
    }
    if out == ausdruck { format!("{ausdruck}.0") } else { out }
}

/// Ein Feld, bei dem nur Groß und klein nicht stimmt, mit seinem Vorsatz.
fn falsch_geschrieben(name: &str, system: System) -> Option<String> {
    let (vorsatz, felder): (&str, &[&str]) = match system {
        System::Lageregelung => ("s", &["winkel", "drehrate"]),
        System::Triebwerk => ("t", &["tempo", "ziel", "temperatur"]),
        _ => return None,
    };
    let klein = name.to_lowercase();
    felder.iter().find(|&&f| f == klein && f != name).map(|f| format!("{vorsatz}.{f}"))
}
