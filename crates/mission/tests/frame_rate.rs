//! A resting map draws about ten pictures per second instead of sixty. The journey must come out
//! exactly the same: autopilot, time warp, solar arrays, a swarm and its defence.

use mission::{Destination, Flight, FlightConfig, Voyage};
use sim::{Body, time::from_date};

/// Everything that could drift apart, bit by bit.
fn fly(frame: f64) -> (i64, [u64; 7], u32, u32, usize, u64) {
    let config = FlightConfig {
        date: from_date(2035, 9, 10),
        g: 0.3,
        destination: Destination::usual(Body::Mars),
    };
    let mut v = Voyage::new(Flight::new(config).unwrap());
    let play = |v: &mut Voyage, seconds: f64| {
        for _ in 0..(seconds / frame).round() as u32 {
            v.advance(frame);
        }
    };
    // Under way, some hours at a high warp, then rocks at 1x.
    play(&mut v, 60.0);
    while v.clock().warp() < 1_000 {
        v.faster();
    }
    v.toggle_arrays();
    play(&mut v, 60.0);
    assert!(v.practice_alarm(), "{:?}", v.hint());
    play(&mut v, 24.0);
    let (s, _) = v.render_state();
    let state = [s.t, s.pos.x, s.pos.y, s.pos.z, s.vel.x, s.vel.y, s.vel.z].map(f64::to_bits);
    let d = v.defence();
    (v.clock().ticks() as i64, state, d.hull(), d.ammunition(), d.rocks().len(), {
        v.power().charge().to_bits()
    })
}

#[test]
fn ten_pictures_per_second_fly_the_same_journey_as_sixty() {
    // 10.7 and 64 per second: both divide a second without rounding, so that the same time goes by.
    let (slow, fast) = (fly(3.0 / 32.0), fly(1.0 / 64.0));
    assert_eq!(slow, fast);
    assert!(fast.3 < 6000, "the guns have fired: {}", fast.3);
}
