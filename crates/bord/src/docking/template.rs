// Projekt: dein Andockprogramm (freiwillig).
//
// Das Schiff fragt dein Programm achtmal pro Sekunde:
// "Was soll ich tun?" Du antwortest mit einer Order.
// Im Andockmodus gibt die Taste 8 ihm das Steuer,
// sobald es die Probe besteht (Speichern: Cmd+S).
//
// Anders als in den Kapiteln behält dein Programm
// zwischen den Aufrufen, was in DockingPilot steht.
//
// ship.pos       wo die Luke ist, vom Port aus, in m.
//                pos.y ist der Abstand davor.
// ship.velocity  wie schnell sie sich bewegt, in m/s
// ship.turn      wie weit noch gedreht werden muss,
//                in Grad; ship.rates: wie schnell
//                sich das Schiff dreht, Grad je Sekunde
// Order::Steer { turn, push, thrust }
//                turn: drehen, push: Düsen,
//                je -1.0 bis 1.0; thrust bleibt 0.0.
//
// Aufgaben:
//   1. Ausrichten: dreh das Schiff, bis es passt.
//   2. Warteplatz: 20 m vor dem Port anhalten.
//   3. Andocken: langsam hinein, höchstens 0.3 m/s.

use crate::*;

// Was tust du gerade?
enum Task {
    Align,
    Hold,
    Push,
}

pub struct DockingPilot {
    task: Task,
}

impl DockingPilot {
    pub fn new() -> Self {
        Self { task: Task::Align }
    }

    pub fn step(&mut self, ship: &Ship) -> Order {
        match self.task {
            Task::Align => Order::Nothing,
            Task::Hold => Order::Nothing,
            Task::Push => Order::Nothing,
        }
    }
}
