// Kapitel 1: Notstrom.
//
// Alles ist aus, nur der Bordcomputer läuft
// auf Batterie.
// Drei kleine Funktionen bringen das Schiff zurück.
// Speichern: Cmd+S (Windows und Linux: Strg+S).
//
// Eine Funktion ist ein Stück Programm mit einem Namen.
// Die letzte Zeile zwischen { und }, OHNE Semikolon,
// ist ihre Antwort.

// 1. main_switch ist der Hauptschalter:
//    true ist an, false ist aus.
pub fn main_switch() -> bool {
    false
}

// 2. Wie viele Stunden reicht die Batterie?
//    time_left heißt Restzeit.
//    charge (Ladung): was noch drin ist.
//    consumption (Verbrauch): was je Stunde weggeht.
pub fn time_left(charge: f64, consumption: f64) -> f64 {
    0.0
}

// 3. Soll gewarnt werden?
//    warning heißt Warnung.
//    hours (Stunden): so lange reicht die Batterie noch.
pub fn warning(hours: f64) -> bool {
    false
}
