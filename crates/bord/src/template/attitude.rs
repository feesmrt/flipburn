// Willkommen an Bord! Die Lageregelung ist ausgefallen, jetzt bist du dran.
//
// Die Funktion unten steuert die kleinen Düsen, die das Schiff drehen.
// Das Spiel ruft sie achtmal je Sekunde Flugzeit auf. Sobald du speicherst
// (Cmd+S, unter Windows und Linux Strg+S), gilt dein neues Programm.
//
// Die Sensoren sagen dir:
//   s.angle      Winkel: wie weit es bis zum Ziel ist,
//                in Grad. Plus oder Minus sagt, auf
//                welcher Seite das Ziel liegt.
//   s.turn_rate  Drehrate: wie schnell sich das Schiff
//                gerade dreht, in Grad je Sekunde. Auch
//                hier sagt das Vorzeichen die Richtung.
//
// Deine Antwort ist die Kraft der Düsen, eine Kommazahl von -1.0 bis 1.0:
//    1.0   volle Kraft in Plus-Richtung
//    0.0   Düsen aus (dreht sich das Schiff schon, dreht es sich weiter!)
//   -1.0   volle Kraft in Minus-Richtung
//
// Zum Nachschauen kannst du Text ins Spiel schreiben:
//   report!("Winkel: {:.1}", s.angle);

use crate::*;

// align heißt ausrichten, s sind die Sensoren.
pub fn align(s: &Sensors) -> f64 {
    // Die letzte Zeile ohne Semikolon ist die Antwort.
    0.0
}

// Der Kompass meldet 0 bis 360 Grad. Gebraucht wird der
// kürzeste Weg zum Ziel, von -180 bis 180 Grad.
// Beispiel: 350 Grad weiter in Plus-Richtung ist dasselbe
// wie 10 Grad zurück, also -10.0.
// Das Schiff rechnet s.angle mit dieser Funktion aus.
// shortest_way heißt kürzester Weg, degrees heißt Grad.
pub fn shortest_way(degrees: f64) -> f64 {
    if degrees > 90.0 {
        degrees + 360.0
    } else {
        degrees
    }
}
