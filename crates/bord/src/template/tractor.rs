// Kapitel 8: Traktorstrahl.
//
// Der Strahl an der Schleuse ist heil, nur weiß er
// nicht, was er holen soll. Er zieht ein Stück heran
// und drückt dabei das Schiff zurück.
// Speichern: Cmd+S (Strg+S).
// Probe mit Übungsstücken: Shift+B.
//
// Jedes Stück (Piece) hat diese Werte:
//     distance  wie weit es von der Luke weg ist, in m
//     speed     wie schnell es ist, vom Schiff aus, m/s
//     mass      wie schwer es ist, in t
//     price     was eine Tonne davon bringt, in Credits

use crate::*;

// Eine Methode gehört zu einem Ding. value (Wert) ist
// schon fertig: p.value() ist der Wert des Stücks p.
impl Piece {
    pub fn value(&self) -> f64 {
        self.mass * self.price
    }
}

// 1. Welches Stück? (choose: wählen)
//    Gesucht ist ein Platz in der Liste: das nächste
//    Stück, das langsam genug ist (speed unter SLOW).
//    Gezählt wird ab 0. Passt keines: None.
//    Merk dir den besten Platz und geh mit
//    for (index, p) in pieces.iter().enumerate() durch.
pub fn choose(pieces: &[Piece]) -> Option<usize> {
    None
}

// 2. Wie stark ziehen? (pull: ziehen)
//    1.0 ist volle Kraft heran, -1.0 volle Kraft weg.
//    An der Luke darf das Stück höchstens 3 m/s haben,
//    sonst prallt es ab und schrammt den Rumpf.
//    memory bleibt von Aufruf zu Aufruf erhalten:
//    memory.distance ist bei einem neuen Stück 0.0.
//    Schreib dir p.distance hinein, dann weißt du beim
//    nächsten Aufruf, wie schnell es näher kommt:
//        (memory.distance - p.distance) / STEP
//    STEP ist die Zeit zwischen zwei Aufrufen.
pub fn pull(p: &Piece, memory: &mut Memory) -> f64 {
    1.0
}

// 3. Lohnt es sich? (worth_it)
//    Passt das Stück nicht mehr hinein: nein.
//    Ist der Frachtraum fast voll (weniger als 10 t
//    frei), lohnen nur noch Stücke, die je Tonne
//    mindestens 80 Credits bringen. Sonst alles.
//        hold.free  wie viel noch hineinpasst, in t
//        hold.load  wie viel an Bord ist, in t
//    Jemand hat zwei Stellen verfälscht.
pub fn worth_it(p: &Piece, hold: &Hold) -> bool {
    if p.mass > hold.free {
        return false;
    }
    let nearly_full = hold.load < 10.0;
    !nearly_full || p.value() < 80.0 * p.mass
}
