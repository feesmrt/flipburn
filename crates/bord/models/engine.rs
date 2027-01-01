// Chapter 4: Engine.
//
// The main engine is fine, its controller is not.
// The comma key (,) or the Ignite button starts your
// program, X always aborts. Save: Cmd+S (Ctrl+S).
//
// While it burns, the ship asks eight times per second:
// How much thrust? 0.0 is off, 1.0 is full.
//
// e.speed        speed: gained since ignition,
//                in m/s
// e.goal         goal: how much it should be, in m/s
// e.temperature  temperature in °C. At 1000 the
//                safety system shuts down.
//
// e bundles several values, the dot takes one out.
// You may also write functions of your own.
// && (and) joins two conditions into one.

use crate::*;

// thrust is how hard the Engine pushes.
pub fn thrust(e: &Engine) -> f64 {
    fn cool(e: &Engine) -> bool {
        e.temperature < 900.0
    }
    if e.speed < e.goal && cool(e) {
        1.0
    } else if e.speed < e.goal {
        0.6
    } else {
        0.0
    }
}

// Three sensors measure the temperature. e.temperature is
// their mean: all three added up, divided by 3.
// mean is another word for average.
pub fn mean(a: f64, b: f64, c: f64) -> f64 {
    (a + b + c) / 3.0
}
