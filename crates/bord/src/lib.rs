//! Bordsysteme, die der Spieler selbst in Rust schreibt: übersetzen mit
//! `rustc` nach WebAssembly, ausführen mit `wasmi`, ohne Bevy.

mod aufgaben;
mod datei;
mod editor;
mod farben;
mod fehler;
mod programm;
mod rechner;
mod tafel;
mod uebersetzen;

pub use aufgaben::{AUFGABEN, Aufgabe, Pruefung};
pub use datei::Terminal;
pub use editor::{Bewegung, Editor, HOECHSTENS, Reihe, Umfang, saeubern};
pub use farben::{Farbe, farben};
pub use fehler::Fehler;
pub use programm::Programm;
pub use rechner::{Bordcomputer, Zustand};
pub use tafel::{Anzeige, Satz, Sitzung, Ton, ZEILE, Zeile, oeffnen_befehl, zustand_wort};
pub use uebersetzen::{Abbruch, Fehlend, uebersetze};

/// Inhalt einer neuen `lageregelung.rs`.
pub const VORLAGE: &str = include_str!("vorlage/lageregelung.rs");
/// Name der Datei, die der Spieler bearbeitet.
pub const DATEI: &str = "lageregelung.rs";
/// Höhe der Tafel außerhalb des Texts (Rand, Titelzeile, Knöpfe) in
/// Entwurfspunkten.
pub const RAHMEN: f64 = 66.0;
