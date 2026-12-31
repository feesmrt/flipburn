//! Checking the three functions of chapter 7 against fixed values, and what is said when one
//! answers wrong. The sentences name the typical mistake where it can be told from the answer.

use crate::{
    Program,
    tasks::{Case, Expect},
};
use lang::t;
use mission::array_control::{MOTOR_MAX, Situation, THRUST_LIMIT_G};

/// As `CELL_POWER` of the frame, W/m².
const CELL_POWER: f64 = 408.3;

/// Below this the way counts as done, degrees.
const THERE: f64 = 0.05;
/// From this way on the motor has to run fast, degrees.
const FAR: f64 = 30.0;
/// Fast, degrees per second.
const FAST: f64 = 10.0;

fn situation(case: &Case) -> Situation {
    match case.args[0] as u32 {
        0 => Situation::Cruise,
        1 => Situation::Thrust(case.args[1]),
        2 => Situation::Docking,
        _ => Situation::Alarm,
    }
}

/// The power of an array of the case with these switches, W: angle in degrees or (wrongly) taken
/// as radians, cut off at 0 or not, shadow or not, distance to the power `exponent`.
fn watts(case: &Case, shadow: f64, degrees: bool, cut: bool, exponent: i32) -> f64 {
    let [area, angle, distance] = case.args;
    let cos = if degrees { angle.to_radians().cos() } else { angle.cos() };
    let cos = if cut { cos.max(0.0) } else { cos };
    CELL_POWER * area * cos / distance.powi(exponent) * (1.0 - shadow)
}

/// What the program answers for this case: a number, and the motor speeds for `steer`. `None`
/// if it has died.
pub(crate) fn answer(case: &Case, program: &Program) -> Option<(f64, [f64; 3])> {
    let mut motors = [0.0; 3];
    let is = match case.expected {
        Expect::Watts(shadow) => {
            let [area, angle, distance] = case.args;
            program.call_power(area, angle, distance, shadow)?
        }
        Expect::Motors => {
            let arrays: Vec<[f64; 4]> =
                case.arrays.iter().map(|&(turn, sun)| [0.0, 0.0, turn, sun]).collect();
            for (slot, x) in motors.iter_mut().zip(program.call_steer(&arrays)?) {
                *slot = x;
            }
            0.0
        }
        _ => f64::from(u8::from(program.call_may_open(situation(case))?)),
    };
    Some((is, motors))
}

/// What is wrong with an answer, `None` if it fits.
pub(crate) fn mismatch(case: &Case, is: f64, motors: &[f64]) -> Option<String> {
    match case.expected {
        Expect::Equals(expected) => fold_mismatch(case, expected != 0.0, is != 0.0),
        Expect::Watts(shadow) => power_mismatch(case, shadow, is),
        Expect::Motors => motor_mismatch(case, motors),
        _ => None,
    }
}

fn fold_mismatch(case: &Case, expected: bool, got: bool) -> Option<String> {
    if expected == got {
        return None;
    }
    let (shown, why) = match situation(case) {
        Situation::Cruise => (
            "Situation::Cruise".to_string(),
            t!(
                "Im freien Flug sollen die Felder raus, sonst gibt es keinen Strom.",
                "While cruising the arrays should be out, or there is no power."
            ),
        ),
        Situation::Thrust(g) => (
            format!("Situation::Thrust({g:?})"),
            if g <= THRUST_LIMIT_G {
                t!(
                    "Bis einschließlich 0.05 g ist der Schub sanft: <= heißt höchstens.",
                    "Up to and including 0.05 g the thrust is gentle: <= means at most."
                )
            } else {
                t!(
                    "Bei kräftigem Schub müssen die Felder rein: Vergleiche g mit 0.05.",
                    "With a hard burn the arrays must be in: compare g with 0.05."
                )
            },
        ),
        Situation::Docking => (
            "Situation::Docking".to_string(),
            t!(
                "Beim Andocken wären die Felder im Weg.",
                "While docking the arrays would be in the way."
            ),
        ),
        Situation::Alarm => (
            "Situation::Alarm".to_string(),
            t!(
                "Bei Alarm sollen die Felder rein, damit kein Brocken sie trifft.",
                "In an alarm the arrays go in so that no rock hits them."
            ),
        ),
    };
    Some(t!(
        format!(
            "Bei {shown} sollte may_open {expected} liefern, dein Programm liefert {got}. {why}"
        ),
        format!(
            "For {shown}, may_open should return {expected}, but your program returns {got}. {why}"
        )
    ))
}

fn power_mismatch(case: &Case, shadow: f64, is: f64) -> Option<String> {
    let expected = watts(case, shadow, true, true, 2);
    let same = |x: f64| (is - x).abs() <= 1e-6 * x.abs() + 1e-3;
    if same(expected) {
        return None;
    }
    let [area, angle, distance] = case.args;
    let why = if same(watts(case, shadow, false, true, 2))
        || same(watts(case, shadow, false, false, 2))
    {
        t!(
            "cos rechnet in Bogenmaß: erst .to_radians(), dann .cos().",
            "cos works in radians: first .to_radians(), then .cos()."
        )
    } else if same(watts(case, shadow, true, false, 2)) {
        t!(
            "Von hinten kommt nichts an: Hänge .max(0.0) an den cos.",
            "Nothing arrives from behind: add .max(0.0) after the cos."
        )
    } else if shadow > 0.0 && same(watts(case, 0.0, true, true, 2)) {
        t!(
            "Der Schatten fehlt: mal (1.0 - sun.shadow).",
            "The shadow is missing: times (1.0 - sun.shadow)."
        )
    } else if same(watts(case, shadow, true, true, 1)) {
        t!(
            "Der Abstand zählt zweimal: durch sun.distance * sun.distance.",
            "The distance counts twice: divide by sun.distance * sun.distance."
        )
    } else if same(watts(case, shadow, true, true, -2)) {
        t!("Durch den Abstand wird geteilt, nicht mal.", "Divide by the distance, do not multiply.")
    } else if same(CELL_POWER * area / distance.powi(2) * (1.0 - shadow)) {
        t!(
            "Der Winkel fehlt: mal cos von self.angle.",
            "The angle is missing: times cos of self.angle."
        )
    } else {
        ""
    };
    let dark = if shadow > 0.0 { format!(", sun.shadow {shadow:?}") } else { String::new() };
    let text = t!(
        format!(
            "Bei self.area {area:?}, self.angle {angle:?}, sun.distance {distance:?}{dark} sollte \
             power etwa {expected:.0} liefern, dein Programm liefert {is:.0}."
        ),
        format!(
            "With self.area {area:?}, self.angle {angle:?}, sun.distance {distance:?}{dark}, \
             power should return about {expected:.0}, but your program returns {is:.0}."
        )
    );
    Some(if why.is_empty() { text } else { format!("{text} {why}") })
}

/// -180 to 180.
fn short(degrees: f64) -> f64 {
    (degrees + 180.0).rem_euclid(360.0) - 180.0
}

fn motor_mismatch(case: &Case, motors: &[f64]) -> Option<String> {
    let all_still = motors.iter().all(|&m| m == 0.0);
    for (i, (&(turn, sun), &motor)) in case.arrays.iter().zip(motors).enumerate() {
        let way = short(sun - turn);
        // Toward the Sun counts as positive.
        let toward = motor * way.signum();
        let why = if motor.abs() > MOTOR_MAX + 1e-9 {
            t!(
                "Schneller als MOTOR_MAX geht nicht: Begrenze mit .clamp(-MOTOR_MAX, MOTOR_MAX).",
                "Faster than MOTOR_MAX is not possible: limit it with .clamp(-MOTOR_MAX, \
                 MOTOR_MAX)."
            )
        } else if way.abs() < THERE {
            if motor.abs() <= 0.5 {
                continue;
            }
            t!(
                "Das Feld zeigt schon richtig, der Motor soll stehen.",
                "The array already points right, the motor should stand still."
            )
        } else if motor == 0.0 {
            if all_still {
                t!(
                    "Kein Motor läuft. Schreib array.motor = ... in der Schleife. Mit let motor \
                     entsteht nur ein neuer Name.",
                    "No motor runs. Write array.motor = ... in the loop. let motor only makes a \
                     new name."
                )
            } else {
                t!(
                    "Nicht jeder Motor läuft. Geh mit for durch alle Felder.",
                    "Not every motor runs. Use for to go through all arrays."
                )
            }
        } else if toward < 0.0 {
            if (sun - turn).abs() > 180.0 && motor * (sun - turn) > 0.0 {
                t!(
                    "Das ist der lange Weg außen herum. Nimm shortest(array.sun - array.turn).",
                    "That is the long way round. Use shortest(array.sun - array.turn)."
                )
            } else {
                t!(
                    "Der Motor dreht von der Sonne weg. Der Weg ist sun - turn, nicht umgekehrt.",
                    "The motor turns away from the Sun. The way is sun - turn, not the other way \
                     round."
                )
            }
        } else if way.abs() >= FAR && toward < FAST {
            t!(
                "Bei so weitem Weg ist das zu langsam. Nimm den ganzen Weg und begrenze ihn.",
                "For such a long way this is too slow. Take the whole way and limit it."
            )
        } else if way.abs() < FAR && toward > 2.0 * way.abs() + 1e-9 {
            t!(
                "So schnell schießt das Feld über das Ziel. Nah am Ziel muss der Motor langsamer \
                 werden.",
                "That fast, the array overshoots. Close to the target the motor has to get slower."
            )
        } else {
            continue;
        };
        return Some(t!(
            format!(
                "Feld {i}: turn {turn:?}, sun {sun:?}. Dein Programm stellt den Motor auf \
                 {motor:.1}. {why}"
            ),
            format!(
                "Array {i}: turn {turn:?}, sun {sun:?}. Your program sets the motor to \
                 {motor:.1}. {why}"
            )
        ));
    }
    None
}
