//! Manual control with a real program on the real ship: independent of frame
//! rate and time warp.

mod common;

use bord::System;
use common::{load, solved};
use mission::{Controls, Flight, FlightConfig, Systems, Voyage};
use sim::{Body, Vec3, time::from_date};
use std::sync::Arc;

const EVERYTHING: Systems = Systems {
    yaw: true,
    thrusters: true,
    hold: true,
    throttle: true,
    boost: true,
    aim: false,
    engine: false,
    drill: false,
    guns: false,
    arrays: false,
    repaired: false,
};

fn voyage(source: &str) -> Voyage {
    let config = FlightConfig {
        date: from_date(2035, 9, 10),
        g: 0.3,
        destination: mission::Destination::usual(Body::Mars),
    };
    let mut v = Voyage::new(Flight::new(config).unwrap());
    v.start_outage();
    v.set_systems(Some(EVERYTHING));
    v.set_helm(Some(load(System::ManualControl, source) as Arc<dyn sim::Helm>));
    v
}

/// `seconds` of flight time with keys held, in frames of length `frame`.
fn hold(v: &mut Voyage, keys: Controls, seconds: f64, warp: u32, frame: f64) {
    while v.clock().warp() < warp {
        v.faster();
    }
    let end = v.clock().elapsed() + seconds;
    while v.clock().elapsed() < end {
        v.control(keys, frame);
        v.advance(frame);
    }
    assert_eq!(v.clock().elapsed(), end);
}

/// A, release, H: turn rates and attitude as bits, plus the turn rate in °/s.
fn flight(source: &str, warp: u32, frame: f64) -> (Vec<u64>, f64) {
    let mut v = voyage(source);
    let left = Controls { left: true, rotate: Vec3::Z, ..Controls::default() };
    hold(&mut v, left, 2.5, warp, frame);
    let turning = v.vessel().rates().length().to_degrees();
    assert!((turning - 5.0).abs() < 0.3, "{turning}");
    hold(&mut v, Controls::default(), 5.0, warp, frame);
    v.toggle_hold();
    hold(&mut v, Controls::default(), 10.0, warp, frame);
    let (q, w) = (v.vessel().attitude(), v.vessel().rates());
    let bits = [q.w, q.x, q.y, q.z, w.x, w.y, w.z].map(f64::to_bits);
    (bits.to_vec(), w.length().to_degrees())
}

#[test]
fn turning_and_braking_do_not_depend_on_frames_or_warp() {
    let source = solved(System::ManualControl, 3);
    let first = flight(&source, 1, 1.0 / 64.0);
    assert!(first.1 < 0.1, "{}", first.1);
    for (warp, frame) in [(1, 0.125), (10, 1.0 / 64.0), (10, 0.125), (10, 0.25)] {
        assert_eq!(flight(&source, warp, frame).0, first.0, "{warp}x {frame}");
    }
}

#[test]
fn the_template_neither_turns_nor_brakes_nor_thrusts() {
    let mut v = voyage(System::ManualControl.chapter().template.get());
    let keys = Controls { left: true, throttle: 1.0, ..Controls::default() };
    hold(&mut v, keys, 4.0, 1, 0.125);
    assert_eq!((v.vessel().rates(), v.throttle()), (Vec3::ZERO, 0.0));
}

#[test]
fn a_crashing_program_only_loses_its_own_keys() {
    let source = common::with_body_of(&solved(System::ManualControl, 3), "hold", "loop {}");
    let mut v = voyage(&source);
    let left = Controls { left: true, ..Controls::default() };
    hold(&mut v, left, 2.0, 1, 0.125);
    v.toggle_hold();
    hold(&mut v, Controls::default(), 2.0, 1, 0.125);
    assert!(v.vessel().rates().length() > 0.0);
    v.set_throttle(0.0);
    assert_eq!(v.throttle(), 0.0);
}
