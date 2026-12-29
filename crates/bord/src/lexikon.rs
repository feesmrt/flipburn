//! Die Bausteine, die der Bordcomputer erklärt, mit Beispielen aus dem Alltag.
//! Kein Beispiel löst eine Aufgabe.

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Thema {
    Funktion,
    Antwort,
    Semikolon,
    Kommazahl,
    WahrFalsch,
    Rechnen,
    Vorzeichen,
    Variable,
    Mut,
    Vergleich,
    IfElse,
    ElseIf,
    UndOder,
    Felder,
    EigeneFunktion,
    Klammern,
    Melde,
    Kommentar,
}

pub struct Eintrag {
    pub titel: &'static str,
    /// Suchwörter und Wendungen.
    pub woerter: &'static [&'static str],
    /// Höchstens drei kurze Sätze.
    pub text: &'static str,
    /// Vollständiger, lauffähiger Code.
    pub beispiel: &'static str,
}

impl Thema {
    pub const ANZAHL: usize = 18;
    /// In der Reihenfolge von [`EINTRAEGE`].
    pub const ALLE: [Self; Self::ANZAHL] = [
        Self::Funktion,
        Self::Antwort,
        Self::Semikolon,
        Self::Kommazahl,
        Self::WahrFalsch,
        Self::Rechnen,
        Self::Vorzeichen,
        Self::Variable,
        Self::Mut,
        Self::Vergleich,
        Self::IfElse,
        Self::ElseIf,
        Self::UndOder,
        Self::Felder,
        Self::EigeneFunktion,
        Self::Klammern,
        Self::Melde,
        Self::Kommentar,
    ];

    pub fn eintrag(self) -> &'static Eintrag {
        &EINTRAEGE[self as usize]
    }
}

static EINTRAEGE: [Eintrag; Thema::ANZAHL] = [
    Eintrag {
        titel: "Funktion",
        woerter: &["funktion", "funktionen", "fn", "pub", "pfeil", "->", "parameter"],
        text: "Eine Funktion ist ein Stück Programm mit einem Namen. In der Klammer steht, was sie \
               bekommt, hinter dem Pfeil, welche Art Wert sie zurückgibt. Zwischen { und } steht, \
               was sie tut.",
        beispiel: "fn doppelte_tassen(tassen: f64) -> f64 {\n    tassen * 2.0\n}",
    },
    Eintrag {
        titel: "Antwort (letzte Zeile)",
        woerter: &[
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
        beispiel: "fn tassen_im_schrank() -> f64 {\n    6.0\n}",
    },
    Eintrag {
        titel: "Semikolon",
        woerter: &["semikolon", "strichpunkt", ";"],
        text: "Das Semikolon ; beendet eine Zeile, nach der noch etwas kommt. Die letzte Zeile, \
               also die Antwort, bekommt keins.",
        beispiel: "fn tee_minuten() -> f64 {\n    let kochen = 3.0;\n    let ziehen = 4.0;\n    \
                   kochen + ziehen\n}",
    },
    Eintrag {
        titel: "Kommazahl",
        woerter: &[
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
        beispiel: "fn liter_tee() -> f64 {\n    1.5\n}",
    },
    Eintrag {
        titel: "Wahr und falsch",
        woerter: &["true", "false", "bool", "wahr", "wahr falsch", "wahrheitswert"],
        text: "true heißt ja oder an, false heißt nein oder aus. Beide schreibt man klein und ohne \
               Anführungszeichen. Ihre Art heißt bool.",
        beispiel: "fn tuer_ist_zu() -> bool {\n    true\n}",
    },
    Eintrag {
        titel: "Rechnen",
        woerter: &[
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
        beispiel: "fn kuchenstuecke(kuchen: f64, gaeste: f64) -> f64 {\n    kuchen * 12.0 / \
                   gaeste\n}",
    },
    Eintrag {
        titel: "Vorzeichen",
        woerter: &[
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
        beispiel: "fn kontostand(schulden: f64) -> f64 {\n    -schulden\n}",
    },
    Eintrag {
        titel: "Variable (let)",
        woerter: &["variable", "variablen", "let", "merken", "speichern", "zwischenergebnis"],
        text: "Mit let merkst du dir einen Wert unter einem Namen. Danach kannst du den Namen \
               statt des Werts benutzen. Die Zeile endet mit ;.",
        beispiel: "fn preis() -> f64 {\n    let brot = 3.0;\n    let kaese = 4.5;\n    brot + \
                   kaese\n}",
    },
    Eintrag {
        titel: "Veränderbar (mut)",
        woerter: &["mut", "veränderbar", "ändern", "wert ändern", "überschreiben"],
        text: "Was du mit let anlegst, bleibt fest. Mit let mut darfst du den Wert später ändern.",
        beispiel: "fn gaeste(es_klingelt: bool) -> f64 {\n    let mut zahl = 2.0;\n    if \
                   es_klingelt {\n        zahl = zahl + 1.0;\n    }\n    zahl\n}",
    },
    Eintrag {
        titel: "Vergleich",
        woerter: &[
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
        beispiel: "fn ist_heiss(grad: f64) -> bool {\n    grad >= 30.0\n}",
    },
    Eintrag {
        titel: "if und else",
        woerter: &[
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
        beispiel: "fn schirme(es_regnet: bool) -> f64 {\n    if es_regnet {\n        1.0\n    } \
                   else {\n        0.0\n    }\n}",
    },
    Eintrag {
        titel: "else if",
        woerter: &[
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
        beispiel: "fn jacken(grad: f64) -> f64 {\n    if grad < 5.0 {\n        2.0\n    } else if \
                   grad < 18.0 {\n        1.0\n    } else {\n        0.0\n    }\n}",
    },
    Eintrag {
        titel: "Und, oder, nicht",
        woerter: &[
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
        beispiel: "fn rausgehen(es_regnet: bool, schirm: bool) -> bool {\n    !es_regnet || \
                   schirm\n}",
    },
    Eintrag {
        titel: "Werte mit Punkt (Felder)",
        woerter: &["feld", "felder", "sensoren", "s.winkel", "s.drehrate", "t.tempo", "t.ziel"],
        text: "Manche Namen bündeln mehrere Werte, man nennt sie Felder. Mit einem Punkt holst du \
               einen heraus.",
        beispiel: "struct Tee {\n    grad: f64,\n}\n\nfn zu_heiss(tee: &Tee) -> bool {\n    \
                   tee.grad > 60.0\n}",
    },
    Eintrag {
        titel: "Eigene Funktion",
        woerter: &["eigene funktion", "funktion schreiben", "neue funktion", "hilfsfunktion"],
        text: "Du darfst selbst Funktionen schreiben, um eine Frage oder Rechnung zu benennen. Du \
               rufst sie mit ihrem Namen und den Werten in Klammern auf.",
        beispiel: "fn ist_nass(regen: f64) -> bool {\n    regen > 0.0\n}\n\nfn stiefel(regen: \
                   f64) -> f64 {\n    if ist_nass(regen) { 2.0 } else { 0.0 }\n}",
    },
    Eintrag {
        titel: "Klammern",
        woerter: &["klammer", "klammern", "geschweifte", "{", "}", "(", ")"],
        text: "Jede öffnende Klammer braucht eine schließende. { } fasst Zeilen zu einem Block \
               zusammen, ( ) gibt Werte mit oder legt fest, was zuerst gerechnet wird.",
        beispiel: "fn eier(gaeste: f64) -> f64 {\n    (gaeste + 1.0) * 2.0\n}",
    },
    Eintrag {
        titel: "Nachricht (melde!)",
        woerter: &[
            "melde",
            "ausgeben",
            "ausgabe",
            "anzeigen",
            "nachricht",
            "drucken",
            "print",
            "println",
        ],
        text: "Mit melde! schreibt dein Programm eine Nachricht ins Spiel. Das ! gehört zum Namen. \
               Bei {} im Text wird ein Wert eingesetzt.",
        beispiel: "fn regal(tassen: f64) -> f64 {\n    melde!(\"Tassen: {}\", tassen);\n    \
                   tassen\n}",
    },
    Eintrag {
        titel: "Kommentar",
        woerter: &["kommentar", "kommentare", "//", "notiz"],
        text: "Alles hinter // ist ein Kommentar, eine Notiz für Menschen. Das Programm übergeht \
               sie.",
        beispiel: "fn loeffel() -> f64 {\n    // Zwei für den Tee.\n    2.0\n}",
    },
];
