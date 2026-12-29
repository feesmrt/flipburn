// Kapitel 5: Scanner.
//
// Der Scanner sieht die Himmelskörper, aber niemand
// liest seine Daten. Speichern: Cmd+S (Strg+S).
//
// Eine Liste sind viele Dinge der gleichen Art
// nacheinander, wie ein Einkaufszettel. Die Liste
// objects (Objekte) hat je Eintrag zwei Werte:
//     name       der Name, zum Beispiel "Mond"
//     distance   der Abstand in Millionen Kilometern
// Einen Wert holst du mit dem Punkt: object.name
//
// [Object] heißt: eine Liste von Objekten. Das & davor
// heißt: Du darfst sie ansehen. Lass beides stehen.

use crate::*;

// 1. Wie viele Objekte stehen in der Liste?
//    count heißt Anzahl.
//    usize ist eine ganze Zahl ab 0, ohne Punkt.
pub fn count(objects: &[Object]) -> usize {
    0
}

// 2. Wie viele sind näher als 1.0 Millionen Kilometer?
//    nearby heißt in der Nähe.
//    for geht eine Liste durch, einen Eintrag nach dem
//    anderen. let mut legt einen Wert an, der sich
//    ändern darf. So zählt man Preise zusammen:
//        let mut total = 0.0;
//        for price in prices {
//            total += price;
//        }
pub fn nearby(objects: &[Object]) -> usize {
    0
}

// 3. Welches Objekt ist am nächsten? (nearest)
//    In einer leeren Liste gibt es keines. Dafür hat
//    Rust Option, eine Schachtel: Some(object) ist
//    eine mit Inhalt, None ist die leere.
pub fn nearest(objects: &[Object]) -> Option<&Object> {
    None
}
