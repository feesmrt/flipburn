//! Zu jeder gelösten Aufgabe ein Kniff: dieselbe Aufgabe kürzer oder klarer.
//! Verrät Lösungen, darum nur für Geschafftes.

use crate::System;

pub struct Trick {
    pub title: &'static str,
    /// Höchstens drei kurze Sätze.
    pub text: &'static str,
    /// Funktionsrümpfe, beide lösen die Aufgabe.
    pub before_code: &'static str,
    pub after_code: &'static str,
}

/// Der Kniff zu einer Aufgabe, ab 0.
pub fn trick(system: System, number: usize) -> Option<&'static Trick> {
    TRICKS[system.number()].get(number)
}

static TRICKS: [[Trick; 3]; System::COUNT] = [
    [
        Trick {
            title: "Ohne return",
            text: "Viele Sprachen brauchen return für die Antwort. In Rust genügt der Wert in der \
                   letzten Zeile. return nimmt man nur, um eine Funktion früher zu verlassen.",
            before_code: "return true;",
            after_code: "true",
        },
        Trick {
            title: "Zwischenschritt sparen",
            text: "Was du nur einmal brauchst, musst du dir nicht mit let merken. Die Rechnung \
                   selbst darf die Antwort sein.",
            before_code: "let hours = charge / consumption;\nhours",
            after_code: "charge / consumption",
        },
        Trick {
            title: "Der Vergleich ist die Antwort",
            text: "Ein Vergleich ergibt schon true oder false. Ein if, das nur true oder false \
                   zurückgibt, kannst du deshalb weglassen.",
            before_code: "if hours < 2.0 {\n    true\n} else {\n    false\n}",
            after_code: "hours < 2.0",
        },
    ],
    [
        Trick {
            title: "Aus wahr wird 1.0",
            text: "f64::from macht aus true die Zahl 1.0 und aus false 0.0. Links minus rechts \
                   ergibt dann alle vier Fälle, auch beide zugleich: 1.0 - 1.0 ist 0.0.",
            before_code: "if left == right {\n    0.0\n} else if left {\n    1.0\n} else {\n    \
                     -1.0\n}",
            after_code: "f64::from(left) - f64::from(right)",
        },
        Trick {
            title: "Rechnen statt fragen",
            text: "Ein Minus davor dreht jedes Vorzeichen um, du musst die Fälle nicht einzeln \
                   abfragen. Nebenbei bremst es sanfter: wenig Drehung, wenig Kraft.",
            before_code: "if turn_rate > 0.0 {\n    -1.0\n} else if turn_rate < 0.0 {\n    1.0\n} else \
                     {\n    0.0\n}",
            after_code: "-turn_rate",
        },
        Trick {
            title: "Begrenzen mit clamp",
            text: "clamp hält eine Zahl zwischen zwei Grenzen fest. Für nur eine Grenze gibt es \
                   min und max.",
            before_code: "if lever < 0.0 {\n    0.0\n} else if lever > 1.0 {\n    1.0\n} else {\n    \
                     lever\n}",
            after_code: "lever.clamp(0.0, 1.0)",
        },
    ],
    [
        Trick {
            title: "Zahlen einen Namen geben",
            text: "Das ist nicht kürzer, aber klarer: const gibt einem festen Wert einen Namen in \
                   Großbuchstaben. Wer den Code liest, weiß dann, was die Zahl bedeutet.",
            before_code: "0.3",
            after_code: "const PUSH: f64 = 0.3;\nPUSH",
        },
        Trick {
            title: "Ohne if mit rem_euclid",
            text: "rem_euclid ist der Rest beim Teilen und nie negativ, auch nicht bei negativen \
                   Zahlen. So bleibt jeder Winkel im Kreis, ganz ohne if.",
            before_code: "if degrees > 180.0 {\n    degrees - 360.0\n} else {\n    degrees\n}",
            after_code: "180.0 - (180.0 - degrees).rem_euclid(360.0)",
        },
        Trick {
            title: "Felder auspacken",
            text: "Mit let und dem Namen Sensors holst du alle Werte auf einmal heraus. Danach \
                   geht es ohne s. davor, das lohnt sich bei längeren Rechnungen.",
            before_code: "let force = s.angle * 0.1 - s.turn_rate * 0.5;\nforce",
            after_code: "let &Sensors { angle, turn_rate } = s;\nangle * 0.1 - turn_rate * 0.5",
        },
    ],
    [
        Trick {
            title: "Sanft anfahren mit min",
            text: "Wer sanft anfahren will, braucht kein if: min nimmt die kleinere von zwei \
                   Zahlen. So steigt der Schub mit dem Tempo und bleibt bei 1.0 stehen.",
            before_code: "if e.speed < 8.0 {\n    0.2 + e.speed / 10.0\n} else {\n    1.0\n}",
            after_code: "(0.2 + e.speed / 10.0).min(1.0)",
        },
        Trick {
            title: "Die Liste zusammenzählen",
            text: "Stehen Werte in [ ], zählt iter().sum() sie zusammen. Bei hundert Fühlern \
                   bleibt die Zeile so kurz wie bei drei.",
            before_code: "(a + b + c) / 3.0",
            after_code: "[a, b, c].iter().sum::<f64>() / 3.0",
        },
        Trick {
            title: "Fälle ordnen mit match",
            text: "match prüft Fälle von oben nach unten, der erste passende gilt. Das _ steht für \
                   alles, hinter if steht die Bedingung. Bei vielen Fällen ist das \
                   übersichtlicher als eine Kette aus else if.",
            before_code: "if e.speed < e.goal && e.temperature < 900.0 {\n    1.0\n} else if e.speed < \
                     e.goal {\n    0.6\n} else {\n    0.0\n}",
            after_code: "match e.temperature {\n    _ if e.speed >= e.goal => 0.0,\n    degrees if degrees < \
                      900.0 => 1.0,\n    _ => 0.6,\n}",
        },
    ],
    [
        Trick {
            title: "len statt Zähler",
            text: "Eine Liste weiß, wie viele Einträge sie hat. Selbst zählen musst du nur, wenn \
                   nicht alle zählen sollen.",
            before_code: "let mut counter = 0;\nfor _ in objects {\n    counter += 1;\n}\ncounter",
            after_code: "objects.len()",
        },
        Trick {
            title: "Sieben und zählen",
            text: "iter() geht die Liste durch, filter behält nur, was passt, und count zählt \
                   den Rest. |o| heißt: für jedes Objekt, hier o genannt.",
            before_code: "let mut counter = 0;\nfor object in objects {\n    if object.distance < 1.0 \
                     {\n        counter += 1;\n    }\n}\ncounter",
            after_code: "objects.iter().filter(|o| o.distance < 1.0).count()",
        },
        Trick {
            title: "Das Kleinste mit min_by",
            text: "min_by sucht den kleinsten Eintrag und sagt von selbst None, wenn die Liste \
                   leer ist. total_cmp vergleicht zwei Kommazahlen.",
            before_code: "let mut closest = None;\nlet mut smallest = f64::INFINITY;\nfor object in \
                     objects {\n    if object.distance < smallest {\n        smallest = \
                     object.distance;\n        closest = Some(object);\n    }\n}\nclosest",
            after_code: "objects.iter().min_by(|a, b| a.distance.total_cmp(&b.distance))",
        },
    ],
];
