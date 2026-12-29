//! Compiler- und Laufzeitfehler, für Einsteiger auf Deutsch erklärt.
//!
//! Die Zuordnung stützt sich auf Fehlercodes und Fundstellen; der Wortlaut der
//! Meldungen ändert sich mit den Versionen von `rustc`.

use crate::{
    Abort, Missing, System, Topic, compile::TARGET, rules, source_text::SourceText,
    systems::Function,
};
use serde_json::Value;

#[derive(Clone, Debug, PartialEq)]
pub struct Problem {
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
    pub topic: Option<Topic>,
}

impl Problem {
    pub(crate) fn new(
        title: &str,
        line: Option<u32>,
        source: &str,
        explanation: impl Into<String>,
        original: impl Into<String>,
    ) -> Self {
        let source = line
            .and_then(|l| source.lines().nth((l as usize).checked_sub(1)?))
            .map(|l| l.trim_end().to_owned());
        Self {
            title: title.into(),
            line,
            source,
            explanation: explanation.into(),
            original: original.into(),
            topic: None,
        }
    }

    pub(crate) fn with_topic(mut self, topic: impl Into<Option<Topic>>) -> Self {
        self.topic = topic.into();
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
fn player_span(span: &Value) -> Option<&Value> {
    let name = text(span, "file_name");
    if PLAYER_FILES.iter().any(|d| name.ends_with(d)) {
        return Some(span);
    }
    let outer = &span["expansion"]["span"];
    if outer.is_object() { player_span(outer) } else { None }
}

/// Die Dateien aller Systeme; je Lauf liegt nur eine davon im Ordner.
const PLAYER_FILES: [&str; System::COUNT] =
    ["emergency_power.rs", "manual_control.rs", "attitude.rs", "engine.rs", "scanner.rs"];

fn primary(diagnose: &Value) -> Option<&Value> {
    list(diagnose, "spans").iter().filter(|s| s["is_primary"] == true).find_map(player_span)
}

fn span_line(span: &Value) -> Option<u32> {
    span["line_start"].as_u64().map(|l| l as u32)
}

/// Markierter Text einer Stelle (erste Zeile).
fn highlighted(span: &Value) -> String {
    let Some(line) = list(span, "text").first() else { return String::new() };
    let at = |key: &str| (line[key].as_u64().unwrap_or(1) as usize).saturating_sub(1);
    let (from, to) = (at("highlight_start"), at("highlight_end"));
    text(line, "text").chars().skip(from).take(to.saturating_sub(from)).collect()
}

/// Vorschlag des Compilers in der Spielerdatei, der `old` durch `replacement` ersetzt.
fn suggestion<'a>(diagnose: &'a Value, old: &str, replacement: &str) -> Option<&'a Value> {
    list(diagnose, "children")
        .iter()
        .flat_map(|c| list(c, "spans"))
        .filter_map(player_span)
        .find(|s| s["suggested_replacement"].as_str() == Some(replacement) && highlighted(s) == old)
}

/// Wertet die JSON-Ausgabe von `rustc` aus. Gezeigt wird der erste Fehler in
/// der Spielerdatei.
pub(crate) fn from_rustc(stderr: &str, source: &str, system: System) -> Abort {
    let problem: Vec<Value> = stderr
        .lines()
        .filter_map(|l| serde_json::from_str::<Value>(l).ok())
        .filter(|d| text(d, "level") == "error" && !text(d, "message").starts_with("aborting"))
        .collect();
    let std_missing = problem.iter().any(|d| {
        let message = text(d, "message");
        text(&d["code"], "code") == "E0463"
            && primary(d).is_none()
            && (message.contains("`std`") || message.contains("`core`"))
    });
    if std_missing {
        return Abort::MissingTool(Missing::Target, format!("rustup target add {TARGET}"));
    }
    let explained = if let Some((d, span)) = problem.iter().find_map(|d| Some((d, primary(d)?))) {
        explain(d, span, source, system)
    } else if let Some(d) =
        problem.iter().find(|d| list(d, "spans").iter().any(|s| text(s, "file_name") == "frame.rs"))
    {
        frame_problem(d, source, system)
    } else {
        let original = problem.first().map_or(stderr, |d| text(d, "message"));
        Problem::new(
            "Fehler beim Übersetzen",
            None,
            source,
            "Der Compiler konnte dein Programm nicht übersetzen. Seine Meldung steht darunter.",
            original,
        )
    };
    Abort::Problem(Box::new(explained))
}

/// Die Funktion, an der der Rahmen scheitert: Er nennt sie als
/// `program::name`.
fn exported_function(diagnose: &Value, system: System) -> &'static Function {
    let functions = system.chapter().functions;
    list(diagnose, "spans")
        .iter()
        .filter(|s| s["is_primary"] == true)
        .flat_map(|s| list(s, "text"))
        .find_map(|line| {
            let line = text(line, "text");
            functions.iter().find(|f| line.contains(&format!("program::{};", f.name)))
        })
        .unwrap_or(&functions[0])
}

/// Der Rahmen kann nur an den Funktionen des Spielers scheitern; seine Zeilen
/// sagen ihm nichts.
fn frame_problem(diagnose: &Value, source: &str, system: System) -> Problem {
    let Function { name, signature, .. } = exported_function(diagnose, system);
    let line = function_line(source, name).map(|i| i as u32 + 1);
    // Steht sie noch unter ihrem deutschen Namen da?
    let old = crate::names::functions(system)
        .iter()
        .find(|p| p.1 == *name)
        .and_then(|p| function_line(source, p.0).map(|i| (p.0, i as u32 + 1)));
    let line = line.or(old.map(|a| a.1));
    let (title, explanation) = match text(&diagnose["code"], "code") {
        "E0425" | "E0423" if old.is_some() => (
            format!("Die Funktion {name} fehlt"),
            format!(
                "An Bord sind die Namen englisch: Deine Funktion {} heißt jetzt {name}. Sie muss \
                 so beginnen: {signature}",
                old.map_or("", |a| a.0)
            ),
        ),
        "E0425" | "E0423" => (
            format!("Die Funktion {name} fehlt"),
            format!(
                "Das Schiff sucht eine Funktion mit genau dem Namen „{name}“. Sie muss so \
                 beginnen: {signature}"
            ),
        ),
        "E0603" => (
            format!("Vor {name} fehlt pub"),
            format!(
                "Ohne „pub“ (öffentlich) darf das Schiff deine Funktion nicht aufrufen. Schreibe: \
                 {signature}"
            ),
        ),
        _ => (
            format!("{name} sieht anders aus als erwartet"),
            format!(
                "Die erste Zeile deiner Funktion muss genau so lauten: {signature}. Die Namen in \
                 der Klammer, die Arten dahinter und die Art hinter dem Pfeil müssen stimmen."
            ),
        ),
    };
    let original = format!("{signature}: {}", text(diagnose, "message"));
    Problem::new(&title, line, source, explanation, original).with_topic(Topic::Function)
}

/// Die Zeile (ab 0), in der `fn name(` steht.
fn function_line(source: &str, name: &str) -> Option<usize> {
    let keyword = format!("fn {name}(");
    source.lines().position(|l| l.contains(&keyword))
}

fn explain(diagnose: &Value, span: &Value, source: &str, system: System) -> Problem {
    let code = text(&diagnose["code"], "code");
    let message = text(diagnose, "message");
    let label = text(span, "label");
    let name = highlighted(span);
    let mut line = span_line(span);
    let original = if label.is_empty() {
        format!("{code} {message}")
    } else {
        format!("{code} {message}: {label}")
    };
    let src = SourceText::new(source);
    let column = span["column_start"].as_u64().unwrap_or(1) as usize;
    let position = src.index_at(line.unwrap_or(1) as usize, column);
    let bracket = code.is_empty() && message.contains("delimiter");
    // Der Vorschlag, ein „;“ zu löschen, trifft immer.
    let extra_semicolon =
        matches!(code, "E0308" | "E0317") && suggestion(diagnose, ";", "").is_some();
    if !bracket && !extra_semicolon {
        let found = rules::Found { code, label, message, name: &name, position };
        if let Some(r) = rules::rule_for(&src, &found, system) {
            line = r.line.or(line);
            return Problem::new(&r.title, line, source, r.explanation, original)
                .with_topic(r.topic);
        }
    }

    let integer = label.contains("found integer")
        || label.contains("found `i")
        || label.contains("found `u")
        || message.contains("{integer}")
        || message.contains("`i32`");

    let mut topic = None;
    let (title, explanation): (&str, String) = match code {
        "E0308" | "E0317" if suggestion(diagnose, ";", "").is_some() => {
            line = suggestion(diagnose, ";", "").and_then(span_line);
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
                if label.contains("`bool`") {
                    "false"
                } else {
                    let function = src.function(line.unwrap_or(1) as usize);
                    rules::placeholder_value(system, function.map_or("", |f| &f.name))
                }
            ),
        ),
        "E0308" if label.contains("expected `()`") && message.contains("mismatched") => {
            let missing_return = system.chapter().functions.iter().find(|f| {
                function_line(source, f.name)
                    .and_then(|i| source.lines().nth(i))
                    .is_some_and(|l| !l.contains("->"))
            });
            if let Some(Function { signature, .. }) = missing_return {
                (
                    "Der Rückgabetyp fehlt",
                    format!(
                        "Hinter der Klammer muss stehen, was die Funktion liefert: {signature}"
                    ),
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
        "E0308" if integer && (label.contains("f64") || label.contains("floating")) => (
            "Ganze Zahl statt Kommazahl",
            format!(
                "Rust unterscheidet ganze Zahlen und Kommazahlen. Hier wird eine Kommazahl \
                 gebraucht: Schreibe {} statt {name} (mit Punkt, nicht mit Komma).",
                add_decimal_points(&name)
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
                 wie degrees > 30.0."
                    .into()
            },
        ),
        "E0308" => (
            "Die Typen passen nicht zusammen",
            "Hier steht ein Wert von anderer Art, als Rust erwartet, zum Beispiel ein Text oder \
             wahr/falsch statt einer Kommazahl (f64)."
                .into(),
        ),
        "E0277" if integer => ("Kommazahl und ganze Zahl gemischt", {
            let digits = src
                .line_range(line.unwrap_or(1) as usize)
                .map(|i| &src.tokens[i])
                .find(|s| is_integer(&s.text))
                .map_or("2", |s| s.text.as_str());
            format!(
                "Rust rechnet und vergleicht Kommazahlen nur mit Kommazahlen. Schreibe \
                     {digits}.0 statt {digits}."
            )
        }),
        "E0425" | "E0423" | "E0433" | "E0412" => {
            let sensor_lines = system == System::Attitude;
            let engine = system == System::Engine;
            let small = name.to_lowercase();
            let same_name = src
                .function(line.unwrap_or(1) as usize)
                .map(|f| src.names(f))
                .and_then(|names| names.into_iter().find(|n| n.to_lowercase() == small));
            let replacement = crate::names::english(system, &name);
            let field = |n: &str| crate::names::fields(system).iter().any(|p| p.1 == n);
            let hint = if let Some(replacement) = replacement {
                let prefix = match replacement {
                    n if !field(n) => "",
                    _ if sensor_lines => "s.",
                    _ => "e.",
                };
                topic = field(replacement).then_some(Topic::Fields);
                format!("An Bord sind die Namen englisch: Schreibe {prefix}{replacement}.")
            } else if sensor_lines && (name == "angle" || name == "turn_rate") {
                topic = Some(Topic::Fields);
                format!("Die Sensorwerte erreichst du über s: s.{name}")
            } else if engine && ["speed", "goal", "temperature"].contains(&name.as_str()) {
                topic = Some(Topic::Fields);
                format!("Die Werte des Triebwerks erreichst du über e: e.{name}")
            } else if name == "none" || name == "NONE" {
                topic = Some(Topic::Optional);
                "None schreibt man mit großem N.".into()
            } else if ["null", "nil", "nichts"].contains(&small.as_str()) {
                topic = Some(Topic::Optional);
                "Für „nichts“ gibt es in Rust None, mit großem N.".into()
            } else if name == "True" || name == "False" {
                topic = Some(Topic::Bool);
                "true und false schreibt man klein.".into()
            } else if ["an", "aus", "ja", "nein", "wahr", "falsch"].contains(&small.as_str()) {
                topic = Some(Topic::Bool);
                "Für an und aus, ja und nein kennt Rust nur die Wörter true und false.".into()
            } else if let Some(correct) = same_name {
                format!("Groß und klein zählt: Schreibe {correct}")
            } else {
                "Ist er richtig geschrieben (Groß und klein zählt)? Eigene Namen musst du vorher \
                 mit let anlegen."
                    .into()
            };
            topic = topic.or(Some(Topic::Variable));
            ("Unbekannter Name", format!("Rust kennt „{name}“ nicht. {hint}"))
        }
        "E0609" | "E0610" | "E0560" | "E0026" if german_field(&name, system).is_some() => (
            "Unbekanntes Feld",
            format!(
                "An Bord sind die Namen englisch: Schreibe {}",
                german_field(&name, system).unwrap_or_default()
            ),
        ),
        "" if message.contains("cannot find macro `melde`") => {
            ("Unbekannter Name", "melde! heißt jetzt report! (melden).".into())
        }
        "E0609" | "E0610" if miscased_field(&name, system).is_some() => (
            "Unbekanntes Feld",
            format!(
                "Groß und klein zählt: Schreibe {}",
                miscased_field(&name, system).unwrap_or_default()
            ),
        ),
        "E0609" | "E0610" if system == System::Scanner => (
            "Unbekanntes Feld",
            "Jedes Objekt hat genau zwei Werte: name und distance, etwa object.distance. Zahlen \
             selbst haben keine Felder."
                .into(),
        ),
        "E0609" | "E0610" if system == System::Engine => (
            "Unbekanntes Feld",
            "Das Triebwerk hat genau drei Werte: e.speed, e.goal und e.temperature. Zahlen selbst \
             haben keine Felder."
                .into(),
        ),
        "E0609" | "E0610" if system != System::Attitude => (
            "Unbekanntes Feld",
            "Zahlen sowie true und false haben keine Felder: Schreibe den Namen ohne Punkt \
             dahinter."
                .into(),
        ),
        "E0609" | "E0610" => (
            "Unbekanntes Feld",
            "Die Sensoren haben genau zwei Werte: s.angle und s.turn_rate. Zahlen selbst haben \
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
                .filter_map(player_span)
                .find(|s| s["suggested_replacement"] == ";")
                .and_then(span_line)
                .or(line);
            if let Some(r) = line.and_then(|l| rules::two_answers(&src, l as usize)) {
                return Problem::new(&r.title, line, source, r.explanation, original)
                    .with_topic(r.topic);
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
    let topic = topic.or_else(|| match title {
        "Ein Semikolon zu viel" | "Ein Semikolon fehlt" => Some(Topic::Semicolon),
        "Beim if fehlt das else" => {
            let has_else_if = line
                .and_then(|l| source.lines().nth((l as usize).checked_sub(1)?))
                .is_some_and(|l| l.contains("else if"));
            Some(if has_else_if { Topic::ElseIf } else { Topic::IfElse })
        }
        "Der Rückgabetyp fehlt" => Some(Topic::Function),
        "Hier wird kein Wert erwartet" => Some(Topic::IfElse),
        "Ganze Zahl statt Kommazahl" | "Kommazahl und ganze Zahl gemischt" => Some(Topic::Float),
        "Hier wird true oder false gebraucht" => Some(Topic::Bool),
        "Unbekanntes Feld" => Some(Topic::Fields),
        "Da fehlt ein mut" => Some(Topic::Mut),
        "Eine Klammer passt nicht" => Some(Topic::Brackets),
        _ => None,
    });
    Problem::new(title, line, source, explanation, original).with_topic(topic)
}

fn is_integer(text: &str) -> bool {
    text.starts_with(|c: char| c.is_ascii_digit()) && text.chars().all(|c| c.is_ascii_digit())
}

/// Jede ganze Zahl im Ausdruck mit `.0`.
fn add_decimal_points(expression: &str) -> String {
    let mut out = String::new();
    let mut word = String::new();
    for c in expression.chars().chain(['\0']) {
        if c.is_alphanumeric() || c == '_' || c == '.' {
            word.push(c);
            continue;
        }
        out.push_str(&word);
        if is_integer(&word) {
            out.push_str(".0");
        }
        word.clear();
        if c != '\0' {
            out.push(c);
        }
    }
    if out == expression { format!("{expression}.0") } else { out }
}

/// `s.winkel` und seinesgleichen.
fn german_field(name: &str, system: System) -> Option<String> {
    let small = name.to_lowercase();
    if system == System::Scanner && small == "abstand" {
        return Some("object.distance".into());
    }
    let prefix = if system == System::Engine { "e" } else { "s" };
    let fields = crate::names::fields(system);
    fields.iter().find(|p| p.0 == small).map(|p| format!("{prefix}.{}", p.1))
}

/// Ein Feld, bei dem nur Groß und klein nicht stimmt, mit seinem Vorsatz.
fn miscased_field(name: &str, system: System) -> Option<String> {
    let (prefix, fields): (&str, &[&str]) = match system {
        System::Attitude => ("s", &["angle", "turn_rate"]),
        System::Engine => ("e", &["speed", "goal", "temperature"]),
        System::Scanner => ("object", &["name", "distance"]),
        _ => return None,
    };
    let small = name.to_lowercase();
    fields.iter().find(|&&f| f == small && f != name).map(|f| format!("{prefix}.{f}"))
}
