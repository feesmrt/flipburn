//! Die Aufgaben an den Spieler und ihre Prüfung.
//!
//! Gefüttert wird mit einem Messwert je Regelschritt, nicht je Bild; so hängt
//! das Ergebnis nicht von Bildrate oder Zeitraffer ab.

use crate::Thema::{
    self, Antwort, EigeneFunktion, ElseIf, Felder, IfElse, Kommazahl, Rechnen, Semikolon, UndOder,
    Variable, Vergleich, Vorzeichen, WahrFalsch,
};

pub struct Aufgabe {
    pub titel: &'static str,
    pub auftrag: &'static str,
    /// Werden einzeln aufgedeckt, der letzte zeigt fast die Lösung.
    pub tipps: [&'static str; 3],
    /// Feste Testwerte, geprüft gleich nach dem Laden.
    pub(crate) faelle: &'static [Fall],
    /// Geschafft erst, wenn es auch im Flug gelingt.
    pub flug: bool,
    /// Die Bausteine, die man dafür braucht.
    pub braucht: &'static [Thema],
    /// Stößt zum Denken an, ohne Code.
    pub ansatz: &'static str,
}

/// Was eine Funktion bei bestimmten Werten antworten soll.
pub(crate) enum Soll {
    /// Gleich dieser Zahl, `bool` als 0.0 oder 1.0, mit Rundung.
    Gleich(f64),
    UnterNull,
    UeberNull,
}

/// Ein Aufruf: Nummer der Funktion im System und ihre Werte.
pub(crate) struct Fall {
    pub funktion: usize,
    pub args: [f64; 3],
    pub soll: Soll,
}

const fn fall(funktion: usize, a: f64, b: f64, soll: Soll) -> Fall {
    Fall { funktion, args: [a, b, 0.0], soll }
}

use Soll::{Gleich, UeberNull, UnterNull};

pub(crate) const NOTSTROM: [Aufgabe; 3] = [
    Aufgabe {
        titel: "Hauptschalter",
        auftrag: "Das Schiff ist dunkel. Drücke den Punkt (.), ändere in hauptschalter das false \
                  zu true und speichere mit Cmd+S (Windows und Linux: Strg+S).",
        tipps: [
            "Zwischen { und } steht die Antwort der Funktion. Gerade antwortet sie false: Der \
             Schalter ist aus.",
            "Für an und aus kennt Rust die beiden Wörter true und false, klein geschrieben.",
            "Ersetze die Zeile false durch: true",
        ],
        faelle: &[fall(0, 0.0, 0.0, Gleich(1.0))],
        flug: false,
        braucht: &[Antwort, WahrFalsch],
        ansatz: "Was soll der Schalter antworten, damit Strom fließt: ja oder nein?",
    },
    Aufgabe {
        titel: "Restzeit",
        auftrag: "restzeit soll ausrechnen, wie viele Stunden die Batterie reicht: ladung ist, \
                  was drin ist, verbrauch, was je Stunde weggeht.",
        tipps: [
            "Beispiel: Sind 12 in der Batterie und 3 gehen je Stunde weg, reicht sie 4 Stunden.",
            "Das ist Teilen. In Rust teilt man mit dem Schrägstrich /.",
            "ladung / verbrauch",
        ],
        faelle: &[
            fall(1, 12.0, 3.0, Gleich(4.0)),
            fall(1, 10.0, 4.0, Gleich(2.5)),
            fall(1, 3.0, 2.0, Gleich(1.5)),
        ],
        flug: false,
        braucht: &[Antwort, Rechnen],
        ansatz: "Wie würdest du es im Kopf rechnen, wenn 12 da sind und je Stunde 3 weggehen? \
                 Genau diese Rechnung schreibst du mit den beiden Namen.",
    },
    Aufgabe {
        titel: "Warnung",
        auftrag: "warnung soll true antworten, wenn die Batterie unter 2 Stunden reicht, sonst \
                  false.",
        tipps: [
            "Du vergleichst stunden mit einer Zahl. Rust will hier eine Kommazahl: 2.0 statt 2.",
            "Kleiner als schreibt man <. Ein Vergleich ist selbst schon true oder false, du \
             brauchst nicht einmal ein if.",
            "stunden < 2.0",
        ],
        faelle: &[
            fall(2, 0.5, 0.0, Gleich(1.0)),
            fall(2, 1.9, 0.0, Gleich(1.0)),
            fall(2, 2.1, 0.0, Gleich(0.0)),
            fall(2, 8.0, 0.0, Gleich(0.0)),
        ],
        flug: false,
        braucht: &[Vergleich, Kommazahl, WahrFalsch],
        ansatz: "Die Warnung ist eine Ja-Nein-Frage über stunden. Wie würdest du sie in \
                 Worten stellen?",
    },
];

pub(crate) const HANDSTEUERUNG: [Aufgabe; 3] = [
    Aufgabe {
        titel: "Drehen",
        auftrag: "drehen soll 1.0 antworten, wenn nur links gedrückt ist, -1.0, wenn nur rechts, \
                  und 0.0, wenn keine oder beide gedrückt sind. Danach: Esc, dann A oder D.",
        tipps: [
            "Mit if, else if und else unterscheidest du drei Fälle.",
            "Am einfachsten zuerst der Fall für 0.0: Er gilt, wenn links == rechts ist, also \
             beide gedrückt oder beide nicht.",
            "if links == rechts { 0.0 } else if links { 1.0 } else { -1.0 }",
        ],
        faelle: &[
            fall(0, 1.0, 0.0, Gleich(1.0)),
            fall(0, 0.0, 1.0, Gleich(-1.0)),
            fall(0, 0.0, 0.0, Gleich(0.0)),
            fall(0, 1.0, 1.0, Gleich(0.0)),
        ],
        flug: false,
        braucht: &[IfElse, ElseIf, Vergleich, UndOder, Kommazahl],
        ansatz: "Schreib dir die vier Möglichkeiten auf: nichts, nur links, nur rechts, \
                 beide. Welche davon bekommen dieselbe Antwort?",
    },
    Aufgabe {
        titel: "Anhalten mit H",
        auftrag: "halten soll gegen die Drehung steuern und bei 0.0 nichts tun. Dann zeig es im \
                  Flug: Terminal mit Esc schließen, A etwa eine Sekunde drücken, dann H.",
        tipps: [
            "Das Vorzeichen von drehrate sagt die Richtung. Deine Antwort braucht das andere \
             Vorzeichen.",
            "Du kannst mit if vergleichen (drehrate > 0.0) oder einfach drehrate mit einem Minus \
             davor zurückgeben.",
            "-drehrate",
        ],
        faelle: &[
            fall(1, 5.0, 0.0, UnterNull),
            fall(1, -5.0, 0.0, UeberNull),
            fall(1, 0.5, 0.0, UnterNull),
            fall(1, -0.5, 0.0, UeberNull),
            fall(1, 0.0, 0.0, Gleich(0.0)),
        ],
        flug: true,
        braucht: &[Vorzeichen, IfElse, Vergleich],
        ansatz: "Das Schiff dreht sich in eine Richtung. In welche müssen die Düsen dann drücken?",
    },
    Aufgabe {
        titel: "Schubhebel",
        auftrag: "schubhebel soll den Hebel begrenzen: unter 0.0 gibt es 0.0, über 1.0 gibt es \
                  1.0, dazwischen genau den Wert des Hebels. V und C kannst du nach Esc schon \
                  ausprobieren.",
        tipps: [
            "Wieder drei Fälle: zu klein, zu groß und passend.",
            "Der erste Fall: if hebel < 0.0 { 0.0 }. Danach kommt else if für zu groß und else \
             für den Rest.",
            "if hebel < 0.0 { 0.0 } else if hebel > 1.0 { 1.0 } else { hebel }",
        ],
        faelle: &[
            fall(2, -0.5, 0.0, Gleich(0.0)),
            fall(2, 0.0, 0.0, Gleich(0.0)),
            fall(2, 0.3, 0.0, Gleich(0.3)),
            fall(2, 0.8, 0.0, Gleich(0.8)),
            fall(2, 1.0, 0.0, Gleich(1.0)),
            fall(2, 1.5, 0.0, Gleich(1.0)),
        ],
        flug: false,
        braucht: &[IfElse, ElseIf, Vergleich, Kommazahl],
        ansatz: "Es gibt drei Lagen für den Hebel. Was soll in jeder davon herauskommen?",
    },
];

pub const AUFGABEN: [Aufgabe; 3] = [
    Aufgabe {
        titel: "Lebenszeichen",
        auftrag: "Bring die Nase in Bewegung, auf das Ziel zu. Ändere dazu, was deine Funktion \
                  zurückgibt, speichere und klicke unten eine Richtung an, etwa PROGRAD (ohne \
                  Terminal: Tasten 5 bis 9).",
        tipps: [
            "Die letzte Zeile der Funktion ist die Kraft deiner Düsen. Bei 0.0 sind sie aus.",
            "Probiere eine Zahl zwischen 0.0 und 1.0. Rust will eine Kommazahl, also mit Punkt: \
             1.0 statt 1.",
            "Ersetze die Zeile 0.0 durch: 0.3",
        ],
        faelle: &[],
        flug: true,
        braucht: &[Antwort, Kommazahl],
        ansatz: "Welche Zahl steht gerade in der letzten Zeile, und was tun die Düsen bei \
                 dieser Zahl?",
    },
    Aufgabe {
        titel: "Richtung",
        auftrag: "Das Ziel liegt mal auf der einen, mal auf der anderen Seite. Dreh jedes Mal in \
                  die richtige Richtung. Probiere beide Seiten aus: RADIAL und mit Umschalt RADIAL IN \
                  (ohne Terminal: Taste 9 und Umschalt+9).",
        tipps: [
            "Das Vorzeichen von s.winkel verrät die Seite: größer als 0.0 oder kleiner.",
            "Mit if und else gibst du je nach Seite etwas anderes zurück. Ein Vergleich sieht so \
             aus: s.winkel > 0.0",
            "if s.winkel > 0.0 { 0.3 } else { -0.3 }",
        ],
        faelle: &[],
        flug: true,
        braucht: &[Felder, IfElse, Vergleich, Kommazahl],
        ansatz: "Woran erkennst du, auf welcher Seite das Ziel liegt? Überlege, was in jedem \
                 der beiden Fälle passieren soll.",
    },
    Aufgabe {
        titel: "Anhalten",
        auftrag: "Dreh zum Ziel und bleib dort stehen: 5 Sekunden lang höchstens 2° daneben \
                  und höchstens 0,5° je Sekunde Drehung. Wähle dafür eine Richtung, die nicht \
                  schon vor der Nase liegt.",
        tipps: [
            "Im Weltraum bremst nichts von selbst. Wer schwungvoll ankommt, fliegt vorbei: Du \
             musst rechtzeitig gegen die Drehung steuern, also mit s.drehrate rechnen.",
            "Rechne zwei Teile zusammen: Einer zieht zum Ziel (aus s.winkel), einer bremst (aus \
             s.drehrate, mit Minus). Mit let kraft = ...; merkst du dir das Ergebnis.",
            "let kraft = s.winkel * 0.1 - s.drehrate * 0.5;\nkraft",
        ],
        faelle: &[],
        flug: true,
        braucht: &[Felder, Rechnen, Variable, Semikolon, Kommazahl],
        ansatz: "Beim Einparken lenkst du zum Ziel und bremst vorher ab. Welcher Messwert \
                 sagt, wohin, und welcher, wie schnell?",
    },
];

pub(crate) const TRIEBWERK: [Aufgabe; 3] = [
    Aufgabe {
        titel: "Zündung",
        auftrag: "Gib in schub Schub, speichere, schließe mit Esc und drücke Komma (,) oder unten \
                  den Knopf ZÜNDEN. Geschafft ab 5 m/s; X bricht ab.",
        tipps: [
            "Die letzte Zeile ist die Antwort: So viel Schub will dein Programm. Bei 0.0 ist das \
             Triebwerk aus.",
            "1.0 ist voller Schub, 0.5 halber. Rust will eine Kommazahl, mit Punkt.",
            "Ersetze die Zeile 0.0 durch: 1.0",
        ],
        faelle: &[],
        flug: true,
        braucht: &[Antwort, Kommazahl],
        ansatz: "Die Antwort ist der Schub. Wie viel soll es sein?",
    },
    Aufgabe {
        titel: "Abschalten",
        auftrag: "Schub, bis t.tempo das t.ziel erreicht, dann 0.0; höchstens 2 m/s darüber. \
                  Zünde mit Komma: Nach 3 Sekunden 0.0 am Ziel endet das Programm.",
        tipps: [
            "Du brauchst if und else: einen Fall mit Schub, einen ohne.",
            "t.tempo ist, was du schon hast, t.ziel, was du willst. Vergleiche die beiden mit <.",
            "if t.tempo < t.ziel { 1.0 } else { 0.0 }",
        ],
        faelle: &[],
        flug: true,
        braucht: &[Felder, IfElse, Vergleich, Kommazahl],
        ansatz: "Wann soll das Triebwerk brennen und wann nicht? Sag den Satz erst auf \
                 Deutsch, mit „wenn“ und „sonst“.",
    },
    Aufgabe {
        titel: "Nicht überhitzen",
        auftrag: "Das Ziel ist jetzt weit: Mit vollem Schub schaltet der Schutz vorher bei 1000 °C \
                  ab. Komm ohne Abschaltung an (Komma zündet).",
        tipps: [
            "Ist t.temperatur hoch, nimm Schub zurück. Mit etwa 0.7 bleibt es gerade unter 1000.",
            "Mit && (und) prüfst du zwei Dinge: noch nicht am Ziel und noch kühl. „Noch kühl?“ \
             passt in eine eigene kleine Funktion.",
            "Ersetze den Inhalt durch: fn kuehl(t: &Triebwerk) -> bool { t.temperatur < 900.0 }\n\
             if t.tempo < t.ziel && kuehl(t) { 1.0 }\n\
             else if t.tempo < t.ziel { 0.6 }\n\
             else { 0.0 }",
        ],
        faelle: &[],
        flug: true,
        braucht: &[Felder, IfElse, ElseIf, UndOder, EigeneFunktion, Vergleich, Kommazahl],
        ansatz: "Voller Schub heizt stark, weniger Schub heizt weniger. Bei welcher \
                 Temperatur willst du zurücknehmen?",
    },
];

/// Drehrate zum Ziel, ab der sich die Nase erkennbar bewegt, in °/s.
const LEBENSZEICHEN: f64 = 1.0;
/// Drehrate, ab der „auf das Ziel zu“ zählt, in °/s.
const ZUGEDREHT: f64 = 0.5;
const HALT_WINKEL: f64 = 2.0;
const HALT_RATE: f64 = 0.5;
const HALT_DAUER: f64 = 5.0;
/// Vor der ruhigen Serie muss das Ziel so weit weg gewesen sein oder das
/// Schiff sich so schnell gedreht haben, sonst gab es nichts anzuhalten.
const ANFLUG: f64 = 5.0;
const ANFLUG_RATE: f64 = 1.0;
/// Größere Lücken zwischen Messwerten unterbrechen die Serie, in s.
const LUECKE: f64 = 1.5;

/// Fortschritt der Sitzung.
#[derive(Clone, Debug, Default)]
pub struct Pruefung {
    geschafft: [bool; 3],
    /// Zu welchen Seiten (positiv, negativ) schon gedreht wurde.
    seiten: [bool; 2],
    angeflogen: bool,
    /// Beginn und letzter Messwert der ruhigen Serie.
    ruhig: Option<(f64, f64)>,
}

impl Pruefung {
    /// Mit dem gespeicherten Fortschritt weitermachen.
    pub fn mit(geschafft: [bool; 3]) -> Self {
        Self { geschafft, ..Self::default() }
    }

    pub fn stand(&self) -> [bool; 3] {
        self.geschafft
    }

    /// Ein Messwert: Flugzeit in s, Winkel in °, Drehrate in °/s, und ob die
    /// Ausrichthilfe an ist.
    pub fn fuettere(&mut self, zeit: f64, winkel: f64, drehrate: f64, hilfe_an: bool) {
        if !hilfe_an {
            self.angeflogen = false;
            self.ruhig = None;
            return;
        }
        // Positiv: Die Nase dreht sich auf das Ziel zu.
        let hin = drehrate * winkel.signum();
        // Nahe 180° sind beide Richtungen gleich gut.
        let seitlich = (1.0..175.0).contains(&winkel.abs());
        if seitlich && hin >= LEBENSZEICHEN {
            self.geschafft[0] = true;
        }
        if seitlich && hin >= ZUGEDREHT {
            self.seiten[usize::from(winkel < 0.0)] = true;
            self.geschafft[1] |= self.seiten == [true; 2];
        }

        self.angeflogen |= winkel.abs() >= ANFLUG || drehrate.abs() >= ANFLUG_RATE;
        let ruhe = self.angeflogen && winkel.abs() <= HALT_WINKEL && drehrate.abs() <= HALT_RATE;
        self.ruhig = ruhe.then(|| match self.ruhig {
            Some((beginn, zuletzt)) if (0.0..=LUECKE).contains(&(zeit - zuletzt)) => (beginn, zeit),
            _ => (zeit, zeit),
        });
        if self.ruhig.is_some_and(|(beginn, _)| zeit - beginn >= HALT_DAUER) {
            self.geschafft[2] = true;
        }
    }

    /// Bei neuem Programm oder Neustart: angefangene Versuche verfallen,
    /// Geschafftes bleibt.
    pub fn neuer_versuch(&mut self) {
        *self = Self { geschafft: self.geschafft, ..Self::default() };
    }

    pub fn geschafft(&self, nummer: usize) -> bool {
        self.geschafft.get(nummer).copied().unwrap_or(false)
    }

    /// Die erste offene Aufgabe.
    pub fn offen(&self) -> Option<usize> {
        self.geschafft.iter().position(|&g| !g)
    }
}

/// Drehrate, mit der es etwas anzuhalten gibt, und ab der es ruht, in °/s.
const BREMSEN_AB: f64 = 1.0;
const BREMSEN_RUHE: f64 = 0.1;
/// So lange muss es ruhen, in s Flugzeit.
const BREMSEN_DAUER: f64 = 2.0;

/// Der Flug zur Aufgabe „Anhalten mit H“: Eine Drehung kommt mit H zur Ruhe.
#[derive(Clone, Debug, Default)]
pub(crate) struct Bremsprobe {
    gedreht: bool,
    /// Beginn und letzter Messwert der Ruhe.
    ruhig: Option<(f64, f64)>,
}

impl Bremsprobe {
    /// Flugzeit in s, Drehrate um alle Achsen in °/s, ob H an ist und ob eine
    /// Drehtaste gehalten wird. `true`, sobald die Probe gelungen ist.
    pub fn fuettere(&mut self, zeit: f64, drehung: f64, halten: bool, taste: bool) -> bool {
        if !halten {
            *self = Self::default();
            return false;
        }
        self.gedreht |= drehung >= BREMSEN_AB;
        let ruhe = self.gedreht && !taste && drehung <= BREMSEN_RUHE;
        self.ruhig = ruhe.then(|| match self.ruhig {
            Some((beginn, zuletzt)) if (0.0..=LUECKE).contains(&(zeit - zuletzt)) => (beginn, zeit),
            _ => (zeit, zeit),
        });
        self.ruhig.is_some_and(|(beginn, _)| zeit - beginn >= BREMSEN_DAUER)
    }
}
