// Kapitel 7: Solarzellen.
//
// Die drei Solarzellenfelder folgen der Sonne nicht mehr von
// selbst. Bei abgeschaltetem Triebwerk liefern nur sie und die
// Batterie Strom.
// Speichern: Cmd+S (Strg+S).
// Übung: Shift+T. Dabei rollt das Schiff, fliegt durch einen
// Schatten und tut so, als ob das Triebwerk zündet.

use crate::*;

// 1. Offen oder eingeklappt? (may_open: darf offen sein)
//    Situation ist ein enum: Das Schiff ist immer in genau
//    einem dieser Fälle:
//        Situation::Cruise     Triebwerk aus, nichts los
//        Situation::Thrust(g)  Triebwerk schiebt mit g
//        Situation::Docking    andocken oder angedockt
//        Situation::Alarm      Brocken in der Nähe
//    true: Felder ausfahren. false: eingeklappt.
//    Offen im freien Flug und bei sanftem Schub (g höchstens
//    0.05). In allen anderen Fällen zu.
//    Ein Beispiel mit match:
//        match weather {
//            Weather::Sunny => true,
//            Weather::Rain(litres) => litres < 1.0,
//        }
pub fn may_open(s: Situation) -> bool {
    false
}

// 2. Wie viel Strom? (power: Leistung)
//    Eine Methode: eine Funktion, die zu einem Ding gehört.
//    Sie steht in impl Array { }, und self ist das Feld, das
//    gefragt wird.
//        self.area     Fläche des Feldes in Quadratmetern
//        self.angle    wie weit die Zellen an der Sonne vorbei
//                      zeigen, in Grad: 0 ist genau darauf
//        sun.distance  Abstand zur Sonne (Erde ist 1.0)
//        sun.shadow    wie viel Sonne verdeckt ist: 0.0 bis 1.0
//    Leistung in Watt =
//        CELL_POWER * Fläche * cos(Winkel) / Abstand hoch 2
//        und davon nur, was nicht im Schatten liegt.
//    Hinter den Zellen (cos unter 0) kommt nichts an: 0.0.
//    Achtung: cos will Bogenmaß, nicht Grad.
impl Array {
    pub fn power(&self, sun: &Sun) -> f64 {
        0.0
    }
}

// 3. Zur Sonne drehen (steer: steuern)
//    Hier kommt nichts zurück: Du änderst die Felder selbst.
//    &mut heißt: Du darfst hineinschreiben.
//        array.turn   wohin die Zellen zeigen, in Grad
//        array.sun    wohin sie zeigen sollen
//        array.motor  wie schnell gedreht wird, Grad je Sekunde
//    Der Motor schafft höchstens MOTOR_MAX (15), in beide
//    Richtungen.
//    Geh mit for alle Felder durch und nimm den kurzen Weg.
//    Den rechnet shortest aus, du kennst es vom Kompass.
pub fn steer(arrays: &mut [Array]) {
    // Hier kommt deine Schleife hin.
}

pub fn shortest(degrees: f64) -> f64 {
    if degrees > 180.0 {
        degrees - 360.0
    } else if degrees < -180.0 {
        degrees + 360.0
    } else {
        degrees
    }
}
