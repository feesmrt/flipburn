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

// 1. Der Hauptschalter: true ist an, false ist aus.
pub fn hauptschalter() -> bool {
    false
}

// 2. Wie viele Stunden reicht die Batterie?
//    ladung: was noch drin ist.
//    verbrauch: was je Stunde weggeht.
pub fn restzeit(ladung: f64, verbrauch: f64) -> f64 {
    0.0
}

// 3. Soll gewarnt werden?
//    stunden: so lange reicht die Batterie noch.
pub fn warnung(stunden: f64) -> bool {
    false
}
