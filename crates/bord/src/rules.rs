//! Typical beginner mistakes, recognised from error code and source text where
//! `rustc`'s message is misleading or explains nothing.
//!
//! Each rule is a function looking at the tokens around the reported spot and
//! returns a title, an explanation and the lexicon [`Topic`]. The first match
//! wins; [`rule_for`] fixes the order.

use crate::{
    System, Topic,
    source_text::{Function, Kind, SourceText, Token},
};
use lang::t;

/// What `rustc` reported.
pub(crate) struct Found<'a> {
    pub code: &'a str,
    pub label: &'a str,
    pub message: &'a str,
    /// The highlighted text.
    pub name: &'a str,
    /// Token at the highlighted spot (index into [`SourceText::tokens`]).
    pub position: usize,
}

/// What a rule has to say about a mistake.
pub(crate) struct Rule {
    pub title: String,
    pub explanation: String,
    pub topic: Topic,
    /// Set if another line is meant than the one `rustc` names.
    pub line: Option<u32>,
}

fn rule(title: impl Into<String>, topic: Topic, explanation: impl Into<String>) -> Rule {
    Rule { title: title.into(), explanation: explanation.into(), topic, line: None }
}

const NON_VALUE_KEYWORDS: [&str; 6] = ["if", "else", "let", "mut", "return", "while"];

/// Can stand at the end of a value.
fn ends_value(s: &Token) -> bool {
    match s.kind {
        Kind::Number | Kind::Literal => true,
        Kind::Word => !NON_VALUE_KEYWORDS.contains(&s.text.as_str()),
        Kind::Symbol => s.text == ")",
    }
}

/// Can begin a new value.
fn starts_value(s: &Token) -> bool {
    s.kind != Kind::Symbol
}

/// What every rule gets to look at.
struct RuleContext<'a> {
    src: &'a SourceText,
    found: &'a Found<'a>,
    function: &'a Function,
    /// Line of the message.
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

    /// `rustc` could not even parse the code.
    fn is_syntax_error(&self) -> bool {
        self.found.code.is_empty()
    }

    fn has_code(&self, codes: &[&str]) -> bool {
        codes.contains(&self.found.code)
    }
}

/// The first matching rule. `None` also if the spot is outside any function.
pub(crate) fn rule_for(src: &SourceText, found: &Found, system: System) -> Option<Rule> {
    let line = src.tokens.get(found.position).or(src.tokens.last())?.line;
    let function = src.function(line)?;
    let l = &RuleContext { src, found, function, line };
    let in_scanner = system == System::Scanner;
    if let Some(r) = in_scanner.then(|| scanner(l)).flatten() {
        return Some(r);
    }
    if let Some(r) = (system == System::Defence).then(|| defence(l)).flatten() {
        return Some(r);
    }
    if let Some(r) = (system == System::Solar).then(|| solar(l)).flatten() {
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

/// `counter++` from other languages.
fn increment(l: &RuleContext) -> Option<Rule> {
    let i = l.current_line().find(|&i| l.is(i, "+") && l.is(i + 1, "+"))?;
    let name = l.prev(i).filter(|s| s.kind == Kind::Word)?;
    l.is_syntax_error().then(|| {
        rule(
            t!("In Rust gibt es kein ++", "Rust has no ++"),
            Topic::Arithmetic,
            t!(
                format!("Eins dazuzählen schreibt man so: {} += 1;", name.text),
                format!("To add one, write: {} += 1;", name.text)
            ),
        )
    })
}

/// Beginner mistakes with list, loop and option. Whole numbers are right here:
/// the rules never advise "0.0" where something is counted.
fn scanner(l: &RuleContext) -> Option<Rule> {
    let Found { code, label, message, name, .. } = *l.found;
    let text = format!("{message} {label}");
    let has = |s: &str| text.contains(s);
    // The name behind `for`, otherwise the usual one.
    let item = l
        .body()
        .find(|&i| l.is(i, "for"))
        .and_then(|i| l.s(i + 1))
        .map_or("object", |s| s.text.as_str());
    let unknown = matches!(code, "E0423" | "E0425");
    let no_field = matches!(code, "E0599" | "E0609" | "E0610" | "E0615");

    if has("`length`") || code == "E0425" && name == "len" {
        return Some(rule(
            t!("Die Länge heißt len()", "The length is called len()"),
            Topic::List,
            t!(
                "Wie lang eine Liste ist, fragt man sie selbst mit len, mit Punkt davor und ( ) \
             dahinter: list.len()",
                "To find out how long a list is, ask the list itself with len, with a dot before it \
            and ( ) after it: list.len()"
            ),
        ));
    }
    if code == "E0615" {
        return Some(rule(
            t!("Hier fehlen die ( )", "The ( ) are missing here"),
            Topic::List,
            t!(
                format!(
                    "{name} ist eine Frage an die Liste, dahinter gehören Klammern: list.{name}()"
                ),
                format!(
                    "{name} is a question you ask the list, so it needs parentheses after it: \
            list.{name}()"
                )
            ),
        ));
    }
    if unknown && matches!(name, "distance" | "name") {
        return Some(rule(
            t!(format!("{name} gehört zu einem Objekt"), format!("{name} belongs to an object")),
            Topic::Fields,
            t!(
                format!("Sag dazu, von welchem Objekt: {item}.{name}"),
                format!("Say which object you mean: {item}.{name}")
            ),
        ));
    }
    if unknown && l.current_line().any(|i| l.is(i, "for")) {
        return Some(rule(
            t!("So geht for", "How for works"),
            Topic::Loops,
            t!(
                "Nach for kommt ein neuer Name für den einzelnen Eintrag, nach in die Liste: for \
             object in objects { }",
                "After for comes a new name for the single entry, and after in comes the list: for \
            object in objects { }"
            ),
        ));
    }
    if unknown
        && name.starts_with(char::is_uppercase)
        && !matches!(name, "Null" | "None" | "True" | "False")
        && l.current_line().any(|i| l.is(i, "name"))
    {
        return Some(rule(
            t!("Namen sind Text", "Names are text"),
            Topic::Comparison,
            t!(
                format!("Text steht in Anführungszeichen: \"{name}\""),
                format!("Text goes in quotation marks: \"{name}\"")
            ),
        ));
    }
    if no_field && has("Option<") {
        return Some(rule(
            t!("Vielleicht ist da nichts", "There may be nothing there"),
            Topic::Optional,
            t!(
                "Das ist eine Option: Some mit Inhalt oder None. An den Inhalt kommst du erst, wenn \
             du gefragt hast, etwa mit if let Some(b) = closest { b.distance }. Oder du merkst dir \
             den Abstand in einem eigenen let mut.",
                "This is an Option: Some with something inside, or None. You only get to the inside \
            after you ask, for example with if let Some(b) = closest { b.distance }. Or keep \
            the distance in a let mut of its own."
            ),
        ));
    }
    if no_field && has("`&[Object]`") {
        return Some(rule(
            t!("Die Liste selbst hat das nicht", "The list itself does not have that"),
            Topic::Loops,
            t!(
                "name und distance hat nur jedes einzelne Objekt. Geh die Liste mit for durch und \
             frag darin das einzelne Objekt.",
                "Only each single object has name and distance. Go through the list with for and ask \
            the single object inside the loop."
            ),
        ));
    }
    if code == "E0277" && has("is not an iterator") {
        return Some(rule(
            t!("for braucht eine Liste", "for needs a list"),
            Topic::Loops,
            t!(
                "for geht die Liste selbst durch, nicht ihre Länge: for object in objects { }",
                "for goes through the list itself, not its length: for object in objects { }"
            ),
        ));
    }
    if code == "E0369" && has("Object`")
        || code == "E0308" && has("expected `&Object`, found floating")
    {
        return Some(rule(
            t!("Welchen Wert des Objekts?", "Which value of the object?"),
            Topic::Fields,
            t!(
                format!(
                    "Ein ganzes Objekt lässt sich nicht mit einer Zahl vergleichen. Meinst du \
                 {item}.distance?"
                ),
                format!(
                    "You cannot compare a whole object with a number. Do you mean {item}.distance?"
                )
            ),
        ));
    }
    if code == "E0308" && has("expected `Option<") && has("Object`") {
        let and_mark = if has("found `Object`") { "&" } else { "" };
        return Some(rule(
            t!("Da fehlt Some", "Some is missing"),
            Topic::Optional,
            t!(
                format!(
                    "Die Antwort ist eine Option. Ein Fund wird in Some(...) gepackt: \
                 Some({and_mark}{name}). Kein Fund ist None."
                ),
                format!(
                    "The answer is an Option. Wrap what you found in Some(...): Some({and_mark}{name}). \
            Nothing found is None."
                )
            ),
        ));
    }
    if code == "E0308" && has("expected `&Object`, found `Object`") {
        return Some(rule(
            t!("Da fehlt ein &", "A & is missing"),
            Topic::List,
            t!(
                format!(
                    "Du sollst nicht das Objekt selbst liefern, sondern einen Verweis darauf in der \
                 Liste: &{name}"
                ),
                format!(
                    "Do not return the object itself, but a reference to it in the list: &{name}"
                )
            ),
        ));
    }
    if code == "E0308" && has("expected `&Object`, found integer") {
        return Some(rule(
            t!("Some braucht ein Objekt", "Some needs an object"),
            Topic::Optional,
            t!(
                "In Some gehört ein Objekt aus der Liste, keine Zahl: Some(object)",
                "Some holds an object from the list, not a number: Some(object)"
            ),
        ));
    }
    let whole = t!("Anzahlen sind ganze Zahlen", "Counts are whole numbers");
    // `{float} += {integer}`: the counter started with a decimal.
    if code == "E0277" && (has("to `{float}`") || has("{float} += {integer}")) {
        let counter = l.current_line().find(|&i| l.is(i, "+=")).and_then(|i| l.prev(i));
        let counter = counter.map_or("counter", |s| s.text.as_str());
        return Some(rule(
            whole,
            Topic::Variable,
            t!(
                format!("Gezählt wird ohne Punkt. Fang so an: let mut {counter} = 0;"),
                format!("You count without a point. Start like this: let mut {counter} = 0;")
            ),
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
                t!(
                    format!("Schreibe {without} statt {}.", z.text),
                    format!("Write {without} instead of {}.", z.text)
                )
            }
            None => {
                // A whole expression can be highlighted as well.
                let word =
                    !name.is_empty() && name.chars().all(|c| c.is_alphanumeric() || c == '_');
                let name = if word { name } else { "counter" };
                t!(
                    format!("Fang beim Zählen ohne Punkt an: let mut {name} = 0;"),
                    format!("Start counting without a point: let mut {name} = 0;")
                )
            }
        };
        return Some(rule(
            whole,
            Topic::Variable,
            t!(
                format!("Anzahlen haben keinen Punkt. {advice}"),
                format!("Counts have no point. {advice}")
            ),
        ));
    }
    if code == "E0308" && has("expected `usize`, found `&[Object]`") {
        return Some(rule(
            t!("Gefragt ist eine Zahl", "A number is wanted"),
            Topic::List,
            t!(
                "Hier steht die ganze Liste, die Antwort soll aber eine Anzahl sein.",
                "This is the whole list, but the answer should be a count."
            ),
        ));
    }
    let inside_loop = l
        .src
        .enclosing_blocks(l.found.position)
        .into_iter()
        .any(|a| l.is(l.src.statement_start(a), "for"));
    if code == "E0308" && label.starts_with("expected `()`") && inside_loop {
        return Some(rule(
            t!("In der Schleife geht der Wert verloren", "The value gets lost in the loop"),
            Topic::Loops,
            t!(
                "In der Schleife kommt keine Antwort heraus. Zum Zählen schreibst du counter += 1; \
             zum Merken etwa closest = Some(object); Die Antwort steht nach der Schleife.",
                "No answer comes out of the loop. To count, write counter += 1; to remember \
            something, for example closest = Some(object); The answer goes after the loop."
            ),
        ));
    }
    // The loop is at the end, nothing comes after it.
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
            t!("Nach der Schleife fehlt die Antwort", "The answer after the loop is missing"),
            Topic::ReturnValue,
            t!(
                format!("Schreibe unter die Schleife den Namen ohne Semikolon: {reply}"),
                format!("Below the loop, write the name without a semicolon: {reply}")
            ),
        ));
    }
    None
}

/// Beginner mistakes with the rocks: the box around `miss`, places in the list and vectors.
fn defence(l: &RuleContext) -> Option<Rule> {
    let Found { code, label, message, .. } = *l.found;
    let text = format!("{message} {label}");
    let has = |s: &str| text.contains(s);
    let mentions_miss = l.current_line().any(|i| l.is(i, "miss"));
    if matches!(code, "E0308" | "E0369" | "E0599" | "E0614") && mentions_miss && has("Option<") {
        return Some(rule(
            t!("miss ist eine Schachtel", "miss is a box"),
            Topic::Match,
            t!(
                "miss ist eine Option: Es steht eine Zahl darin oder nichts. Öffne sie zuerst: \
                 match r.miss { Some(m) => ..., None => ... }",
                "miss is an Option: there is a number in it or nothing. Open it first: match \
                 r.miss { Some(m) => ..., None => ... }"
            ),
        ));
    }
    if code == "E0308" && has("expected `Option<usize>`") && has("found `usize`") {
        return Some(rule(
            t!("Da fehlt Some", "Some is missing"),
            Topic::Optional,
            t!(
                "Die Antwort ist eine Option. Einen gefundenen Platz packst du in Some(...), etwa \
                 Some(index). Keiner gefunden ist None.",
                "The answer is an Option. Wrap a place you found in Some(...), such as \
                 Some(index). Nothing found is None."
            ),
        ));
    }
    if code == "E0308" && has("expected `Vector`") {
        return Some(rule(
            t!("Gefragt ist ein Vector", "A Vector is wanted"),
            Topic::Struct,
            t!(
                "Die Antwort hat drei Zahlen: Vector { x: ..., y: ..., z: ... }",
                "The answer has three numbers: Vector { x: ..., y: ..., z: ... }"
            ),
        ));
    }
    if code == "E0063" {
        return Some(rule(
            t!("Im Vector fehlt eine Zahl", "A number is missing in the Vector"),
            Topic::Struct,
            t!(
                "Ein Vector braucht alle drei: x, y und z.",
                "A Vector needs all three: x, y and z."
            ),
        ));
    }
    if code == "E0608" || code == "E0277" && has("cannot be indexed") {
        return Some(rule(
            t!("Der Platz ist eine ganze Zahl", "A place is a whole number"),
            Topic::Index,
            t!(
                "In den eckigen Klammern steht ein Platz, gezählt ab 0: rocks[0] oder rocks[index].",
                "Between the square brackets stands a place, counted from 0: rocks[0] or \
                 rocks[index]."
            ),
        ));
    }
    None
}

/// Beginner mistakes with the arrays: cases of an enum, methods, and writing into a list.
fn solar(l: &RuleContext) -> Option<Rule> {
    let Found { code, label, message, name, .. } = *l.found;
    let text = format!("{message} {label}");
    let has = |s: &str| text.contains(s);
    let case = ["Cruise", "Thrust", "Docking", "Alarm"].contains(&name);
    if code == "E0170" || matches!(code, "E0425" | "E0408" | "E0531" | "E0532") && case {
        return Some(rule(
            t!("Vor dem Fall fehlt Situation::", "Situation:: is missing before the case"),
            Topic::Enum,
            t!(
                "Die Fälle gehören zu Situation. Schreibe sie so: Situation::Cruise => ...",
                "The cases belong to Situation. Write them like this: Situation::Cruise => ..."
            ),
        ));
    }
    if code == "E0004" {
        return Some(rule(
            t!("Im match fehlt ein Fall", "A case is missing in the match"),
            Topic::Enum,
            t!(
                "match muss jeden Fall kennen: Cruise, Thrust(g), Docking und Alarm.",
                "match has to cover every case: Cruise, Thrust(g), Docking and Alarm."
            ),
        ));
    }
    if matches!(code, "E0532" | "E0023" | "E0533") && has("Thrust") {
        return Some(rule(
            t!("Thrust bringt eine Zahl mit", "Thrust carries a number"),
            Topic::Enum,
            t!(
                "Gib der Zahl in Klammern einen Namen: Situation::Thrust(g) => g <= 0.05",
                "Give the number in parentheses a name: Situation::Thrust(g) => g <= 0.05"
            ),
        ));
    }
    let fields = ["area", "angle", "distance", "shadow", "turn", "sun", "motor"];
    if code == "E0425" && fields.contains(&name) {
        let owner = match name {
            "area" | "angle" => "self",
            "distance" | "shadow" => "sun",
            _ => "array",
        };
        return Some(rule(
            t!(format!("{name} gehört zu etwas"), format!("{name} belongs to something")),
            Topic::Method,
            t!(
                format!("Schreibe {owner}.{name}: erst, wem der Wert gehört, dann ein Punkt."),
                format!("Write {owner}.{name}: first whose value it is, then a dot.")
            ),
        ));
    }
    if code == "E0425" && matches!(name, "cos" | "to_radians" | "max") {
        return Some(rule(
            t!(format!("{name} steht hinter der Zahl"), format!("{name} goes after the number")),
            Topic::Method,
            t!(
                "Mit einem Punkt, etwa: self.angle.to_radians().cos().max(0.0)",
                "With a dot, such as: self.angle.to_radians().cos().max(0.0)"
            ),
        ));
    }
    if code == "E0594" || code == "E0596" {
        return Some(rule(
            t!("Hier darfst du nur lesen", "You may only read here"),
            Topic::MutBorrow,
            t!(
                "Zum Ändern geh so durch die Liste: for array in arrays { } (oder \
                 arrays.iter_mut()). Mit iter() darfst du nur lesen.",
                "To change them, go through the list like this: for array in arrays { } (or \
                 arrays.iter_mut()). With iter() you may only read."
            ),
        ));
    }
    if matches!(code, "E0609" | "E0615") && has("[") {
        return Some(rule(
            t!("Eine Liste hat keinen Motor", "A list has no motor"),
            Topic::MutBorrow,
            t!(
                "arrays sind alle Felder. Nimm eines nach dem anderen: for array in arrays { \
                 array.motor = ... }",
                "arrays is all of them. Take one after the other: for array in arrays { \
                 array.motor = ... }"
            ),
        ));
    }
    if matches!(code, "E0369" | "E0277" | "E0599") && l.current_line().any(|i| l.is(i, "^")) {
        return Some(rule(
            t!("Für hoch 2 gibt es kein ^", "There is no ^ for powers"),
            Topic::Arithmetic,
            t!(
                "Schreibe den Wert zweimal: sun.distance * sun.distance",
                "Write the value twice: sun.distance * sun.distance"
            ),
        ));
    }
    None
}

/// `2,0` instead of `2.0`, but not the commas of a call.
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
            // In English the comma also groups thousands.
            let group = b.split('.').next().map_or(0, str::len);
            let thousands = group == 3 && lang::current() == lang::Lang::English;
            let title = match thousands {
                true => "No commas in numbers",
                false => t!("Komma statt Punkt", "Comma instead of point"),
            };
            let explanation = match thousands {
                true => format!(
                    "Rust does not use commas in big numbers: write {a}{b}. Decimals use a point, \
                     as in 2.5."
                ),
                false => t!(
                    format!("Rust schreibt Kommazahlen mit Punkt: {a}.{b} statt {a},{b}."),
                    format!("Rust writes decimal numbers with a point: {a}.{b}, not {a},{b}.")
                ),
            };
            return Some(rule(title, Topic::Float, explanation));
        }
    }
    None
}

fn use_slash() -> Rule {
    rule(
        t!("Zum Teilen nimmt man /", "Use / to divide"),
        Topic::Arithmetic,
        t!(
            "In Rust teilt man mit dem Schrägstrich /. Ein Doppelpunkt oder das Zeichen aus der Schule \
         geht nicht.",
            "In Rust you divide with the slash /. A colon or the division sign from school does \
            not work."
        ),
    )
}

fn unicode_operators(l: &RuleContext) -> Option<Rule> {
    if !l.is_syntax_error() {
        return None;
    }
    l.current_line().find_map(|i| match l.s(i)?.text.as_str() {
        "÷" => Some(use_slash()),
        "×" => Some(rule(
            t!("Zum Malnehmen nimmt man *", "Use * to multiply"),
            Topic::Arithmetic,
            t!("In Rust nimmt man mit dem Stern * mal.", "In Rust you multiply with the star *."),
        )),
        _ => None,
    })
}

/// `question ? a : b` from other languages.
fn question_mark(l: &RuleContext) -> Option<Rule> {
    let both_texts =
        l.current_line().any(|i| l.is(i, "?")) && l.current_line().any(|i| l.is(i, ":"));
    (l.is_syntax_error() && both_texts).then(|| {
        rule(
            t!("Dafür nimmt man if und else", "Use if and else for this"),
            Topic::IfElse,
            t!("Die Schreibweise mit ? und : gibt es in Rust nicht. Schreibe: if frage { 1.0 } else \
             { 0.0 }", "Rust has no ? and : like that. Write: if question { 1.0 } else { 0.0 }"),
        )
    })
}

/// `a : b` in the body. `rustc` highlights the whole block for it.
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
    // After if or else the colon is meant to start a block.
    let block = (l.src.statement_start(i)..i).any(|k| l.is(k, "if") || l.is(k, "else"));
    let r = if block { braces_required() } else { use_slash() };
    Some(Rule { line: Some(l.s(i)?.line as u32), ..r })
}

/// Words from other programming languages or from German.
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
                    t!("„elif“ heißt in Rust else if", "\"elif\" is called else if in Rust"),
                    Topic::ElseIf,
                    t!("Für eine weitere Frage schreibt man in Rust zwei Wörter: else if.", "For one more question, Rust uses two words: else if."),
                ));
            }
            "then" if has_rhs => {
                return Some(rule(
                    t!("In Rust gibt es kein then", "Rust has no then"),
                    Topic::IfElse,
                    t!("Nach der Frage kommt gleich der Block in { }, auch nach else: if frage { } \
                     else { }", "The block in { } comes right after the question, and after else too: if question { \
            } else { }"),
                ));
            }
            "and" | "und" if has_rhs && has_lhs => "&&",
            "or" | "oder" if has_rhs && has_lhs => "||",
            "not" | "nicht" if !has_rhs && has_lhs => "!",
            _ => return None,
        };
        Some(rule(
            t!(format!("„{word}“ heißt in Rust {chars}"), format!("\"{word}\" is written {chars} in Rust")),
            Topic::AndOr,
            t!(format!("Rust benutzt dafür Zeichen. Schreibe {chars} statt {word}."), format!("Rust uses symbols for this. Write {chars} instead of {word}.")),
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
        t!("Die Zeichen sind vertauscht", "The symbols are the wrong way round"),
        Topic::Comparison,
        t!(
            format!("Erst kommt das Spitzzeichen, dann das =. Schreibe {spelled}"),
            format!("The angle bracket comes first, then the =. Write {spelled}")
        ),
    ))
}

/// `&` instead of `&&`, `|` instead of `||`.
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
    let word = if chars == "&&" { t!("und", "and") } else { t!("oder", "or") };
    Some(rule(
        t!(format!("Hier braucht es {chars}"), format!("You need {chars} here")),
        Topic::AndOr,
        t!(
            format!(
                "Zwei Fragen verbindet man mit doppeltem Zeichen: {chars} heißt {word}. Ein \
             einzelnes bedeutet etwas anderes."
            ),
            format!(
                "To join two questions, double the symbol: {chars} means {word}. A single one means \
            something else."
            )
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
                    t!("Nur ein Vergleich auf einmal", "One comparison at a time"),
                    Topic::AndOr,
                    t!(
                        format!(
                            "Rust kann nicht drei Werte auf einmal vergleichen. Stelle zwei Fragen \
                         und verbinde sie mit &&: {x} {op1} {m} && {m} {op2} {y}"
                        ),
                        format!(
                            "Rust cannot compare three values at once. Ask two questions and join them with &&: \
            {x} {op1} {m} && {m} {op2} {y}"
                        )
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
        t!("Um die Werte gehören { }", "The values need { }"),
        Topic::IfElse,
        t!(
            "Nach if und nach else steht immer ein Block in { }, auch bei nur einem Wert: if frage \
         { 1.0 } else { 0.0 }",
            "After if and after else there is always a block in { }, even for a single value: if \
            question { 1.0 } else { 0.0 }"
        ),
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
            t!("Nachrichten schreibt man mit report!", "Write messages with report!"),
            Topic::Report,
            t!(
                "Eine Nachricht ins Spiel schreibst du mit report!, mit Ausrufezeichen. Zum Beispiel: \
             report!(\"Hallo\");",
                "You write a message into the game with report!, with an exclamation mark. For \
            example: report!(\"Hello\");"
            ),
        )),
        "min" | "max" | "abs" | "clamp" => Some(rule(
            t!(format!("{name} steht hinter der Zahl"), format!("{name} goes after the number")),
            Topic::Arithmetic,
            t!(
                "In Rust hängt man so etwas mit Punkt an die Zahl: price.min(9.0) ist die kleinere \
             der beiden, price.max(1.0) die größere.",
                "In Rust you attach this to the number with a dot: price.min(9.0) is the smaller of \
            the two, price.max(1.0) the bigger one."
            ),
        )),
        _ => None,
    }
}

/// A single `=` that does not belong to a `let`.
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
            t!("Zum Vergleichen braucht es ==", "Use == to compare"),
            Topic::Comparison,
            t!(
                format!(
                    "Ein einzelnes = legt einen Wert ab, == fragt, ob zwei Werte gleich sind. \
                 Schreibe: {fixed}"
                ),
                format!(
                    "A single = stores a value, == asks whether two values are equal. Write: {fixed}"
                )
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
                t!(format!("{name} lässt sich nicht ändern"), format!("You cannot change {name}")),
                Topic::Mut,
                t!(format!("Was in der Klammer der Funktion steht, bleibt fest. Lege dir einen eigenen \
                     Wert an, den du ändern darfst: let mut x = {name};"), format!("What is in the parentheses of the function stays fixed. Make your own value that \
            you may change: let mut x = {name};")),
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
            t!("Die Antwort braucht kein =", "The answer needs no ="),
            Topic::ReturnValue,
            t!(
                format!(
                    "Ein = legt einen Wert ab, es antwortet nicht. Schreibe nur den Wert in die letzte \
                 Zeile: {value}"
                ),
                format!(
                    "A = stores a value, it does not answer. Just write the value in the last line: \
            {value}"
                )
            ),
        ))
    } else if l.found.code == "E0425" {
        Some(rule(
            t!("Beim neuen Namen fehlt let", "A new name needs let"),
            Topic::Variable,
            t!(
                format!("Einen neuen Namen legst du mit let an: let {name} = {value};"),
                format!("You create a new name with let: let {name} = {value};")
            ),
        ))
    } else {
        None
    }
}

fn value_from_loop(l: &RuleContext) -> Option<Rule> {
    // In the scanner loops belong.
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
            t!("Eine Schleife passt hier nicht", "A loop does not fit here"),
            Topic::IfElse,
            t!("Das Schiff fragt dein Programm von selbst immer wieder. Du brauchst nur eine Antwort \
             für jetzt: Nimm if und else statt einer Schleife.", "The ship asks your program again and again by itself. You only need one answer for \
            right now: use if and else instead of a loop."),
        )
    })
}

/// A value in an `if` with something following it.
fn if_with_value(l: &RuleContext) -> Option<Rule> {
    if l.found.code != "E0308" || !l.found.label.starts_with("expected `()`") {
        return None;
    }
    let open = *l.src.enclosing_blocks(l.found.position).last()?;
    let keyword = l.src.statement_start(open);
    if !l.is(keyword, "if") && !l.is(keyword, "else") {
        return None;
    }
    // Behind the whole chain of if and else.
    let mut next = l.src.closing_brace(open) + 1;
    while l.is(next, "else") {
        let block = (next..l.function.close).find(|&k| l.is(k, "{"))?;
        next = l.src.closing_brace(block) + 1;
    }
    Some(if l.is(next, "if") {
        rule(
            t!("Die if gehören zusammen", "The ifs belong together"),
            Topic::ElseIf,
            t!(
                "Jedes if steht hier für sich, darum gehen die Werte verloren. Verbinde sie zu einer \
             Kette: Schreibe else if vor das zweite und am Ende else mit dem Wert für den Rest.",
                "Each if stands on its own here, so the values get lost. Join them into a chain: \
            write else if in front of the second one, and at the end else with the value for \
            the rest."
            ),
        )
    } else {
        rule(
            t!("Der Wert im if geht verloren", "The value in the if gets lost"),
            Topic::IfElse,
            t!(
                "Nach diesem if kommt noch etwas, darum zählt sein Wert nicht als Antwort. Schreibe \
             den Rest in einen else Block oder setze return vor den Wert.",
                "Something comes after this if, so its value does not count as the answer. Put the \
            rest into an else block, or put return in front of the value."
            ),
        )
    })
}

fn arithmetic_with_bool(l: &RuleContext) -> Option<Rule> {
    let bool_value = l.found.message.contains("`bool`") || l.found.label.contains("`bool`");
    let computed = l.current_line().any(|i| ["+", "-", "*", "/"].iter().any(|o| l.is(i, o)));
    (l.has_code(&["E0277", "E0369", "E0600"]) && bool_value && computed).then(|| {
        rule(
            t!("Mit true und false rechnet man nicht", "You cannot do math with true and false"),
            Topic::IfElse,
            t!(
                "true und false sind keine Zahlen. Frage mit if, was gilt, und gib dann eine Zahl \
             zurück: if es_regnet { 1.0 } else { 0.0 }",
                "true and false are not numbers. Ask with if which one it is, then give back a \
            number: if is_raining { 1.0 } else { 0.0 }"
            ),
        )
    })
}

/// The most harmless value this function can answer.
pub(crate) fn placeholder_value(system: System, name: &str) -> &'static str {
    let functions = system.chapter().functions;
    match functions.iter().find(|f| f.name == name).map(|f| f.returns) {
        Some(crate::systems::Kind::Bool) => "false",
        Some(crate::systems::Kind::Count) => "0",
        Some(crate::systems::Kind::Optional | crate::systems::Kind::Index) => "None",
        Some(crate::systems::Kind::Vector) => "r.position",
        _ => "0.0",
    }
}

fn empty_body(l: &RuleContext, system: System) -> Option<Rule> {
    if l.found.code != "E0308" || !l.body().is_empty() {
        return None;
    }
    let value = placeholder_value(system, &l.function.name);
    Some(rule(
        t!("Die Funktion ist leer", "The function is empty"),
        Topic::ReturnValue,
        t!(
            format!("Zwischen {{ und }} fehlt die Antwort. Schreibe zum Beispiel {value} hinein."),
            format!(
                "The answer is missing between {{ and }}. For example, write {value} in there."
            )
        ),
    ))
}

/// The function ends with `let …;` and therefore gives no answer.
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
        t!("Die letzte Zeile fehlt", "The last line is missing"),
        Topic::ReturnValue,
        t!(
            format!(
                "Mit let merkst du dir den Wert nur. Schreibe darunter noch den Namen ohne Semikolon, \
             dann ist er die Antwort: {name}"
            ),
            format!(
                "let only stores the value. Below it, write the name without a semicolon, then it is \
            the answer: {name}"
            )
        ),
    ))
}

/// A missing ";" where in truth two answers stand one below the other.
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
            t!("Zwei Antworten untereinander", "Two answers, one below the other"),
            Topic::ReturnValue,
            t!(
                "Eine Funktion antwortet nur mit der letzten Zeile, hier stehen aber zwei Werte \
             untereinander. Lösche eine der beiden Zeilen.",
                "A function only answers with its last line, but there are two values here, one \
            below the other. Delete one of the two lines."
            ),
        )
    })
}
