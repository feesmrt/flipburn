// Projekt: dein Handelskapitän (freiwillig).
//
// Dein Kapitän führt eine Handelsroute: andocken,
// verkaufen, kaufen, hinfliegen, andocken, zurück.
// Er drückt keine Tasten, er nennt Ziele: du antwortest
// mit einer Order, und das Schiff erledigt sie.
// Umschalt+H gibt ihm das Schiff, sobald er die Probe
// besteht (Speichern: Cmd+S).
//
// Wie beim Andockprogramm behält er zwischen den
// Aufrufen, was in Captain steht.
//
// ship.docked     Some(Place::Harbor1) oder None
// ship.money      dein Geld in Cr
// ship.hold       so viele Tonnen passen hinein
// ship.cargo(g)   so viele Tonnen von g an Bord
// ship.price(g)   Preise hier: buy, sell, stock, wanted
// ship.last       was aus der letzten Order wurde:
//                 Running, Done, Refused(warum)
//
// Order::Wait, FlyTo(ort), Dock, Undock, Refuel,
// Order::Buy(Good::Food, 5), Order::Sell(gut, 5)
//
// Aufgaben:
//   1. Am Dock etwas kaufen.
//   2. Zu einer anderen Station fliegen, andocken.
//   3. Verkaufen, zurückfliegen, wieder andocken.

use crate::*;

// Was tust du gerade?
enum Task {
    Trade,
    Fly,
    Dock,
}

pub struct Captain {
    task: Task,
}

impl Captain {
    pub fn new() -> Self {
        Self { task: Task::Trade }
    }

    pub fn step(&mut self, ship: &Ship) -> Order {
        match self.task {
            Task::Trade => Order::Wait,
            Task::Fly => Order::Wait,
            Task::Dock => Order::Wait,
        }
    }
}
