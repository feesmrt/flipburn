//! The German names the player code used to have, and today's. The conversion of
//! old files and the error help share this list.

use crate::System;

pub(crate) type Pairs = &'static [(&'static str, &'static str)];

/// The functions the ship calls.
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
        System::Scanner | System::Defence | System::Solar | System::Tractor => &[],
    }
}

/// Values that stand behind a dot.
pub(crate) fn fields(system: System) -> Pairs {
    match system {
        System::Attitude => &[("winkel", "angle"), ("drehrate", "turn_rate")],
        System::Engine => &[("tempo", "speed"), ("ziel", "goal"), ("temperatur", "temperature")],
        _ => &[],
    }
}

/// Types and constants of the ship.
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

/// Names that only appeared in the template: whoever types them out of habit is
/// told today's name.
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

/// Today's name for a German one. Upper and lower case matter for types.
pub(crate) fn english(system: System, name: &str) -> Option<&'static str> {
    let own = [functions(system), fields(system), types(system), OTHER_NAMES];
    let exact = own.iter().flat_map(|p| p.iter()).find(|p| p.0 == name);
    let lower = name.to_lowercase();
    exact.or_else(|| own.iter().flat_map(|p| p.iter()).find(|p| p.0 == lower)).map(|p| p.1)
}
