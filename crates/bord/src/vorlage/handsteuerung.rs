// Kapitel 2: Handsteuerung.
//
// Die Tasten sind da, aber niemand sagt den Düsen,
// was sie bedeuten.
// Speichern: Cmd+S (Windows und Linux: Strg+S).

// 1. Die Tasten A (links) und D (rechts).
//    true heißt: Taste gedrückt.
//    Antwort: 1.0 nach links, -1.0 nach rechts,
//    0.0 gar nicht.
pub fn drehen(links: bool, rechts: bool) -> f64 {
    0.0
}

// 2. Die Taste H hält das Schiff an.
//    drehrate: so schnell dreht es sich,
//    in Grad je Sekunde.
//    Das Vorzeichen sagt, in welche Richtung.
//    Antwort: Kraft der Düsen von -1.0 bis 1.0.
pub fn halten(drehrate: f64) -> f64 {
    0.0
}

// 3. Der Schubhebel (Tasten V und C). Er klemmt und meldet
//    auch Werte unter 0.0 und über 1.0.
//    Antwort: der Schub von 0.0 bis 1.0.
pub fn schubhebel(hebel: f64) -> f64 {
    0.0
}
