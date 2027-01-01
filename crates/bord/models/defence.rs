// Chapter 6: Defence.
//
// The four guns are fine, only their brain is gone.
// Save: Cmd+S (Ctrl+S).
// Trial with practice rocks: Shift+B.
//
// Every rock (Rock) has these values:
//     position  where it is, from the ship, in m
//     velocity  how it flies, in m/s
//     distance  how far away it is, in m
//     miss      how close it will pass the ship,
//               in m. None: it never gets closer.
//     time      in how many seconds it is
//               closest
// position and velocity are a Vector: an arrow
// with three numbers x, y and z.

use crate::*;

// 1. Is it coming at us? (on course)
//    true if it passes closer than 50 m.
//    miss is an Option, a kind of box: you open it
//    with match. An example:
//        match cups {
//            Some(number) => number > 2.0,
//            None => false,
//        }
pub fn on_course(r: &Rock) -> bool {
    match r.miss {
        Some(m) => m < 50.0,
        None => false,
    }
}

// 2. Which one first? (most urgent)
//    Wanted is the place (index) in the list of the
//    rock on course with the smallest time.
//    Counting starts at 0. None on course: None.
//    for index in 0..rocks.len() goes through the
//    places 0, 1, 2 and so on.
//    Someone has broken two places.
pub fn most_urgent(rocks: &[Rock]) -> Option<usize> {
    let mut best = None;
    let mut soonest = f64::INFINITY;
    for index in 0..rocks.len() {
        let r = &rocks[index];
        if on_course(r) && r.time < soonest {
            best = Some(index);
            soonest = r.time;
        }
    }
    best
}

// 3. Aim ahead
//    A round flies 1500 m/s (SHOT_SPEED). Until it
//    arrives, the rock has moved on.
//    Point to aim at = position + velocity * time of
//    flight, and time of flight = distance / speed.
//    Example: for 3000 m the round needs 2 s. If the
//    rock flies 100 m/s sideways, it is 200 m
//    further on by then.
//    Work out t and complete the three lines.
pub fn aim(r: &Rock) -> Vector {
    let t = r.distance / SHOT_SPEED;
    Vector {
        x: r.position.x + r.velocity.x * t,
        y: r.position.y + r.velocity.y * t,
        z: r.position.z + r.velocity.z * t,
    }
}

// May a gun fire? error says how far it still
// points off (an angle, 0.0 is spot on).
// You can leave this as it is.
pub fn fire(r: &Rock, error: f64) -> bool {
    error < 0.02
}
