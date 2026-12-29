
/// Was die Sensoren melden.
pub struct Sensors {
    /// Winkel zum Ziel in Grad, das Vorzeichen nennt die Drehrichtung.
    pub angle: f64,
    /// Drehrate in Grad je Sekunde.
    pub turn_rate: f64,
}

/// Drehbeschleunigung bei Rückgabe 1.0, in Grad je Sekunde².
pub const FULL_FORCE: f64 = 2.0;
/// Schneller dreht sich das Schiff nicht, in Grad je Sekunde.
pub const MAX_TURN_RATE: f64 = 10.0;

#[path = "attitude.rs"]
#[forbid(unsafe_code)]
mod program;

/// Der Kompass misst 0 bis 360 Grad. Genau -180 bleibt knapp auf seiner Seite,
/// sonst drehte sich das Schiff dort anders herum als zuvor. Ebenso in
/// `board.rs`.
fn compass(angle: f64) -> f64 {
    let degrees = angle.rem_euclid(360.0);
    if angle < 0.0 { degrees.max(180f64.next_up()) } else { degrees }
}

#[unsafe(export_name = "align")]
pub extern "C" fn e_align(angle: f64, turn_rate: f64, _: f64) -> f64 {
    let f: fn(&Sensors) -> f64 = program::align;
    let shortest: fn(f64) -> f64 = program::shortest_way;
    f(&Sensors { angle: shortest(compass(angle)), turn_rate })
}

#[unsafe(export_name = "shortest_way")]
pub extern "C" fn e_shortest_way(degrees: f64, _: f64, _: f64) -> f64 {
    let f: fn(f64) -> f64 = program::shortest_way;
    f(degrees)
}
