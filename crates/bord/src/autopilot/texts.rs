//! The three milestones of the autopilot, with hints and neat tricks.

use crate::project::Goal;
use lang::Text;

/// The milestones, in order.
pub static GOALS: [Goal; 3] = [
    Goal {
        title: Text::new("Losfliegen", "Set off"),
        instruction: Text::new(
            "Schieb das Schiff auf das Ziel zu. ship.pos zeigt vom Ziel zum Schiff.",
            "Push the ship towards the destination. ship.pos points from the destination to the \
             ship.",
        ),
        tips: [
            Text::new(
                "Wenn pos vom Ziel zum Schiff zeigt, dann zeigt -ship.pos vom Schiff zum Ziel.",
                "If pos points from the destination to the ship, then -ship.pos points from the \
                 ship to the destination.",
            ),
            Text::new(
                "Order::Burn mit along: -ship.pos, g: 0.1 und seconds: 60.0. Mehr Schub kostet \
                 viel mehr Treibstoff, als er Zeit spart.",
                "Order::Burn with along: -ship.pos, g: 0.1 and seconds: 60.0. More thrust costs far \
                 more propellant than it saves time.",
            ),
            Text::new(
                "Order::Burn { along: -ship.pos, g: 0.1, seconds: 60.0 }",
                "Order::Burn { along: -ship.pos, g: 0.1, seconds: 60.0 }",
            ),
        ],
        trick: Text::new(
            "seconds darf weit weg vom Ziel groß sein: Dann wird dein Programm nur selten gefragt.",
            "Far from the destination seconds may be large: then your program is rarely asked.",
        ),
    },
    Goal {
        title: Text::new("Rechtzeitig wenden und bremsen", "Turn and brake in time"),
        instruction: Text::new(
            "Wer nur schiebt, rast vorbei. Fang an zu bremsen, solange der Weg noch reicht.",
            "If you only push, you shoot past. Start to brake while the way is still long enough.",
        ),
        tips: [
            Text::new(
                "Mit der Bremsbeschleunigung a brauchst du aus dem Tempo v die Strecke v*v/(2*a). \
                 Anders gesagt: Im Abstand d darfst du höchstens (2*a*d).sqrt() schnell sein.",
                "Braking with the acceleration a from the speed v takes the way v*v/(2*a). Put the \
                 other way round: at the distance d you may be at most (2*a*d).sqrt() fast.",
            ),
            Text::new(
                "Rechne aus, wie schnell du jetzt sein willst, und in welche Richtung: \
                 -ship.pos.normalized() mal diesem Tempo. Nimm für a nur die Hälfte deines \
                 Schubs, dann bleibt Platz zum Wenden.",
                "Work out how fast you want to be now, and which way: -ship.pos.normalized() times \
                 that speed. Take only half your thrust for a, then there is room to turn.",
            ),
            Text::new(
                "let a = 0.05 * G;\n\
                 let wanted = -ship.pos.normalized() * (2.0 * a * ship.distance).sqrt();\n\
                 let error = wanted - ship.velocity;\n\
                 Order::Burn { along: error, g: 0.1, seconds: ... }",
                "let a = 0.05 * G;\n\
                 let wanted = -ship.pos.normalized() * (2.0 * a * ship.distance).sqrt();\n\
                 let error = wanted - ship.velocity;\n\
                 Order::Burn { along: error, g: 0.1, seconds: ... }",
            ),
        ],
        trick: Text::new(
            "Schieb immer entlang von Wunschtempo minus Tempo: Dann wendet das Schiff von selbst, \
             wenn die Bremskurve erreicht ist.",
            "Always push along wanted velocity minus velocity: then the ship turns by itself once \
             it reaches the braking curve.",
        ),
    },
    Goal {
        title: Text::new("Neben der Station zur Ruhe kommen", "Come to rest beside the station"),
        instruction: Text::new(
            "Höchstens 2 km vom Ziel und langsamer als 5 m/s: Dann bestelle Order::Arrived.",
            "At most 2 km from the destination and slower than 5 m/s: then order Order::Arrived.",
        ),
        tips: [
            Text::new(
                "Nah am Ziel muss jede Order kurz und sanft sein: Nimm für seconds die Zeit, in \
                 der dein Schub den Fehler gerade abbaut.",
                "Close to the destination every order has to be short and gentle: take for seconds \
                 the time in which your thrust just removes the error.",
            ),
            Text::new(
                "seconds = (error.length() / a).clamp(1.0, 600.0) und g = error.length() / seconds \
                 / G, höchstens 0.1.",
                "seconds = (error.length() / a).clamp(1.0, 600.0) and g = error.length() / seconds \
                 / G, at most 0.1.",
            ),
            Text::new(
                "if ship.distance < ARRIVE_DISTANCE && ship.speed < ARRIVE_SPEED {\n    \
                 return Order::Arrived;\n}\n\
                 let seconds = (error.length() / a).clamp(1.0, 600.0);\n\
                 let g = (error.length() / seconds / G).min(0.1);\n\
                 Order::Burn { along: error, g, seconds }",
                "if ship.distance < ARRIVE_DISTANCE && ship.speed < ARRIVE_SPEED {\n    \
                 return Order::Arrived;\n}\n\
                 let seconds = (error.length() / a).clamp(1.0, 600.0);\n\
                 let g = (error.length() / seconds / G).min(0.1);\n\
                 Order::Burn { along: error, g, seconds }",
            ),
        ],
        trick: Text::new(
            "Ist ein Planet im Weg (ship.obstacle), schau, ob du auf ihn zufliegst (seine pos und \
             velocity gegen deine). Dann schieb zuerst quer weg von seiner Mitte, kräftig. Sonst \
             ziel ein paar Radien neben ihn.",
            "If a planet is in the way (ship.obstacle), see whether you are flying at it (its pos \
             and velocity against yours). Then first push sideways, away from its middle, hard. \
             Otherwise aim a few radii beside it.",
        ),
    },
];
