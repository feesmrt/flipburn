//! Die Bordsysteme, eines je Kapitel: Datei, Rahmen, Vorlage, Funktionen und
//! Aufgaben. Übersetzen, Ausführen, Editor und Tafel sind für alle gleich.
//!
//! Ein weiteres System braucht eine Variante in [`System`], sein [`Kapitel`],
//! eine Vorlage in `vorlage/` und einen Rahmen in `rahmen/`.

use crate::aufgaben::{AUFGABEN, Aufgabe, HANDSTEUERUNG, NOTSTROM, TRIEBWERK};

/// In der Reihenfolge der Kapitel: Eines wird frei, wenn das vorige geschafft
/// ist.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum System {
    Notstrom,
    Handsteuerung,
    #[default]
    Lageregelung,
    Triebwerk,
}

/// Art eines Werts in einer Funktion des Spielers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Art {
    Zahl,
    Wahr,
    /// Nur über den Rahmen zu füllen, nicht in Meldungen zu schreiben.
    Sensoren,
    /// Ebenso: die drei Werte des Triebwerks.
    Triebwerk,
}

pub(crate) struct Funktion {
    pub name: &'static str,
    pub signatur: &'static str,
    pub werte: &'static [Art],
    pub antwort: Art,
}

pub struct Kapitel {
    /// Überschrift, auch der Reiter im Terminal.
    pub name: &'static str,
    /// Name der Datei, die der Spieler bearbeitet.
    pub datei: &'static str,
    pub vorlage: &'static str,
    pub(crate) rahmen: &'static str,
    pub(crate) funktionen: &'static [Funktion],
    pub aufgaben: &'static [Aufgabe; 3],
    /// Meldungen des Bordcomputers, je höchstens zwei Sätze.
    pub beginn: &'static str,
    pub ende: &'static str,
    /// Auf der Tafel, wenn alles geschafft ist.
    pub geschafft: &'static str,
}

macro_rules! rahmen {
    ($datei:literal) => {
        concat!(include_str!("rahmen.rs"), include_str!(concat!("rahmen/", $datei)))
    };
}

static KAPITEL: [Kapitel; System::ANZAHL] = [
    Kapitel {
        name: "Notstrom",
        datei: "notstrom.rs",
        vorlage: include_str!("vorlage/notstrom.rs"),
        rahmen: rahmen!("notstrom.rs"),
        funktionen: &[
            Funktion {
                name: "hauptschalter",
                signatur: "pub fn hauptschalter() -> bool",
                werte: &[],
                antwort: Art::Wahr,
            },
            Funktion {
                name: "restzeit",
                signatur: "pub fn restzeit(ladung: f64, verbrauch: f64) -> f64",
                werte: &[Art::Zahl, Art::Zahl],
                antwort: Art::Zahl,
            },
            Funktion {
                name: "warnung",
                signatur: "pub fn warnung(stunden: f64) -> bool",
                werte: &[Art::Zahl],
                antwort: Art::Wahr,
            },
        ],
        aufgaben: &NOTSTROM,
        beginn: "Guten Morgen. Alle meine Programme sind weg, ich laufe auf Batterie.",
        ende: "Der Reaktor läuft wieder. Ich hatte mich schon fast ans Dunkle gewöhnt.",
        geschafft: "Alle drei Aufgaben geschafft: Das Schiff hat wieder Strom. Weiter geht es mit \
                    der Handsteuerung (im Terminal der Reiter „Handsteuerung“, Taste Punkt).",
    },
    Kapitel {
        name: "Handsteuerung",
        datei: "handsteuerung.rs",
        vorlage: include_str!("vorlage/handsteuerung.rs"),
        rahmen: rahmen!("handsteuerung.rs"),
        funktionen: &[
            Funktion {
                name: "drehen",
                signatur: "pub fn drehen(links: bool, rechts: bool) -> f64",
                werte: &[Art::Wahr, Art::Wahr],
                antwort: Art::Zahl,
            },
            Funktion {
                name: "halten",
                signatur: "pub fn halten(drehrate: f64) -> f64",
                werte: &[Art::Zahl],
                antwort: Art::Zahl,
            },
            Funktion {
                name: "schubhebel",
                signatur: "pub fn schubhebel(hebel: f64) -> f64",
                werte: &[Art::Zahl],
                antwort: Art::Zahl,
            },
        ],
        aufgaben: &HANDSTEUERUNG,
        beginn: "Die Tasten sind noch da. Leider weiß keine Düse, was sie bedeuten.",
        ende: "Du hast das Steuer zurück. Fahr vorsichtig, der Lack ist neu.",
        geschafft: "Alle drei Aufgaben geschafft. Nach Esc steuerst du selbst: A/D, W/S, Q/E, \
                    I J K L U O, H, V/C, B und X. Weiter mit der Lageregelung (Reiter im \
                    Terminal).",
    },
    Kapitel {
        name: "Lageregelung",
        datei: crate::DATEI,
        vorlage: crate::VORLAGE,
        rahmen: rahmen!("lageregelung.rs"),
        funktionen: &[Funktion {
            name: "ausrichten",
            signatur: "pub fn ausrichten(s: &Sensoren) -> f64",
            werte: &[Art::Sensoren],
            antwort: Art::Zahl,
        }],
        aufgaben: &AUFGABEN,
        beginn: "Die Nase findet ihr Ziel nicht mehr allein. Bring ihr bei, wie das geht.",
        ende: "Das Schiff dreht wieder, wohin du willst. Gut gemacht.",
        geschafft: "Glückwunsch! Alle drei Aufgaben sind geschafft. Die Tasten 5 bis 9 richten \
                    mit deinem Programm aus. Weiter mit dem Triebwerk (Reiter im Terminal).",
    },
    Kapitel {
        name: "Triebwerk",
        datei: "triebwerk.rs",
        vorlage: include_str!("vorlage/triebwerk.rs"),
        rahmen: rahmen!("triebwerk.rs"),
        funktionen: &[Funktion {
            name: "schub",
            signatur: "pub fn schub(t: &Triebwerk) -> f64",
            werte: &[Art::Triebwerk],
            antwort: Art::Zahl,
        }],
        aufgaben: &TRIEBWERK,
        beginn: "Das Haupttriebwerk ist heil, nur sein Regler ist weg. Die Kühlung hat auch schon \
                 bessere Tage gesehen.",
        ende: "Gebrannt und nichts geschmolzen: Das Schiff fliegt wieder. Sensoren und Orbit \
               kommen erst noch.",
        geschafft: "Alle drei Aufgaben geschafft: Das Schiff fliegt wieder, Komma zündet dein \
                    Programm. Sensoren und Orbit kommen in einem späteren Stand.",
    },
];

impl System {
    pub const ANZAHL: usize = 4;
    pub const ALLE: [Self; Self::ANZAHL] =
        [Self::Notstrom, Self::Handsteuerung, Self::Lageregelung, Self::Triebwerk];

    /// Platz in [`System::ALLE`]; die Kapitelnummer ist eins mehr.
    pub fn nummer(self) -> usize {
        self as usize
    }

    pub fn kapitel(self) -> &'static Kapitel {
        &KAPITEL[self.nummer()]
    }
}
