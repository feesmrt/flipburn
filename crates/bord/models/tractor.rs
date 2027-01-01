// Chapter 8: Tractor beam.
//
// The beam at the airlock is fine, it just does not know
// what to fetch. It draws one piece in and pushes the
// ship back while it does.
// Save: Cmd+S (Ctrl+S).
// Trial with practice pieces: Shift+B.
//
// Every piece (Piece) has these values:
//     distance  how far it is from the hatch, in m
//     speed     how fast it is, seen from the ship, m/s
//     mass      how heavy it is, in t
//     price     what a tonne of it brings, in credits

use crate::*;

// A method belongs to a thing. value is done already:
// p.value() is the value of the piece p.
impl Piece {
    pub fn value(&self) -> f64 {
        self.mass * self.price
    }
}

// 1. Which piece? (choose)
//    Wanted is a place in the list: the nearest piece
//    that is slow enough (speed below SLOW).
//    Counting starts at 0. If none fits: None.
//    Keep the best place in mind and go through all of
//    them: for (index, p) in pieces.iter().enumerate().
pub fn choose(pieces: &[Piece]) -> Option<usize> {
    let mut best = None;
    let mut near = RANGE;
    for (i, p) in pieces.iter().enumerate() {
        if p.speed < SLOW && p.distance < near {
            (best, near) = (Some(i), p.distance);
        }
    }
    best
}

// 2. How hard to pull? (pull)
//    1.0 is full force towards the hatch, -1.0 full
//    force away. At the hatch a piece may have at most
//    3 m/s, or it bounces off and scrapes the hull.
//    memory stays from one call to the next:
//    memory.distance is 0.0 for a new piece.
//    Write p.distance into it, and at the next call you
//    know how fast it comes closer:
//        (memory.distance - p.distance) / STEP
//    STEP is the time between two calls.
pub fn pull(p: &Piece, memory: &mut Memory) -> f64 {
    let closing = (memory.distance - p.distance) / STEP;
    memory.distance = p.distance;
    let wanted = (p.distance / 8.0).clamp(1.0, 12.0);
    (wanted - closing).clamp(-1.0, 1.0)
}

// 3. Is it worth it? (worth_it)
//    If the piece does not fit any more: no.
//    With a nearly full hold (less than 10 t free) only
//    pieces are worth it that bring at least 80 credits
//    per tonne. Otherwise everything.
//        hold.free  how much still fits, in t
//        hold.load  how much is on board, in t
//    Somebody has falsified two places.
pub fn worth_it(p: &Piece, hold: &Hold) -> bool {
    if p.mass > hold.free {
        return false;
    }
    let nearly_full = hold.free < 10.0;
    !nearly_full || p.value() >= 80.0 * p.mass
}
