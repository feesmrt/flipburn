//! Typische Einsteigerfehler, an Fehlercode und Quelltext erkannt, wo die
//! Meldung von `rustc` in die Irre führt oder nichts erklärt.

use crate::{
    System, Topic,
    source_text::{Function, Kind, SourceText, Token},
};

/// Was `rustc` gemeldet hat.
pub(crate) struct Found<'a> {
    pub code: &'a str,
    pub label: &'a str,
    pub message: &'a str,
    /// Der markierte Text.
    pub name: &'a str,
    /// Stück an der markierten Stelle.
    pub position: usize,
}

pub(crate) struct Rule {
    pub title: String,
    pub explanation: String,
    pub topic: Topic,
    /// Falls eine andere Zeile gemeint ist als die von `rustc`.
    pub line: Option<u32>,
}

fn rule(title: impl Into<String>, topic: Topic, explanation: impl Into<String>) -> Rule {
    Rule { title: title.into(), explanation: explanation.into(), topic, line: None }
}

const NON_VALUE_KEYWORDS: [&str; 6] = ["if", "else", "let", "mut", "return", "while"];

/// Kann am Ende eines Werts stehen.
fn ends_value(s: &Token) -> bool {
    match s.kind {
        Kind::Number | Kind::Literal => true,
        Kind::Word => !NON_VALUE_KEYWORDS.contains(&s.text.as_str()),
        Kind::Symbol => s.text == ")",
    }
}

/// Kann einen neuen Wert beginnen.
fn starts_value(s: &Token) -> bool {
    s.kind != Kind::Symbol
}

struct RuleContext<'a> {
    src: &'a SourceText,
    found: &'a Found<'a>,
    function: &'a Function,
    /// Zeile der Meldung.
    line: usize,
}

impl<'a> RuleContext<'a> {
    fn s(&self, i: usize) -> Option<&'a Token> {
        self.src.tokens.get(i)
    }

    fn is(&self, i: usize, text: &str) -> bool {
        self.s(i).is_some_and(|s| s.is(text))
    }

    fn prev(&self, i: usize) -> Option<&'a Token> {
        self.s(i.checked_sub(1)?)
    }

    fn current_line(&self) -> std::ops::Range<usize> {
        self.src.line_range(self.line)
    }

    fn body(&self) -> std::ops::Range<usize> {
        self.function.open + 1..self.function.close
    }

    /// `rustc` hat den Code nicht einmal lesen können.
    fn is_syntax_error(&self) -> bool {
        self.found.code.is_empty()
    }

    fn has_code(&self, codes: &[&str]) -> bool {
        codes.contains(&self.found.code)
    }
}

/// Die erste passende Regel.
pub(crate) fn rule_for(src: &SourceText, found: &Found, system: System) -> Option<Rule> {
    let line = src.tokens.get(found.position).or(src.tokens.last())?.line;
    let function = src.function(line)?;
    let l = &RuleContext { src, found, function, line };
    let in_scanner = system == System::Scanner;
    if let Some(r) = in_scanner.then(|| scanner(l)).flatten() {
        return Some(r);
    }
    let rules: [fn(&RuleContext) -> Option<Rule>; 15] = [
        increment,
        decimal_comma,
        unicode_operators,
        question_mark,
        colon,
        foreign_words,
        reversed_operator,
        single_operator,
        chained_comparison,
        missing_braces,
        bad_call,
        assignment,
        value_from_loop,
        if_with_value,
        arithmetic_with_bool,
    ];
    rules.iter().find_map(|r| r(l)).or_else(|| empty_body(l, system)).or_else(|| missing_tail(l))
}

/// `counter++` aus anderen Sprachen.
fn increment(l: &RuleContext) -> Option<Rule> {
    let i = l.current_line().find(|&i| l.is(i, "+") && l.is(i + 1, "+"))?;
    let name = l.prev(i).filter(|s| s.kind == Kind::Word)?;
    l.is_syntax_error().then(|| {
        rule(
            "In Rust gibt es kein ++",
            Topic::Arithmetic,
            format!("Eins dazuzählen schreibt man so: {} += 1;", name.text),
        )
    })
}

/// Anfängerfehler mit Liste, Schleife und Option. Ganze Zahlen sind hier
/// richtig: Nie raten die Regeln zu „0.0“, wo gezählt wird.
fn scanner(l: &RuleContext) -> Option<Rule> {
    let Found { code, label, message, name, .. } = *l.found;
    let text = format!("{message} {label}");
    let has = |s: &str| text.contains(s);
    // Der Name hinter `for`, sonst der übliche.
    let item = l
        .body()
        .find(|&i| l.is(i, "for"))
        .and_then(|i| l.s(i + 1))
        .map_or("object", |s| s.text.as_str());
    let unknown = matches!(code, "E0423" | "E0425");
    let no_field = matches!(code, "E0599" | "E0609" | "E0610" | "E0615");

    if has("`length`") || code == "E0425" && name == "len" {
        return Some(rule(
            "Die Länge heißt len()",
            Topic::List,
            "Wie lang eine Liste ist, fragt man sie selbst mit len, mit Punkt davor und ( ) \
             dahinter: list.len()",
        ));
    }
    if code == "E0615" {
        return Some(rule(
            "Hier fehlen die ( )",
            Topic::List,
            format!("{name} ist eine Frage an die Liste, dahinter gehören Klammern: list.{name}()"),
        ));
    }
    if unknown && matches!(name, "distance" | "name") {
        return Some(rule(
            format!("{name} gehört zu einem Objekt"),
            Topic::Fields,
            format!("Sag dazu, von welchem Objekt: {item}.{name}"),
        ));
    }
    if unknown && l.current_line().any(|i| l.is(i, "for")) {
        return Some(rule(
            "So geht for",
            Topic::Loops,
            "Nach for kommt ein neuer Name für den einzelnen Eintrag, nach in die Liste: for \
             object in objects { }",
        ));
    }
    if unknown
        && name.starts_with(char::is_uppercase)
        && !matches!(name, "Null" | "None" | "True" | "False")
        && l.current_line().any(|i| l.is(i, "name"))
    {
        return Some(rule(
            "Namen sind Text",
            Topic::Comparison,
            format!("Text steht in Anführungszeichen: \"{name}\""),
        ));
    }
    if no_field && has("Option<") {
        return Some(rule(
            "Vielleicht ist da nichts",
            Topic::Optional,
            "Das ist eine Option: Some mit Inhalt oder None. An den Inhalt kommst du erst, wenn \
             du gefragt hast, etwa mit if let Some(b) = closest { b.distance }. Oder du merkst dir \
             den Abstand in einem eigenen let mut.",
        ));
    }
    if no_field && has("`&[Object]`") {
        return Some(rule(
            "Die Liste selbst hat das nicht",
            Topic::Loops,
            "name und distance hat nur jedes einzelne Objekt. Geh die Liste mit for durch und \
             frag darin das einzelne Objekt.",
        ));
    }
    if code == "E0277" && has("is not an iterator") {
        return Some(rule(
            "for braucht eine Liste",
            Topic::Loops,
            "for geht die Liste selbst durch, nicht ihre Länge: for object in objects { }",
        ));
    }
    if code == "E0369" && has("Object`")
        || code == "E0308" && has("expected `&Object`, found floating")
    {
        return Some(rule(
            "Welchen Wert des Objekts?",
            Topic::Fields,
            format!(
                "Ein ganzes Objekt lässt sich nicht mit einer Zahl vergleichen. Meinst du \
                 {item}.distance?"
            ),
        ));
    }
    if code == "E0308" && has("expected `Option<") && has("Object`") {
        let and_mark = if has("found `Object`") { "&" } else { "" };
        return Some(rule(
            "Da fehlt Some",
            Topic::Optional,
            format!(
                "Die Antwort ist eine Option. Ein Fund wird in Some(...) gepackt: \
                 Some({and_mark}{name}). Kein Fund ist None."
            ),
        ));
    }
    if code == "E0308" && has("expected `&Object`, found `Object`") {
        return Some(rule(
            "Da fehlt ein &",
            Topic::List,
            format!(
                "Du sollst nicht das Objekt selbst liefern, sondern einen Verweis darauf in der \
                 Liste: &{name}"
            ),
        ));
    }
    if code == "E0308" && has("expected `&Object`, found integer") {
        return Some(rule(
            "Some braucht ein Objekt",
            Topic::Optional,
            "In Some gehört ein Objekt aus der Liste, keine Zahl: Some(object)",
        ));
    }
    let whole = "Anzahlen sind ganze Zahlen";
    // `{float} += {integer}`: Der Zähler begann mit Komma.
    if code == "E0277" && (has("to `{float}`") || has("{float} += {integer}")) {
        let counter = l.current_line().find(|&i| l.is(i, "+=")).and_then(|i| l.prev(i));
        let counter = counter.map_or("counter", |s| s.text.as_str());
        return Some(rule(
            whole,
            Topic::Variable,
            format!("Gezählt wird ohne Punkt. Fang so an: let mut {counter} = 0;"),
        ));
    }
    let mixed = has("{float}") && (has("{integer}") || has("`usize`"));
    let instead_of_usize = code == "E0308" && has("expected `usize`, found floating");
    if code == "E0277" && mixed || instead_of_usize {
        let number_of = l
            .current_line()
            .filter_map(|i| l.s(i))
            .find(|s| s.kind == Kind::Number && s.text.ends_with(".0"));
        let advice = match number_of {
            Some(z) => {
                let without = z.text.trim_end_matches(".0");
                format!("Schreibe {without} statt {}.", z.text)
            }
            None => {
                // Markiert sein kann auch ein ganzer Ausdruck.
                let word =
                    !name.is_empty() && name.chars().all(|c| c.is_alphanumeric() || c == '_');
                let name = if word { name } else { "counter" };
                format!("Fang beim Zählen ohne Punkt an: let mut {name} = 0;")
            }
        };
        return Some(rule(
            whole,
            Topic::Variable,
            format!("Anzahlen haben keinen Punkt. {advice}"),
        ));
    }
    if code == "E0308" && has("expected `usize`, found `&[Object]`") {
        return Some(rule(
            "Gefragt ist eine Zahl",
            Topic::List,
            "Hier steht die ganze Liste, die Antwort soll aber eine Anzahl sein.",
        ));
    }
    let inside_loop = l
        .src
        .enclosing_blocks(l.found.position)
        .into_iter()
        .any(|a| l.is(l.src.statement_start(a), "for"));
    if code == "E0308" && label.starts_with("expected `()`") && inside_loop {
        return Some(rule(
            "In der Schleife geht der Wert verloren",
            Topic::Loops,
            "In der Schleife kommt keine Antwort heraus. Zum Zählen schreibst du counter += 1; \
             zum Merken etwa closest = Some(object); Die Antwort steht nach der Schleife.",
        ));
    }
    // Die Schleife steht am Ende, danach kommt nichts mehr.
    let close = l.function.close.checked_sub(1)?;
    let loop_at_end = l.is(close, "}")
        && l.body().any(|i| {
            l.is(i, "for") && {
                (i..close)
                    .find(|&k| l.is(k, "{"))
                    .is_some_and(|open| l.src.closing_brace(open) == close)
            }
        });
    if code == "E0308" && label.ends_with("found `()`") && loop_at_end {
        let reply = l.src.locals(l.function).into_iter().next();
        let reply = reply.unwrap_or_else(|| "counter".into());
        return Some(rule(
            "Nach der Schleife fehlt die Antwort",
            Topic::ReturnValue,
            format!("Schreibe unter die Schleife den Namen ohne Semikolon: {reply}"),
        ));
    }
    None
}

/// `2,0` statt `2.0`, aber nicht die Kommas eines Aufrufs.
fn decimal_comma(l: &RuleContext) -> Option<Rule> {
    if !l.is_syntax_error() {
        return None;
    }
    let mut brackets_of = Vec::new();
    for i in l.current_line() {
        let s = l.s(i)?;
        if s.is("(") || s.is("[") {
            let bad_call = l.prev(i).is_some_and(|d| {
                d.is("!") || d.kind == Kind::Word && !["if", "return"].contains(&d.text.as_str())
            });
            brackets_of.push(bad_call || s.is("["));
        } else if s.is(")") || s.is("]") {
            brackets_of.pop();
        }
        let (Some(a), Some(b)) = (l.prev(i), l.s(i + 1)) else { continue };
        if s.is(",")
            && a.kind == Kind::Number
            && b.kind == Kind::Number
            && a.adjoins(s)
            && s.adjoins(b)
            && brackets_of.last() != Some(&true)
        {
            let (a, b) = (&a.text, &b.text);
            return Some(rule(
                "Komma statt Punkt",
                Topic::Float,
                format!("Rust schreibt Kommazahlen mit Punkt: {a}.{b} statt {a},{b}."),
            ));
        }
    }
    None
}

fn use_slash() -> Rule {
    rule(
        "Zum Teilen nimmt man /",
        Topic::Arithmetic,
        "In Rust teilt man mit dem Schrägstrich /. Ein Doppelpunkt oder das Zeichen aus der Schule \
         geht nicht.",
    )
}

fn unicode_operators(l: &RuleContext) -> Option<Rule> {
    if !l.is_syntax_error() {
        return None;
    }
    l.current_line().find_map(|i| match l.s(i)?.text.as_str() {
        "÷" => Some(use_slash()),
        "×" => Some(rule(
            "Zum Malnehmen nimmt man *",
            Topic::Arithmetic,
            "In Rust nimmt man mit dem Stern * mal.",
        )),
        _ => None,
    })
}

/// `question ? a : b` aus anderen Sprachen.
fn question_mark(l: &RuleContext) -> Option<Rule> {
    let both_texts =
        l.current_line().any(|i| l.is(i, "?")) && l.current_line().any(|i| l.is(i, ":"));
    (l.is_syntax_error() && both_texts).then(|| {
        rule(
            "Dafür nimmt man if und else",
            Topic::IfElse,
            "Die Schreibweise mit ? und : gibt es in Rust nicht. Schreibe: if frage { 1.0 } else \
             { 0.0 }",
        )
    })
}

/// `a : b` im Rumpf. `rustc` markiert dabei den ganzen Block.
fn colon(l: &RuleContext) -> Option<Rule> {
    if !l.is_syntax_error() {
        return None;
    }
    let i = l.body().find(|&i| {
        let value = |s: &Token| ends_value(s) || s.is("(");
        let struct_literal = l.src.enclosing_blocks(i).last().is_some_and(|&open| {
            l.prev(open).is_some_and(|d| d.text.starts_with(char::is_uppercase))
        });
        l.is(i, ":")
            && l.prev(i).is_some_and(ends_value)
            && l.s(i + 1).is_some_and(value)
            && !(l.src.statement_start(i)..i).any(|k| l.is(k, "let"))
            && !struct_literal
    })?;
    // Hinter if oder else soll der Doppelpunkt einen Block beginnen.
    let block = (l.src.statement_start(i)..i).any(|k| l.is(k, "if") || l.is(k, "else"));
    let r = if block { braces_required() } else { use_slash() };
    Some(Rule { line: Some(l.s(i)?.line as u32), ..r })
}

/// Wörter aus anderen Sprachen oder aus dem Deutschen.
fn foreign_words(l: &RuleContext) -> Option<Rule> {
    if !l.is_syntax_error() {
        return None;
    }
    l.current_line().find_map(|i| {
        let s = l.s(i)?;
        let has_rhs = l.prev(i).is_some_and(ends_value);
        let has_lhs = l.s(i + 1).is_some_and(|n| starts_value(n) || n.is("("));
        let word = s.text.as_str();
        let chars = match word {
            "elif" => {
                return Some(rule(
                    "„elif“ heißt in Rust else if",
                    Topic::ElseIf,
                    "Für eine weitere Frage schreibt man in Rust zwei Wörter: else if.",
                ));
            }
            "then" if has_rhs => {
                return Some(rule(
                    "In Rust gibt es kein then",
                    Topic::IfElse,
                    "Nach der Frage kommt gleich der Block in { }, auch nach else: if frage { } \
                     else { }",
                ));
            }
            "and" | "und" if has_rhs && has_lhs => "&&",
            "or" | "oder" if has_rhs && has_lhs => "||",
            "not" | "nicht" if !has_rhs && has_lhs => "!",
            _ => return None,
        };
        Some(rule(
            format!("„{word}“ heißt in Rust {chars}"),
            Topic::AndOr,
            format!("Rust benutzt dafür Zeichen. Schreibe {chars} statt {word}."),
        ))
    })
}

fn reversed_operator(l: &RuleContext) -> Option<Rule> {
    if !l.is_syntax_error() {
        return None;
    }
    let spelled = l.current_line().find_map(|i| {
        let s = l.s(i)?;
        if s.is("=") && l.s(i + 1).is_some_and(|n| n.is("<") && s.adjoins(n)) {
            Some("<=")
        } else if s.is("=>") && !l.body().any(|k| l.is(k, "match")) {
            Some(">=")
        } else {
            None
        }
    })?;
    Some(rule(
        "Die Zeichen sind vertauscht",
        Topic::Comparison,
        format!("Erst kommt das Spitzzeichen, dann das =. Schreibe {spelled}"),
    ))
}

/// `&` statt `&&`, `|` statt `||`.
fn single_operator(l: &RuleContext) -> Option<Rule> {
    if !l.has_code(&["", "E0277", "E0369"]) {
        return None;
    }
    let chars = l.current_line().find_map(|i| {
        let between_values = l.prev(i).is_some_and(ends_value)
            && l.s(i + 1).is_some_and(|n| starts_value(n) || n.is("!") || n.is("("));
        match l.s(i)?.text.as_str() {
            "&" if between_values => Some("&&"),
            "|" if between_values => Some("||"),
            _ => None,
        }
    })?;
    let word = if chars == "&&" { "und" } else { "oder" };
    Some(rule(
        format!("Hier braucht es {chars}"),
        Topic::AndOr,
        format!(
            "Zwei Fragen verbindet man mit doppeltem Zeichen: {chars} heißt {word}. Ein \
             einzelnes bedeutet etwas anderes."
        ),
    ))
}

/// `a < b < c`
fn chained_comparison(l: &RuleContext) -> Option<Rule> {
    if !l.is_syntax_error() {
        return None;
    }
    let mut first_index: Option<usize> = None;
    for i in l.current_line() {
        match l.s(i)?.text.as_str() {
            "&&" | "||" | "{" | "}" | "(" | ")" | ";" | "," | "=" => first_index = None,
            "<" | ">" | "<=" | ">=" | "==" | "!=" => {
                let Some(a) = first_index else {
                    first_index = Some(i);
                    continue;
                };
                let lhs = (l.src.statement_start(a)..a)
                    .rev()
                    .take_while(|&k| !["if", "&&", "||", "(", "="].iter().any(|t| l.is(k, t)))
                    .last()
                    .unwrap_or(a);
                let rhs_end = (i + 1..l.current_line().end)
                    .find(|&k| ["{", "&&", "||", ")", ";"].iter().any(|t| l.is(k, t)))
                    .unwrap_or(l.current_line().end);
                let (x, op1) = (l.src.slice(lhs, a), &l.s(a)?.text);
                let (m, op2) = (l.src.slice(a + 1, i), &l.s(i)?.text);
                let y = l.src.slice(i + 1, rhs_end);
                return Some(rule(
                    "Nur ein Vergleich auf einmal",
                    Topic::AndOr,
                    format!(
                        "Rust kann nicht drei Werte auf einmal vergleichen. Stelle zwei Fragen \
                         und verbinde sie mit &&: {x} {op1} {m} && {m} {op2} {y}"
                    ),
                ));
            }
            _ => {}
        }
    }
    None
}

/// `if a < b true else false`
fn missing_braces(l: &RuleContext) -> Option<Rule> {
    if !l.is_syntax_error() {
        return None;
    }
    let close = l.current_line().end;
    let missing = l.body().take_while(|&i| i < close).any(|i| {
        if l.is(i, "else") {
            return l.s(i + 1).is_some_and(|n| !n.is("{") && !n.is("if"));
        }
        l.is(i, "if")
            && (i + 2..close).take_while(|&k| !l.is(k, "{")).any(|k| {
                let (Some(a), Some(b)) = (l.prev(k), l.s(k)) else { return false };
                b.line == l.line && ends_value(a) && starts_value(b) && !a.is("as") && !b.is("as")
            })
    });
    missing.then(braces_required)
}

fn braces_required() -> Rule {
    rule(
        "Um die Werte gehören { }",
        Topic::IfElse,
        "Nach if und nach else steht immer ein Block in { }, auch bei nur einem Wert: if frage \
         { 1.0 } else { 0.0 }",
    )
}

/// `println(..)`, `melde(..)`, `min(a, b)`.
fn bad_call(l: &RuleContext) -> Option<Rule> {
    let name = l.found.name;
    if !l.has_code(&["E0423", "E0425"]) || !l.is(l.found.position + 1, "(") {
        return None;
    }
    match name {
        "melde" | "println" | "print" | "eprintln" => Some(rule(
            "Nachrichten schreibt man mit report!",
            Topic::Report,
            "Eine Nachricht ins Spiel schreibst du mit report!, mit Ausrufezeichen. Zum Beispiel: \
             report!(\"Hallo\");",
        )),
        "min" | "max" | "abs" | "clamp" => Some(rule(
            format!("{name} steht hinter der Zahl"),
            Topic::Arithmetic,
            "In Rust hängt man so etwas mit Punkt an die Zahl: price.min(9.0) ist die kleinere \
             der beiden, price.max(1.0) die größere.",
        )),
        _ => None,
    }
}

/// Ein einzelnes `=`, das nicht zu `let` gehört.
fn assignment(l: &RuleContext) -> Option<Rule> {
    if !l.has_code(&["", "E0067", "E0070", "E0308", "E0384", "E0423", "E0425"]) {
        return None;
    }
    let i = l.current_line().find(|&i| l.is(i, "="))?;
    let start = l.src.statement_start(i);
    let close = l.current_line().end;
    if let Some(keyword) = (start..i).find(|&k| l.is(k, "if") || l.is(k, "while")) {
        let end = (i + 1..close)
            .find(|&k| l.is(k, "{") || l.is(k, "&&") || l.is(k, "||"))
            .unwrap_or(close);
        let fixed = format!("{} == {}", l.src.slice(keyword + 1, i), l.src.slice(i + 1, end));
        return Some(rule(
            "Zum Vergleichen braucht es ==",
            Topic::Comparison,
            format!(
                "Ein einzelnes = legt einen Wert ab, == fragt, ob zwei Werte gleich sind. \
                 Schreibe: {fixed}"
            ),
        ));
    }
    if i != start + 1 || l.prev(start).is_some_and(|s| s.is("let")) {
        return None;
    }
    let lhs = l.s(start)?;
    let name = &lhs.text;
    let end = (i + 1..close).find(|&k| l.is(k, ";") || l.is(k, "}")).unwrap_or(close);
    let value = l.src.slice(i + 1, end);
    if l.function.params.contains(name) {
        return (l.found.code == "E0384").then(|| {
            rule(
                format!("{name} lässt sich nicht ändern"),
                Topic::Mut,
                format!(
                    "Was in der Klammer der Funktion steht, bleibt fest. Lege dir einen eigenen \
                     Wert an, den du ändern darfst: let mut x = {name};"
                ),
            )
        });
    }
    if l.src.locals(l.function).contains(name) {
        return None;
    }
    let is_last = (end..l.function.close).all(|k| l.is(k, ";"));
    let is_literal = lhs.kind != Kind::Word || name == "true" || name == "false";
    if is_last || is_literal || *name == l.function.name {
        Some(rule(
            "Die Antwort braucht kein =",
            Topic::ReturnValue,
            format!(
                "Ein = legt einen Wert ab, es antwortet nicht. Schreibe nur den Wert in die letzte \
                 Zeile: {value}"
            ),
        ))
    } else if l.found.code == "E0425" {
        Some(rule(
            "Beim neuen Namen fehlt let",
            Topic::Variable,
            format!("Einen neuen Namen legst du mit let an: let {name} = {value};"),
        ))
    } else {
        None
    }
}

fn value_from_loop(l: &RuleContext) -> Option<Rule> {
    // Im Scanner gehören Schleifen dazu.
    let takes_list = l.function.params.iter().any(|p| p == "objects");
    if takes_list || !l.has_code(&["E0308", "E0317"]) {
        return None;
    }
    let is_loop = |i: usize| ["while", "for", "loop"].iter().any(|w| l.is(i, w));
    let inside_area = l
        .src
        .enclosing_blocks(l.found.position)
        .into_iter()
        .any(|a| is_loop(l.src.statement_start(a)));
    (inside_area || l.current_line().any(is_loop)).then(|| {
        rule(
            "Eine Schleife passt hier nicht",
            Topic::IfElse,
            "Das Schiff fragt dein Programm von selbst immer wieder. Du brauchst nur eine Antwort \
             für jetzt: Nimm if und else statt einer Schleife.",
        )
    })
}

/// Ein Wert in einem `if`, hinter dem noch etwas kommt.
fn if_with_value(l: &RuleContext) -> Option<Rule> {
    if l.found.code != "E0308" || !l.found.label.starts_with("expected `()`") {
        return None;
    }
    let open = *l.src.enclosing_blocks(l.found.position).last()?;
    let keyword = l.src.statement_start(open);
    if !l.is(keyword, "if") && !l.is(keyword, "else") {
        return None;
    }
    // Hinter die ganze Kette aus if und else.
    let mut next = l.src.closing_brace(open) + 1;
    while l.is(next, "else") {
        let block = (next..l.function.close).find(|&k| l.is(k, "{"))?;
        next = l.src.closing_brace(block) + 1;
    }
    Some(if l.is(next, "if") {
        rule(
            "Die if gehören zusammen",
            Topic::ElseIf,
            "Jedes if steht hier für sich, darum gehen die Werte verloren. Verbinde sie zu einer \
             Kette: Schreibe else if vor das zweite und am Ende else mit dem Wert für den Rest.",
        )
    } else {
        rule(
            "Der Wert im if geht verloren",
            Topic::IfElse,
            "Nach diesem if kommt noch etwas, darum zählt sein Wert nicht als Antwort. Schreibe \
             den Rest in einen else Block oder setze return vor den Wert.",
        )
    })
}

fn arithmetic_with_bool(l: &RuleContext) -> Option<Rule> {
    let bool_value = l.found.message.contains("`bool`") || l.found.label.contains("`bool`");
    let computed = l.current_line().any(|i| ["+", "-", "*", "/"].iter().any(|o| l.is(i, o)));
    (l.has_code(&["E0277", "E0369", "E0600"]) && bool_value && computed).then(|| {
        rule(
            "Mit true und false rechnet man nicht",
            Topic::IfElse,
            "true und false sind keine Zahlen. Frage mit if, was gilt, und gib dann eine Zahl \
             zurück: if es_regnet { 1.0 } else { 0.0 }",
        )
    })
}

/// Der harmloseste Wert, den diese Funktion antworten kann.
pub(crate) fn placeholder_value(system: System, name: &str) -> &'static str {
    let functions = system.chapter().functions;
    match functions.iter().find(|f| f.name == name).map(|f| f.returns) {
        Some(crate::systems::Kind::Bool) => "false",
        Some(crate::systems::Kind::Count) => "0",
        Some(crate::systems::Kind::Optional) => "None",
        _ => "0.0",
    }
}

fn empty_body(l: &RuleContext, system: System) -> Option<Rule> {
    if l.found.code != "E0308" || !l.body().is_empty() {
        return None;
    }
    let value = placeholder_value(system, &l.function.name);
    Some(rule(
        "Die Funktion ist leer",
        Topic::ReturnValue,
        format!("Zwischen {{ und }} fehlt die Antwort. Schreibe zum Beispiel {value} hinein."),
    ))
}

/// Die Funktion endet mit `let …;` und antwortet deshalb nicht.
fn missing_tail(l: &RuleContext) -> Option<Rule> {
    let keyword = l.s(l.function.keyword)?.line;
    if l.found.code != "E0308" || !l.found.label.ends_with("found `()`") || l.line != keyword {
        return None;
    }
    let close = l.function.close.checked_sub(1)?;
    if !l.is(close, ";") || !l.is(l.src.statement_start(close), "let") {
        return None;
    }
    let name = l.src.locals(l.function).pop()?;
    Some(rule(
        "Die letzte Zeile fehlt",
        Topic::ReturnValue,
        format!(
            "Mit let merkst du dir den Wert nur. Schreibe darunter noch den Namen ohne Semikolon, \
             dann ist er die Antwort: {name}"
        ),
    ))
}

/// Ein fehlendes „;“, wo in Wahrheit zwei Antworten untereinander stehen.
pub(crate) fn two_answers(src: &SourceText, line: usize) -> Option<Rule> {
    let current_line = src.line_range(line);
    let last = current_line.end.checked_sub(1).filter(|i| current_line.contains(i))?;
    let start = src.statement_start(last);
    let nearest = src.tokens.get(current_line.end)?;
    let statement = src.tokens.get(start..current_line.end)?;
    let macro_call = statement.windows(2).any(|p| p[1].is("!") && p[0].kind == Kind::Word);
    let has_more = statement.iter().any(|s| ["let", "return", "="].iter().any(|t| s.is(t)));
    (starts_value(nearest) && !macro_call && !has_more).then(|| {
        rule(
            "Zwei Antworten untereinander",
            Topic::ReturnValue,
            "Eine Funktion antwortet nur mit der letzten Zeile, hier stehen aber zwei Werte \
             untereinander. Lösche eine der beiden Zeilen.",
        )
    })
}
