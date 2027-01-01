//! The board systems, one per chapter: file, frame, template, functions and
//! tasks. Compiling, running, editor and board are the same for all.
//!
//! A further system needs:
//!
//! - a variant in [`System`] (at its place in the chapter order) and the new
//!   [`System::COUNT`] and [`System::ALL`],
//! - its [`Chapter`] in `CHAPTERS`, in the same order, with three tasks in
//!   `tasks.rs`,
//! - templates in `template/` (German) and `template/en/` (English) with
//!   identical code,
//! - a frame in `frame/` that exports each function with its name and three
//!   `f64` parameters; `frame.rs` is put in front of it,
//! - the file name in the list of player files in `problem.rs`,
//! - a neat trick per task in `tricks.rs`, and whatever the board in `board.rs`
//!   should show and how the program is called from [`crate::Program`].

use lang::Text;

use crate::tasks::{
    ATTITUDE, DEFENCE, EMERGENCY_POWER, ENGINE, MANUAL_CONTROL, SCANNER, SOLAR, TRACTOR, Task,
};

/// In the order of the chapters: one becomes available when the previous one is
/// done.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum System {
    /// Chapter 1: main switch, time left, warning.
    EmergencyPower,
    /// Chapter 2: turning, stopping, thrust lever.
    ManualControl,
    /// Chapter 3: aligning the ship.
    #[default]
    Attitude,
    /// Chapter 4: controlling the main engine.
    Engine,
    /// Chapter 5: reading the scanner's list.
    Scanner,
    /// Chapter 6: the fire control of the guns.
    Defence,
    /// Chapter 7: folding and turning the solar arrays.
    Solar,
    /// Chapter 8: hauling in pieces with the tractor beam.
    Tractor,
}

/// Kind of a value in one of the player's functions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    /// An `f64`.
    Number,
    /// A `bool`, passed as 0.0 or 1.0.
    Bool,
    /// Only filled through the frame, not written into messages.
    Sensors,
    /// Likewise: the three values of the engine.
    Engine,
    /// The scanner's list, only filled through the frame's buffer.
    List,
    /// A whole number from 0.
    Count,
    /// `Option<&Object>`: the index in the list or -1 for `None`.
    Optional,
    /// One rock, filled through the frame's buffer.
    Rock,
    /// The list of rocks, likewise.
    Rocks,
    /// `Option<usize>`: a place in the list or -1 for `None`.
    Index,
    /// Three numbers.
    Vector,
    /// What the ship is doing, as two numbers: which case and the acceleration.
    Situation,
    /// One solar array with the Sun, filled through the frame's buffer.
    Array,
    /// The list of the arrays, likewise.
    Arrays,
    /// One piece near the ship, filled through the frame's buffer.
    Piece,
    /// The list of pieces, likewise.
    Pieces,
    /// What the program keeps between calls, as two numbers.
    Memory,
    /// The hold, likewise through the buffer.
    Hold,
}

/// A function the ship calls.
pub(crate) struct Function {
    pub name: &'static str,
    pub signature: &'static str,
    pub params: &'static [Kind],
    pub returns: Kind,
}

/// Everything that makes up one system.
pub struct Chapter {
    /// Heading, also the tab in the terminal.
    pub name: Text,
    /// Name of the file the player edits.
    pub file: &'static str,
    /// Content of a new file, per language.
    pub template: Text,
    pub(crate) frame: &'static str,
    pub(crate) functions: &'static [Function],
    /// The three tasks, in order.
    pub tasks: &'static [Task; 3],
    /// Messages of the board computer, at most two sentences each.
    pub intro: Text,
    /// When it is done.
    pub outro: Text,
    /// On the board once everything is solved.
    pub done_text: Text,
}

/// The template in both languages: the same code, its own comments.
macro_rules! template {
    ($file:literal) => {
        Text::new(
            include_str!(concat!("template/", $file)),
            include_str!(concat!("template/en/", $file)),
        )
    };
}
pub(crate) use template;

/// Common frame and the system's part, as one source file for `rustc`.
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
            "Gebrannt und nichts geschmolzen: Das Schiff fliegt wieder. Scanner, Abwehr und \
               Solarzellen (der Reaktor lädt nur noch mit dem Triebwerk) stehen dir jetzt offen.",
            "Burned and nothing melted: the ship is flying again. Scanner, defence and solar \
            arrays (the reactor now only charges with the drive) are open to you.",
        ),
        done_text: Text::new(
            "Alle drei Aufgaben geschafft: Das Schiff fliegt wieder, Shift+Komma zündet dein \
                    Programm. Scanner, Abwehr und Solarzellen warten in beliebiger Reihenfolge \
                    (Reiter im Terminal).",
            "All three tasks done: the ship is flying again, and Shift+comma ignites your \
            program. Scanner, defence and solar arrays are waiting, in any order (tabs in the \
            terminal).",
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
                    sieht.",
            "All three tasks done: the scanner is running, and the board shows what it sees.",
        ),
    },
    Chapter {
        name: Text::new("Abwehr", "Defence"),
        file: "defence.rs",
        template: template!("defence.rs"),
        frame: frame!("defence.rs"),
        functions: &[
            Function {
                name: "on_course",
                signature: "pub fn on_course(r: &Rock) -> bool",
                params: &[Kind::Rock],
                returns: Kind::Bool,
            },
            Function {
                name: "most_urgent",
                signature: "pub fn most_urgent(rocks: &[Rock]) -> Option<usize>",
                params: &[Kind::Rocks],
                returns: Kind::Index,
            },
            Function {
                name: "aim",
                signature: "pub fn aim(r: &Rock) -> Vector",
                params: &[Kind::Rock],
                returns: Kind::Vector,
            },
            Function {
                name: "fire",
                signature: "pub fn fire(r: &Rock, error: f64) -> bool",
                params: &[Kind::Rock, Kind::Number],
                returns: Kind::Bool,
            },
        ],
        tasks: &DEFENCE,
        intro: Text::new(
            "Draußen treibt Schutt, und die Geschütze warten auf Befehle. Sag ihnen, worauf sie \
                 schießen und wohin.",
            "There is rubble drifting out there, and the guns are waiting for orders. Tell them \
            what to shoot at and where.",
        ),
        outro: Text::new(
            "Die Geschütze gehorchen. Ab jetzt wehren sie sich mit deinem Programm, und du \
                 darfst selbst ran.",
            "The guns obey. From now on they defend with your program, and you may take over \
            yourself.",
        ),
        done_text: Text::new(
            "Alle drei Aufgaben geschafft: Dein Programm wehrt jetzt auch echte Schwärme ab. \
                    F feuert von Hand, Tab wählt, Shift+P schaltet es ab und an, Shift+B übt.",
            "All three tasks done: your program now fends off real swarms too. F fires by hand, \
            Tab chooses, Shift+P switches it off and on, Shift+B practises.",
        ),
    },
    Chapter {
        name: Text::new("Solarzellen", "Solar Arrays"),
        file: "solar.rs",
        template: template!("solar.rs"),
        frame: frame!("solar.rs"),
        functions: &[
            Function {
                name: "may_open",
                signature: "pub fn may_open(s: Situation) -> bool",
                params: &[Kind::Situation],
                returns: Kind::Bool,
            },
            Function {
                name: "power",
                signature: "pub fn power(&self, sun: &Sun) -> f64",
                params: &[Kind::Array],
                returns: Kind::Number,
            },
            Function {
                name: "steer",
                signature: "pub fn steer(arrays: &mut [Array])",
                params: &[Kind::Arrays],
                returns: Kind::Number,
            },
        ],
        tasks: &SOLAR,
        intro: Text::new(
            "Der Reaktor läuft ab jetzt nur noch mit dem Triebwerk, und die Solarzellen folgen \
                 der Sonne nicht mehr. Die Batterie wird leerer: Schreib ihre Steuerung.",
            "From now on the reactor only runs with the drive, and the solar arrays no longer \
            follow the Sun. The battery is running down: write their control.",
        ),
        outro: Text::new(
            "Strom von der Sonne, und die Batterie füllt sich. So kann man leben.",
            "Power from the Sun, and the battery is filling up. I could live like this.",
        ),
        done_text: Text::new(
            "Alle drei Aufgaben geschafft: Die Solarzellen laufen mit deinem Programm. Taste T \
                    übt noch einmal.",
            "All three tasks done: the solar arrays run on your program. The T key repeats the \
            exercise.",
        ),
    },
    Chapter {
        name: Text::new("Traktorstrahl", "Tractor Beam"),
        file: "tractor.rs",
        template: template!("tractor.rs"),
        frame: frame!("tractor.rs"),
        functions: &[
            Function {
                name: "choose",
                signature: "pub fn choose(pieces: &[Piece]) -> Option<usize>",
                params: &[Kind::Pieces],
                returns: Kind::Index,
            },
            Function {
                name: "pull",
                signature: "pub fn pull(p: &Piece, memory: &mut Memory) -> f64",
                params: &[Kind::Piece, Kind::Memory],
                returns: Kind::Number,
            },
            Function {
                name: "worth_it",
                signature: "pub fn worth_it(p: &Piece, hold: &Hold) -> bool",
                params: &[Kind::Piece, Kind::Hold],
                returns: Kind::Bool,
            },
        ],
        tasks: &TRACTOR,
        intro: Text::new(
            "Draußen liegt Erz in handlichen Stücken, und der Traktorstrahl starrt Löcher in die \
                 Luft. Sag ihm, was er holen und wie er ziehen soll.",
            "There is ore lying around in handy pieces, and the tractor beam is staring into space. \
            Tell it what to fetch and how to pull.",
        ),
        outro: Text::new(
            "Der Strahl holt, was du willst, und nichts davon verbeult mich. Respekt.",
            "The beam fetches what you want, and none of it dents me. Respect.",
        ),
        done_text: Text::new(
            "Alle drei Aufgaben geschafft: In den Feldern holt dein Programm die Stücke. Shift+T \
                    schaltet den Strahl ab und an, Shift+B übt.",
            "All three tasks done: in the fields your program hauls in the pieces. Shift+T switches \
            the beam off and on, Shift+B practises.",
        ),
    },
];

impl System {
    /// Number of systems.
    pub const COUNT: usize = 8;
    /// The first chapters, which tell the system failure one after the other. The others are
    /// projects of the free game afterwards, all open at once.
    pub const PROLOGUE: usize = 4;
    /// All systems in chapter order.
    pub const ALL: [Self; Self::COUNT] = [
        Self::EmergencyPower,
        Self::ManualControl,
        Self::Attitude,
        Self::Engine,
        Self::Scanner,
        Self::Defence,
        Self::Solar,
        Self::Tractor,
    ];

    /// Position in [`System::ALL`]; the chapter number is one more.
    pub fn number(self) -> usize {
        self as usize
    }

    /// The data of this system.
    pub fn chapter(self) -> &'static Chapter {
        &CHAPTERS[self.number()]
    }
}
