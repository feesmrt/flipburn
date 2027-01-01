//! The words of the trade captain: the three milestones of the trial with hints and tricks.

use crate::project::Goal;
use lang::Text;

/// The three milestones, in order.
pub static GOALS: [Goal; 3] = [
    Goal {
        title: Text::new("Kaufen", "Buy"),
        instruction: Text::new(
            "Die Probe beginnt angedockt an Hafen 1. Kauf dort etwas: Order::Buy(gut, tonnen).",
            "The trial starts docked at Harbor 1. Buy something there: Order::Buy(good, tonnes).",
        ),
        tips: [
            Text::new(
                "Gib die Order in Task::Trade und wechsle danach den Zustand. Das Schiff kauft so viel, wie Geld und Laderaum erlauben.",
                "Give the order in Task::Trade and change the state afterwards. The ship buys as much as money and hold allow.",
            ),
            Text::new(
                "Lebensmittel sind auf der Erde billig und auf dem Mars teuer. Order::Buy(Good::Food, ship.hold) kauft so viel wie möglich.",
                "Food is cheap on Earth and dear on Mars. Order::Buy(Good::Food, ship.hold) buys as much as possible.",
            ),
            Text::new(
                "// Task::Trade:\nlet good = Good::Food;\nself.task = Task::Fly;\nOrder::Buy(good, ship.hold)",
                "// Task::Trade:\nlet good = Good::Food;\nself.task = Task::Fly;\nOrder::Buy(good, ship.hold)",
            ),
        ],
        trick: Text::new(
            "Ein zu großer Wert schadet nicht: ship.hold als Menge heißt \"so viel wie geht\".",
            "A large number does no harm: ship.hold as the amount means \"as much as possible\".",
        ),
    },
    Goal {
        title: Text::new("Hinfliegen", "Fly there"),
        instruction: Text::new(
            "Flieg nach Depot 2 (oder zu einer anderen Station) und docke dort an. In der Probe hilft dir das gekaufte Andockprogramm.",
            "Fly to Depot 2 (or another station) and dock there. In the trial the bought docking program helps you.",
        ),
        tips: [
            Text::new(
                "Order::FlyTo(Place::Depot2) fliegt hin und wartet 3 km daneben. Dann sagt ship.near, dass du da bist, und Order::Dock dockt an.",
                "Order::FlyTo(Place::Depot2) flies there and waits 3 km beside it. Then ship.near says you are there, and Order::Dock docks.",
            ),
            Text::new(
                "Merk dir das Ziel in self.to. Bis eine Order fertig ist, steht in ship.last Running: Gib dann dieselbe Order oder Order::Wait.",
                "Keep the destination in self.to. Until an order is finished ship.last says Running: give the same order or Order::Wait then.",
            ),
            Text::new(
                "// self.to: Place, in new(): Place::Depot2\n// Task::Fly:\nif ship.near == Some(self.to) {\n    self.task = Task::Dock;\n    Order::Dock\n} else {\n    Order::FlyTo(self.to)\n}",
                "// self.to: Place, in new(): Place::Depot2\n// Task::Fly:\nif ship.near == Some(self.to) {\n    self.task = Task::Dock;\n    Order::Dock\n} else {\n    Order::FlyTo(self.to)\n}",
            ),
        ],
        trick: Text::new(
            "ship.last ist auch Refused(warum). Bei Why::NoPropellant hilft Order::Refuel.",
            "ship.last may also be Refused(why). For Why::NoPropellant, Order::Refuel helps.",
        ),
    },
    Goal {
        title: Text::new("Die Runde", "The round"),
        instruction: Text::new(
            "Verkaufe dort, kaufe neu, flieg zurück und docke an Hafen 1 an: ohne Ende, Runde um Runde.",
            "Sell there, buy anew, fly back and dock at Harbor 1: round after round, without end.",
        ),
        tips: [
            Text::new(
                "Verkaufe erst alles, was die Station nimmt, dann kaufe. Beim Mars ist Platin billig und auf der Erde teuer.",
                "First sell all the station takes, then buy. Platinum is cheap at Mars and dear on Earth.",
            ),
            Text::new(
                "for good in Good::ALL geht alle Waren durch. Nur verkaufen, wenn ship.cargo(good) > 0 und ship.price(good) noch wanted > 0 hat.",
                "for good in Good::ALL goes through all goods. Sell only if ship.cargo(good) > 0 and ship.price(good) still has wanted > 0.",
            ),
            Text::new(
                "// Task::Dock:\nif ship.docked == Some(self.to) {\n    self.to = if self.to == Place::Depot2 {\n        Place::Harbor1\n    } else {\n        Place::Depot2\n    };\n    self.task = Task::Trade;\n    Order::Wait\n} else {\n    Order::Dock\n}\n// Task::Trade, first sell everything:\nfor good in Good::ALL {\n    let wanted = ship.price(good).map_or(0, |p| p.wanted);\n    if ship.cargo(good) > 0 && wanted > 0 {\n        return Order::Sell(good, ship.cargo(good));\n    }\n}\n// then buy: Food at Harbor1, Platinum at Depot2",
                "// Task::Dock:\nif ship.docked == Some(self.to) {\n    self.to = if self.to == Place::Depot2 {\n        Place::Harbor1\n    } else {\n        Place::Depot2\n    };\n    self.task = Task::Trade;\n    Order::Wait\n} else {\n    Order::Dock\n}\n// Task::Trade, first sell everything:\nfor good in Good::ALL {\n    let wanted = ship.price(good).map_or(0, |p| p.wanted);\n    if ship.cargo(good) > 0 && wanted > 0 {\n        return Order::Sell(good, ship.cargo(good));\n    }\n}\n// then buy: Food at Harbor1, Platinum at Depot2",
            ),
        ],
        trick: Text::new(
            "Mit ship.seen(ort, gut) kannst du die Ware wählen, die dort am meisten bringt.",
            "With ship.seen(place, good) you can choose the good that brings the most there.",
        ),
    },
];
