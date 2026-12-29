
/// Was die Sensoren melden.
pub struct Sensoren {
    /// Winkel zum Ziel in Grad, das Vorzeichen nennt die Drehrichtung.
    pub winkel: f64,
    /// Drehrate in Grad je Sekunde.
    pub drehrate: f64,
}

/// Drehbeschleunigung bei Rückgabe 1.0, in Grad je Sekunde².
pub const VOLLE_KRAFT: f64 = 2.0;
/// Schneller dreht sich das Schiff nicht, in Grad je Sekunde.
pub const HOECHSTRATE: f64 = 10.0;

#[path = "lageregelung.rs"]
#[forbid(unsafe_code)]
mod programm;

#[unsafe(export_name = "ausrichten")]
pub extern "C" fn e_ausrichten(winkel: f64, drehrate: f64, _: f64) -> f64 {
    let f: fn(&Sensoren) -> f64 = programm::ausrichten;
    f(&Sensoren { winkel, drehrate })
}
