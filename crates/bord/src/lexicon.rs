//! Die Bausteine, die der Bordcomputer erklärt, mit Beispielen aus dem Alltag.
//! Kein Beispiel löst eine Aufgabe.

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Topic {
    Function,
    ReturnValue,
    Semicolon,
    Float,
    Bool,
    Arithmetic,
    Sign,
    Variable,
    Mut,
    Comparison,
    IfElse,
    ElseIf,
    AndOr,
    Fields,
    OwnFunction,
    Brackets,
    Report,
    Comment,
    List,
    Loops,
    Optional,
    Debugging,
}

pub struct LexiconEntry {
    pub title: &'static str,
    /// Suchwörter und Wendungen.
    pub words: &'static [&'static str],
    /// Höchstens drei kurze Sätze.
    pub text: &'static str,
    /// Vollständiger, lauffähiger Code.
    pub example: &'static str,
}

impl Topic {
    pub const COUNT: usize = 22;
    /// In der Reihenfolge von [`ENTRIES`].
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
        Self::Debugging,
    ];

    pub fn entry(self) -> &'static LexiconEntry {
        &ENTRIES[self as usize]
    }
}

static ENTRIES: [LexiconEntry; Topic::COUNT] = [
    LexiconEntry {
        title: "Funktion",
        words: &[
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
        text: "Eine Funktion ist ein Stück Programm mit einem Namen. In der Klammer steht, was sie \
               bekommt, hinter dem Pfeil, welche Art Wert sie zurückgibt. Zwischen { und } steht, \
               was sie tut.",
        example: "fn double_cups(cups: f64) -> f64 {\n    cups * 2.0\n}",
    },
    LexiconEntry {
        title: "Antwort (letzte Zeile)",
        words: &[
            "antwort",
            "antworten",
            "letzte zeile",
            "zurückgeben",
            "zurück geben",
            "rückgabe",
            "ergebnis",
            "return",
        ],
        text: "Die letzte Zeile zwischen { und } ist die Antwort der Funktion. Sie steht dort ohne \
               Semikolon.",
        example: "fn cups_in_cupboard() -> f64 {\n    6.0\n}",
    },
    LexiconEntry {
        title: "Semikolon",
        words: &["semikolon", "strichpunkt", ";"],
        text: "Das Semikolon ; beendet eine Zeile, nach der noch etwas kommt. Die letzte Zeile, \
               also die Antwort, bekommt keins.",
        example: "fn tea_minutes() -> f64 {\n    let boil = 3.0;\n    let steep = 4.0;\n    \
                   boil + steep\n}",
    },
    LexiconEntry {
        title: "Kommazahl",
        words: &[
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
        text: "Kommazahlen schreibt Rust mit Punkt: 2.5 statt 2,5. Auch eine runde Zahl braucht \
               den Punkt, also 2.0. Ihre Art heißt f64.",
        example: "fn liters_of_tea() -> f64 {\n    1.5\n}",
    },
    LexiconEntry {
        title: "Wahr und falsch",
        words: &["true", "false", "bool", "wahr", "wahr falsch", "wahrheitswert"],
        text: "true heißt ja oder an, false heißt nein oder aus. Beide schreibt man klein und ohne \
               Anführungszeichen. Ihre Art heißt bool.",
        example: "fn door_is_closed() -> bool {\n    true\n}",
    },
    LexiconEntry {
        title: "Rechnen",
        words: &[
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
        text: "Rust rechnet mit + (plus), - (minus), * (mal) und / (geteilt). Beide Seiten müssen \
               von derselben Art sein, etwa zwei Kommazahlen.",
        example: "fn pieces(cake: f64, guests: f64) -> f64 {\n    cake * 12.0 / \
                   guests\n}",
    },
    LexiconEntry {
        title: "Vorzeichen",
        words: &[
            "vorzeichen",
            "minus",
            "-",
            "negativ",
            "positiv",
            "umdrehen",
            "gegenteil",
            "richtung",
        ],
        text: "Das Vorzeichen sagt, ob eine Zahl über oder unter null liegt. Ein Minus vor einem \
               Namen dreht es um: Aus 3.0 wird -3.0, aus -3.0 wird 3.0.",
        example: "fn balance(debt: f64) -> f64 {\n    -debt\n}",
    },
    LexiconEntry {
        title: "Variable (let)",
        words: &["variable", "variablen", "let", "merken", "speichern", "zwischenergebnis"],
        text: "Mit let merkst du dir einen Wert unter einem Namen. Danach kannst du den Namen \
               statt des Werts benutzen. Die Zeile endet mit ;.",
        example: "fn total_price() -> f64 {\n    let bread = 3.0;\n    let cheese = 4.5;\n    bread + \
                   cheese\n}",
    },
    LexiconEntry {
        title: "Veränderbar (mut)",
        words: &["mut", "veränderbar", "ändern", "wert ändern", "überschreiben"],
        text: "Was du mit let anlegst, bleibt fest. Mit let mut darfst du den Wert später ändern.",
        example: "fn guests(bell_rings: bool) -> f64 {\n    let mut number = 2.0;\n    if \
                   bell_rings {\n        number = number + 1.0;\n    }\n    number\n}",
    },
    LexiconEntry {
        title: "Vergleich",
        words: &[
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
        text: "Ein Vergleich ist eine Frage, die true oder false ergibt: < kleiner, > größer, == \
               gleich, != ungleich. <= und >= lassen auch Gleichstand zu. Ein einzelnes = \
               vergleicht nicht.",
        example: "fn is_hot(degrees: f64) -> bool {\n    degrees >= 30.0\n}",
    },
    LexiconEntry {
        title: "if und else",
        words: &[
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
        text: "Mit if entscheidet dein Programm: Wenn die Frage true ist, gilt der erste Block in \
               { }. Sonst gilt der Block nach else. Beide Blöcke liefern dieselbe Art Wert.",
        example: "fn umbrellas(raining: bool) -> f64 {\n    if raining {\n        1.0\n    } \
                   else {\n        0.0\n    }\n}",
    },
    LexiconEntry {
        title: "else if",
        words: &[
            "else if",
            "elseif",
            "elif",
            "drei fälle",
            "mehrere fälle",
            "sonst wenn",
            "noch ein fall",
        ],
        text: "Mit else if fragst du weiter, wenn die erste Frage false war. So entstehen drei \
               oder mehr Fälle. Ganz am Ende steht else für den Rest.",
        example: "fn jackets(degrees: f64) -> f64 {\n    if degrees < 5.0 {\n        2.0\n    } else if \
                   degrees < 18.0 {\n        1.0\n    } else {\n        0.0\n    }\n}",
    },
    LexiconEntry {
        title: "Und, oder, nicht",
        words: &[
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
        text: "&& heißt und: Beides muss stimmen. || heißt oder: Eines genügt. Ein ! davor heißt \
               nicht und dreht true und false um.",
        example: "fn go_out(raining: bool, umbrella: bool) -> bool {\n    !raining || \
                   umbrella\n}",
    },
    LexiconEntry {
        title: "Werte mit Punkt (Felder)",
        words: &[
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
        text: "Manche Namen bündeln mehrere Werte, man nennt sie Felder. Mit einem Punkt holst du \
               einen heraus.",
        example: "struct Tea {\n    degrees: f64,\n}\n\nfn too_hot(tea: &Tea) -> bool {\n    \
                   tea.degrees > 60.0\n}",
    },
    LexiconEntry {
        title: "Eigene Funktion",
        words: &["eigene funktion", "funktion schreiben", "neue funktion", "hilfsfunktion"],
        text: "Du darfst selbst Funktionen schreiben, um eine Frage oder Rechnung zu benennen. Du \
               rufst sie mit ihrem Namen und den Werten in Klammern auf.",
        example: "fn is_wet(rain: f64) -> bool {\n    rain > 0.0\n}\n\nfn boots(rain: \
                   f64) -> f64 {\n    if is_wet(rain) { 2.0 } else { 0.0 }\n}",
    },
    LexiconEntry {
        title: "Klammern",
        words: &["klammer", "klammern", "geschweifte", "{", "}", "(", ")"],
        text: "Jede öffnende Klammer braucht eine schließende. { } fasst Zeilen zu einem Block \
               zusammen, ( ) gibt Werte mit oder legt fest, was zuerst gerechnet wird.",
        example: "fn eggs(guests: f64) -> f64 {\n    (guests + 1.0) * 2.0\n}",
    },
    LexiconEntry {
        title: "Nachricht (report!)",
        words: &[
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
        text: "Mit report! schreibt dein Programm eine Nachricht ins Spiel. Das ! gehört zum Namen. \
               Bei {} im Text wird ein Wert eingesetzt.",
        example: "fn shelf(cups: f64) -> f64 {\n    report!(\"Tassen: {}\", cups);\n    \
                   cups\n}",
    },
    LexiconEntry {
        title: "Kommentar",
        words: &["kommentar", "kommentare", "//", "notiz"],
        text: "Alles hinter // ist ein Kommentar, eine Notiz für Menschen. Das Programm übergeht \
               sie.",
        example: "fn spoons() -> f64 {\n    // Zwei für den Tee.\n    2.0\n}",
    },
    LexiconEntry {
        title: "Liste",
        words: &["liste", "listen", "slice", "eckige klammern", "eintrag", "vec"],
        text: "Eine Liste sind viele Dinge der gleichen Art nacheinander. &[f64] heißt: eine Liste \
               von Kommazahlen, die du nur ansiehst. Mit einem Punkt fragst du sie etwas, etwa ob \
               sie leer ist, und gezählt wird ab 0.",
        example: "fn first_price(prices: &[f64]) -> f64 {\n    if prices.is_empty() {\n        \
                   0.0\n    } else {\n        prices[0]\n    }\n}",
    },
    LexiconEntry {
        title: "Schleife (for)",
        words: &["schleife", "schleifen", "for", "for in", "wiederholen", "durchgehen"],
        text: "for geht eine Liste durch: Der Block in { } läuft einmal für jeden Eintrag. Was \
               du dabei sammelst, legst du vorher mit let mut an.",
        example: "fn total(prices: &[f64]) -> f64 {\n    let mut total = 0.0;\n    for price \
                   in prices {\n        total += price;\n    }\n    total\n}",
    },
    LexiconEntry {
        title: "Option (vielleicht nichts)",
        words: &["option", "some", "none", "vielleicht", "null", "leere liste"],
        text: "Option heißt: vielleicht ist etwas da. Some(x) ist ein Fund, None ist nichts. Eine \
               Funktion mit Option antwortet immer mit einem von beiden.",
        example: "fn first_guest(guests: &[f64]) -> Option<f64> {\n    if guests.is_empty() \
                   {\n        None\n    } else {\n        Some(guests[0])\n    }\n}",
    },
    LexiconEntry {
        title: "Fehler finden",
        words: &["fehler finden", "fehler suchen", "fehlersuche", "sabotage", "nachrechnen"],
        text: "Nimm einen Beispielwert und geh den Code Zeile für Zeile durch, wie der Computer. \
               Schreib auf, was herauskommt, und vergleiche mit dem, was herauskommen soll.",
        example: "// Soll: zwei Kekse je Gast. Mit 3 Gästen: 6.\nfn cookies(guests: f64) -> f64 \
                   {\n    guests * 2.0 // 3.0 * 2.0 ist 6.0, stimmt\n}",
    },
];
