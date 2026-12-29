// Kapitel 2: Handsteuerung.
//
// Die Tasten sind da, aber niemand sagt den Düsen,
// was sie bedeuten.
// Speichern: Cmd+S (Windows und Linux: Strg+S).

// 1. turn heißt drehen: die Tasten A und D.
//    left (links) ist A, right (rechts) ist D.
//    true heißt: Taste gedrückt.
//    Antwort: 1.0 nach links, -1.0 nach rechts,
//    0.0 gar nicht.
pub fn turn(left: bool, right: bool) -> f64 {
    0.0
}

// 2. hold heißt anhalten: die Taste H.
//    turn_rate (Drehrate): so schnell dreht sich
//    das Schiff, in Grad je Sekunde.
//    Das Vorzeichen sagt, in welche Richtung.
//    Antwort: Kraft der Düsen von -1.0 bis 1.0.
pub fn hold(turn_rate: f64) -> f64 {
    0.0
}

// 3. throttle ist der Schubhebel (Tasten V und C).
//    lever (Hebel) klemmt und meldet auch Werte
//    unter 0.0 und über 1.0.
//    Antwort: der Schub von 0.0 bis 1.0.
pub fn throttle(lever: f64) -> f64 {
    0.0
}
