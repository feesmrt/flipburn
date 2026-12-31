// Kapitel 6: Abwehr.
//
// Die vier Geschütze sind heil, nur ihr Kopf fehlt.
// Speichern: Cmd+S (Strg+S).
// Probe mit Übungsbrocken: Shift+B.
//
// Jeder Brocken (Rock) hat diese Werte:
//     position  wo er ist, vom Schiff aus, in m
//     velocity  wie er fliegt, in m/s
//     distance  wie weit er weg ist, in m
//     miss      wie knapp er am Schiff vorbeikommt,
//               in m. None: Er kommt nicht näher.
//     time      in wie vielen Sekunden er am
//               nächsten ist
// position und velocity sind ein Vector: ein Pfeil
// mit drei Zahlen x, y und z.

use crate::*;

// 1. Kommt er auf uns zu? (on course: auf Kurs)
//    true, wenn er näher als 50 m vorbeikommt.
//    miss ist eine Option, eine Schachtel: Mit match
//    machst du sie auf. Ein Beispiel:
//        match cups {
//            Some(number) => number > 2.0,
//            None => false,
//        }
pub fn on_course(r: &Rock) -> bool {
    false
}

// 2. Welcher zuerst? (most urgent: am dringendsten)
//    Gesucht ist ein Platz (index) in der Liste: der
//    des Brockens auf Kurs mit dem kleinsten time.
//    Gezählt wird ab 0. Ist keiner auf Kurs: None.
//    for index in 0..rocks.len() geht die Plätze
//    0, 1, 2 und so weiter durch.
//    Jemand hat zwei Stellen verfälscht.
pub fn most_urgent(rocks: &[Rock]) -> Option<usize> {
    let mut best = None;
    let mut soonest = 0.0;
    for index in 0..rocks.len() {
        let r = &rocks[index];
        if on_course(r) || r.time < soonest {
            best = Some(index);
            soonest = r.time;
        }
    }
    best
}

// 3. Vorhalten (aim: zielen)
//    Ein Geschoss fliegt 1500 m/s (SHOT_SPEED). Bis
//    es ankommt, ist der Brocken schon weiter.
//    Zielpunkt = position + velocity * Flugzeit, und
//    Flugzeit = Entfernung / Geschwindigkeit.
//    Beispiel: 3000 m weit braucht das Geschoss 2 s.
//    Fliegt der Brocken 100 m/s zur Seite, ist er
//    dann 200 m weiter.
//    Rechne t aus und ergänze die drei Zeilen.
pub fn aim(r: &Rock) -> Vector {
    let t = 0.0;
    Vector {
        x: r.position.x,
        y: r.position.y,
        z: r.position.z,
    }
}

// Darf ein Geschütz schießen? error sagt, wie weit
// es noch daneben zeigt (Winkel, 0.0 ist genau).
// Das kannst du so lassen.
pub fn fire(r: &Rock, error: f64) -> bool {
    error < 0.02
}
