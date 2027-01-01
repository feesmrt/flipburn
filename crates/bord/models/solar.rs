// Chapter 7: Solar arrays.
//
// The three arrays no longer follow the Sun by themselves. With
// the engine off they and the battery are all the power there is.
// Save: Cmd+S (Ctrl+S).
// Exercise: the T key. The ship then rolls, passes through a
// shadow and pretends a burn.
//

use crate::*;

// 1. Open or fold? (may_open)
//    Situation is an enum: the ship is always in exactly one of
//    these cases:
//        Situation::Cruise     drive off, nothing around
//        Situation::Thrust(g)  the drive burns with g
//        Situation::Docking    docking or docked
//        Situation::Alarm      rocks are around
//    true: arrays out. false: arrays in their boxes.
//    Out while cruising, and while the drive only pushes gently
//    (g at most 0.05). In all other cases in.
//    An example with match:
//        match weather {
//            Weather::Sunny => true,
//            Weather::Rain(litres) => litres < 1.0,
//        }
pub fn may_open(s: Situation) -> bool {
    match s {
        Situation::Cruise => true,
        Situation::Thrust(g) => g <= 0.05,
        _ => false,
    }
}

// 2. How much power? (power)
//    A method: a function that belongs to a thing. It stands
//    in impl Array { }, and self is the array that is asked.
//        self.area     area in square metres
//        self.angle    how far the cells point past the Sun,
//                      in degrees: 0 is straight at it
//        sun.distance  distance to the Sun (Earth is 1.0)
//        sun.shadow    how much of the Sun is hidden: 0.0 to 1.0
//    Power in watts =
//        CELL_POWER * area * cos(angle) / distance squared
//        and of that only what is not in the shadow.
//    Behind the cells (cos below 0) nothing arrives: 0.0.
//    Careful: cos wants radians, not degrees.
//
impl Array {
    pub fn power(&self, sun: &Sun) -> f64 {
        let facing = self.angle.to_radians().cos().max(0.0);
        let square = sun.distance * sun.distance;
        CELL_POWER * self.area * facing / square * (1.0 - sun.shadow)
    }
}

// 3. Turn to the Sun (steer)
//    Nothing comes back here: you change the arrays themselves.
//    &mut means: you may write into them.
//        array.turn   where the cells point now, in degrees
//        array.sun    where they should point
//        array.motor  how fast to turn, in degrees per second
//    The motor does at most MOTOR_MAX (15), both ways.
//    Go through all arrays with for and take the short way.
//    shortest works it out, you know it from the compass.
//
pub fn steer(arrays: &mut [Array]) {
    for array in arrays {
        let way = shortest(array.sun - array.turn);
        array.motor = way.clamp(-MOTOR_MAX, MOTOR_MAX);
    }
}

pub fn shortest(degrees: f64) -> f64 {
    if degrees > 180.0 {
        degrees - 360.0
    } else if degrees < -180.0 {
        degrees + 360.0
    } else {
        degrees
    }
}
