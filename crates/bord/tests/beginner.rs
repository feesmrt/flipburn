//! Eingaben, wie sie Einsteiger tippen: Jede bekommt eine zutreffende
//! Erklärung, und der genannte Rat übersetzt. Jeweils mit echtem `rustc`.

mod common;

use bord::{Abort, Problem, System, Topic, compile_for};
use common::with_body_of;

/// Was der Compiler zu diesem Rumpf sagt; `None`: Er übersetzt.
fn try_it(system: System, name: &str, body: &str) -> Option<Problem> {
    let source = with_body_of(system.chapter().template.get(), name, body);
    match compile_for(system, &source) {
        Ok(_) => None,
        Err(Abort::Problem(f)) => Some(*f),
        Err(e) => panic!("{e:?}"),
    }
}

struct Case {
    system: System,
    name: &'static str,
    body: &'static str,
    title: &'static str,
    topic: Topic,
    /// Muss so in der Erklärung stehen.
    names_it: &'static str,
    /// Der Rumpf, nach dem Rat verbessert.
    fixed: &'static str,
}

#[allow(clippy::too_many_arguments)]
const fn f(
    system: System,
    name: &'static str,
    body: &'static str,
    title: &'static str,
    topic: Topic,
    names_it: &'static str,
    fixed: &'static str,
) -> Case {
    Case { system, name, body, title, topic, names_it, fixed }
}

use System::{Attitude as L, EmergencyPower as N, Engine as T, ManualControl as H, Scanner as S};
use Topic as Th;

const WHOLE: &str = "Ganze Zahl statt Kommazahl";
const MIXED: &str = "Kommazahl und ganze Zahl gemischt";
const NAME: &str = "Unbekannter Name";
const EXTRA_SEMI: &str = "Ein Semikolon zu viel";
const BOOL: &str = "Hier wird true oder false gebraucht";
const NO_EQUALS: &str = "Die Antwort braucht kein =";
const TWO: &str = "Zwei Antworten untereinander";
const DIVIDE: &str = "Zum Teilen nimmt man /";
const WITHOUT_ELSE: &str = "Beim if fehlt das else";
const SEVERAL_IF: &str = "Die if gehören zusammen";
const COMPARE: &str = "Zum Vergleichen braucht es ==";
const REPORT: &str = "Nachrichten schreibt man mit report!";

const TURN_AND: &str = "if left && !right { 1.0 } else { 0.0 }";
const WARNS: &str = "if hours < 2.0 { true } else { false }";

const CASES: &[Case] = &[
    f(N, "main_switch", "True", NAME, Th::Bool, "klein", "true"),
    f(N, "main_switch", "true;", EXTRA_SEMI, Th::Semicolon, "Lösche", "true"),
    f(N, "main_switch", "an", NAME, Th::Bool, "true", "true"),
    f(N, "main_switch", "1", BOOL, Th::Bool, "true", "true"),
    f(N, "main_switch", "\"true\"", BOOL, Th::Bool, "Anführungszeichen", "true"),
    f(N, "main_switch", "false = true", NO_EQUALS, Th::ReturnValue, "true", "true"),
    f(N, "main_switch", "main_switch = true", NO_EQUALS, Th::ReturnValue, "true", "true"),
    f(N, "main_switch", "false\n    true", TWO, Th::ReturnValue, "eine", "true"),
    f(N, "main_switch", "", "Die Funktion ist leer", Th::ReturnValue, "false", "false"),
    f(N, "time_left", "charge : consumption", DIVIDE, Th::Arithmetic, "/", "charge / consumption"),
    f(
        N,
        "time_left",
        "charge/consumption;",
        EXTRA_SEMI,
        Th::Semicolon,
        "Lösche",
        "charge/consumption",
    ),
    f(N, "time_left", "Charge / Consumption", NAME, Th::Variable, "charge", "charge / consumption"),
    f(N, "time_left", "12 / 3", WHOLE, Th::Float, "12.0 / 3.0", "12.0 / 3.0"),
    f(N, "time_left", "charge ÷ consumption", DIVIDE, Th::Arithmetic, "/", "charge / consumption"),
    f(
        N,
        "time_left",
        "time_left = charge / consumption",
        NO_EQUALS,
        Th::ReturnValue,
        "charge / consumption",
        "charge / consumption",
    ),
    f(
        N,
        "time_left",
        "let h = charge / consumption;",
        "Die letzte Zeile fehlt",
        Th::ReturnValue,
        "h",
        "let h = charge / consumption;\n    h",
    ),
    f(
        N,
        "time_left",
        "let h = charge / consumption\n    h",
        "Ein Semikolon fehlt",
        Th::Semicolon,
        ";",
        "let h = charge / consumption;\n    h",
    ),
    f(
        N,
        "time_left",
        "charge / consumption\n    0.0",
        TWO,
        Th::ReturnValue,
        "eine",
        "charge / consumption",
    ),
    f(N, "warning", "hours < 2", WHOLE, Th::Float, "2.0", "hours < 2.0"),
    f(N, "warning", "hours < 2,0", "Komma statt Punkt", Th::Float, "2.0", "hours < 2.0"),
    f(N, "warning", "if hours < 2.0 { true }", WITHOUT_ELSE, Th::IfElse, "else { false }", WARNS),
    f(
        N,
        "warning",
        "if hours < 2.0 then true else false",
        "In Rust gibt es kein then",
        Th::IfElse,
        "{ }",
        WARNS,
    ),
    f(
        N,
        "warning",
        "if hours < 2.0 { true; } else { false; }",
        EXTRA_SEMI,
        Th::Semicolon,
        "Lösche",
        WARNS,
    ),
    f(
        N,
        "warning",
        "if hours < 2.0 \n true\n else\n false",
        "Um die Werte gehören { }",
        Th::IfElse,
        "{ }",
        WARNS,
    ),
    f(
        N,
        "warning",
        "hours =< 2.0",
        "Die Zeichen sind vertauscht",
        Th::Comparison,
        "<=",
        "hours <= 2.0",
    ),
    f(
        N,
        "warning",
        "if hours < 2.0 { println(\"Warnung\") }\n false",
        REPORT,
        Th::Report,
        "report!",
        "if hours < 2.0 { report!(\"Warnung\") }\n false",
    ),
    f(
        H,
        "turn",
        "if left = true { 1.0 } else { 0.0 }",
        COMPARE,
        Th::Comparison,
        "==",
        "if left == true { 1.0 } else { 0.0 }",
    ),
    f(
        H,
        "turn",
        "if left { 1.0 }\n    if right { -1.0 }\n    0.0",
        SEVERAL_IF,
        Th::ElseIf,
        "else if",
        "if left { 1.0 }\n    else if right { -1.0 }\n    else { 0.0 }",
    ),
    f(
        H,
        "turn",
        "if left { 1 } else if right { -1 } else { 0 }",
        WHOLE,
        Th::Float,
        "1.0",
        "if left { 1.0 } else if right { -1.0 } else { 0.0 }",
    ),
    f(
        H,
        "turn",
        "if left and not right { 1.0 } else { 0.0 }",
        "„and“ heißt in Rust &&",
        Th::AndOr,
        "&&",
        TURN_AND,
    ),
    f(
        H,
        "turn",
        "if left { 1.0 } elif right { -1.0 } else { 0.0 }",
        "„elif“ heißt in Rust else if",
        Th::ElseIf,
        "else if",
        "if left { 1.0 } else if right { -1.0 } else { 0.0 }",
    ),
    f(
        H,
        "turn",
        "if left { 1.0 } else if right { -1.0 }",
        WITHOUT_ELSE,
        Th::ElseIf,
        "else { 0.0 }",
        "if left { 1.0 } else if right { -1.0 } else { 0.0 }",
    ),
    f(
        H,
        "turn",
        "left - right",
        "Mit true und false rechnet man nicht",
        Th::IfElse,
        "if",
        "if left { 1.0 } else { 0.0 }",
    ),
    f(
        H,
        "turn",
        "if Left { 1.0 } else { 0.0 }",
        NAME,
        Th::Variable,
        "left",
        "if left { 1.0 } else { 0.0 }",
    ),
    f(
        H,
        "turn",
        "if left { 1.0 else { 0.0 }",
        "Eine Klammer passt nicht",
        Th::Brackets,
        "}",
        "if left { 1.0 } else { 0.0 }",
    ),
    f(H, "hold", "turn_rate * -1", MIXED, Th::Float, "1.0", "turn_rate * -1.0"),
    f(
        H,
        "hold",
        "if turn_rate > 0 { -1.0 } else { 1.0 }",
        WHOLE,
        Th::Float,
        "0.0",
        "if turn_rate > 0.0 { -1.0 } else { 1.0 }",
    ),
    f(
        H,
        "throttle",
        "if 0.0 < lever < 1.0 { lever } else { 0.0 }",
        "Nur ein Vergleich auf einmal",
        Th::AndOr,
        "&&",
        "if 0.0 < lever && lever < 1.0 { lever } else { 0.0 }",
    ),
    f(
        H,
        "throttle",
        "if lever < 0.0 { lever = 0.0 }\n    lever",
        "lever lässt sich nicht ändern",
        Th::Mut,
        "let mut x = lever;",
        "let mut x = lever;\n    if x < 0.0 { x = 0.0 }\n    x",
    ),
    f(
        H,
        "throttle",
        "if lever < 0.0 { 0.0 }\n    if lever > 1.0 { 1.0 }\n    lever",
        SEVERAL_IF,
        Th::ElseIf,
        "else if",
        "if lever < 0.0 { 0.0 }\n    else if lever > 1.0 { 1.0 }\n    else { lever }",
    ),
    f(
        H,
        "throttle",
        "min(max(lever, 0.0), 1.0)",
        "min steht hinter der Zahl",
        Th::Arithmetic,
        "price.min(9.0)",
        "lever.min(9.0)",
    ),
    f(L, "align", "angle", NAME, Th::Fields, "s.angle", "s.angle"),
    f(L, "align", "1", WHOLE, Th::Float, "1.0", "1.0"),
    f(
        L,
        "align",
        "if s.angle > 0 { 1.0 } else { -1.0 }",
        WHOLE,
        Th::Float,
        "0.0",
        "if s.angle > 0.0 { 1.0 } else { -1.0 }",
    ),
    f(L, "align", "s.Winkel * 0.1", "Unbekanntes Feld", Th::Fields, "s.angle", "s.angle * 0.1"),
    f(L, "align", "s.angle / 10", MIXED, Th::Float, "10.0", "s.angle / 10.0"),
    f(
        L,
        "align",
        "melde(\"hi\");\n    0.0",
        REPORT,
        Th::Report,
        "report!",
        "report!(\"hi\");\n    0.0",
    ),
    f(
        L,
        "align",
        "force = s.angle * 0.1;\n    force",
        "Beim neuen Namen fehlt let",
        Th::Variable,
        "let force = s.angle * 0.1;",
        "let force = s.angle * 0.1;\n    force",
    ),
    f(
        L,
        "align",
        "let force = 0.0;\n    force = s.angle;\n    force",
        "Da fehlt ein mut",
        Th::Mut,
        "let mut",
        "let mut force = 0.0;\n    force = s.angle;\n    force",
    ),
    f(
        T,
        "thrust",
        "if tempo < ziel { 1.0 } else { 0.0 }",
        NAME,
        Th::Fields,
        "e.speed",
        "if e.speed < e.goal { 1.0 } else { 0.0 }",
    ),
    f(
        T,
        "thrust",
        "if e.speed < e.goal { 1.0 }",
        WITHOUT_ELSE,
        Th::IfElse,
        "else { 0.0 }",
        "if e.speed < e.goal { 1.0 } else { 0.0 }",
    ),
    f(
        T,
        "thrust",
        "while e.speed < e.goal { 1.0 }\n    0.0",
        "Eine Schleife passt hier nicht",
        Th::IfElse,
        "if",
        "if e.speed < e.goal { 1.0 } else { 0.0 }",
    ),
    f(
        T,
        "thrust",
        "if e.speed < e.goal und e.temperature < 900.0 { 1.0 } else { 0.0 }",
        "„und“ heißt in Rust &&",
        Th::AndOr,
        "&&",
        "if e.speed < e.goal && e.temperature < 900.0 { 1.0 } else { 0.0 }",
    ),
    f(
        T,
        "thrust",
        "if e.speed < e.goal & e.temperature < 900.0 { 1.0 } else { 0.0 }",
        "Hier braucht es &&",
        Th::AndOr,
        "&&",
        "if e.speed < e.goal && e.temperature < 900.0 { 1.0 } else { 0.0 }",
    ),
    f(
        T,
        "thrust",
        "if e.temperature < 900 { 1.0 } else { 0.5 }",
        WHOLE,
        Th::Float,
        "900.0",
        "if e.temperature < 900.0 { 1.0 } else { 0.5 }",
    ),
    // Weitere Schreibweisen derselben Fehler.
    f(
        N,
        "warning",
        "if hours < 2.0: true\n    else: false",
        "Um die Werte gehören { }",
        Th::IfElse,
        "{ }",
        WARNS,
    ),
    f(
        N,
        "warning",
        "hours < 2.0 ? true : false",
        "Dafür nimmt man if und else",
        Th::IfElse,
        "else",
        WARNS,
    ),
    f(
        H,
        "turn",
        "if left or right { 1.0 } else { 0.0 }",
        "„or“ heißt in Rust ||",
        Th::AndOr,
        "||",
        "if left || right { 1.0 } else { 0.0 }",
    ),
    f(
        H,
        "turn",
        "if left oder right { 1.0 } else { 0.0 }",
        "„oder“ heißt in Rust ||",
        Th::AndOr,
        "||",
        "if left || right { 1.0 } else { 0.0 }",
    ),
    f(
        H,
        "turn",
        "if not left { 1.0 } else { 0.0 }",
        "„not“ heißt in Rust !",
        Th::AndOr,
        "!",
        "if !left { 1.0 } else { 0.0 }",
    ),
    f(
        N,
        "warning",
        "hours => 2.0",
        "Die Zeichen sind vertauscht",
        Th::Comparison,
        ">=",
        "hours >= 2.0",
    ),
    f(
        N,
        "time_left",
        "// teilen: 2,0 und then\n    charge : consumption // a and b",
        DIVIDE,
        Th::Arithmetic,
        "/",
        "charge / consumption",
    ),
    f(L, "align", "report!(\"and 2,0 ÷ then =< elif\");\n    1", WHOLE, Th::Float, "1.0", "1.0"),
];

/// Ein Rumpf mit Zähler und Schleife.
macro_rules! counts {
    ($start:literal, $step_of:literal) => {
        concat!($start, "\n for object in objects {\n ", $step_of, "\n }\n counter")
    };
}

const COUNTS: &str = counts!("let mut counter = 0;", "if object.distance < 1.0 { counter += 1; }");
const NEAREST: &str = "let mut closest = None;\n for object in objects {\n closest = \
                         Some(object);\n }\n closest";
const WHOLE_NUMBERS: &str = "Anzahlen sind ganze Zahlen";
const LENGTH: &str = "Die Länge heißt len()";
const SOME: &str = "Da fehlt Some";

/// Die typischen Fehler im Scanner: Listen, Schleifen, Option.
const SCANNER: &[Case] = &[
    f(
        S,
        "nearby",
        counts!("let counter = 0;", "if object.distance < 1.0 { counter += 1; }"),
        "Da fehlt ein mut",
        Th::Mut,
        "let mut",
        COUNTS,
    ),
    f(
        S,
        "nearby",
        counts!("let mut counter = 0;", "if object < 1.0 { counter += 1; }"),
        "Welchen Wert des Objekts?",
        Th::Fields,
        "object.distance",
        COUNTS,
    ),
    f(
        S,
        "nearby",
        counts!("let mut counter = 0;", "if distance < 1.0 { counter += 1; }"),
        "distance gehört zu einem Objekt",
        Th::Fields,
        "object.distance",
        COUNTS,
    ),
    f(
        S,
        "nearby",
        counts!("let mut counter = 0.0;", "if object.distance < 1.0 { counter += 1.0; }"),
        WHOLE_NUMBERS,
        Th::Variable,
        "let mut counter = 0;",
        COUNTS,
    ),
    f(
        S,
        "nearby",
        counts!("let mut counter = 0.0;", "if object.distance < 1.0 { counter += 1; }"),
        WHOLE_NUMBERS,
        Th::Variable,
        "let mut counter = 0;",
        COUNTS,
    ),
    f(
        S,
        "nearby",
        counts!("let mut counter = 0;", "if object.distance < 1.0 { counter += 1.0; }"),
        WHOLE_NUMBERS,
        Th::Variable,
        "Schreibe 1 statt 1.0",
        COUNTS,
    ),
    f(
        S,
        "nearby",
        counts!("let mut counter = 0;", "if object.distance < 1.0 { counter = counter + 1.0; }"),
        WHOLE_NUMBERS,
        Th::Variable,
        "Schreibe 1 statt 1.0",
        COUNTS,
    ),
    f(
        S,
        "nearby",
        counts!("let mut counter = 0;", "if object.distance < 1 { counter += 1; }"),
        WHOLE,
        Th::Float,
        "1.0",
        COUNTS,
    ),
    f(
        S,
        "nearby",
        counts!("let mut counter = 0;", "if object.distance < 1.0 { counter++; }"),
        "In Rust gibt es kein ++",
        Th::Arithmetic,
        "counter += 1;",
        COUNTS,
    ),
    f(
        S,
        "nearby",
        counts!("let mut counter = 0;", "if object.distance < 1.0 { counter + 1 }"),
        "In der Schleife geht der Wert verloren",
        Th::Loops,
        "counter += 1;",
        COUNTS,
    ),
    f(
        S,
        "nearby",
        "let mut counter = 0;\n for object in objects {\n counter += 1;\n }",
        "Nach der Schleife fehlt die Antwort",
        Th::ReturnValue,
        "counter",
        COUNTS,
    ),
    f(S, "nearby", "0.0", WHOLE_NUMBERS, Th::Variable, "Schreibe 0 statt 0.0", "0"),
    f(S, "nearby", "", "Die Funktion ist leer", Th::ReturnValue, "Schreibe zum Beispiel 0 ", "0"),
    f(S, "nearest", "", "Die Funktion ist leer", Th::ReturnValue, "None", "None"),
    f(
        S,
        "nearby",
        "if true { 1 }",
        WITHOUT_ELSE,
        Th::IfElse,
        "else { 0 }",
        "if true { 1 } else { 0 }",
    ),
    f(S, "count", "objects.length", LENGTH, Th::List, "len", "objects.len()"),
    f(S, "count", "objects.length()", LENGTH, Th::List, "len", "objects.len()"),
    f(S, "count", "len(objects)", LENGTH, Th::List, "len", "objects.len()"),
    f(S, "count", "objects.len", "Hier fehlen die ( )", Th::List, "len()", "objects.len()"),
    f(S, "count", "objects", "Gefragt ist eine Zahl", Th::List, "Anzahl", "objects.len()"),
    f(
        S,
        "nearest",
        "let mut closest = None;\n for object in objects {\n closest = object;\n }\n closest",
        SOME,
        Th::Optional,
        "Some(object)",
        NEAREST,
    ),
    f(S, "nearest", "objects[0]", SOME, Th::Optional, "Some(&objects[0])", "Some(&objects[0])"),
    f(S, "nearest", "&objects[0]", SOME, Th::Optional, "Some(&objects[0])", NEAREST),
    f(S, "nearest", "Some(objects[0])", "Da fehlt ein &", Th::List, "&objects[0]", NEAREST),
    f(S, "nearest", "Some(0)", "Some braucht ein Objekt", Th::Optional, "Some", NEAREST),
    f(S, "nearest", "none", NAME, Th::Optional, "großem N", "None"),
    f(S, "nearest", "null", NAME, Th::Optional, "None", "None"),
    f(
        S,
        "nearest",
        "let closest: Option<&Object> = None;\n if closest.distance < 1.0 { closest } else { None }",
        "Vielleicht ist da nichts",
        Th::Optional,
        "if let Some",
        "None",
    ),
    f(S, "nearby", "objects.distance", "Die Liste selbst hat das nicht", Th::Loops, "for", COUNTS),
    f(
        S,
        "nearby",
        "let mut counter = 0;\n for object in objects.len() {\n counter += 1;\n }\n counter",
        "for braucht eine Liste",
        Th::Loops,
        "for object in objects",
        COUNTS,
    ),
    f(
        S,
        "nearby",
        counts!("let mut counter = 0;", "if object.Abstand < 1.0 { counter += 1; }"),
        "Unbekanntes Feld",
        Th::Fields,
        "object.distance",
        COUNTS,
    ),
    f(
        S,
        "nearby",
        counts!("let mut counter = 0;", "if object.name == Mond { counter += 1; }"),
        "Namen sind Text",
        Th::Comparison,
        "\"Mond\"",
        COUNTS,
    ),
];

#[test]
fn mistakes_with_lists_are_explained() {
    load_program(SCANNER);
}

/// Übersetzen, obwohl sie anders aussehen als gelehrt.
const CORRECT: &[(System, &str, &str)] = &[
    (N, "main_switch", "return true"),
    (N, "time_left", "12.0 / 3.0"),
    (N, "warning", "if (hours < 2.0) { true } else { false }"),
    (N, "warning", "if hours < 2.0 { return true; }\n false"),
    (H, "turn", "if left == true { 1.0 } else if right == true { -1.0 } else { 0.0 }"),
    (H, "turn", "if left & !right { 1.0 } else { 0.0 }"),
    (H, "hold", "- turn_rate"),
    (H, "hold", "turn_rate - turn_rate"),
    (
        H,
        "throttle",
        "let mut x = lever;\n    if x < 0.0 { x = 0.0; }\n    if x > 1.0 { x = 1.0; }\n    x",
    ),
    (H, "throttle", "f64::max(lever, 0.0)"),
];

/// Nur Zeichen, die die Schrift im Spiel sicher kennt.
fn readable_text(text: &str) -> bool {
    text.chars().all(|c| c.is_ascii() || "äöüÄÖÜß°×·„“".contains(c))
}

#[test]
fn beginner_mistakes_are_explained() {
    load_program(CASES);
}

fn load_program(cases: &[Case]) {
    let mut wrong = Vec::new();
    for case in cases {
        let context = format!("{} {:?}", case.name, case.body);
        let Some(e) = try_it(case.system, case.name, case.body) else {
            wrong.push(format!("{context}: übersetzt"));
            continue;
        };
        if (e.title.as_str(), e.topic) != (case.title, Some(case.topic)) {
            wrong.push(format!("{context}: {} {:?} ({})", e.title, e.topic, e.original));
        } else if !e.explanation.contains(case.names_it) {
            wrong.push(format!("{context}: ohne {}: {}", case.names_it, e.explanation));
        }
        // Das ÷ aus der Eingabe darf im Titel und Rat nicht vorkommen.
        if !readable_text(&e.title) || !readable_text(&e.explanation) {
            wrong.push(format!("{context}: Zeichen in {} {}", e.title, e.explanation));
        }
        if let Some(e) = try_it(case.system, case.name, case.fixed) {
            wrong.push(format!("{context}: Rat übersetzt nicht: {} {}", e.title, e.original));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn unusual_but_right_code_compiles() {
    for &(system, name, body) in CORRECT {
        let e = try_it(system, name, body);
        assert!(e.is_none(), "{name} {body:?}: {e:#?}");
    }
}

#[test]
fn rules_do_not_take_over_other_errors() {
    for (name, body, title) in [
        // Kommas eines Aufrufs sind keine Dezimalkommas.
        ("time_left", "let a = f64::max(1,5)\n    a", "Ein Semikolon fehlt"),
        ("time_left", "f64::max(1.0, 2)", WHOLE),
        // Ein Wert mit let wird nicht zur Antwort erklärt.
        ("time_left", "let a = 1.0\n    let b = a;\n    b", "Ein Semikolon fehlt"),
        ("time_left", "charge.wurzel()", "Fehler im Programm"),
    ] {
        let e = try_it(N, name, body).unwrap();
        assert_eq!(e.title, title, "{body:?}: {e:#?}");
    }
}

/// Alle Fälle noch einmal auf Englisch: derselbe Baustein, ein anderer Titel
/// und keine deutschen Reste. Der Rat im Code ist in beiden Sprachen gleich.
#[test]
fn beginner_mistakes_are_explained_in_english() {
    lang::with(lang::Lang::English, || {
        let mut wrong = Vec::new();
        for case in CASES.iter().chain(SCANNER) {
            let context = format!("{} {:?}", case.name, case.body);
            let e = try_it(case.system, case.name, case.body).expect(&context);
            if e.topic != Some(case.topic) || e.title == case.title {
                wrong.push(format!("{context}: {} {:?}", e.title, e.topic));
            }
            // Was in Anführungszeichen steht, stammt vom Spieler.
            let unquoted: String =
                e.explanation.split('"').step_by(2).collect::<Vec<_>>().join(" ");
            // Auch die Wörter aus seinem Code dürfen genannt werden.
            let own: Vec<&str> = case.body.split_whitespace().collect();
            for text in [&e.title, &unquoted] {
                let rest: Vec<&str> = text
                    .split_whitespace()
                    .filter(|w| !own.contains(&w.trim_end_matches('.')))
                    .collect();
                let rest = rest.join(" ").replace("\"und\"", "").replace("\"oder\"", "");
                if let Some(word) = common::german_leftover(&rest) {
                    wrong.push(format!("{context}: {word}: {} / {}", e.title, e.explanation));
                }
                if !text.chars().all(|c| c.is_ascii() || "°×·÷".contains(c)) {
                    wrong.push(format!("{context}: Zeichen in {text}"));
                }
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    });
}
