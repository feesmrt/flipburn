// Chapter 2: Manual Control.
//
// The keys are there, but nobody tells the thrusters
// what they mean.
// Save: Cmd+S (Windows and Linux: Ctrl+S).

// 1. turn is for the keys A and D.
//    left is A, right is D.
//    true means: the key is pressed.
//    Answer: 1.0 to the left, -1.0 to the right,
//    0.0 no turn at all.
pub fn turn(left: bool, right: bool) -> f64 {
    if left == right {
        0.0
    } else if left {
        1.0
    } else {
        -1.0
    }
}

// 2. hold stops the spin: the H key.
//    turn_rate: how fast the ship is turning,
//    in degrees per second.
//    The sign says in which direction.
//    Answer: thruster force from -1.0 to 1.0.
pub fn hold(turn_rate: f64) -> f64 {
    -turn_rate
}

// 3. throttle is the thrust lever (keys V and C).
//    lever is jammed and also reports values
//    below 0.0 and above 1.0.
//    Answer: the thrust from 0.0 to 1.0.
pub fn throttle(lever: f64) -> f64 {
    if lever < 0.0 {
        0.0
    } else if lever > 1.0 {
        1.0
    } else {
        lever
    }
}
