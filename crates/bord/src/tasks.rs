//! Die Aufgaben an den Spieler und ihre Prüfung.
//!
//! Gefüttert wird mit einem Messwert je Regelschritt, nicht je Bild; so hängt
//! das Ergebnis nicht von Bildrate oder Zeitraffer ab.

use crate::Topic::{
    self, AndOr, Arithmetic, Bool, Brackets, Comparison, Debugging, ElseIf, Fields, Float, IfElse,
    List, Loops, Mut, Optional, OwnFunction, ReturnValue, Semicolon, Sign, Variable,
};

pub struct Task {
    /// Die Funktion, an der man dafür schreibt.
    pub function: &'static str,
    pub title: &'static str,
    pub instruction: &'static str,
    /// Werden einzeln aufgedeckt, der letzte zeigt fast die Lösung.
    pub tips: [&'static str; 3],
    /// Feste Testwerte, geprüft gleich nach dem Laden.
    pub(crate) cases: &'static [Case],
    /// Geschafft erst, wenn es auch im Flug gelingt.
    pub needs_flight: bool,
    /// Die Bausteine, die man dafür braucht.
    pub needs: &'static [Topic],
    /// Stößt zum Denken an, ohne Code.
    pub approach_hint: &'static str,
}

/// Was eine Funktion bei bestimmten Werten antworten soll.
pub(crate) enum Expect {
    /// Gleich dieser Zahl, `bool` als 0.0 oder 1.0, mit Rundung.
    Equals(f64),
    Negative,
    Positive,
    /// Das Objekt mit dieser Nummer in der Liste, `None`: keines.
    Object(Option<usize>),
}

/// Eine feste Testliste: Name und Abstand.
pub(crate) type TestList = &'static [(&'static str, f64)];

/// Ein Aufruf: Nummer der Funktion im System und ihre Werte.
pub(crate) struct Case {
    pub function: usize,
    pub args: [f64; 3],
    /// Die Liste des Scanners, sonst leer.
    pub list: TestList,
    pub expected: Expect,
}

const fn case(function: usize, a: f64, b: f64, expected: Expect) -> Case {
    Case { function, args: [a, b, 0.0], list: &[], expected }
}

const fn case3(function: usize, a: f64, b: f64, c: f64, expected: Expect) -> Case {
    Case { function, args: [a, b, c], list: &[], expected }
}

const fn list_case(function: usize, list: TestList, expected: Expect) -> Case {
    Case { function, args: [0.0; 3], list, expected }
}

use Expect::{Equals, Negative, Object, Positive};

pub(crate) const EMERGENCY_POWER: [Task; 3] = [
    Task {
        function: "main_switch",
        title: "Hauptschalter",
        instruction: "Das Schiff ist dunkel. Drücke den Punkt (.), ändere in main_switch (Hauptschalter) das false \
                  zu true und speichere mit Cmd+S (Windows und Linux: Strg+S).",
        tips: [
            "Zwischen { und } steht die Antwort der Funktion. Gerade antwortet sie false: Der \
             Schalter ist aus.",
            "Für an und aus kennt Rust die beiden Wörter true und false, klein geschrieben.",
            "Ersetze die Zeile false durch: true",
        ],
        cases: &[case(0, 0.0, 0.0, Equals(1.0))],
        needs_flight: false,
        needs: &[ReturnValue, Bool],
        approach_hint: "Was soll der Schalter antworten, damit Strom fließt: ja oder nein?",
    },
    Task {
        function: "time_left",
        title: "Restzeit",
        instruction: "time_left (Restzeit) soll ausrechnen, wie viele Stunden die Batterie reicht: charge (Ladung) ist, \
                  was drin ist, consumption (Verbrauch), was je Stunde weggeht.",
        tips: [
            "Beispiel: Sind 12 in der Batterie und 3 gehen je Stunde weg, reicht sie 4 Stunden.",
            "Das ist Teilen. In Rust teilt man mit dem Schrägstrich /.",
            "charge / consumption",
        ],
        cases: &[
            case(1, 12.0, 3.0, Equals(4.0)),
            case(1, 10.0, 4.0, Equals(2.5)),
            case(1, 3.0, 2.0, Equals(1.5)),
        ],
        needs_flight: false,
        needs: &[ReturnValue, Arithmetic],
        approach_hint: "Wie würdest du es im Kopf rechnen, wenn 12 da sind und je Stunde 3 weggehen? \
                 Genau diese Rechnung schreibst du mit den beiden Namen.",
    },
    Task {
        function: "warning",
        title: "Warnung",
        instruction: "warning (Warnung) soll true antworten, wenn hours (Stunden, die die \
                  Batterie noch reicht) unter 2 liegt, sonst false.",
        tips: [
            "Du vergleichst hours mit einer Zahl. Rust will hier eine Kommazahl: 2.0 statt 2.",
            "Kleiner als schreibt man <. Ein Vergleich ist selbst schon true oder false, du \
             brauchst nicht einmal ein if.",
            "hours < 2.0",
        ],
        cases: &[
            case(2, 0.5, 0.0, Equals(1.0)),
            case(2, 1.9, 0.0, Equals(1.0)),
            case(2, 2.1, 0.0, Equals(0.0)),
            case(2, 8.0, 0.0, Equals(0.0)),
        ],
        needs_flight: false,
        needs: &[Comparison, Float, Bool],
        approach_hint: "Die Warnung ist eine Ja-Nein-Frage über hours. Wie würdest du sie in \
                 Worten stellen?",
    },
];

pub(crate) const MANUAL_CONTROL: [Task; 3] = [
    Task {
        function: "turn",
        title: "Drehen",
        instruction: "turn (drehen) soll 1.0 antworten, wenn nur left (links) gedrückt ist, -1.0, wenn nur right (rechts), \
                  und 0.0, wenn keine oder beide gedrückt sind. Danach: Esc, dann A oder D.",
        tips: [
            "Mit if, else if und else unterscheidest du drei Fälle.",
            "Am einfachsten zuerst der Fall für 0.0: Er gilt, wenn left == right ist, also \
             beide gedrückt oder beide nicht.",
            "if left == right { 0.0 } else if left { 1.0 } else { -1.0 }",
        ],
        cases: &[
            case(0, 1.0, 0.0, Equals(1.0)),
            case(0, 0.0, 1.0, Equals(-1.0)),
            case(0, 0.0, 0.0, Equals(0.0)),
            case(0, 1.0, 1.0, Equals(0.0)),
        ],
        needs_flight: false,
        needs: &[IfElse, ElseIf, Comparison, AndOr, Float],
        approach_hint: "Schreib dir die vier Möglichkeiten auf: nichts, nur links, nur rechts, \
                 beide. Welche davon bekommen dieselbe Antwort?",
    },
    Task {
        function: "hold",
        title: "Anhalten mit H",
        instruction: "hold (halten) soll gegen die Drehung steuern, die turn_rate (Drehrate) nennt, und bei 0.0 nichts tun. Dann zeig es im \
                  Flug: Terminal mit Esc schließen, A etwa eine Sekunde drücken, dann H.",
        tips: [
            "Das Vorzeichen von turn_rate sagt die Richtung. Deine Antwort braucht das andere \
             Vorzeichen.",
            "Du kannst mit if vergleichen (turn_rate > 0.0) oder einfach turn_rate mit einem Minus \
             davor zurückgeben.",
            "-turn_rate",
        ],
        cases: &[
            case(1, 5.0, 0.0, Negative),
            case(1, -5.0, 0.0, Positive),
            case(1, 0.5, 0.0, Negative),
            case(1, -0.5, 0.0, Positive),
            case(1, 0.0, 0.0, Equals(0.0)),
        ],
        needs_flight: true,
        needs: &[Sign, IfElse, Comparison],
        approach_hint: "Das Schiff dreht sich in eine Richtung. In welche müssen die Düsen dann drücken?",
    },
    Task {
        function: "throttle",
        title: "Schubhebel",
        instruction: "throttle (Schubhebel) soll lever (den Hebel) begrenzen: unter 0.0 gibt es 0.0, über 1.0 gibt es \
                  1.0, dazwischen genau den Wert des Hebels. V und C kannst du nach Esc schon \
                  ausprobieren.",
        tips: [
            "Wieder drei Fälle: zu klein, zu groß und passend.",
            "Der erste Fall: if lever < 0.0 { 0.0 }. Danach kommt else if für zu groß und else \
             für den Rest.",
            "if lever < 0.0 { 0.0 } else if lever > 1.0 { 1.0 } else { lever }",
        ],
        cases: &[
            case(2, -0.5, 0.0, Equals(0.0)),
            case(2, 0.0, 0.0, Equals(0.0)),
            case(2, 0.3, 0.0, Equals(0.3)),
            case(2, 0.8, 0.0, Equals(0.8)),
            case(2, 1.0, 0.0, Equals(1.0)),
            case(2, 1.5, 0.0, Equals(1.0)),
        ],
        needs_flight: false,
        needs: &[IfElse, ElseIf, Comparison, Float],
        approach_hint: "Es gibt drei Lagen für den Hebel. Was soll in jeder davon herauskommen?",
    },
];

pub const ATTITUDE: [Task; 3] = [
    Task {
        function: "align",
        title: "Lebenszeichen",
        instruction: "Bring die Nase in Bewegung, auf das Ziel zu. Ändere dazu, was deine Funktion \
                  zurückgibt, speichere und klicke unten eine Richtung an, etwa PROGRAD (ohne \
                  Terminal: Tasten 5 bis 9).",
        tips: [
            "Die letzte Zeile der Funktion ist die Kraft deiner Düsen. Bei 0.0 sind sie aus.",
            "Probiere eine Zahl zwischen 0.0 und 1.0. Rust will eine Kommazahl, also mit Punkt: \
             1.0 statt 1.",
            "Ersetze die Zeile 0.0 durch: 0.3",
        ],
        cases: &[],
        needs_flight: true,
        needs: &[ReturnValue, Float],
        approach_hint: "Welche Zahl steht gerade in der letzten Zeile, und was tun die Düsen bei \
                 dieser Zahl?",
    },
    Task {
        function: "shortest_way",
        title: "Sabotage im Kompass",
        instruction: "Jemand hat shortest_way (kürzester Weg) verändert: Zwei Stellen sind falsch. Geh Zeile für \
                  Zeile mit einem Beispiel durch, etwa 270: Was kommt heraus, was sollte es?",
        tips: [
            "Nimm auch 170: Der Weg ist kurz genug, es sollte 170 bleiben. Welcher Block läuft \
             bei dir, und was macht er daraus?",
            "Erst ab der Hälfte des Kreises ist der andere Weg kürzer. Und wer eine ganze Runde \
             zurückdreht, zieht 360 ab.",
            "Ersetze den Inhalt durch: if degrees > 180.0 {\n    degrees - 360.0\n} else {\n    \
             degrees\n}",
        ],
        cases: &[
            case(1, 270.0, 0.0, Equals(-90.0)),
            case(1, 350.0, 0.0, Equals(-10.0)),
            case(1, 170.0, 0.0, Equals(170.0)),
            case(1, 180.0, 0.0, Equals(180.0)),
            case(1, 90.0, 0.0, Equals(90.0)),
            case(1, 0.0, 0.0, Equals(0.0)),
        ],
        needs_flight: false,
        needs: &[Debugging, IfElse, Comparison, Arithmetic, Float],
        approach_hint: "Spiel Computer: Setz eine Zahl für degrees ein und lies Zeile für Zeile. Passt \
                 das Ergebnis zu dem, was der Kompass meint?",
    },
    Task {
        function: "align",
        title: "Anhalten",
        instruction: "Dreh zum Ziel und bleib dort stehen: 5 Sekunden lang höchstens 2° daneben \
                  und höchstens 0,5° je Sekunde Drehung. Wähle dafür eine Richtung, die nicht \
                  schon vor der Nase liegt.",
        tips: [
            "Im Weltraum bremst nichts von selbst. Wer schwungvoll ankommt, fliegt vorbei: Du \
             musst rechtzeitig gegen die Drehung steuern, also mit s.turn_rate rechnen.",
            "Rechne zwei Teile zusammen: Einer zieht zum Ziel (aus s.angle), einer bremst (aus \
             s.turn_rate, mit Minus). Mit let force = ...; merkst du dir das Ergebnis.",
            "let force = s.angle * 0.1 - s.turn_rate * 0.5;\nforce",
        ],
        cases: &[],
        needs_flight: true,
        needs: &[Fields, Arithmetic, Variable, Semicolon, Float],
        approach_hint: "Beim Einparken lenkst du zum Ziel und bremst vorher ab. Welcher Messwert \
                 sagt, wohin, und welcher, wie schnell?",
    },
];

pub(crate) const ENGINE: [Task; 3] = [
    Task {
        function: "thrust",
        title: "Zündung",
        instruction: "Gib in thrust (Schub) Schub, speichere, schließe mit Esc und drücke Komma (,) oder unten \
                  den Knopf ZÜNDEN. Geschafft ab 5 m/s; X bricht ab.",
        tips: [
            "Die letzte Zeile ist die Antwort: So viel Schub will dein Programm. Bei 0.0 ist das \
             Triebwerk aus.",
            "1.0 ist voller Schub, 0.5 halber. Rust will eine Kommazahl, mit Punkt.",
            "Ersetze die Zeile 0.0 durch: 1.0",
        ],
        cases: &[],
        needs_flight: true,
        needs: &[ReturnValue, Float],
        approach_hint: "Die Antwort ist der Schub. Wie viel soll es sein?",
    },
    Task {
        function: "mean",
        title: "Sabotage im Fühler",
        instruction: "Jemand hat mean (Mittelwert) verändert: Zwei Stellen sind falsch. Geh die Zeile mit \
                  Beispielen durch, etwa 10, 20, 30: Was kommt heraus, was sollte es?",
        tips: [
            "Der Mittelwert von 10, 20 und 30 ist 20. Rechne die Zeile so, wie Rust sie \
             rechnet: Punkt vor Strich.",
            "Kommt jeder der drei Fühler genau einmal vor? Und was wird durch 3 geteilt, alles \
             oder nur ein Teil? Was in ( ) steht, wird zuerst gerechnet.",
            "Ersetze die Zeile durch: (a + b + c) / 3.0",
        ],
        cases: &[
            case3(1, 10.0, 20.0, 30.0, Equals(20.0)),
            case3(1, 30.0, 20.0, 10.0, Equals(20.0)),
            case3(1, 6.0, 6.0, 9.0, Equals(7.0)),
        ],
        needs_flight: false,
        needs: &[Debugging, Arithmetic, Brackets, Float],
        approach_hint: "Wie rechnest du im Kopf den Durchschnitt von drei Zahlen? Vergleich deine \
                 Schritte mit dem, was in der Zeile steht.",
    },
    Task {
        function: "thrust",
        title: "Nicht überhitzen",
        instruction: "Das Ziel ist weit, voller Schub überhitzt. Komm ohne Schutzabschaltung an und \
                  gib am Ziel wieder 0.0 (Komma zündet).",
        tips: [
            "Ist e.temperature hoch, nimm Schub zurück, etwa 0.7. Ab e.goal gibst du 0.0: \
             Vergleiche dazu e.speed mit e.goal.",
            "Mit && (und) prüfst du zwei Dinge: noch nicht am Ziel und noch kühl. „Noch kühl?“ \
             passt in eine eigene kleine Funktion.",
            "Ersetze den Inhalt durch: fn cool(e: &Engine) -> bool { e.temperature < 900.0 }\n\
             if e.speed < e.goal && cool(e) { 1.0 }\n\
             else if e.speed < e.goal { 0.6 }\n\
             else { 0.0 }",
        ],
        cases: &[],
        needs_flight: true,
        needs: &[Fields, IfElse, ElseIf, AndOr, OwnFunction, Comparison, Float],
        approach_hint: "Voller Schub heizt stark, weniger Schub heizt weniger. Bei welcher \
                 Temperatur willst du zurücknehmen?",
    },
];

const THREE_BODIES: TestList = &[("Erde", 0.04), ("Mond", 0.35), ("Mars", 78.0)];
const REVERSED: TestList = &[("Mars", 78.0), ("Mond", 0.35), ("Erde", 0.04)];
const NEAREST_IN_MIDDLE: TestList = &[("Venus", 40.0), ("Komet", 2.5), ("Saturn", 1280.0)];
const SINGLE: TestList = &[("Mond", 0.35)];
const ON_THE_LIMIT: TestList = &[("Sonde", 1.0)];
const FIVE: TestList = &[("Erde", 0.5), ("A", 0.1), ("B", 3.0), ("Mond", 0.9), ("C", 9.0)];

pub(crate) const SCANNER: [Task; 3] = [
    Task {
        function: "count",
        title: "Wie viele?",
        instruction: "count (Anzahl) soll sagen, wie viele Objekte in der Liste stehen. Eine Liste weiß \
                  selbst, wie lang sie ist.",
        tips: [
            "Du fragst die Liste selbst: erst ihr Name, dann ein Punkt, dann die Frage.",
            "Länge heißt auf Englisch length, in Rust kurz len. Dahinter gehören ( ).",
            "Ersetze die Zeile 0 durch: objects.len()",
        ],
        cases: &[
            list_case(0, THREE_BODIES, Equals(3.0)),
            list_case(0, SINGLE, Equals(1.0)),
            list_case(0, &[], Equals(0.0)),
            list_case(0, FIVE, Equals(5.0)),
        ],
        needs_flight: false,
        needs: &[List, ReturnValue],
        approach_hint: "Du musst nicht selbst zählen. Was kann man eine Liste direkt fragen?",
    },
    Task {
        function: "nearby",
        title: "In der Nähe",
        instruction: "nearby (in der Nähe) zählt die Objekte mit distance (Abstand) unter 1.0 \
                  Millionen Kilometern. Geh die Liste mit for durch.",
        tips: [
            "Du brauchst einen Zähler (counter), der bei 0 beginnt: let mut counter = 0; Am Ende ist er \
             die Antwort.",
            "for object in objects { } geht die Liste durch. Darin fragst du mit if nach \
             object.distance. counter += 1; zählt eins dazu.",
            "Ersetze die Zeile 0 durch: let mut counter = 0;\nfor object in objects {\n    if \
             object.distance < 1.0 {\n        counter += 1;\n    }\n}\ncounter",
        ],
        cases: &[
            list_case(1, THREE_BODIES, Equals(2.0)),
            list_case(1, ON_THE_LIMIT, Equals(0.0)),
            list_case(1, SINGLE, Equals(1.0)),
            list_case(1, &[], Equals(0.0)),
            list_case(1, FIVE, Equals(3.0)),
        ],
        needs_flight: false,
        needs: &[List, Loops, Variable, Mut, IfElse, Fields, Comparison, Float],
        approach_hint: "Stell dir vor, du gehst einen Zettel Zeile für Zeile durch und machst Striche. \
                 Wann machst du einen Strich?",
    },
    Task {
        function: "nearest",
        title: "Das nächste",
        instruction: "nearest liefert das nächste object als Some(object), sonst None.",
        tips: [
            "Merk dir das bisher nächste Objekt und seinen Abstand. Kommt ein näheres, tausch \
             beides aus.",
            "Vor der Schleife: let mut closest = None; (das nächste) und let mut smallest = \
             f64::INFINITY; (mehr als jeder Abstand).",
            "Ersetze die Zeile None durch: let mut closest = None;\nlet mut smallest = \
             f64::INFINITY;\nfor object in objects {\n    if object.distance < smallest {\n        \
             smallest = object.distance; closest = Some(object);\n    }\n}\nclosest",
        ],
        cases: &[
            list_case(2, THREE_BODIES, Object(Some(0))),
            list_case(2, REVERSED, Object(Some(2))),
            list_case(2, NEAREST_IN_MIDDLE, Object(Some(1))),
            list_case(2, SINGLE, Object(Some(0))),
            list_case(2, &[], Object(None)),
        ],
        needs_flight: false,
        needs: &[List, Loops, Optional, Variable, Mut, IfElse, Fields, Comparison],
        approach_hint: "Du suchst den kleinsten Wert auf einem Zettel, den du nur einmal lesen darfst. \
                 Was musst du dir dabei merken?",
    },
];

/// Drehrate zum Ziel, ab der sich die Nase erkennbar bewegt, in °/s.
const SIGN_OF_LIFE: f64 = 1.0;
const HOLD_ANGLE: f64 = 2.0;
const HOLD_RATE: f64 = 0.5;
const HOLD_TIME: f64 = 5.0;
/// Vor der ruhigen Serie muss das Ziel so weit weg gewesen sein oder das
/// Schiff sich so schnell gedreht haben, sonst gab es nichts anzuhalten.
const APPROACH: f64 = 5.0;
const APPROACH_RATE: f64 = 1.0;
/// Größere Lücken zwischen Messwerten unterbrechen die Serie, in s.
const MAX_SAMPLE_GAP: f64 = 1.5;

/// Fortschritt der Sitzung.
#[derive(Clone, Debug, Default)]
pub struct Check {
    solved: [bool; 3],
    approached: bool,
    /// Beginn und letzter Messwert der ruhigen Serie.
    calm_since: Option<(f64, f64)>,
}

impl Check {
    /// Mit dem gespeicherten Fortschritt weitermachen.
    pub fn resume(solved: [bool; 3]) -> Self {
        Self { solved, ..Self::default() }
    }

    pub fn progress(&self) -> [bool; 3] {
        self.solved
    }

    /// Für die Aufgabe mit festen Testwerten.
    pub(crate) fn solve(&mut self, number: usize) {
        self.solved[number] = true;
    }

    /// Ein Messwert: Flugzeit in s, Winkel in °, Drehrate in °/s, und ob die
    /// Ausrichthilfe an ist.
    pub fn feed(&mut self, time_at: f64, angle: f64, turn_rate: f64, assist_on: bool) {
        if !assist_on {
            self.approached = false;
            self.calm_since = None;
            return;
        }
        // Positiv: Die Nase dreht sich auf das Ziel zu.
        let closing_rate = turn_rate * angle.signum();
        // Nahe 180° sind beide Richtungen gleich gut.
        let sideways = (1.0..175.0).contains(&angle.abs());
        if sideways && closing_rate >= SIGN_OF_LIFE {
            self.solved[0] = true;
        }
        // Angehalten wird erst nach der Fehlersuche (Aufgabe 2).
        if !self.solved[1] {
            self.approached = false;
            self.calm_since = None;
            return;
        }

        self.approached |= angle.abs() >= APPROACH || turn_rate.abs() >= APPROACH_RATE;
        let quiet = self.approached && angle.abs() <= HOLD_ANGLE && turn_rate.abs() <= HOLD_RATE;
        self.calm_since = quiet.then(|| match self.calm_since {
            Some((started, last_time))
                if (0.0..=MAX_SAMPLE_GAP).contains(&(time_at - last_time)) =>
            {
                (started, time_at)
            }
            _ => (time_at, time_at),
        });
        if self.calm_since.is_some_and(|(started, _)| time_at - started >= HOLD_TIME) {
            self.solved[2] = true;
        }
    }

    /// Bei neuem Programm oder Neustart: angefangene Versuche verfallen,
    /// Geschafftes bleibt.
    pub fn new_attempt(&mut self) {
        *self = Self { solved: self.solved, ..Self::default() };
    }

    pub fn is_solved(&self, number: usize) -> bool {
        self.solved.get(number).copied().unwrap_or(false)
    }

    /// Die erste offene Aufgabe.
    pub fn next_task(&self) -> Option<usize> {
        self.solved.iter().position(|&g| !g)
    }
}

/// Drehrate, mit der es etwas anzuhalten gibt, und ab der es ruht, in °/s.
const BRAKE_FROM: f64 = 1.0;
const BRAKE_CALM: f64 = 0.1;
/// So lange muss es ruhen, in s Flugzeit.
const BRAKE_TIME: f64 = 2.0;

/// Der Flug zur Aufgabe „Anhalten mit H“: Eine Drehung kommt mit H zur Ruhe.
#[derive(Clone, Debug, Default)]
pub(crate) struct BrakeCheck {
    turned: bool,
    /// Beginn und letzter Messwert der Ruhe.
    calm_since: Option<(f64, f64)>,
}

impl BrakeCheck {
    /// Flugzeit in s, Drehrate um alle Achsen in °/s, ob H an ist und ob eine
    /// Drehtaste gehalten wird. `true`, sobald die Probe gelungen ist.
    pub fn feed(&mut self, time_at: f64, rotation: f64, hold: bool, key_down: bool) -> bool {
        if !hold {
            *self = Self::default();
            return false;
        }
        self.turned |= rotation >= BRAKE_FROM;
        let quiet = self.turned && !key_down && rotation <= BRAKE_CALM;
        self.calm_since = quiet.then(|| match self.calm_since {
            Some((started, last_time))
                if (0.0..=MAX_SAMPLE_GAP).contains(&(time_at - last_time)) =>
            {
                (started, time_at)
            }
            _ => (time_at, time_at),
        });
        self.calm_since.is_some_and(|(started, _)| time_at - started >= BRAKE_TIME)
    }
}
