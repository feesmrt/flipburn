//! The tasks with real programs on the real ship.

mod common;

use bord::{ATTITUDE, Check, TEMPLATE};
use common::{attitude_file, program};
use mission::{Flight, FlightConfig, Voyage};
use sim::{
    Aim, Assist, Body, G0, Mode, Quat, Vec3, Vessel,
    attitude::{NOSE, angle_between},
    autopilot::Target,
    ship::Ship,
    time::from_date,
};

const DEG: f64 = std::f64::consts::PI / 180.0;

/// The last hint of the third task.
fn solution() -> String {
    attitude_file(&format!("    {}", ATTITUDE[2].tips[2].get()))
}

/// The debugging task (task 2) is already solved.
fn third() -> Check {
    Check::resume([true, true, false])
}

/// Prograde in Earth orbit, off by `yaw` degrees: angle when switching on,
/// settling time until permanently below 2° and 0.5°/s, time of the check and
/// largest overshoot.
fn settle(source: &str, yaw: f64) -> (f64, f64, Option<f64>, f64) {
    let date = from_date(2035, 9, 10);
    let start = Target::circular_orbit(Body::Earth, 6_778e3, NOSE, Vec3::Z).state(date);
    let earth = Body::Earth.state(date);
    let (up, ahead) = (start.pos - earth.pos, start.vel - earth.vel);
    let normal = up.cross(ahead);
    let mut v = Vessel::new(start, Ship::default(), 0.3 * G0);
    v.set_attitude(Quat::from_axis_angle(normal, yaw * DEG) * Quat::look_along(ahead, normal));
    v.set_attitude_failure(true);
    v.set_pilot(Some(program(source)));
    v.set_mode(Mode::Manual);
    v.set_assist(Some(Assist { aim: Aim::Prograde, body: Body::Earth, station: None }));
    let first = v.steering().unwrap().0;
    let mut check = third();
    let (mut settled, mut done, mut beyond) = (0.0, None, 0.0_f64);
    for step in 1..=8 * 120 {
        v.advance_to(v.ticks() + 8);
        let time = f64::from(step) / 8.0;
        let (angle, rate) = v.steering().unwrap();
        check.feed(time, angle, rate, true);
        if done.is_none() && check.is_solved(2) {
            done = Some(time);
        }
        let dir = Aim::Prograde.direction(v.state(), Body::Earth).unwrap();
        let off = angle_between(v.attitude().rotate(NOSE), dir) / DEG;
        if off > 2.0 || rate.abs() > 0.5 {
            settled = time;
        }
        if angle * first < 0.0 && angle.abs() < 90.0 {
            beyond = beyond.max(angle.abs());
        }
    }
    (first, settled, done, beyond)
}

#[test]
fn last_hint_stops_cleanly() {
    let source = solution();
    for yaw in [180.0, 90.0, 10.0, -90.0] {
        let (first, settled, done, beyond) = settle(&source, yaw);
        println!(
            "Start {first:.1}°: calm after {settled:.1} s, solved after {done:?}, \
             overshoot {beyond:.2}°"
        );
        assert!((first.abs() - yaw.abs()).abs() < 0.5);
        assert!(settled < 45.0 && beyond < 2.0 && done.is_some());
    }
}

#[test]
fn template_solves_nothing() {
    for yaw in [180.0, 90.0, 0.0] {
        assert_eq!(settle(TEMPLATE.get(), yaw).2, None);
    }
}

fn voyage() -> Voyage {
    let config = FlightConfig {
        date: from_date(2035, 9, 10),
        g: 0.3,
        destination: mission::Destination::usual(Body::Mars),
    };
    let mut v = Voyage::new(Flight::new(config).unwrap());
    v.set_attitude_failure(true);
    v
}

/// Flies `seconds` of flight time in frames of length `frame` and checks along.
fn fly(v: &mut Voyage, check: &mut Check, seconds: f64, warp: u32, frame: f64) {
    while v.clock().warp() < warp {
        v.faster();
    }
    while v.clock().warp() > warp {
        v.slower();
    }
    let end = v.clock().elapsed() + seconds;
    while v.clock().elapsed() < end {
        v.advance(frame);
        for r in v.take_readings() {
            check.feed(r.time, r.angle, r.rate, r.aid);
        }
    }
}

/// How a beginner plays: one hint after the other.
fn play(warp: u32, frame: f64) -> [bool; 3] {
    let mut v = voyage();
    let mut check = Check::default();
    let load = |v: &mut Voyage, check: &mut Check, body: &str| {
        v.set_pilot(Some(program(&attitude_file(body))));
        check.new_attempt();
    };

    load(&mut v, &mut check, "    0.3");
    v.aim(Aim::Retrograde);
    fly(&mut v, &mut check, 8.0, warp, frame);
    assert!(check.is_solved(0) && !check.is_solved(1) && !check.is_solved(2), "{check:?}");

    // Task 2 is checked by the session against fixed values, see `sabotage.rs`.
    load(&mut v, &mut check, "    if s.angle > 0.0 { 0.3 } else { -0.3 }");
    v.aim(Aim::RadialOut);
    fly(&mut v, &mut check, 40.0, warp, frame);
    v.aim(Aim::RadialIn);
    fly(&mut v, &mut check, 40.0, warp, frame);
    check = third();

    load(&mut v, &mut check, &format!("    {}", ATTITUDE[2].tips[2].get()));
    v.aim(Aim::Retrograde);
    fly(&mut v, &mut check, 60.0, warp, frame);
    [0, 1, 2].map(|i| check.is_solved(i))
}

#[test]
fn a_beginner_solves_all_tasks_at_any_frame_rate() {
    for (warp, frame) in [(1, 1.0 / 60.0), (10, 1.0 / 30.0), (100, 0.25)] {
        assert_eq!(play(warp, frame), [true; 3], "{warp}x, {frame}");
    }
}

#[test]
fn pilot_and_failure_survive_restart_and_frames_do_not_matter() {
    let run = |frame: f64| {
        let mut v = voyage();
        v.set_pilot(Some(program(&solution())));
        v.restart();
        assert!(v.attitude_failed() && v.mode() == Mode::Coast);
        v.aim(Aim::Retrograde);
        while v.clock().ticks() == 0 {
            v.advance(frame);
        }
        let mut check = third();
        fly(&mut v, &mut check, 60.0, 1, frame);
        assert!(check.is_solved(2) && v.steering().is_some());
        let (angle, _) = v.steering().unwrap();
        assert!(angle.abs() < 1.0, "{angle}");
    };
    run(1.0 / 60.0);
    run(0.1);
}

#[test]
fn texts_fit_the_font() {
    let ok = |text: &str| text.chars().all(|c| c.is_ascii() || "äöüÄÖÜß°×·„“".contains(c));
    for task in &ATTITUDE {
        for text in [task.title, task.instruction].into_iter().chain(task.tips) {
            assert!(ok(text.de) && ok(text.en), "{text}");
        }
    }
    assert!(ok(TEMPLATE.de) && ok(TEMPLATE.en));
}

#[test]
fn check_needs_an_approach_and_no_gaps() {
    let mut check = third();
    for i in 0..100 {
        check.feed(f64::from(i) * 0.125, 0.0, 0.0, true);
    }
    assert!(!check.is_solved(2));
    check.feed(20.0, 30.0, 0.0, true);
    for i in 0..30 {
        check.feed(21.0 + f64::from(i) * 0.125, 1.0, 0.0, true);
    }
    // Restart: time jumps back, the series starts anew.
    for i in 0..30 {
        check.feed(f64::from(i) * 0.125, 1.0, 0.0, true);
    }
    assert!(!check.is_solved(2));
    for i in 30..41 {
        check.feed(f64::from(i) * 0.125, 1.0, 0.0, true);
    }
    assert!(check.is_solved(2));
    assert_eq!(check.next_task(), None);
}

#[test]
fn both_versions_of_each_trick_solve_the_task() {
    // The neat trick for the debugging task (task 2) is checked against fixed
    // values.
    for n in [0, 2] {
        let k = bord::trick(bord::System::Attitude, n).unwrap();
        for body in [k.before_code, k.after_code] {
            let mut v = voyage();
            v.set_pilot(Some(program(&attitude_file(body))));
            let mut check = Check::resume([n > 0, n > 1, false]);
            for aim in [Aim::RadialOut, Aim::RadialIn, Aim::Prograde] {
                v.aim(aim);
                fly(&mut v, &mut check, 60.0, 1, 1.0 / 60.0);
            }
            assert!(check.is_solved(n), "{body}");
        }
    }
    let system = bord::System::Attitude;
    let k = bord::trick(system, 1).unwrap();
    for body in [k.before_code, k.after_code] {
        let source = common::with_body_of(system.chapter().template.get(), "shortest_way", body);
        let mut progress = bord::Progress::default();
        progress[0] = [true; 3];
        progress[1] = [true; 3];
        progress[2] = [true, false, false];
        let mut s = bord::Session::with_progress(progress);
        s.load_program(common::load(system, &source));
        assert!(s.is_solved(system, 1), "{body}");
    }
}
