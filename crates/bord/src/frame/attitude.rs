
/// What the sensors report.
pub struct Sensors {
        /// Angle to the target in degrees; the sign gives the direction to turn.
    pub angle: f64,
        /// Turn rate in degrees per second.
    pub turn_rate: f64,
}

/// Angular acceleration at a return value of 1.0, in degrees per second².
pub const FULL_FORCE: f64 = 2.0;
/// The ship does not turn faster than this, in degrees per second.
pub const MAX_TURN_RATE: f64 = 10.0;

#[path = "attitude.rs"]
#[forbid(unsafe_code)]
mod program;

/// The compass reads 0 to 360 degrees. Exactly -180 stays just barely on its own
/// side, otherwise the ship would turn the other way there than before. The same
/// is done in `board.rs`.
fn compass(angle: f64) -> f64 {
    let degrees = angle.rem_euclid(360.0);
    if angle < 0.0 { degrees.max(180f64.next_up()) } else { degrees }
}

#[unsafe(export_name = "align")]
pub extern "C" fn e_align(angle: f64, turn_rate: f64, _: f64) -> f64 {
    let f: fn(&Sensors) -> f64 = program::align;
    let shortest: fn(f64) -> f64 = program::shortest_way;
    f(&Sensors { angle: shortest(compass(angle)), turn_rate })
}

#[unsafe(export_name = "shortest_way")]
pub extern "C" fn e_shortest_way(degrees: f64, _: f64, _: f64) -> f64 {
    let f: fn(f64) -> f64 = program::shortest_way;
    f(degrees)
}
