//! Zu jeder gelösten Aufgabe ein Kniff: dieselbe Aufgabe kürzer oder klarer.
//! Verrät Lösungen, darum nur für Geschafftes.

use crate::System;

pub struct Kniff {
    pub titel: &'static str,
    /// Höchstens drei kurze Sätze.
    pub text: &'static str,
    /// Funktionsrümpfe, beide lösen die Aufgabe.
    pub vorher: &'static str,
    pub nachher: &'static str,
}

/// Der Kniff zu einer Aufgabe, ab 0.
pub fn kniff(system: System, nummer: usize) -> Option<&'static Kniff> {
    KNIFFE[system.nummer()].get(nummer)
}

static KNIFFE: [[Kniff; 3]; System::ANZAHL] = [
    [
        Kniff {
            titel: "Ohne return",
            text: "Viele Sprachen brauchen return für die Antwort. In Rust genügt der Wert in der \
                   letzten Zeile. return nimmt man nur, um eine Funktion früher zu verlassen.",
            vorher: "return true;",
            nachher: "true",
        },
        Kniff {
            titel: "Zwischenschritt sparen",
            text: "Was du nur einmal brauchst, musst du dir nicht mit let merken. Die Rechnung \
                   selbst darf die Antwort sein.",
            vorher: "let stunden = ladung / verbrauch;\nstunden",
            nachher: "ladung / verbrauch",
        },
        Kniff {
            titel: "Der Vergleich ist die Antwort",
            text: "Ein Vergleich ergibt schon true oder false. Ein if, das nur true oder false \
                   zurückgibt, kannst du deshalb weglassen.",
            vorher: "if stunden < 2.0 {\n    true\n} else {\n    false\n}",
            nachher: "stunden < 2.0",
        },
    ],
    [
        Kniff {
            titel: "Aus wahr wird 1.0",
            text: "f64::from macht aus true die Zahl 1.0 und aus false 0.0. Links minus rechts \
                   ergibt dann alle vier Fälle, auch beide zugleich: 1.0 - 1.0 ist 0.0.",
            vorher: "if links == rechts {\n    0.0\n} else if links {\n    1.0\n} else {\n    \
                     -1.0\n}",
            nachher: "f64::from(links) - f64::from(rechts)",
        },
        Kniff {
            titel: "Rechnen statt fragen",
            text: "Ein Minus davor dreht jedes Vorzeichen um, du musst die Fälle nicht einzeln \
                   abfragen. Nebenbei bremst es sanfter: wenig Drehung, wenig Kraft.",
            vorher: "if drehrate > 0.0 {\n    -1.0\n} else if drehrate < 0.0 {\n    1.0\n} else \
                     {\n    0.0\n}",
            nachher: "-drehrate",
        },
        Kniff {
            titel: "Begrenzen mit clamp",
            text: "clamp hält eine Zahl zwischen zwei Grenzen fest. Für nur eine Grenze gibt es \
                   min und max.",
            vorher: "if hebel < 0.0 {\n    0.0\n} else if hebel > 1.0 {\n    1.0\n} else {\n    \
                     hebel\n}",
            nachher: "hebel.clamp(0.0, 1.0)",
        },
    ],
    [
        Kniff {
            titel: "Zahlen einen Namen geben",
            text: "Das ist nicht kürzer, aber klarer: const gibt einem festen Wert einen Namen in \
                   Großbuchstaben. Wer den Code liest, weiß dann, was die Zahl bedeutet.",
            vorher: "0.3",
            nachher: "const SCHWUNG: f64 = 0.3;\nSCHWUNG",
        },
        Kniff {
            titel: "Nur das Vorzeichen",
            text: "signum macht aus jeder Zahl über null 1.0 und aus jeder darunter -1.0. Mal 0.3 \
                   genommen ersetzt das die ganze Abfrage.",
            vorher: "if s.winkel > 0.0 {\n    0.3\n} else {\n    -0.3\n}",
            nachher: "0.3 * s.winkel.signum()",
        },
        Kniff {
            titel: "Felder auspacken",
            text: "Mit let und dem Namen Sensoren holst du alle Werte auf einmal heraus. Danach \
                   geht es ohne s. davor, das lohnt sich bei längeren Rechnungen.",
            vorher: "let kraft = s.winkel * 0.1 - s.drehrate * 0.5;\nkraft",
            nachher: "let &Sensoren { winkel, drehrate } = s;\nwinkel * 0.1 - drehrate * 0.5",
        },
    ],
    [
        Kniff {
            titel: "Sanft anfahren mit min",
            text: "Wer sanft anfahren will, braucht kein if: min nimmt die kleinere von zwei \
                   Zahlen. So steigt der Schub mit dem Tempo und bleibt bei 1.0 stehen.",
            vorher: "if t.tempo < 8.0 {\n    0.2 + t.tempo / 10.0\n} else {\n    1.0\n}",
            nachher: "(0.2 + t.tempo / 10.0).min(1.0)",
        },
        Kniff {
            titel: "Vergleich wird Schub",
            text: "Auch ein Vergleich ist true oder false. f64::from macht daraus 1.0 oder 0.0, \
                   also vollen Schub oder keinen.",
            vorher: "if t.tempo < t.ziel {\n    1.0\n} else {\n    0.0\n}",
            nachher: "f64::from(t.tempo < t.ziel)",
        },
        Kniff {
            titel: "Fälle ordnen mit match",
            text: "match prüft Fälle von oben nach unten, der erste passende gilt. Das _ steht für \
                   alles, hinter if steht die Bedingung. Bei vielen Fällen ist das \
                   übersichtlicher als eine Kette aus else if.",
            vorher: "if t.tempo < t.ziel && t.temperatur < 900.0 {\n    1.0\n} else if t.tempo < \
                     t.ziel {\n    0.6\n} else {\n    0.0\n}",
            nachher: "match t.temperatur {\n    _ if t.tempo >= t.ziel => 0.0,\n    grad if grad < \
                      900.0 => 1.0,\n    _ => 0.6,\n}",
        },
    ],
];
