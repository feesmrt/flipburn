//! The arrays under a program: exercise, battery and saves, without a compiler.

use mission::{
    Destination, FlightConfig, Systems, Voyage,
    array_control::{ArrayProgram, EXERCISE_TIME, MOTOR_MAX, Reading, Situation},
    flight::Flight,
    power,
};
use sim::{Body, time::from_date};
use std::sync::Arc;

/// What the sample solutions of the chapter do.
struct Good;

impl ArrayProgram for Good {
    fn open(&self, situation: Situation) -> Option<bool> {
        Some(match situation {
            Situation::Cruise => true,
            Situation::Thrust(g) => g <= 0.05,
            Situation::Docking | Situation::Alarm => false,
        })
    }

    fn motors(&self, arrays: &[Reading]) -> Option<Vec<f64>> {
        let way = |a: &Reading| (a.sun - a.turn + 180.0).rem_euclid(360.0) - 180.0;
        Some(arrays.iter().map(|a| way(a).clamp(-MOTOR_MAX, MOTOR_MAX)).collect())
    }
}

fn voyage() -> Voyage {
    let config = FlightConfig {
        date: from_date(2035, 9, 10),
        g: 0.3,
        destination: Destination::usual(Body::Mars),
    };
    let mut v = Voyage::new(Flight::new(config).unwrap());
    v.start_outage();
    v
}

fn programmed() -> Voyage {
    let mut v = voyage();
    v.set_systems(Some(Systems { arrays: true, ..Systems::default() }));
    v.set_array_program(Some(Arc::new(Good)));
    v
}

fn run(v: &mut Voyage, seconds: f64, frame: f64) {
    let end = v.clock().elapsed() + seconds;
    while v.clock().elapsed() < end {
        v.advance(frame);
    }
}

fn kwh(v: &Voyage) -> f64 {
    v.power().charge() * power::CAPACITY / 3.6e6
}

#[test]
fn before_the_chapter_the_arrays_stay_in_their_boxes() {
    let mut v = voyage();
    v.set_systems(Some(Systems::default()));
    v.set_array_program(Some(Arc::new(Good)));
    run(&mut v, 60.0, 0.1);
    assert!(!v.arrays_running());
    assert_eq!(v.arrays_shown().0, 0.0);
    assert!(!v.start_exercise());
}

#[test]
fn the_program_opens_and_turns_and_the_battery_fills() {
    let mut v = programmed();
    assert!((kwh(&v) - 36.0).abs() < 1e-9, "{}", kwh(&v));
    run(&mut v, 60.0, 0.1);
    assert_eq!(v.arrays_shown().0, 1.0);
    let light = v.sunlight();
    assert!(light.solar > power::LOAD, "{light:?}");
    assert!(kwh(&v) > 36.0, "{}", kwh(&v));
    // Without a program they go back and nothing comes in.
    v.set_array_program(None);
    run(&mut v, 60.0, 0.1);
    assert_eq!(v.arrays_shown().0, 0.0);
    assert_eq!(v.sunlight().solar, 0.0);
}

#[test]
fn the_exercise_rolls_the_ship_and_puts_it_back() {
    let mut v = programmed();
    run(&mut v, 30.0, 0.1);
    let before = v.vessel().attitude();
    let state = (v.vessel().main_engine(), v.engine().burning().is_some(), v.mode());
    assert!(v.start_exercise(), "{state:?}");
    assert!(v.start_exercise(), "starting again begins anew");
    run(&mut v, 10.0, 0.1);
    assert!(v.vessel().rates().x.abs() > 0.01);
    v.stop_exercise();
    assert_eq!(v.vessel().attitude(), before);
    assert_eq!(v.vessel().rates(), sim::Vec3::ZERO);

    assert!(v.start_exercise());
    run(&mut v, EXERCISE_TIME + 1.0, 0.25);
    let report = v.take_exercise_report().expect("over");
    assert!(report.passed, "{report:?}");
    assert!(v.exercise().is_none() && v.take_exercise_report().is_none());
    assert_eq!(v.vessel().attitude(), before);
}

#[test]
fn the_exercise_does_not_depend_on_frames_or_time_warp() {
    let fly = |warp: u32, frame: f64| {
        let mut v = programmed();
        for _ in 0..warp {
            v.faster();
        }
        assert!(v.start_exercise());
        while v.exercise().is_some() {
            v.advance(frame);
        }
        v.take_exercise_report().unwrap()
    };
    let report = fly(0, 1.0 / 60.0);
    for (warp, frame) in [(0, 0.25), (1, 0.1), (2, 0.0167)] {
        assert_eq!(fly(warp, frame), report, "{warp} {frame}");
    }
}

#[test]
fn a_save_keeps_the_chapter_and_the_battery() {
    let mut v = programmed();
    run(&mut v, 120.0, 0.25);
    let json = v.to_json().expect("free flight");
    let again = Voyage::from_json(&json).unwrap();
    assert_eq!(again.systems(), v.systems());
    assert!((kwh(&again) - kwh(&v)).abs() < 1e-9, "{}", kwh(&again));
}
