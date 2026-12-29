// Welcome aboard! Attitude control is down, now it is your turn.
//
// The function below fires the small thrusters that turn the ship.
// The game calls it eight times per second of flight time. As soon as
// you save (Cmd+S, Windows/Linux: Ctrl+S), your new program counts.
//
// The sensors tell you:
//   s.angle      The angle: how far it is to the target,
//                in degrees. Plus or minus tells you on
//                which side the target is.
//   s.turn_rate  The turn rate: how fast the ship is
//                turning right now, in degrees per second.
//                Here too, the sign gives the direction.
//
// Your answer is the thruster force, a decimal from -1.0 to 1.0:
//    1.0   full force in the plus direction
//    0.0   thrusters off (a spinning ship keeps on spinning!)
//   -1.0   full force in the minus direction
//
// To look things up, you can write text into the game:
//   report!("Angle: {:.1}", s.angle);

use crate::*;

// align points the ship at the target, s holds the sensors.
pub fn align(s: &Sensors) -> f64 {
    // The last line without a semicolon is the answer.
    0.0
}

// The compass reports 0 to 360 degrees. What you need is the
// shortest way to the target, from -180 to 180 degrees.
// Example: 350 degrees further in the plus direction is the
// same as 10 degrees back, so -10.0.
// The ship works out s.angle with this function.
// degrees is what the compass says.
pub fn shortest_way(degrees: f64) -> f64 {
    if degrees > 90.0 {
        degrees + 360.0
    } else {
        degrees
    }
}
