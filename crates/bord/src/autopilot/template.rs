// Dein eigener Autopilot. Er fliegt das Schiff von neben einer Station bis neben eine andere.
//
// Das Schiff ruft step auf, und deine Antwort sagt, wie lange sie gilt: von einer Sekunde bis zu
// einer Stunde. Dann wirst du wieder gefragt. Was du wissen kannst, steht in `ship`:
//
//   ship.pos          wo das Schiff ist, vom Ziel aus gesehen (m)
//   ship.velocity     wie schnell es sich relativ zum Ziel bewegt (m/s)
//   ship.distance     Abstand zum Ziel (m)
//   ship.speed        Tempo relativ zum Ziel (m/s)
//   ship.max_g        der stärkste Schub des Schiffs (g)
//   ship.turn_seconds so lange dauert eine Wende (s)
//   ship.obstacle     ein Planet oder Mond im Weg, falls es einen gibt
//
// Bestellen kannst du:
//
//   Order::Burn { along: richtung, g: 0.3, seconds: 60.0 }   Nase drehen und schieben
//   Order::Coast { seconds: 60.0 }                           treiben lassen
//   Order::Arrived                                           neben der Station in Ruhe
//
// Alles Weitere steht in api.rs und im Buch unter "Dein Autopilot".

use crate::*;

/// Was dein Autopilot gerade tut.
enum Task {
    /// Nichts: das Schiff treibt.
    Wait,
}

pub struct Autopilot {
    task: Task,
}

impl Autopilot {
    pub fn new() -> Self {
        Autopilot { task: Task::Wait }
    }

    pub fn step(&mut self, ship: &Ship) -> Order {
        match self.task {
            Task::Wait => {
                let km = ship.distance / 1000.0;
                report!("Noch {km:.0} km bis zum Ziel.");
                Order::Coast { seconds: LONGEST }
            }
        }
    }
}
