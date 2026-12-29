//! Die deutschen Namen, die der Spielercode früher hatte, und ihre heutigen.
//! Die Umstellung alter Dateien und die Fehlerhilfe kennen dieselbe Liste.

use crate::System;

pub(crate) type Pairs = &'static [(&'static str, &'static str)];

/// Die Funktionen, die das Schiff ruft.
pub(crate) fn functions(system: System) -> Pairs {
    match system {
        System::EmergencyPower => {
            &[("hauptschalter", "main_switch"), ("restzeit", "time_left"), ("warnung", "warning")]
        }
        System::ManualControl => {
            &[("drehen", "turn"), ("halten", "hold"), ("schubhebel", "throttle")]
        }
        System::Attitude => &[("ausrichten", "align")],
        System::Engine => &[("schub", "thrust")],
        System::Scanner => &[],
    }
}

/// Werte, die hinter einem Punkt stehen.
pub(crate) fn fields(system: System) -> Pairs {
    match system {
        System::Attitude => &[("winkel", "angle"), ("drehrate", "turn_rate")],
        System::Engine => &[("tempo", "speed"), ("ziel", "goal"), ("temperatur", "temperature")],
        _ => &[],
    }
}

/// Typen und Konstanten des Schiffs.
pub(crate) fn types(system: System) -> Pairs {
    match system {
        System::Attitude => &[
            ("Sensoren", "Sensors"),
            ("VOLLE_KRAFT", "FULL_FORCE"),
            ("HOECHSTRATE", "MAX_TURN_RATE"),
        ],
        System::Engine => &[("Triebwerk", "Engine")],
        _ => &[],
    }
}

/// Namen, die nur in der Vorlage standen: Wer sie aus Gewohnheit tippt,
/// bekommt den heutigen genannt.
const OTHER_NAMES: Pairs = &[
    ("ladung", "charge"),
    ("verbrauch", "consumption"),
    ("stunden", "hours"),
    ("links", "left"),
    ("rechts", "right"),
    ("hebel", "lever"),
    ("drehrate", "turn_rate"),
    ("grad", "degrees"),
    ("kuerzester_weg", "shortest_way"),
    ("mittelwert", "mean"),
    ("anzahl", "count"),
    ("nahe", "nearby"),
    ("naechstes", "nearest"),
    ("objekte", "objects"),
    ("objekt", "object"),
    ("abstand", "distance"),
    ("melde", "report"),
    ("Objekt", "Object"),
];

/// Der heutige Name zu einem deutschen. Groß und klein zählt bei Typen.
pub(crate) fn english(system: System, name: &str) -> Option<&'static str> {
    let own = [functions(system), fields(system), types(system), OTHER_NAMES];
    let exact = own.iter().flat_map(|p| p.iter()).find(|p| p.0 == name);
    let lower = name.to_lowercase();
    exact.or_else(|| own.iter().flat_map(|p| p.iter()).find(|p| p.0 == lower)).map(|p| p.1)
}
