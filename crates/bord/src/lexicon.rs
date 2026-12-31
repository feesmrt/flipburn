//! The building blocks the board computer explains, with examples from everyday
//! life. No example solves a task.
//!
//! Each [`Topic`] has one [`LexiconEntry`] in both languages, including the
//! phrases by which [`crate::answer`] finds it in a question.

use lang::Text;

/// A building block of the language (or of working with it) that can be asked
/// about.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Topic {
    /// Functions and their parts.
    Function,
    /// The value a function answers with.
    ReturnValue,
    /// The `;` and what it does to the last line.
    Semicolon,
    /// Decimal numbers (`f64`).
    Float,
    /// `true` and `false`.
    Bool,
    /// Calculating.
    Arithmetic,
    /// The sign of a number.
    Sign,
    /// `let`.
    Variable,
    /// `let mut`.
    Mut,
    /// Comparisons.
    Comparison,
    /// `if` and `else`.
    IfElse,
    /// `else if`.
    ElseIf,
    /// `&&` and `||`.
    AndOr,
    /// Fields reached with a dot.
    Fields,
    /// Writing a function of one's own.
    OwnFunction,
    /// Brackets.
    Brackets,
    /// `report!`.
    Report,
    /// Comments.
    Comment,
    /// Lists (slices).
    List,
    /// `for` loops.
    Loops,
    /// `Option`: `Some` and `None`.
    Optional,
    /// `match`: looking into a box.
    Match,
    /// Places in a list, counted from 0.
    Index,
    /// Values bundled into one (`struct`).
    Struct,
    /// Finding mistakes.
    Debugging,
    /// A type with a fixed set of cases (`enum`).
    Enum,
    /// Functions that belong to a value (`impl`, `self`).
    Method,
    /// Changing what was borrowed (`&mut`).
    MutBorrow,
}

/// Search words and phrases per language.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Phrases {
    /// German.
    pub de: &'static [&'static str],
    /// English.
    pub en: &'static [&'static str],
}

impl Phrases {
    /// The list of the selected language.
    pub fn get(self) -> &'static [&'static str] {
        lang::t!(self.de, self.en)
    }
}

/// What the board computer says about a topic.
pub struct LexiconEntry {
    /// Name of the building block, also on its button.
    pub title: Text,
    /// Phrases that point to it in a question.
    pub words: Phrases,
    /// At most three short sentences.
    pub text: Text,
    /// Complete, runnable code.
    pub example: Text,
}

impl Topic {
    /// Number of topics.
    pub const COUNT: usize = 28;
    /// In the order of `ENTRIES`, which is the order of the variants.
    pub const ALL: [Self; Self::COUNT] = [
        Self::Function,
        Self::ReturnValue,
        Self::Semicolon,
        Self::Float,
        Self::Bool,
        Self::Arithmetic,
        Self::Sign,
        Self::Variable,
        Self::Mut,
        Self::Comparison,
        Self::IfElse,
        Self::ElseIf,
        Self::AndOr,
        Self::Fields,
        Self::OwnFunction,
        Self::Brackets,
        Self::Report,
        Self::Comment,
        Self::List,
        Self::Loops,
        Self::Optional,
        Self::Match,
        Self::Index,
        Self::Struct,
        Self::Debugging,
        Self::Enum,
        Self::Method,
        Self::MutBorrow,
    ];

    /// The entry of this topic.
    pub fn entry(self) -> &'static LexiconEntry {
        &ENTRIES[self as usize]
    }
}

static ENTRIES: [LexiconEntry; Topic::COUNT] = [
    LexiconEntry {
        title: Text::new("Funktion", "Function"),
        words: Phrases {
            de: &[
                "funktion",
                "funktionen",
                "fn",
                "pub",
                "pfeil",
                "->",
                "parameter",
                "align",
                "thrust",
                "shortest_way",
                "main_switch",
                "time_left",
            ],
            en: &[
                "function",
                "functions",
                "fn",
                "pub",
                "arrow",
                "->",
                "parameter",
                "parameters",
                "align",
                "thrust",
                "shortest_way",
                "main_switch",
                "time_left",
            ],
        },
        text: Text::new(
            "Eine Funktion ist ein Stück Programm mit einem Namen. In der Klammer steht, was sie \
               bekommt, hinter dem Pfeil, welche Art Wert sie zurückgibt. Zwischen { und } steht, \
               was sie tut.",
            "A function is a piece of program with a name. The parentheses say what it gets, and \
            after the arrow is the type of value it gives back. What it does goes between { and \
            }.",
        ),
        example: Text::new(
            "fn double_cups(cups: f64) -> f64 {\n    cups * 2.0\n}",
            "fn double_cups(cups: f64) -> f64 {\n    cups * 2.0\n}",
        ),
    },
    LexiconEntry {
        title: Text::new("Antwort (letzte Zeile)", "Answer (last line)"),
        words: Phrases {
            de: &[
                "antwort",
                "antworten",
                "letzte zeile",
                "zurückgeben",
                "zurück geben",
                "rückgabe",
                "ergebnis",
                "return",
            ],
            en: &[
                "answer",
                "last line",
                "return",
                "returns",
                "return value",
                "give back",
                "give an answer",
                "send back",
                "result",
            ],
        },
        text: Text::new(
            "Die letzte Zeile zwischen { und } ist die Antwort der Funktion. Sie steht dort ohne \
               Semikolon.",
            "The last line between { and } is the answer of the function, its return value. It \
            has no semicolon.",
        ),
        example: Text::new(
            "fn cups_in_cupboard() -> f64 {\n    6.0\n}",
            "fn cups_in_cupboard() -> f64 {\n    6.0\n}",
        ),
    },
    LexiconEntry {
        title: Text::new("Semikolon", "Semicolon"),
        words: Phrases {
            de: &["semikolon", "strichpunkt", ";"],
            en: &["semicolon", "semicolons", "semi colon", ";"],
        },
        text: Text::new(
            "Das Semikolon ; beendet eine Zeile, nach der noch etwas kommt. Die letzte Zeile, \
               also die Antwort, bekommt keins.",
            "The semicolon ; ends a line that is followed by something else. The last line, the \
            answer, does not get one.",
        ),
        example: Text::new(
            "fn tea_minutes() -> f64 {\n    let boil = 3.0;\n    let steep = 4.0;\n    \
                   boil + steep\n}",
            "fn tea_minutes() -> f64 {\n    let boil = 3.0;\n    let steep = 4.0;\n    \
                   boil + steep\n}",
        ),
    },
    LexiconEntry {
        title: Text::new("Kommazahl", "Decimal number"),
        words: Phrases {
            de: &[
                "kommazahl",
                "kommazahlen",
                "komma",
                "dezimalzahl",
                "nachkommastelle",
                "ganze zahl",
                "zahl",
                "zahlen",
                "f64",
            ],
            en: &[
                "decimal",
                "decimals",
                "decimal number",
                "decimal point",
                "comma",
                "point after",
                "whole number",
                "integer",
                "what is a number",
                "with a point",
                "float",
                "f64",
            ],
        },
        text: Text::new(
            "Kommazahlen schreibt Rust mit Punkt: 2.5 statt 2,5. Auch eine runde Zahl braucht \
               den Punkt, also 2.0. Ihre Art heißt f64.",
            "Rust writes decimal numbers with a point: 2.5. Even a round number needs the point, \
            so 2.0. This type is called f64.",
        ),
        example: Text::new(
            "fn liters_of_tea() -> f64 {\n    1.5\n}",
            "fn liters_of_tea() -> f64 {\n    1.5\n}",
        ),
    },
    LexiconEntry {
        title: Text::new("Wahr und falsch", "True and false"),
        words: Phrases {
            de: &["true", "false", "bool", "wahr", "wahr falsch", "wahrheitswert"],
            en: &[
                "true",
                "false",
                "bool",
                "boolean",
                "booleans",
                "true or false",
                "true and false",
                "yes or no",
            ],
        },
        text: Text::new(
            "true heißt ja oder an, false heißt nein oder aus. Beide schreibt man klein und ohne \
               Anführungszeichen. Ihre Art heißt bool.",
            "true means yes or on, false means no or off. Both are written in lowercase and \
            without quotation marks. Their type is called bool.",
        ),
        example: Text::new(
            "fn door_is_closed() -> bool {\n    true\n}",
            "fn door_is_closed() -> bool {\n    true\n}",
        ),
    },
    LexiconEntry {
        title: Text::new("Rechnen", "Math"),
        words: Phrases {
            de: &[
                "rechnen",
                "rechne",
                "teilen",
                "geteilt",
                "dividieren",
                "malnehmen",
                "multiplizieren",
                "addieren",
                "zusammenzählen",
                "abziehen",
                "plus",
                "+",
                "*",
                "/",
            ],
            en: &[
                "add two numbers",
                "add numbers",
                "subtract two numbers",
                "divide two numbers",
                "divide numbers",
                "multiply two numbers",
                "math",
                "calculate",
                "calculation",
                "calculating",
                "divide",
                "dividing",
                "division",
                "multiply",
                "multiplying",
                "multiplication",
                "add",
                "subtract",
                "plus",
                "times",
                "+",
                "*",
                "/",
            ],
        },
        text: Text::new(
            "Rust rechnet mit + (plus), - (minus), * (mal) und / (geteilt). Beide Seiten müssen \
               von derselben Art sein, etwa zwei Kommazahlen.",
            "Rust does math with + (plus), - (minus), * (times), and / (divided by). Both sides \
            must be of the same type, such as two decimal numbers.",
        ),
        example: Text::new(
            "fn pieces(cake: f64, guests: f64) -> f64 {\n    cake * 12.0 / \
                   guests\n}",
            "fn pieces(cake: f64, guests: f64) -> f64 {\n    cake * 12.0 / \
                   guests\n}",
        ),
    },
    LexiconEntry {
        title: Text::new("Vorzeichen", "Sign"),
        words: Phrases {
            de: &[
                "vorzeichen",
                "minus",
                "-",
                "negativ",
                "positiv",
                "umdrehen",
                "gegenteil",
                "richtung",
            ],
            en: &[
                "sign",
                "signs",
                "minus",
                "negative",
                "positive",
                "flip",
                "opposite",
                "direction",
                "-",
            ],
        },
        text: Text::new(
            "Das Vorzeichen sagt, ob eine Zahl über oder unter null liegt. Ein Minus vor einem \
               Namen dreht es um: Aus 3.0 wird -3.0, aus -3.0 wird 3.0.",
            "The sign says whether a number is above or below zero. A minus in front of a name \
            flips it: 3.0 becomes -3.0, and -3.0 becomes 3.0.",
        ),
        example: Text::new(
            "fn balance(debt: f64) -> f64 {\n    -debt\n}",
            "fn balance(debt: f64) -> f64 {\n    -debt\n}",
        ),
    },
    LexiconEntry {
        title: Text::new("Variable (let)", "Variable (let)"),
        words: Phrases {
            de: &["variable", "variablen", "let", "merken", "speichern", "zwischenergebnis"],
            en: &[
                "variable",
                "variables",
                "let",
                "remember",
                "remember a value",
                "store",
                "store a value",
                "save a value",
                "save a number",
                "save a result",
                "keep a value",
            ],
        },
        text: Text::new(
            "Mit let merkst du dir einen Wert unter einem Namen. Danach kannst du den Namen \
               statt des Werts benutzen. Die Zeile endet mit ;.",
            "With let you store a value under a name. After that you can use the name instead of \
            the value. The line ends with ;.",
        ),
        example: Text::new(
            "fn total_price() -> f64 {\n    let bread = 3.0;\n    let cheese = 4.5;\n    bread + \
                   cheese\n}",
            "fn total_price() -> f64 {\n    let bread = 3.0;\n    let cheese = 4.5;\n    bread + \
                   cheese\n}",
        ),
    },
    LexiconEntry {
        title: Text::new("Veränderbar (mut)", "Changeable (mut)"),
        words: Phrases {
            de: &["mut", "veränderbar", "ändern", "wert ändern", "überschreiben"],
            en: &[
                "mut",
                "mutable",
                "changeable",
                "change a value",
                "change the value",
                "change a variable",
                "overwrite",
                "reassign",
            ],
        },
        text: Text::new(
            "Was du mit let anlegst, bleibt fest. Mit let mut darfst du den Wert später ändern.",
            "What you create with let stays fixed. With let mut you may change the value later.",
        ),
        example: Text::new(
            "fn guests(bell_rings: bool) -> f64 {\n    let mut number = 2.0;\n    if \
                   bell_rings {\n        number = number + 1.0;\n    }\n    number\n}",
            "fn guests(bell_rings: bool) -> f64 {\n    let mut number = 2.0;\n    if \
                   bell_rings {\n        number = number + 1.0;\n    }\n    number\n}",
        ),
    },
    LexiconEntry {
        title: Text::new("Vergleich", "Comparison"),
        words: Phrases {
            de: &[
                "vergleich",
                "vergleichen",
                "kleiner",
                "größer",
                "gleich",
                "ungleich",
                "==",
                "!=",
                "<",
                ">",
                "<=",
                ">=",
            ],
            en: &[
                "compare two numbers",
                "compare numbers",
                "compare",
                "comparing",
                "comparison",
                "comparisons",
                "smaller",
                "bigger",
                "greater",
                "larger",
                "less than",
                "greater than",
                "equal",
                "equals",
                "not equal",
                "unequal",
                "==",
                "!=",
                "<",
                ">",
                "<=",
                ">=",
            ],
        },
        text: Text::new(
            "Ein Vergleich ist eine Frage, die true oder false ergibt: < kleiner, > größer, == \
               gleich, != ungleich. <= und >= lassen auch Gleichstand zu. Ein einzelnes = \
               vergleicht nicht.",
            "A comparison is a question that gives true or false: < less than, > greater than, \
            == equal, != not equal. <= and >= also allow a tie. A single = does not compare.",
        ),
        example: Text::new(
            "fn is_hot(degrees: f64) -> bool {\n    degrees >= 30.0\n}",
            "fn is_hot(degrees: f64) -> bool {\n    degrees >= 30.0\n}",
        ),
    },
    LexiconEntry {
        title: Text::new("if und else", "if and else"),
        words: Phrases {
            de: &[
                "if",
                "else",
                "if else",
                "wenn",
                "wenn dann",
                "sonst",
                "bedingung",
                "verzweigung",
                "entscheiden",
            ],
            en: &[
                "if",
                "else",
                "if else",
                "condition",
                "conditions",
                "decide",
                "decision",
                "branch",
                "otherwise",
            ],
        },
        text: Text::new(
            "Mit if entscheidet dein Programm: Wenn die Frage true ist, gilt der erste Block in \
               { }. Sonst gilt der Block nach else. Beide Blöcke liefern dieselbe Art Wert.",
            "With if your program makes a decision: if the question is true, the first block in \
            { } counts. Otherwise the block after else counts. Both blocks give the same type \
            of value.",
        ),
        example: Text::new(
            "fn umbrellas(raining: bool) -> f64 {\n    if raining {\n        1.0\n    } \
                   else {\n        0.0\n    }\n}",
            "fn umbrellas(raining: bool) -> f64 {\n    if raining {\n        1.0\n    } \
                   else {\n        0.0\n    }\n}",
        ),
    },
    LexiconEntry {
        title: Text::new("else if", "else if"),
        words: Phrases {
            de: &[
                "else if",
                "elseif",
                "elif",
                "drei fälle",
                "mehrere fälle",
                "sonst wenn",
                "noch ein fall",
            ],
            en: &[
                "else if",
                "elseif",
                "elif",
                "three cases",
                "more cases",
                "several cases",
                "another case",
                "more than two",
            ],
        },
        text: Text::new(
            "Mit else if fragst du weiter, wenn die erste Frage false war. So entstehen drei \
               oder mehr Fälle. Ganz am Ende steht else für den Rest.",
            "With else if you keep asking when the first question was false. That gives you \
            three or more cases. At the very end, else covers the rest.",
        ),
        example: Text::new(
            "fn jackets(degrees: f64) -> f64 {\n    if degrees < 5.0 {\n        2.0\n    } else if \
                   degrees < 18.0 {\n        1.0\n    } else {\n        0.0\n    }\n}",
            "fn jackets(degrees: f64) -> f64 {\n    if degrees < 5.0 {\n        2.0\n    } else if \
                   degrees < 18.0 {\n        1.0\n    } else {\n        0.0\n    }\n}",
        ),
    },
    LexiconEntry {
        title: Text::new("Und, oder, nicht", "And, or, not"),
        words: Phrases {
            de: &[
                "&&",
                "||",
                "!",
                "und oder",
                "was ist und",
                "was ist oder",
                "wie und",
                "wie oder",
                "und bedingung",
                "oder bedingung",
                "zwei bedingungen",
                "beide",
                "gleichzeitig",
                "verbinden",
                "verneinen",
                "umkehren",
            ],
            en: &[
                "&&",
                "||",
                "!",
                "and or",
                "what is and",
                "what is or",
                "how does and",
                "how does or",
                "and condition",
                "or condition",
                "two conditions",
                "two questions",
                "both",
                "at the same time",
                "combine",
                "negate",
                "negation",
                "not true",
            ],
        },
        text: Text::new(
            "&& heißt und: Beides muss stimmen. || heißt oder: Eines genügt. Ein ! davor heißt \
               nicht und dreht true und false um.",
            "&& means and: both must be true. || means or: one is enough. A ! in front means not \
            and flips true and false.",
        ),
        example: Text::new(
            "fn go_out(raining: bool, umbrella: bool) -> bool {\n    !raining || \
                   umbrella\n}",
            "fn go_out(raining: bool, umbrella: bool) -> bool {\n    !raining || \
                   umbrella\n}",
        ),
    },
    LexiconEntry {
        title: Text::new("Werte mit Punkt (Felder)", "Values with a dot (fields)"),
        words: Phrases {
            de: &[
                "feld",
                "felder",
                "sensoren",
                "s.angle",
                "s.turn_rate",
                "e.speed",
                "e.goal",
                "s.winkel",
                "s.drehrate",
                "angle",
                "winkel",
                "turn_rate",
                "drehrate",
                "speed",
                "tempo",
                "goal",
                "temperature",
                "temperatur",
                "distance",
                "abstand",
            ],
            en: &[
                "field",
                "fields",
                "sensor",
                "sensors",
                "s.angle",
                "s.turn_rate",
                "e.speed",
                "e.goal",
                "angle",
                "turn_rate",
                "turn rate",
                "speed",
                "goal",
                "temperature",
                "distance",
            ],
        },
        text: Text::new(
            "Manche Namen bündeln mehrere Werte, man nennt sie Felder. Mit einem Punkt holst du \
               einen heraus.",
            "Some names bundle several values, and these are called fields. With a dot you take \
            one of them out.",
        ),
        example: Text::new(
            "struct Tea {\n    degrees: f64,\n}\n\nfn too_hot(tea: &Tea) -> bool {\n    \
                   tea.degrees > 60.0\n}",
            "struct Tea {\n    degrees: f64,\n}\n\nfn too_hot(tea: &Tea) -> bool {\n    \
                   tea.degrees > 60.0\n}",
        ),
    },
    LexiconEntry {
        title: Text::new("Eigene Funktion", "Your own function"),
        words: Phrases {
            de: &["eigene funktion", "funktion schreiben", "neue funktion", "hilfsfunktion"],
            en: &[
                "own function",
                "my own function",
                "write a function",
                "writing a function",
                "new function",
                "helper function",
                "make a function",
            ],
        },
        text: Text::new(
            "Du darfst selbst Funktionen schreiben, um eine Frage oder Rechnung zu benennen. Du \
               rufst sie mit ihrem Namen und den Werten in Klammern auf.",
            "You may write functions of your own to give a question or a calculation a name. You \
            call them by their name, with the values in parentheses.",
        ),
        example: Text::new(
            "fn is_wet(rain: f64) -> bool {\n    rain > 0.0\n}\n\nfn boots(rain: \
                   f64) -> f64 {\n    if is_wet(rain) { 2.0 } else { 0.0 }\n}",
            "fn is_wet(rain: f64) -> bool {\n    rain > 0.0\n}\n\nfn boots(rain: \
                   f64) -> f64 {\n    if is_wet(rain) { 2.0 } else { 0.0 }\n}",
        ),
    },
    LexiconEntry {
        title: Text::new("Klammern", "Brackets and braces"),
        words: Phrases {
            de: &["klammer", "klammern", "geschweifte", "{", "}", "(", ")"],
            en: &[
                "bracket",
                "brackets",
                "brace",
                "braces",
                "curly",
                "curly braces",
                "parenthesis",
                "parentheses",
                "{",
                "}",
                "(",
                ")",
            ],
        },
        text: Text::new(
            "Jede öffnende Klammer braucht eine schließende. { } fasst Zeilen zu einem Block \
               zusammen, ( ) gibt Werte mit oder legt fest, was zuerst gerechnet wird.",
            "Every opening bracket needs a closing one. { } groups lines into a block, ( ) \
            passes values or sets what is calculated first.",
        ),
        example: Text::new(
            "fn eggs(guests: f64) -> f64 {\n    (guests + 1.0) * 2.0\n}",
            "fn eggs(guests: f64) -> f64 {\n    (guests + 1.0) * 2.0\n}",
        ),
    },
    LexiconEntry {
        title: Text::new("Nachricht (report!)", "Message (report!)"),
        words: Phrases {
            de: &[
                "report",
                "melde",
                "ausgeben",
                "ausgabe",
                "anzeigen",
                "nachricht",
                "drucken",
                "print",
                "println",
            ],
            en: &[
                "report",
                "output",
                "print",
                "printing",
                "println",
                "message",
                "log",
                "display",
                "show text",
                "show a value",
            ],
        },
        text: Text::new(
            "Mit report! schreibt dein Programm eine Nachricht ins Spiel. Das ! gehört zum Namen. \
               Bei {} im Text wird ein Wert eingesetzt.",
            "With report! your program writes a message into the game. The ! is part of the \
            name. A value is filled in wherever the text says {}.",
        ),
        example: Text::new(
            "fn shelf(cups: f64) -> f64 {\n    report!(\"Tassen: {}\", cups);\n    \
                   cups\n}",
            "fn shelf(cups: f64) -> f64 {\n    report!(\"Cups: {}\", cups);\n    \
                   cups\n}",
        ),
    },
    LexiconEntry {
        title: Text::new("Kommentar", "Comment"),
        words: Phrases {
            de: &["kommentar", "kommentare", "//", "notiz"],
            en: &["comment", "comments", "//", "note"],
        },
        text: Text::new(
            "Alles hinter // ist ein Kommentar, eine Notiz für Menschen. Das Programm übergeht \
               sie.",
            "Everything after // is a comment, a note for humans. The program ignores it.",
        ),
        example: Text::new(
            "fn spoons() -> f64 {\n    // Zwei für den Tee.\n    2.0\n}",
            "fn spoons() -> f64 {\n    // Two for the tea.\n    2.0\n}",
        ),
    },
    LexiconEntry {
        title: Text::new("Liste", "List"),
        words: Phrases {
            de: &["liste", "listen", "slice", "eckige klammern", "eintrag", "vec"],
            en: &[
                "list",
                "lists",
                "slice",
                "square brackets",
                "item",
                "items",
                "entry",
                "entries",
                "vec",
                "array",
            ],
        },
        text: Text::new(
            "Eine Liste sind viele Dinge der gleichen Art nacheinander. &[f64] heißt: eine Liste \
               von Kommazahlen, die du nur ansiehst. Mit einem Punkt fragst du sie etwas, etwa ob \
               sie leer ist, und gezählt wird ab 0.",
            "A list is many things of the same kind, one after another. &[f64] means: a list of \
            decimal numbers that you only look at. With a dot you ask it things, such as \
            whether it is empty, and counting starts at 0.",
        ),
        example: Text::new(
            "fn first_price(prices: &[f64]) -> f64 {\n    if prices.is_empty() {\n        \
                   0.0\n    } else {\n        prices[0]\n    }\n}",
            "fn first_price(prices: &[f64]) -> f64 {\n    if prices.is_empty() {\n        \
                   0.0\n    } else {\n        prices[0]\n    }\n}",
        ),
    },
    LexiconEntry {
        title: Text::new("Schleife (for)", "Loop (for)"),
        words: Phrases {
            de: &["schleife", "schleifen", "for", "for in", "wiederholen", "durchgehen"],
            en: &[
                "loop",
                "loops",
                "for loop",
                "for loops",
                "for in",
                "what is for",
                "what does for",
                "how does for",
                "use for",
                "repeat",
                "repeating",
                "go through",
                "iterate",
            ],
        },
        text: Text::new(
            "for geht eine Liste durch: Der Block in { } läuft einmal für jeden Eintrag. Was \
               du dabei sammelst, legst du vorher mit let mut an.",
            "for goes through a list: the block in { } runs once for every entry. Whatever you \
            collect along the way, you create beforehand with let mut.",
        ),
        example: Text::new(
            "fn total(prices: &[f64]) -> f64 {\n    let mut total = 0.0;\n    for price \
                   in prices {\n        total += price;\n    }\n    total\n}",
            "fn total(prices: &[f64]) -> f64 {\n    let mut total = 0.0;\n    for price \
                   in prices {\n        total += price;\n    }\n    total\n}",
        ),
    },
    LexiconEntry {
        title: Text::new("Option (vielleicht nichts)", "Option (maybe nothing)"),
        words: Phrases {
            de: &["option", "some", "none", "vielleicht", "null", "leere liste"],
            en: &[
                "option",
                "optional",
                "none",
                "maybe",
                "null",
                "empty list",
                "what is some",
                "some (",
            ],
        },
        text: Text::new(
            "Option heißt: vielleicht ist etwas da. Some(x) ist ein Fund, None ist nichts. Eine \
               Funktion mit Option antwortet immer mit einem von beiden.",
            "Option means: maybe something is there. Some(x) is a find, None is nothing. A \
            function with Option always answers with one of the two.",
        ),
        example: Text::new(
            "fn first_guest(guests: &[f64]) -> Option<f64> {\n    if guests.is_empty() \
                   {\n        None\n    } else {\n        Some(guests[0])\n    }\n}",
            "fn first_guest(guests: &[f64]) -> Option<f64> {\n    if guests.is_empty() \
                   {\n        None\n    } else {\n        Some(guests[0])\n    }\n}",
        ),
    },
    LexiconEntry {
        title: Text::new("match (Schachtel öffnen)", "match (open the box)"),
        words: Phrases {
            de: &["match", "schachtel öffnen", "auspacken", "if let", "fall fehlt", "inhalt"],
            en: &["match", "open the box", "unpack", "if let", "what is inside", "missing case"],
        },
        text: Text::new(
            "match öffnet eine Option und sagt für jeden Fall, was gilt: Some(name) holt den \
               Inhalt heraus, None ist die leere Schachtel. Kurz für nur einen Fall: if let \
               Some(name) = schachtel { }.",
            "match opens an Option and says for every case what counts: Some(name) takes out what \
            is inside, None is the empty box. Short for just one case: if let Some(name) = box \
            { }.",
        ),
        example: Text::new(
            "fn scoops(wish: Option<f64>) -> f64 {\n    match wish {\n        Some(number) => \
                   number,\n        None => 1.0,\n    }\n}",
            "fn scoops(wish: Option<f64>) -> f64 {\n    match wish {\n        Some(number) => \
                   number,\n        None => 1.0,\n    }\n}",
        ),
    },
    LexiconEntry {
        title: Text::new("Platz in der Liste", "Place in a list"),
        words: Phrases {
            de: &["platz", "index", "stelle in der liste", "wievielte", "eckige klammern"],
            en: &[
                "index",
                "place in the list",
                "position in the list",
                "square brackets",
                "which place",
                "which number is it",
            ],
        },
        text: Text::new(
            "Jeder Eintrag hat einen Platz, gezählt ab 0: list[0] ist der erste. 0..list.len() \
               sind alle Plätze nacheinander. Ein Platz ist eine ganze Zahl (usize).",
            "Every entry has a place, counted from 0: list[0] is the first. 0..list.len() are all \
            the places one after the other. A place is a whole number (usize).",
        ),
        example: Text::new(
            "fn last_long_queue(queues: &[f64]) -> Option<usize> {\n    let mut found = None;\n    \
                   for index in 0..queues.len() {\n        if queues[index] > 9.0 {\n            \
                   found = Some(index);\n        }\n    }\n    found\n}",
            "fn last_long_queue(queues: &[f64]) -> Option<usize> {\n    let mut found = None;\n    \
                   for index in 0..queues.len() {\n        if queues[index] > 9.0 {\n            \
                   found = Some(index);\n        }\n    }\n    found\n}",
        ),
    },
    LexiconEntry {
        title: Text::new("struct (Werte bündeln)", "struct (bundle values)"),
        words: Phrases {
            de: &["struct", "vector", "vektor", "bündeln", "pfeil mit drei zahlen"],
            en: &["struct", "vector", "bundle", "arrow with three numbers"],
        },
        text: Text::new(
            "Ein struct bündelt mehrere Werte unter einem Namen, neu angelegt mit Name { feld: \
               wert, ... }. Jeden Wert holst du mit dem Punkt wieder heraus.",
            "A struct bundles several values under one name, made with Name { field: value, ... }. \
            With a dot you take each value out again.",
        ),
        example: Text::new(
            "struct Spot {\n    x: f64,\n    y: f64,\n}\n\nfn one_step_right(spot: Spot) -> Spot \
                   {\n    Spot { x: spot.x + 1.0, y: spot.y }\n}",
            "struct Spot {\n    x: f64,\n    y: f64,\n}\n\nfn one_step_right(spot: Spot) -> Spot \
                   {\n    Spot { x: spot.x + 1.0, y: spot.y }\n}",
        ),
    },
    LexiconEntry {
        title: Text::new("Fehler finden", "Finding bugs"),
        words: Phrases {
            de: &["fehler finden", "fehler suchen", "fehlersuche", "sabotage", "nachrechnen"],
            en: &[
                "find the error",
                "find the bug",
                "find a bug",
                "finding bugs",
                "find errors",
                "debug",
                "debugging",
                "sabotage",
                "check by hand",
            ],
        },
        text: Text::new(
            "Nimm einen Beispielwert und geh den Code Zeile für Zeile durch, wie der Computer. \
               Schreib auf, was herauskommt, und vergleiche mit dem, was herauskommen soll.",
            "Take an example value and go through the code line by line, like the computer does. \
            Write down what comes out and compare it with what should come out.",
        ),
        example: Text::new(
            "// Soll: zwei Kekse je Gast. Mit 3 Gästen: 6.\nfn cookies(guests: f64) -> f64 \
                   {\n    guests * 2.0 // 3.0 * 2.0 ist 6.0, stimmt\n}",
            "// Goal: two cookies per guest. With 3 guests: 6.\nfn cookies(guests: f64) -> f64 \
                   {\n    guests * 2.0 // 3.0 * 2.0 is 6.0, correct\n}",
        ),
    },
    LexiconEntry {
        title: Text::new("enum (ein Fall von mehreren)", "enum (one of several cases)"),
        words: Phrases {
            de: &["enum", "situation", "fälle", "variante", "varianten", "::"],
            en: &["enum", "situation", "cases", "variant", "variants", "::"],
        },
        text: Text::new(
            "Ein enum zählt alle Fälle auf, die es gibt. Ein Fall kann eine Zahl mitbringen, wie \
               Situation::Thrust(g). Mit match behandelst du jeden.",
            "An enum lists all the cases there are. A case can carry a number, like \
            Situation::Thrust(g). With match you deal with each one.",
        ),
        example: Text::new(
            "// Zucker je Getränk.\nenum Drink {\n    Water,\n    Coffee(f64),\n}\n\nfn sugar(drink: Drink) -> f64 {\n    \
             match drink {\n        Drink::Water => 0.0,\n        Drink::Coffee(cups) => cups * \
             2.0,\n    }\n}",
            "// Sugar for each drink.\nenum Drink {\n    Water,\n    Coffee(f64),\n}\n\nfn sugar(drink: Drink) -> f64 {\n    \
             match drink {\n        Drink::Water => 0.0,\n        Drink::Coffee(cups) => cups * \
             2.0,\n    }\n}",
        ),
    },
    LexiconEntry {
        title: Text::new("Methode (impl, self)", "Method (impl, self)"),
        words: Phrases {
            de: &["methode", "methoden", "impl", "self", "cos", "to_radians", "bogenmaß", "max"],
            en: &["method", "methods", "impl", "self", "cos", "to_radians", "radians", "max"],
        },
        text: Text::new(
            "Eine Methode gehört zu einem Ding und steht in impl Name { }. self ist das Ding, das \
               gefragt wird. Auch Zahlen haben Methoden: angle.to_radians().cos().",
            "A method belongs to a thing and stands in impl Name { }. self is the thing that is \
            asked. Numbers have methods too: angle.to_radians().cos().",
        ),
        example: Text::new(
            "// Die Fläche eines Zimmers.\nstruct Room {\n    width: f64,\n    length: f64,\n}\n\nimpl Room {\n    fn floor(&self) \
             -> f64 {\n        self.width * self.length\n    }\n}",
            "// The floor of a room.\nstruct Room {\n    width: f64,\n    length: f64,\n}\n\nimpl Room {\n    fn floor(&self) \
             -> f64 {\n        self.width * self.length\n    }\n}",
        ),
    },
    LexiconEntry {
        title: Text::new("&mut (ändern dürfen)", "&mut (allowed to change)"),
        words: Phrases {
            de: &["&mut", "iter_mut", "ändern darf", "hineinschreiben", "veränderlich"],
            en: &["&mut", "iter_mut", "change them", "write into", "mutable reference"],
        },
        text: Text::new(
            "&mut heißt: Du darfst das Geliehene ändern. for thing in list gibt dir eines nach dem \
               anderen, und du schreibst thing.wert = ... Eine Antwort braucht es nicht.",
            "&mut means: you may change what you borrowed. for thing in list hands you one after \
            the other, and you write thing.value = ... No answer is needed.",
        ),
        example: Text::new(
            "// Alle Tassen vollschenken.\nstruct Cup {\n    fill: f64,\n}\n\nfn pour(cups: &mut [Cup]) {\n    for cup in cups \
             {\n        cup.fill = 1.0;\n    }\n}",
            "// Fill every cup.\nstruct Cup {\n    fill: f64,\n}\n\nfn pour(cups: &mut [Cup]) {\n    for cup in cups \
             {\n        cup.fill = 1.0;\n    }\n}",
        ),
    },
];
