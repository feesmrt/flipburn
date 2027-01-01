// Chapter 1: Emergency Power.
//
// Everything is off, only the board computer still
// runs on battery.
// Three small functions will bring the ship back.
// Save: Cmd+S (Windows and Linux: Ctrl+S).
//
// A function is a piece of program with a name.
// The last line between { and }, WITHOUT a semicolon,
// is its answer.

// 1. main_switch is the main power switch:
//    true is on, false is off.
pub fn main_switch() -> bool {
    true
}

// 2. How many hours will the battery last?
//    time_left is the time that remains.
//    charge: what is still in the battery.
//    consumption: what gets used every hour.
pub fn time_left(charge: f64, consumption: f64) -> f64 {
    charge / consumption
}

// 3. Should there be a warning?
//    warning answers true or false.
//    hours: how long the battery still lasts.
pub fn warning(hours: f64) -> bool {
    hours < 2.0
}
