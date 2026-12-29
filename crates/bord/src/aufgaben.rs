//! Die Aufgaben an den Spieler und ihre Prüfung.
//!
//! Gefüttert wird mit einem Messwert je Regelschritt, nicht je Bild; so hängt
//! das Ergebnis nicht von Bildrate oder Zeitraffer ab.

pub struct Aufgabe {
    pub titel: &'static str,
    pub auftrag: &'static str,
    /// Werden einzeln aufgedeckt, der letzte zeigt fast die Lösung.
    pub tipps: [&'static str; 3],
}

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
