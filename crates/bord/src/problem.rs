//! Compiler and runtime errors, explained for beginners.
//!
//! The assignment relies on error codes and locations; the wording of the
//! messages changes between versions of `rustc`. From the JSON diagnostics only
//! the first error in the player file is explained: first by the rules in
//! `rules.rs`, otherwise by error code. Errors in the frame can only come from
//! the signatures of the player's functions and are reported as such.

use crate::{
    Abort, Missing, System, Topic, compile::TARGET, rules, source_text::SourceText,
    systems::Function,
};
use lang::{Text, t};
use serde_json::Value;

/// An error to show the player.
#[derive(Clone, Debug, PartialEq)]
pub struct Problem {
    /// Short heading.
    pub title: String,
    /// Line in the player file, from 1.
    pub line: Option<u32>,
    /// That line of code.
    pub source: Option<String>,
    /// Explanation in the language that applied when it was created.
    pub explanation: String,
    /// Message of the compiler or of the program.
    pub original: String,
    /// The building block it is about.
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

/// The location in a player file, for macros also via the call site. The player's files lie
/// beside the frame; the standard library has whole paths.
fn player_span(span: &Value) -> Option<&Value> {
    let name = text(span, "file_name");
    if name.ends_with(".rs") && name != "frame.rs" && !name.contains(['/', '\\']) {
        return Some(span);
    }
    let outer = &span["expansion"]["span"];
    if outer.is_object() { player_span(outer) } else { None }
}

/// The errors of the JSON output of `rustc`.
fn errors(stderr: &str) -> Vec<Value> {
    stderr
        .lines()
        .filter_map(|l| serde_json::from_str::<Value>(l).ok())
        .filter(|d| text(d, "level") == "error" && !text(d, "message").starts_with("aborting"))
        .collect()
}

/// The first error in a player file: its name, code, label and message.
pub(crate) fn first_error(stderr: &str) -> Option<(String, String, String, String)> {
    let errors = errors(stderr);
    let (d, span) = errors.iter().find_map(|d| Some((d, primary(d)?)))?;
    let own = |v: &Value, k| text(v, k).to_string();
    Some((own(span, "file_name"), own(&d["code"], "code"), own(span, "label"), own(d, "message")))
}

/// The first error in a player file, explained with the text of that file.
pub(crate) fn from_rustc_of(stderr: &str, source: &str, file: &str, system: System) -> Abort {
    let errors = errors(stderr);
    match errors.iter().find_map(|d| Some((d, primary(d)?))) {
        Some((d, span)) if text(span, "file_name") == file => {
            Abort::Problem(Box::new(explain(d, span, source, system)))
        }
        _ => from_rustc(stderr, source, system),
    }
}

fn primary(diagnose: &Value) -> Option<&Value> {
    list(diagnose, "spans").iter().filter(|s| s["is_primary"] == true).find_map(player_span)
}

fn span_line(span: &Value) -> Option<u32> {
    span["line_start"].as_u64().map(|l| l as u32)
}

/// Highlighted text of a location (first line).
fn highlighted(span: &Value) -> String {
    let Some(line) = list(span, "text").first() else { return String::new() };
    let at = |key: &str| (line[key].as_u64().unwrap_or(1) as usize).saturating_sub(1);
    let (from, to) = (at("highlight_start"), at("highlight_end"));
    text(line, "text").chars().skip(from).take(to.saturating_sub(from)).collect()
}

/// The compiler's suggestion in the player file that replaces `old` with
/// `replacement`.
fn suggestion<'a>(diagnose: &'a Value, old: &str, replacement: &str) -> Option<&'a Value> {
    list(diagnose, "children")
        .iter()
        .flat_map(|c| list(c, "spans"))
        .filter_map(player_span)
        .find(|s| s["suggested_replacement"].as_str() == Some(replacement) && highlighted(s) == old)
}

/// Evaluates the JSON output of `rustc`. The first error in the player file is
/// shown. A missing standard library for wasm is reported as a missing tool.
pub(crate) fn from_rustc(stderr: &str, source: &str, system: System) -> Abort {
    let problem = errors(stderr);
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
            t!("Fehler beim Übersetzen", "Error while building"),
            None,
            source,
            t!(
                "Der Compiler konnte dein Programm nicht übersetzen. Seine Meldung steht darunter.",
                "The compiler could not build your program. Its message is shown below."
            ),
            original,
        )
    };
    Abort::Problem(Box::new(explained))
}

/// The function at which the frame fails: it names it as `program::name`.
fn exported_function(diagnose: &Value, system: System) -> &'static Function {
    let functions = system.chapter().functions;
    list(diagnose, "spans")
        .iter()
        .filter(|s| s["is_primary"] == true)
        .flat_map(|s| list(s, "text"))
        .find_map(|line| {
            let line = text(line, "text");
            // Chapter 7 names its method as `Array::name`.
            functions.iter().find(|f| {
                line.contains(&format!("program::{};", f.name))
                    || line.contains(&format!("Array::{};", f.name))
            })
        })
        .unwrap_or(&functions[0])
}

/// The frame can only fail at the player's functions; its own lines mean nothing
/// to the player.
fn frame_problem(diagnose: &Value, source: &str, system: System) -> Problem {
    let Function { name, signature, .. } = exported_function(diagnose, system);
    let line = function_line(source, name).map(|i| i as u32 + 1);
    // Is it still there under its German name?
    let old = crate::names::functions(system)
        .iter()
        .find(|p| p.1 == *name)
        .and_then(|p| function_line(source, p.0).map(|i| (p.0, i as u32 + 1)));
    let line = line.or(old.map(|a| a.1));
    let (title, explanation) = match text(&diagnose["code"], "code") {
        // The method of chapter 7: not inside `impl`, or without `self`.
        "E0599" if system == System::Solar && *name == "power" => (
            t!("Die Methode power fehlt", "The method power is missing").to_string(),
            t!(
                format!(
                    "power gehört in den Block impl Array {{ }} und muss so beginnen: {signature}"
                ),
                format!(
                    "power belongs inside the block impl Array {{ }} and has to start like this: \
                     {signature}"
                )
            ),
        ),
        "E0425" | "E0423" if old.is_some() => (
            t!(format!("Die Funktion {name} fehlt"), format!("The function {name} is missing")),
            t!(
                format!(
                    "An Bord sind die Namen englisch: Deine Funktion {} heißt jetzt {name}. Sie muss \
                 so beginnen: {signature}",
                    old.map_or("", |a| a.0)
                ),
                format!(
                    "Your function {} is called {name} on board. It has to start like this: {signature}",
                    old.map_or("", |a| a.0)
                )
            ),
        ),
        "E0425" | "E0423" => (
            t!(format!("Die Funktion {name} fehlt"), format!("The function {name} is missing")),
            t!(
                format!(
                    "Das Schiff sucht eine Funktion mit genau dem Namen „{name}“. Sie muss so \
                 beginnen: {signature}"
                ),
                format!(
                    "The ship looks for a function with exactly the name \"{name}\". It has to start \
            like this: {signature}"
                )
            ),
        ),
        "E0603" | "E0624" => (
            t!(format!("Vor {name} fehlt pub"), format!("pub is missing before {name}")),
            t!(
                format!(
                    "Ohne „pub“ (öffentlich) darf das Schiff deine Funktion nicht aufrufen. Schreibe: \
                 {signature}"
                ),
                format!(
                    "Without \"pub\" (public) the ship is not allowed to call your function. Write: \
            {signature}"
                )
            ),
        ),
        _ => (
            t!(
                format!("{name} sieht anders aus als erwartet"),
                format!("{name} looks different than expected")
            ),
            t!(
                format!(
                    "Die erste Zeile deiner Funktion muss genau so lauten: {signature}. Die Namen in \
                 der Klammer, die Arten dahinter und die Art hinter dem Pfeil müssen stimmen."
                ),
                format!(
                    "The first line of your function must be exactly: {signature}. The names in the \
            parentheses, their types, and the type after the arrow all have to match."
                )
            ),
        ),
    };
    let original = format!("{signature}: {}", text(diagnose, "message"));
    Problem::new(&title, line, source, explanation, original).with_topic(Topic::Function)
}

/// The line (from 0) with `fn name(`.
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
    // The suggestion to delete a ";" is always right.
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
    let (title, explanation): (Text, String) = match code {
        "E0308" | "E0317" if suggestion(diagnose, ";", "").is_some() => {
            line = suggestion(diagnose, ";", "").and_then(span_line);
            (
                Text::new("Ein Semikolon zu viel", "One semicolon too many"),
                t!("Die letzte Zeile ist die Antwort deiner Funktion. Mit „;“ am Ende wird der Wert \
                 weggeworfen und es kommt nichts zurück. Lösche das Semikolon.", "The last line is the answer of your function. With \";\" at the end, the value is \
            thrown away and nothing comes back. Delete the semicolon.")
                    .into(),
            )
        }
        "E0317" => (
            Text::new("Beim if fehlt das else", "The if is missing an else"),
            t!(format!("Wenn ein if einen Wert liefern soll, muss es auch sagen, was sonst gilt. \
                 Ergänze: else {{ {} }}",
                if label.contains("`bool`") {
                    "false"
                } else {
                    let function = src.function(line.unwrap_or(1) as usize);
                    rules::placeholder_value(system, function.map_or("", |f| &f.name))
                }), format!("If an if should give a value, it also has to say what happens otherwise. Add: else \
            {{ {} }}",
                if label.contains("`bool`") {
                    "false"
                } else {
                    let function = src.function(line.unwrap_or(1) as usize);
                    rules::placeholder_value(system, function.map_or("", |f| &f.name))
                })),
        ),
        "E0308" if label.contains("expected `()`") && message.contains("mismatched") => {
            let missing_return = system.chapter().functions.iter().find(|f| {
                function_line(source, f.name)
                    .and_then(|i| source.lines().nth(i))
                    .is_some_and(|l| !l.contains("->"))
            });
            if let Some(Function { signature, .. }) = missing_return {
                (
                    Text::new("Der Rückgabetyp fehlt", "The return type is missing"),
                    t!(format!("Hinter der Klammer muss stehen, was die Funktion liefert: {signature}"), format!("After the parentheses you have to say what the function returns: {signature}")),
                )
            } else {
                (
                    Text::new("Hier wird kein Wert erwartet", "No value is expected here"),
                    t!("An dieser Stelle darf nichts zurückkommen. Oft fehlt vor dem Wert ein \
                     „return“, oder nach einem if fehlt das else.", "Nothing may come back at this spot. Often a \"return\" is missing before the value, \
            or an if is missing its else.")
                        .into(),
                )
            }
        }
        "E0308" if integer && (label.contains("f64") || label.contains("floating")) => (
            Text::new("Ganze Zahl statt Kommazahl", "Whole number instead of a decimal"),
            t!(format!("Rust unterscheidet ganze Zahlen und Kommazahlen. Hier wird eine Kommazahl \
                 gebraucht: Schreibe {} statt {name} (mit Punkt, nicht mit Komma).",
                add_decimal_points(&name)), format!("Rust treats whole numbers and decimal numbers as different. A decimal is needed \
            here: write {} instead of {name} (with a point).",
                add_decimal_points(&name))),
        ),
        "E0308" if label.contains("expected `bool`") => (
            Text::new("Hier wird true oder false gebraucht", "true or false is needed here"),
            if name.starts_with('"') {
                t!("Ohne Anführungszeichen: true oder false. Mit Anführungszeichen ist es nur ein \
                 Text.", "No quotation marks: true or false. With quotation marks it is just text.")
                    .into()
            } else {
                t!("An dieser Stelle erwartet Rust wahr oder falsch: true, false oder einen Vergleich \
                 wie degrees > 30.0.", "Rust expects true or false here: true, false, or a comparison such as degrees > \
            30.0.")
                    .into()
            },
        ),
        "E0308" => (
            Text::new("Die Typen passen nicht zusammen", "The types do not match"),
            t!("Hier steht ein Wert von anderer Art, als Rust erwartet, zum Beispiel ein Text oder \
             wahr/falsch statt einer Kommazahl (f64).", "This value is of a different type than Rust expects, for example text or true/false \
            instead of a decimal number (f64).")
                .into(),
        ),
        "E0277" if integer => (Text::new("Kommazahl und ganze Zahl gemischt", "Decimals and whole numbers mixed"), {
            let digits = src
                .line_range(line.unwrap_or(1) as usize)
                .map(|i| &src.tokens[i])
                .find(|s| is_integer(&s.text))
                .map_or("2", |s| s.text.as_str());
            t!(format!("Rust rechnet und vergleicht Kommazahlen nur mit Kommazahlen. Schreibe \
                     {digits}.0 statt {digits}."), format!("Rust only calculates and compares decimal numbers with decimal numbers. Write \
            {digits}.0 instead of {digits}."))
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
                t!(format!("An Bord sind die Namen englisch: Schreibe {prefix}{replacement}."), format!("The names on board are different: write {prefix}{replacement}."))
            } else if sensor_lines && (name == "angle" || name == "turn_rate") {
                topic = Some(Topic::Fields);
                t!(format!("Die Sensorwerte erreichst du über s: s.{name}"), format!("You reach the sensor values through s: s.{name}"))
            } else if engine && ["speed", "goal", "temperature"].contains(&name.as_str()) {
                topic = Some(Topic::Fields);
                t!(format!("Die Werte des Triebwerks erreichst du über e: e.{name}"), format!("You reach the values of the engine through e: e.{name}"))
            } else if name == "none" || name == "NONE" {
                topic = Some(Topic::Optional);
                t!("None schreibt man mit großem N.", "None is written with a capital N.").into()
            } else if ["null", "nil", "nichts", "nothing"].contains(&small.as_str()) {
                topic = Some(Topic::Optional);
                t!("Für „nichts“ gibt es in Rust None, mit großem N.", "For \"nothing\", Rust has None, with a capital N.").into()
            } else if name == "True" || name == "False" {
                topic = Some(Topic::Bool);
                t!("true und false schreibt man klein.", "true and false are written in lowercase.").into()
            } else if ["an", "aus", "ja", "nein", "wahr", "falsch", "on", "off", "yes", "no"]
                .contains(&small.as_str()) {
                topic = Some(Topic::Bool);
                t!("Für an und aus, ja und nein kennt Rust nur die Wörter true und false.", "For on and off, yes and no, Rust only knows the words true and false.").into()
            } else if let Some(correct) = same_name {
                t!(format!("Groß und klein zählt: Schreibe {correct}"), format!("Upper and lower case matter: write {correct}"))
            } else {
                t!("Ist er richtig geschrieben (Groß und klein zählt)? Eigene Namen musst du vorher \
                 mit let anlegen.", "Is it spelled correctly (upper and lower case matter)? You have to create your own \
            names with let first.")
                    .into()
            };
            topic = topic.or(Some(Topic::Variable));
            (Text::new("Unbekannter Name", "Unknown name"), t!(format!("Rust kennt „{name}“ nicht. {hint}"), format!("Rust does not know \"{name}\". {hint}")))
        }
        "E0609" | "E0610" | "E0560" | "E0026" if german_field(&name, system).is_some() => (
            Text::new("Unbekanntes Feld", "Unknown field"),
            t!(format!("An Bord sind die Namen englisch: Schreibe {}",
                german_field(&name, system).unwrap_or_default()), format!("The names on board are different: write {}",
                german_field(&name, system).unwrap_or_default())),
        ),
        "" if message.contains("cannot find macro `melde`") => {
            (Text::new("Unbekannter Name", "Unknown name"), t!("melde! heißt jetzt report! (melden).", "melde! is now called report!.").into())
        }
        "E0609" | "E0610" if miscased_field(&name, system).is_some() => (
            Text::new("Unbekanntes Feld", "Unknown field"),
            t!(format!("Groß und klein zählt: Schreibe {}",
                miscased_field(&name, system).unwrap_or_default()), format!("Upper and lower case matter: write {}",
                miscased_field(&name, system).unwrap_or_default())),
        ),
        "E0609" | "E0610" if system == System::Scanner => (
            Text::new("Unbekanntes Feld", "Unknown field"),
            t!("Jedes Objekt hat genau zwei Werte: name und distance, etwa object.distance. Zahlen \
             selbst haben keine Felder.", "Every object has exactly two values: name and distance, such as object.distance. \
            Numbers themselves have no fields.")
                .into(),
        ),
        "E0609" | "E0610" if system == System::Defence => (
            Text::new("Unbekanntes Feld", "Unknown field"),
            t!("Ein Brocken hat position, velocity, distance, miss und time, etwa r.distance. \
             position und velocity haben x, y und z. miss ist eine Option: Die musst du erst mit \
             match öffnen.", "A rock has position, velocity, distance, miss and time, such as r.distance. \
            position and velocity have x, y and z. miss is an Option: you have to open it with \
            match first.")
                .into(),
        ),
        "E0004" => (
            Text::new("Ein Fall fehlt", "A case is missing"),
            t!("match muss alle Fälle nennen. Bei einer Option sind das Some(...) und None: \
             Ergänze None => ... mit der Antwort für die leere Schachtel.", "match has to name every case. For an Option these are Some(...) and None: add \
            None => ... with the answer for the empty box.")
                .into(),
        ),
        "E0609" | "E0610" if system == System::Engine => (
            Text::new("Unbekanntes Feld", "Unknown field"),
            t!("Das Triebwerk hat genau drei Werte: e.speed, e.goal und e.temperature. Zahlen selbst \
             haben keine Felder.", "The engine has exactly three values: e.speed, e.goal, and e.temperature. Numbers \
            themselves have no fields.")
                .into(),
        ),
        "E0609" | "E0610" if system != System::Attitude => (
            Text::new("Unbekanntes Feld", "Unknown field"),
            t!("Zahlen sowie true und false haben keine Felder: Schreibe den Namen ohne Punkt \
             dahinter.", "Numbers and true and false have no fields: write the name without a dot after it.")
                .into(),
        ),
        "E0609" | "E0610" => (
            Text::new("Unbekanntes Feld", "Unknown field"),
            t!("Die Sensoren haben genau zwei Werte: s.angle und s.turn_rate. Zahlen selbst haben \
             keine Felder.", "The sensors have exactly two values: s.angle and s.turn_rate. Numbers themselves \
            have no fields.")
                .into(),
        ),
        "E0384" => (
            Text::new("Da fehlt ein mut", "A mut is missing"),
            t!("Ein Wert mit let bleibt fest. Willst du ihn später ändern, schreibe beim Anlegen \
             „let mut“.", "A value made with let stays fixed. If you want to change it later, write \"let \
            mut\" when you create it.")
                .into(),
        ),
        "unsafe_code" => {
            (Text::new("unsafe ist an Bord verboten", "unsafe is not allowed on board"), t!("Dein Programm kommt ganz ohne unsafe aus.", "Your program does not need unsafe at all.").into())
        }
        "" if message.contains("delimiter") => (
            Text::new("Eine Klammer passt nicht", "A bracket does not match"),
            t!("Zu jeder öffnenden Klammer { ( [ gehört genau eine schließende } ) ]. Hier fehlt \
             eine oder es ist eine zu viel. Zähle von der markierten Zeile aus nach.", "Every opening bracket { ( [ needs exactly one closing } ) ]. Here one is missing or \
            there is one too many. Count from the marked line.")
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
            (Text::new("Ein Semikolon fehlt", "A semicolon is missing"), t!("Am Ende dieser Anweisung fehlt ein „;“.", "A \";\" is missing at the end of this statement.").into())
        }
        _ => (
            Text::new("Fehler im Programm", "Error in the program"),
            t!("Diesen Fehler kann ich noch nicht auf Deutsch erklären. Die Meldung des Compilers \
             steht darunter.", "I cannot explain this error yet. The compiler's message is shown below.")
                .into(),
        ),
    };
    let topic = topic.or_else(|| match title.de {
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
        "Ein Fall fehlt" => Some(Topic::Match),
        "Da fehlt ein mut" => Some(Topic::Mut),
        "Eine Klammer passt nicht" => Some(Topic::Brackets),
        _ => None,
    });
    Problem::new(title.get(), line, source, explanation, original).with_topic(topic)
}

fn is_integer(text: &str) -> bool {
    text.starts_with(|c: char| c.is_ascii_digit()) && text.chars().all(|c| c.is_ascii_digit())
}

/// Every whole number in the expression with `.0`.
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

/// `s.winkel` and the like.
fn german_field(name: &str, system: System) -> Option<String> {
    let small = name.to_lowercase();
    if system == System::Scanner && small == "abstand" {
        return Some("object.distance".into());
    }
    let prefix = if system == System::Engine { "e" } else { "s" };
    let fields = crate::names::fields(system);
    fields.iter().find(|p| p.0 == small).map(|p| format!("{prefix}.{}", p.1))
}

/// A field where only upper and lower case are wrong, with its prefix.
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
