// Willkommen an Bord! Die Lageregelung ist ausgefallen, jetzt bist du dran.
//
// Die Funktion unten steuert die kleinen Düsen, die das Schiff drehen.
// Das Spiel ruft sie achtmal je Sekunde Flugzeit auf. Sobald du speicherst
// (Cmd+S, unter Windows und Linux Strg+S), gilt dein neues Programm.
//
// Die Sensoren sagen dir:
//   s.winkel    wie weit es bis zum Ziel ist, in Grad.
//               Plus oder Minus sagt, auf welcher Seite das Ziel liegt.
//   s.drehrate  wie schnell sich das Schiff gerade dreht, in Grad je Sekunde.
//               Auch hier sagt das Vorzeichen, in welche Richtung.
//
// Deine Antwort ist die Kraft der Düsen, eine Kommazahl von -1.0 bis 1.0:
//    1.0   volle Kraft in Plus-Richtung
//    0.0   Düsen aus (dreht sich das Schiff schon, dreht es sich weiter!)
//   -1.0   volle Kraft in Minus-Richtung
//
// Zum Nachschauen kannst du Text ins Spiel schreiben:
//   melde!("Winkel: {:.1}", s.winkel);

use crate::*;

pub fn ausrichten(s: &Sensoren) -> f64 {
    // Die letzte Zeile ohne Semikolon ist die Antwort.
    0.0
}
