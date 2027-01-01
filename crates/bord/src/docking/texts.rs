//! The words of the docking project: the three tasks with their hints and neat tricks.

use lang::Text;

/// One of the three milestones of the trial.
pub struct Goal {
    /// Short heading.
    pub title: Text,
    /// What to do.
    pub instruction: Text,
    /// Revealed one at a time, the last one shows almost the solution.
    pub tips: [Text; 3],
    /// A neat trick, once it is reached.
    pub trick: Text,
}

/// The three milestones, in order.
pub static GOALS: [Goal; 3] = [
    Goal {
        title: Text::new("Ausrichten", "Line up"),
        instruction: Text::new(
            "Dreh das Schiff, bis ship.angle klein ist und es sich nicht mehr dreht.",
            "Turn the ship until ship.angle is small and it no longer rotates.",
        ),
        tips: [
            Text::new(
                "Gib erst eine Wunschdrehzahl vor: je weiter weg, desto schneller. Dann gleichst du den Unterschied zur echten Drehzahl mit dem Stick aus.",
                "First choose a wanted rate: the farther away, the faster. Then use the stick to close the gap to the real rate.",
            ),
            Text::new(
                "Für jede Achse: want = (ship.turn.x * 0.3).clamp(-0.8, 0.8). Ein Stick von 1.0 ändert die Drehzahl in einem Schritt um ship.turn_accel * STEP.",
                "For each axis: want = (ship.turn.x * 0.3).clamp(-0.8, 0.8). A stick of 1.0 changes the rate by ship.turn_accel * STEP in one step.",
            ),
            Text::new(
                "fn stick(ship: &Ship, turn: f64, rate: f64) -> f64 {\n    let want = (turn * 0.3).clamp(-0.8, 0.8);\n    let gap = want - rate;\n    (0.5 * gap / (ship.turn_accel * STEP)).clamp(-1.0, 1.0)\n}\n// in step:\nlet turn = [\n    stick(ship, ship.turn.x, ship.rates.x),\n    stick(ship, ship.turn.y, ship.rates.y),\n    stick(ship, ship.turn.z, ship.rates.z),\n];\n// Task::Align:\nOrder::Steer { turn, push: [0.0; 3], thrust: 0.0 }\n// and before it:\nif ship.angle < 2.0 && ship.rates.length() < 0.2 {\n    self.task = Task::Hold;\n}",
                "fn stick(ship: &Ship, turn: f64, rate: f64) -> f64 {\n    let want = (turn * 0.3).clamp(-0.8, 0.8);\n    let gap = want - rate;\n    (0.5 * gap / (ship.turn_accel * STEP)).clamp(-1.0, 1.0)\n}\n// in step:\nlet turn = [\n    stick(ship, ship.turn.x, ship.rates.x),\n    stick(ship, ship.turn.y, ship.rates.y),\n    stick(ship, ship.turn.z, ship.rates.z),\n];\n// Task::Align:\nOrder::Steer { turn, push: [0.0; 3], thrust: 0.0 }\n// and before it:\nif ship.angle < 2.0 && ship.rates.length() < 0.2 {\n    self.task = Task::Hold;\n}",
            ),
        ],
        trick: Text::new(
            "Eine kleine eigene Funktion für eine Achse spart dir, dreimal dasselbe zu schreiben.",
            "A small function of your own for one axis saves writing the same thing three times.",
        ),
    },
    Goal {
        title: Text::new("Warteplatz", "Holding point"),
        instruction: Text::new(
            "Flieg zu 20 m vor dem Port (pos.x = 0, pos.y = 20, pos.z = 0) und halte dort an. \
             Merk dir in self.task, wie weit du bist.",
            "Fly to 20 m in front of the port (pos.x = 0, pos.y = 20, pos.z = 0) and stop there. \
             Keep in self.task how far you are.",
        ),
        tips: [
            Text::new(
                "Wie beim Drehen: erst eine Wunschgeschwindigkeit zum Ziel hin, dann den Unterschied zur echten mit push ausgleichen. Bist du da, wechsle den Zustand.",
                "As with turning: first a wanted velocity towards the goal, then close the gap to the real one with push. Once there, change the state.",
            ),
            Text::new(
                "Nah am Ziel muss die Wunschgeschwindigkeit klein werden: (-0.05 * abstand), begrenzt auf -1.0 bis 1.0. Die Steuerung ist wie beim Drehen, mit ship.push_accel.",
                "Near the goal the wanted velocity must get small: (-0.05 * distance), limited to -1.0 to 1.0. Steer it as when turning, with ship.push_accel.",
            ),
            Text::new(
                "fn push(ship: &Ship, offset: f64, speed: f64) -> f64 {\n    let want = (-0.05 * offset).clamp(-1.0, 1.0);\n    let gap = want - speed;\n    (0.5 * gap / (ship.push_accel * STEP)).clamp(-1.0, 1.0)\n}\n// Task::Hold:\nlet y = ship.pos.y - 20.0;\nif y.abs() < 1.0 && ship.velocity.length() < 0.1\n    && ship.pos.x.abs() < 0.2 && ship.pos.z.abs() < 0.2\n{\n    self.task = Task::Push;\n}\nOrder::Steer { turn, thrust: 0.0, push: [\n    push(ship, ship.pos.x, ship.velocity.x),\n    push(ship, y, ship.velocity.y),\n    push(ship, ship.pos.z, ship.velocity.z),\n] }",
                "fn push(ship: &Ship, offset: f64, speed: f64) -> f64 {\n    let want = (-0.05 * offset).clamp(-1.0, 1.0);\n    let gap = want - speed;\n    (0.5 * gap / (ship.push_accel * STEP)).clamp(-1.0, 1.0)\n}\n// Task::Hold:\nlet y = ship.pos.y - 20.0;\nif y.abs() < 1.0 && ship.velocity.length() < 0.1\n    && ship.pos.x.abs() < 0.2 && ship.pos.z.abs() < 0.2\n{\n    self.task = Task::Push;\n}\nOrder::Steer { turn, thrust: 0.0, push: [\n    push(ship, ship.pos.x, ship.velocity.x),\n    push(ship, y, ship.velocity.y),\n    push(ship, ship.pos.z, ship.velocity.z),\n] }",
            ),
        ],
        trick: Text::new(
            "Der Wechsel des Zustands gehört an eine Stelle: if angekommen { self.task = \
             Task::Push; } Dann liest sich match wie ein Fahrplan.",
            "Change the state in one place: if arrived { self.task = Task::Push; } Then match \
             reads like a timetable.",
        ),
    },
    Goal {
        title: Text::new("Andocken", "Dock"),
        instruction: Text::new(
            "Vom Warteplatz langsam hinein: höchstens 0,3 m/s, in der Mitte bleiben.",
            "From the holding point slowly in: at most 0.3 m/s, stay in the middle.",
        ),
        tips: [
            Text::new(
                "Nah am Port langsam: nach vorn höchstens etwa 0,2 m/s. Dreh weiter und halte die Mitte wie zuvor.",
                "Go slowly near the port: at most about 0.2 m/s forward. Keep turning and centring as before.",
            ),
            Text::new(
                "Nach vorn heißt -y: want = -(0.05 * ship.pos.y).clamp(0.1, 0.2). Sobald die Klammern greifen, fragt niemand mehr.",
                "Forward means -y: want = -(0.05 * ship.pos.y).clamp(0.1, 0.2). Once the clamps catch, nobody asks any more.",
            ),
            Text::new(
                "// Task::Push:\nlet want = -(0.05 * ship.pos.y).clamp(0.1, 0.2);\nlet gap = want - ship.velocity.y;\nlet y = (0.5 * gap / (ship.push_accel * STEP)).clamp(-1.0, 1.0);\nOrder::Steer { turn, thrust: 0.0, push: [\n    push(ship, ship.pos.x, ship.velocity.x),\n    y,\n    push(ship, ship.pos.z, ship.velocity.z),\n] }",
                "// Task::Push:\nlet want = -(0.05 * ship.pos.y).clamp(0.1, 0.2);\nlet gap = want - ship.velocity.y;\nlet y = (0.5 * gap / (ship.push_accel * STEP)).clamp(-1.0, 1.0);\nOrder::Steer { turn, thrust: 0.0, push: [\n    push(ship, ship.pos.x, ship.velocity.x),\n    y,\n    push(ship, ship.pos.z, ship.velocity.z),\n] }",
            ),
        ],
        trick: Text::new(
            "Mit ship.bumped merkt dein Programm, dass es abgeprallt ist, und kann zurück zum \
             Warteplatz gehen.",
            "With ship.bumped your program notices that it bounced off and can go back to the \
             holding point.",
        ),
    },
];
