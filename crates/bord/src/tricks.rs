//! For every solved task a neat trick: the same task shorter or clearer. It
//! gives away solutions, so only for what is solved.

use crate::System;
use lang::Text;

/// One trick: a short text and the code before and after.
pub struct Trick {
    /// Heading.
    pub title: Text,
    /// At most three short sentences.
    pub text: Text,
    /// Function bodies, both solve the task.
    pub before_code: &'static str,
    /// The shorter or clearer body.
    pub after_code: &'static str,
}

/// The trick for a task, from 0.
pub fn trick(system: System, number: usize) -> Option<&'static Trick> {
    TRICKS[system.number()].get(number)
}

static TRICKS: [[Trick; 3]; System::COUNT] = [
    [
        Trick {
            title: Text::new("Ohne return", "No return needed"),
            text: Text::new(
                "Viele Sprachen brauchen return für die Antwort. In Rust genügt der Wert in der \
                   letzten Zeile. return nimmt man nur, um eine Funktion früher zu verlassen.",
                "Many languages need return for the answer. In Rust, the value in the last line is \
            enough. You only use return to leave a function early.",
            ),
            before_code: "return true;",
            after_code: "true",
        },
        Trick {
            title: Text::new("Zwischenschritt sparen", "Skip the in-between step"),
            text: Text::new(
                "Was du nur einmal brauchst, musst du dir nicht mit let merken. Die Rechnung \
                   selbst darf die Antwort sein.",
                "If you need something only once, you do not have to store it with let. The \
            calculation itself can be the answer.",
            ),
            before_code: "let hours = charge / consumption;\nhours",
            after_code: "charge / consumption",
        },
        Trick {
            title: Text::new("Der Vergleich ist die Antwort", "The comparison is the answer"),
            text: Text::new(
                "Ein Vergleich ergibt schon true oder false. Ein if, das nur true oder false \
                   zurückgibt, kannst du deshalb weglassen.",
                "A comparison already gives true or false. So you can drop an if that only returns \
            true or false.",
            ),
            before_code: "if hours < 2.0 {\n    true\n} else {\n    false\n}",
            after_code: "hours < 2.0",
        },
    ],
    [
        Trick {
            title: Text::new("Aus wahr wird 1.0", "True becomes 1.0"),
            text: Text::new(
                "f64::from macht aus true die Zahl 1.0 und aus false 0.0. Links minus rechts \
                   ergibt dann alle vier Fälle, auch beide zugleich: 1.0 - 1.0 ist 0.0.",
                "f64::from turns true into the number 1.0 and false into 0.0. Left minus right then \
            covers all four cases, even both at once: 1.0 - 1.0 is 0.0.",
            ),
            before_code: "if left == right {\n    0.0\n} else if left {\n    1.0\n} else {\n    \
                     -1.0\n}",
            after_code: "f64::from(left) - f64::from(right)",
        },
        Trick {
            title: Text::new("Rechnen statt fragen", "Math instead of questions"),
            text: Text::new(
                "Ein Minus davor dreht jedes Vorzeichen um, du musst die Fälle nicht einzeln \
                   abfragen. Nebenbei bremst es sanfter: wenig Drehung, wenig Kraft.",
                "A minus in front flips any sign, so you do not have to check the cases one by one. \
            It also brakes more gently: little spin, little force.",
            ),
            before_code: "if turn_rate > 0.0 {\n    -1.0\n} else if turn_rate < 0.0 {\n    1.0\n} else \
                     {\n    0.0\n}",
            after_code: "-turn_rate",
        },
        Trick {
            title: Text::new("Begrenzen mit clamp", "Limit with clamp"),
            text: Text::new(
                "clamp hält eine Zahl zwischen zwei Grenzen fest. Für nur eine Grenze gibt es \
                   min und max.",
                "clamp keeps a number between two limits. For just one limit there are min and max.",
            ),
            before_code: "if lever < 0.0 {\n    0.0\n} else if lever > 1.0 {\n    1.0\n} else {\n    \
                     lever\n}",
            after_code: "lever.clamp(0.0, 1.0)",
        },
    ],
    [
        Trick {
            title: Text::new("Zahlen einen Namen geben", "Give numbers a name"),
            text: Text::new(
                "Das ist nicht kürzer, aber klarer: const gibt einem festen Wert einen Namen in \
                   Großbuchstaben. Wer den Code liest, weiß dann, was die Zahl bedeutet.",
                "This is not shorter, but it is clearer: const gives a fixed value a name in capital \
            letters. Whoever reads the code then knows what the number means.",
            ),
            before_code: "0.3",
            after_code: "const PUSH: f64 = 0.3;\nPUSH",
        },
        Trick {
            title: Text::new("Ohne if mit rem_euclid", "No if, thanks to rem_euclid"),
            text: Text::new(
                "rem_euclid ist der Rest beim Teilen und nie negativ, auch nicht bei negativen \
                   Zahlen. So bleibt jeder Winkel im Kreis, ganz ohne if.",
                "rem_euclid is the remainder of a division and is never negative, even for negative \
            numbers. That keeps every angle inside the circle, without any if.",
            ),
            before_code: "if degrees > 180.0 {\n    degrees - 360.0\n} else {\n    degrees\n}",
            after_code: "180.0 - (180.0 - degrees).rem_euclid(360.0)",
        },
        Trick {
            title: Text::new("Felder auspacken", "Unpack the fields"),
            text: Text::new(
                "Mit let und dem Namen Sensors holst du alle Werte auf einmal heraus. Danach \
                   geht es ohne s. davor, das lohnt sich bei längeren Rechnungen.",
                "With let and the name Sensors you take out all values at once. After that you can \
            leave off the s. in front, which pays off in longer calculations.",
            ),
            before_code: "let force = s.angle * 0.1 - s.turn_rate * 0.5;\nforce",
            after_code: "let &Sensors { angle, turn_rate } = s;\nangle * 0.1 - turn_rate * 0.5",
        },
    ],
    [
        Trick {
            title: Text::new("Sanft anfahren mit min", "Start gently with min"),
            text: Text::new(
                "Wer sanft anfahren will, braucht kein if: min nimmt die kleinere von zwei \
                   Zahlen. So steigt der Schub mit dem Tempo und bleibt bei 1.0 stehen.",
                "To start gently you do not need an if: min takes the smaller of two numbers. So the \
            thrust rises with the speed and stops at 1.0.",
            ),
            before_code: "if e.speed < 8.0 {\n    0.2 + e.speed / 10.0\n} else {\n    1.0\n}",
            after_code: "(0.2 + e.speed / 10.0).min(1.0)",
        },
        Trick {
            title: Text::new("Die Liste zusammenzählen", "Add up a list"),
            text: Text::new(
                "Stehen Werte in [ ], zählt iter().sum() sie zusammen. Bei hundert Fühlern \
                   bleibt die Zeile so kurz wie bei drei.",
                "For values in [ ], iter().sum() adds them up. With a hundred sensors the line stays \
            as short as with three.",
            ),
            before_code: "(a + b + c) / 3.0",
            after_code: "[a, b, c].iter().sum::<f64>() / 3.0",
        },
        Trick {
            title: Text::new("Fälle ordnen mit match", "Sort cases with match"),
            text: Text::new(
                "match prüft Fälle von oben nach unten, der erste passende gilt. Das _ steht für \
                   alles, hinter if steht die Bedingung. Bei vielen Fällen ist das \
                   übersichtlicher als eine Kette aus else if.",
                "match checks cases from top to bottom, and the first one that fits wins. The _ \
            stands for anything, and the condition goes after if. With many cases this is \
            easier to read than a chain of else if.",
            ),
            before_code: "if e.speed < e.goal && e.temperature < 900.0 {\n    1.0\n} else if e.speed < \
                     e.goal {\n    0.6\n} else {\n    0.0\n}",
            after_code: "match e.temperature {\n    _ if e.speed >= e.goal => 0.0,\n    degrees if degrees < \
                      900.0 => 1.0,\n    _ => 0.6,\n}",
        },
    ],
    [
        Trick {
            title: Text::new("len statt Zähler", "len instead of a counter"),
            text: Text::new(
                "Eine Liste weiß, wie viele Einträge sie hat. Selbst zählen musst du nur, wenn \
                   nicht alle zählen sollen.",
                "A list knows how many entries it has. You only need to count yourself when not all \
            of them should count.",
            ),
            before_code: "let mut counter = 0;\nfor _ in objects {\n    counter += 1;\n}\ncounter",
            after_code: "objects.len()",
        },
        Trick {
            title: Text::new("Sieben und zählen", "Filter and count"),
            text: Text::new(
                "iter() geht die Liste durch, filter behält nur, was passt, und count zählt \
                   den Rest. |o| heißt: für jedes Objekt, hier o genannt.",
                "iter() goes through the list, filter keeps only what fits, and count counts the \
            rest. |o| means: for every object, called o here.",
            ),
            before_code: "let mut counter = 0;\nfor object in objects {\n    if object.distance < 1.0 \
                     {\n        counter += 1;\n    }\n}\ncounter",
            after_code: "objects.iter().filter(|o| o.distance < 1.0).count()",
        },
        Trick {
            title: Text::new("Das Kleinste mit min_by", "Find the smallest with min_by"),
            text: Text::new(
                "min_by sucht den kleinsten Eintrag und sagt von selbst None, wenn die Liste \
                   leer ist. total_cmp vergleicht zwei Kommazahlen.",
                "min_by looks for the smallest entry and says None by itself when the list is empty. \
            total_cmp compares two decimal numbers.",
            ),
            before_code: "let mut closest = None;\nlet mut smallest = f64::INFINITY;\nfor object in \
                     objects {\n    if object.distance < smallest {\n        smallest = \
                     object.distance;\n        closest = Some(object);\n    }\n}\nclosest",
            after_code: "objects.iter().min_by(|a, b| a.distance.total_cmp(&b.distance))",
        },
    ],
    [
        Trick {
            title: Text::new("Ja oder nein in einer Zeile", "Yes or no in one line"),
            text: Text::new(
                "is_some_and öffnet die Schachtel und fragt den Inhalt. Ist sie leer, ist die \
                   Antwort false. |m| heißt: den Inhalt nenne ich m.",
                "is_some_and opens the box and asks about what is inside. If it is empty, the \
            answer is false. |m| means: I call what is inside m.",
            ),
            before_code: "match r.miss {\n    Some(m) => m < 50.0,\n    None => false,\n}",
            after_code: "r.miss.is_some_and(|m| m < 50.0)",
        },
        Trick {
            title: Text::new("Sieben und das Kleinste nehmen", "Filter and take the smallest"),
            text: Text::new(
                "enumerate zählt die Plätze mit, filter behält die auf Kurs, min_by nimmt das \
                   kleinste time, und map gibt nur den Platz zurück.",
                "enumerate keeps the places, filter keeps those on course, min_by takes the \
            smallest time, and map gives back only the place.",
            ),
            before_code: "let mut best = None;\nlet mut soonest = f64::INFINITY;\nfor index in \
                     0..rocks.len() {\n    let r = &rocks[index];\n    if on_course(r) && r.time < \
                     soonest {\n        best = Some(index);\n        soonest = r.time;\n    }\n}\nbest",
            after_code: "rocks\n    .iter()\n    .enumerate()\n    .filter(|(_, r)| on_course(r))\n    \
                     .min_by(|a, b| a.1.time.total_cmp(&b.1.time))\n    .map(|(index, _)| index)",
        },
        Trick {
            title: Text::new("Mit Pfeilen rechnen", "Calculate with arrows"),
            text: Text::new(
                "Ein Vector lässt sich addieren und mal eine Zahl nehmen, alle drei Werte auf \
                   einmal. Noch genauer: Nimm als Weg die Entfernung zum neuen Punkt, \
                   (r.position + r.velocity * t).length(), und rechne t neu.",
                "A Vector can be added and multiplied by a number, all three values at once. More \
            exact still: take as distance the one to the new point, \
            (r.position + r.velocity * t).length(), and work out t again.",
            ),
            before_code: "let t = r.distance / SHOT_SPEED;\nVector {\n    x: r.position.x + \
                     r.velocity.x * t,\n    y: r.position.y + r.velocity.y * t,\n    z: r.position.z \
                     + r.velocity.z * t,\n}",
            after_code: "let t = r.distance / SHOT_SPEED;\nr.position + r.velocity * t",
        },
    ],
    [
        Trick {
            title: Text::new("Zwei Fälle in einer Zeile", "Two cases in one line"),
            text: Text::new(
                "Mit | stehen mehrere Fälle in einer Zeile. Ein _ nähme alle übrigen, doch wer \
                   jeden nennt, dem sagt Rust, wenn ein neuer Fall dazukommt.",
                "With | several cases share one line. A _ would take all the rest, but if you name \
            every one, Rust tells you when a new case is added.",
            ),
            before_code: "match s {\n    Situation::Cruise => true,\n    Situation::Thrust(g) => g <= \
                     0.05,\n    Situation::Docking => false,\n    Situation::Alarm => false,\n}",
            after_code: "match s {\n    Situation::Cruise => true,\n    Situation::Thrust(g) => g <= \
                     0.05,\n    Situation::Docking | Situation::Alarm => false,\n}",
        },
        Trick {
            title: Text::new("powi statt zweimal", "powi instead of twice"),
            text: Text::new(
                "powi(2) rechnet eine Zahl hoch 2. So steht der Name nur einmal da.",
                "powi(2) squares a number. That way the name is written only once.",
            ),
            before_code: "let facing = self.angle.to_radians().cos().max(0.0);\nCELL_POWER * \
                     self.area * facing / (sun.distance * sun.distance)\n    * (1.0 - sun.shadow)",
            after_code: "let facing = self.angle.to_radians().cos().max(0.0);\nCELL_POWER * \
                     self.area * facing / sun.distance.powi(2)\n    * (1.0 - sun.shadow)",
        },
        Trick {
            title: Text::new("Alles in einer Kette", "All in one chain"),
            text: Text::new(
                "Was eine Methode liefert, kann gleich die nächste bekommen. Die Zwischennamen \
                   fallen weg.",
                "What one method gives can go straight into the next. The names in between are \
            not needed.",
            ),
            before_code: "for array in arrays {\n    let way = shortest(array.sun - array.turn);\n    \
                     array.motor = way.clamp(-MOTOR_MAX, MOTOR_MAX);\n}",
            after_code: "for array in arrays {\n    array.motor = shortest(array.sun - \
                     array.turn).clamp(-MOTOR_MAX, MOTOR_MAX);\n}",
        },
    ],
    [
        Trick {
            title: Text::new("if let statt zwei Variablen", "if let instead of two variables"),
            text: Text::new(
                "Wer den besten Platz hat, kennt auch dessen Entfernung: pieces[i].distance. Dann \
                 braucht es die zweite Variable nicht.",
                "Whoever has the best place also knows its distance: pieces[i].distance. Then the \
                 second variable is not needed.",
            ),
            before_code: "let mut best = None;\nlet mut near = RANGE;\nfor (i, p) in \
                     pieces.iter().enumerate() {\n    if p.speed < SLOW && p.distance < near {\n      \
                     (best, near) = (Some(i), p.distance);\n    }\n}\nbest",
            after_code: "let mut best: Option<usize> = None;\nfor index in 0..pieces.len() {\n    \
                     let p = &pieces[index];\n    let nearer = best.is_none_or(|b| p.distance < \
                     pieces[b].distance);\n    if p.speed < SLOW && nearer {\n        best = \
                     Some(index);\n    }\n}\nbest",
        },
        Trick {
            title: Text::new("replace in einem Schritt", "replace in one step"),
            text: Text::new(
                "std::mem::replace legt den neuen Wert hinein und gibt den alten zurück.",
                "std::mem::replace puts the new value in and hands back the old one.",
            ),
            before_code: "let closing = (memory.distance - p.distance) / STEP;\nmemory.distance = \
                     p.distance;\nlet wanted = (p.distance / 8.0).clamp(1.0, 12.0);\n(wanted - \
                     closing).clamp(-1.0, 1.0)",
            after_code: "let old = std::mem::replace(&mut memory.distance, p.distance);\nlet wanted \
                     = (p.distance / 8.0).clamp(1.0, 12.0);\n(wanted - (old - p.distance) / \
                     STEP).clamp(-1.0, 1.0)",
        },
        Trick {
            title: Text::new("Alles in einer Bedingung", "All in one condition"),
            text: Text::new(
                "Ein bool kann gleich die Antwort sein: mit && und || braucht es kein return.",
                "A bool can be the answer itself: with && and || there is no need for return.",
            ),
            before_code: "if p.mass > hold.free {\n    return false;\n}\nlet nearly_full = \
                     hold.free < 10.0;\n!nearly_full || p.value() >= 80.0 * p.mass",
            after_code: "p.mass <= hold.free\n    && (hold.free >= 10.0 || p.value() >= 80.0 * \
                     p.mass)",
        },
    ],
];
