//! Die Bordsysteme, eines je Kapitel: Datei, Rahmen, Vorlage, Funktionen und
//! Aufgaben. Übersetzen, Ausführen, Editor und Tafel sind für alle gleich.
//!
//! Ein weiteres System braucht eine Variante in [`System`], sein [`Chapter`],
//! eine Vorlage in `template/` und einen Rahmen in `frame/`.

use lang::Text;

use crate::tasks::{ATTITUDE, EMERGENCY_POWER, ENGINE, MANUAL_CONTROL, SCANNER, Task};

/// In der Reihenfolge der Kapitel: Eines wird frei, wenn das vorige geschafft
/// ist.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum System {
    EmergencyPower,
    ManualControl,
    #[default]
    Attitude,
    Engine,
    Scanner,
}

/// Art eines Werts in einer Funktion des Spielers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Number,
    Bool,
    /// Nur über den Rahmen zu füllen, nicht in Meldungen zu schreiben.
    Sensors,
    /// Ebenso: die drei Werte des Triebwerks.
    Engine,
    /// Die Liste des Scanners, nur über den Puffer des Rahmens zu füllen.
    List,
    /// Eine ganze Zahl ab 0.
    Count,
    /// `Option<&Object>`: die Nummer in der Liste oder -1 für `None`.
    Optional,
}

pub(crate) struct Function {
    pub name: &'static str,
    pub signature: &'static str,
    pub params: &'static [Kind],
    pub returns: Kind,
}

pub struct Chapter {
    /// Überschrift, auch der Reiter im Terminal.
    pub name: Text,
    /// Name der Datei, die der Spieler bearbeitet.
    pub file: &'static str,
    pub template: Text,
    pub(crate) frame: &'static str,
    pub(crate) functions: &'static [Function],
    pub tasks: &'static [Task; 3],
    /// Meldungen des Bordcomputers, je höchstens zwei Sätze.
    pub intro: Text,
    pub outro: Text,
    /// Auf der Tafel, wenn alles geschafft ist.
    pub done_text: Text,
}

/// Die Vorlage in beiden Sprachen: derselbe Code, eigene Kommentare.
macro_rules! template {
    ($file:literal) => {
        Text::new(
            include_str!(concat!("template/", $file)),
            include_str!(concat!("template/en/", $file)),
        )
    };
}
pub(crate) use template;

macro_rules! frame {
    ($file:literal) => {
        concat!(include_str!("frame.rs"), include_str!(concat!("frame/", $file)))
    };
}

static CHAPTERS: [Chapter; System::COUNT] = [
    Chapter {
        name: Text::new("Notstrom", "Emergency Power"),
        file: "emergency_power.rs",
        template: template!("emergency_power.rs"),
        frame: frame!("emergency_power.rs"),
        functions: &[
            Function {
                name: "main_switch",
                signature: "pub fn main_switch() -> bool",
                params: &[],
                returns: Kind::Bool,
            },
            Function {
                name: "time_left",
                signature: "pub fn time_left(charge: f64, consumption: f64) -> f64",
                params: &[Kind::Number, Kind::Number],
                returns: Kind::Number,
            },
            Function {
                name: "warning",
                signature: "pub fn warning(hours: f64) -> bool",
                params: &[Kind::Number],
                returns: Kind::Bool,
            },
        ],
        tasks: &EMERGENCY_POWER,
        intro: Text::new(
            "Guten Morgen. Alle meine Programme sind weg, ich laufe auf Batterie.",
            "Good morning. All my programs are gone, and I am running on battery.",
        ),
        outro: Text::new(
            "Der Reaktor läuft wieder. Ich hatte mich schon fast ans Dunkle gewöhnt.",
            "The reactor is running again. I had almost gotten used to the dark.",
        ),
        done_text: Text::new(
            "Alle drei Aufgaben geschafft: Das Schiff hat wieder Strom. Weiter geht es mit \
                    der Handsteuerung (im Terminal der Reiter „Handsteuerung“, Taste Punkt).",
            "All three tasks done: the ship has power again. Next up is Manual Control (in the \
            terminal, the \"Manual Control\" tab, period key).",
        ),
    },
    Chapter {
        name: Text::new("Handsteuerung", "Manual Control"),
        file: "manual_control.rs",
        template: template!("manual_control.rs"),
        frame: frame!("manual_control.rs"),
        functions: &[
            Function {
                name: "turn",
                signature: "pub fn turn(left: bool, right: bool) -> f64",
                params: &[Kind::Bool, Kind::Bool],
                returns: Kind::Number,
            },
            Function {
                name: "hold",
                signature: "pub fn hold(turn_rate: f64) -> f64",
                params: &[Kind::Number],
                returns: Kind::Number,
            },
            Function {
                name: "throttle",
                signature: "pub fn throttle(lever: f64) -> f64",
                params: &[Kind::Number],
                returns: Kind::Number,
            },
        ],
        tasks: &MANUAL_CONTROL,
        intro: Text::new(
            "Die Tasten sind noch da. Leider weiß keine Düse, was sie bedeuten.",
            "The keys are still there. Sadly, not one thruster knows what they mean.",
        ),
        outro: Text::new(
            "Du hast das Steuer zurück. Fahr vorsichtig, der Lack ist neu.",
            "You have the helm back. Drive carefully, the paint is new.",
        ),
        done_text: Text::new(
            "Alle drei Aufgaben geschafft. Nach Esc steuerst du selbst: A/D, W/S, Q/E, \
                    I J K L U O, H, V/C, B und X. Weiter mit der Lageregelung (Reiter im \
                    Terminal).",
            "All three tasks done. After Esc you steer yourself: A/D, W/S, Q/E, I J K L U O, H, \
            V/C, B and X. Next up is Attitude Control (tab in the terminal).",
        ),
    },
    Chapter {
        name: Text::new("Lageregelung", "Attitude Control"),
        file: crate::FILE,
        template: crate::TEMPLATE,
        frame: frame!("attitude.rs"),
        functions: &[
            Function {
                name: "align",
                signature: "pub fn align(s: &Sensors) -> f64",
                params: &[Kind::Sensors],
                returns: Kind::Number,
            },
            Function {
                name: "shortest_way",
                signature: "pub fn shortest_way(degrees: f64) -> f64",
                params: &[Kind::Number],
                returns: Kind::Number,
            },
        ],
        tasks: &ATTITUDE,
        intro: Text::new(
            "Die Nase findet ihr Ziel nicht mehr allein. Bring ihr bei, wie das geht.",
            "The nose no longer finds its target by itself. Teach it how.",
        ),
        outro: Text::new(
            "Das Schiff dreht wieder, wohin du willst. Gut gemacht.",
            "The ship turns where you want it again. Well done.",
        ),
        done_text: Text::new(
            "Glückwunsch! Alle drei Aufgaben sind geschafft. Die Tasten 5 bis 9 richten \
                    mit deinem Programm aus. Weiter mit dem Triebwerk (Reiter im Terminal).",
            "Congratulations! All three tasks are done. Keys 5 to 9 now align with your program. \
            Next up is the engine (tab in the terminal).",
        ),
    },
    Chapter {
        name: Text::new("Triebwerk", "Engine"),
        file: "engine.rs",
        template: template!("engine.rs"),
        frame: frame!("engine.rs"),
        functions: &[
            Function {
                name: "thrust",
                signature: "pub fn thrust(e: &Engine) -> f64",
                params: &[Kind::Engine],
                returns: Kind::Number,
            },
            Function {
                name: "mean",
                signature: "pub fn mean(a: f64, b: f64, c: f64) -> f64",
                params: &[Kind::Number, Kind::Number, Kind::Number],
                returns: Kind::Number,
            },
        ],
        tasks: &ENGINE,
        intro: Text::new(
            "Das Haupttriebwerk ist heil, nur sein Regler ist weg. Die Kühlung hat auch schon \
                 bessere Tage gesehen.",
            "The main engine is fine, only its controller is gone. The cooling has seen better \
            days too.",
        ),
        outro: Text::new(
            "Gebrannt und nichts geschmolzen: Das Schiff fliegt wieder. Jetzt muss es nur noch \
               sehen können.",
            "Burned and nothing melted: the ship is flying again. Now it just needs to see.",
        ),
        done_text: Text::new(
            "Alle drei Aufgaben geschafft: Das Schiff fliegt wieder, Komma zündet dein \
                    Programm. Weiter mit dem Scanner (Reiter im Terminal).",
            "All three tasks done: the ship is flying again, and the comma key ignites your \
            program. Next up is the scanner (tab in the terminal).",
        ),
    },
    Chapter {
        name: Text::new("Scanner", "Scanner"),
        file: "scanner.rs",
        template: template!("scanner.rs"),
        frame: frame!("scanner.rs"),
        functions: &[
            Function {
                name: "count",
                signature: "pub fn count(objects: &[Object]) -> usize",
                params: &[Kind::List],
                returns: Kind::Count,
            },
            Function {
                name: "nearby",
                signature: "pub fn nearby(objects: &[Object]) -> usize",
                params: &[Kind::List],
                returns: Kind::Count,
            },
            Function {
                name: "nearest",
                signature: "pub fn nearest(objects: &[Object]) -> Option<&Object>",
                params: &[Kind::List],
                returns: Kind::Optional,
            },
        ],
        tasks: &SCANNER,
        intro: Text::new(
            "Das Triebwerk läuft, aber ich bin blind. Der Scanner liefert Daten, nur liest \
                 sie keiner mehr.",
            "The engine is running, but I am blind. The scanner delivers data, only nobody reads \
            it anymore.",
        ),
        outro: Text::new(
            "Ich sehe wieder, wer da draußen ist. Blind zu fliegen war nicht mein Ding.",
            "I can see who is out there again. Flying blind was not my thing.",
        ),
        done_text: Text::new(
            "Alle drei Aufgaben geschafft: Der Scanner läuft, und die Tafel zeigt, was er \
                    sieht. Weitere Kapitel kommen in einem späteren Stand.",
            "All three tasks done: the scanner is running, and the board shows what it sees. \
            More chapters will come in a later version.",
        ),
    },
];

impl System {
    pub const COUNT: usize = 5;
    pub const ALL: [Self; Self::COUNT] =
        [Self::EmergencyPower, Self::ManualControl, Self::Attitude, Self::Engine, Self::Scanner];

    /// Platz in [`System::ALL`]; die Kapitelnummer ist eins mehr.
    pub fn number(self) -> usize {
        self as usize
    }

    pub fn chapter(self) -> &'static Chapter {
        &CHAPTERS[self.number()]
    }
}
