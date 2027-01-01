//! The two debugging tasks: fixed values between two flights, the values on the
//! board and the addition to older player files.

mod common;

use bord::{Progress, Readout, RunState, Session, System};
use common::{COMPASS_FIX, SENSOR_FIX, load, solution, with_body_of};
use mission::burn::{Burn, End, Engine, Program};
use sim::Pilot;

const ATTITUDE: System = System::Attitude;
const WORKS: System = System::Engine;

/// The chapters before are done, plus these tasks.
fn session(system: System, solved_flags: [bool; 3]) -> Session {
    let mut progress = Progress::default();
    progress.iter_mut().take(system.number()).for_each(|s| *s = [true; 3]);
    progress[system.number()] = solved_flags;
    let mut s = Session::with_progress(progress);
    while s.message().is_some() {
        s.dismiss_message();
    }
    s
}

fn board(s: &Session, system: System, values: Option<(f64, f64)>) -> String {
    let a = Readout {
        system,
        status: Some(&RunState::Running),
        has_program: true,
        values,
        ..Readout::default()
    };
    let sheet = s.sheet(&a, 900.0, f64::INFINITY, 12.0, 1.0);
    sheet.lines.iter().map(|z| z.text.as_str()).collect::<Vec<_>>().join(" ")
}

/// The template with compass or sensor corrected.
fn corrected(system: System) -> String {
    let (name, body) =
        if system == ATTITUDE { ("shortest_way", COMPASS_FIX) } else { ("mean", SENSOR_FIX) };
    with_body_of(system.chapter().template.get(), name, body)
}

/// Thrust up to the goal, then rest.
#[derive(Debug)]
struct Gentle;

impl Program for Gentle {
    fn thrust(&self, gained: f64, goal: f64, _: f64) -> Option<f64> {
        Some(if gained < goal { 0.4 } else { 0.0 })
    }
}

/// A finished run.
fn done(long: bool) -> Burn {
    let mut engine = Engine::default();
    engine.start(if long { 147.0 } else { 44.0 }, long);
    while engine.burning().is_some() {
        engine.ask(Some(&Gentle));
        engine.step(10.0, 8, true);
    }
    let run = engine.take_finished()[0];
    assert_eq!(run.end, Some(End::Done));
    run
}

/// A running run with some speed gained.
fn running() -> Burn {
    let mut engine = Engine::default();
    engine.start(44.0, false);
    engine.ask(Some(&Gentle));
    engine.step(10.0, 8, true);
    engine.burning().unwrap()
}

#[test]
fn the_sabotage_tasks_are_solved_by_their_last_hint() {
    for (system, name) in [(ATTITUDE, "shortest_way"), (WORKS, "mean")] {
        let mut s = session(system, [true, false, false]);
        s.load_program(load(system, system.chapter().template.get()));
        assert_eq!(s.open_task(system), Some(1));
        let source = with_body_of(system.chapter().template.get(), name, solution(system, 1));
        s.load_program(load(system, &source));
        assert_eq!(s.open_task(system), Some(2), "{}", board(&s, system, None));
    }
}

#[test]
fn each_single_error_is_not_enough() {
    for (system, name, body, message) in [
        (
            ATTITUDE,
            "shortest_way",
            "if degrees > 180.0 { degrees + 360.0 } else { degrees }",
            "shortest_way(270.0) sollte -90.0 liefern, dein Programm liefert 630.0.",
        ),
        (
            ATTITUDE,
            "shortest_way",
            "if degrees > 90.0 { degrees - 360.0 } else { degrees }",
            "shortest_way(170.0) sollte 170.0 liefern, dein Programm liefert -190.0.",
        ),
        (
            WORKS,
            "mean",
            "a + b + c / 3.0",
            "mean(10.0, 20.0, 30.0) sollte 20.0 liefern, dein Programm liefert 40.0.",
        ),
        (
            WORKS,
            "mean",
            "(a + b + a) / 3.0",
            "mean(10.0, 20.0, 30.0) sollte 20.0 liefern, dein Programm liefert 13.333.",
        ),
    ] {
        let mut s = session(system, [true, false, false]);
        s.load_program(load(system, &with_body_of(system.chapter().template.get(), name, body)));
        let text = board(&s, system, None);
        assert!(s.open_task(system) == Some(1) && text.contains(message), "{body}: {text}");
    }
}

#[test]
fn task_two_counts_after_one_and_then_at_once() {
    // Already corrected, but task 1 is still open.
    let mut s = session(ATTITUDE, [false; 3]);
    s.load_program(load(ATTITUDE, &corrected(ATTITUDE)));
    assert_eq!(s.open_task(ATTITUDE), Some(0));
    s.record_attitude(0.0, 40.0, 2.0, true);
    assert_eq!(s.open_task(ATTITUDE), Some(2), "ohne neues Speichern");
    assert_eq!(s.take_solved(), [(ATTITUDE, 0), (ATTITUDE, 1)]);
    s.record_attitude(0.125, -40.0, -2.0, true);
    assert!(s.take_solved().is_empty() && s.message().is_none());

    let mut s = session(WORKS, [false; 3]);
    s.load_program(load(WORKS, &corrected(WORKS)));
    assert_eq!(s.open_task(WORKS), Some(0));
    // A finished long run does not count for task 3 yet either.
    s.burn_ended(&done(true));
    assert_eq!(s.open_task(WORKS), Some(2), "1 durch Zünden, 2 gleich danach");
    assert_eq!(s.take_solved(), [(WORKS, 0), (WORKS, 1)]);
    s.burn_ended(&done(true));
    assert_eq!(s.open_task(WORKS), None);
    assert_eq!(s.take_solved(), [(WORKS, 2)]);
    assert_eq!(s.message(), Some(WORKS.chapter().outro.get()));
    s.dismiss_message();
    // A project introduces itself when its tab is opened, not by itself.
    assert_eq!(s.message(), None);
    s.introduce(System::Scanner);
    s.introduce(System::Scanner);
    assert_eq!(s.message(), Some(System::Scanner.chapter().intro.get()));
    s.dismiss_message();
    assert_eq!(s.message(), None);
}

#[test]
fn task_three_needs_task_two_also_in_flight() {
    let mut s = session(ATTITUDE, [true, false, false]);
    s.load_program(load(ATTITUDE, ATTITUDE.chapter().template.get()));
    s.record_attitude(0.0, 40.0, 0.0, true);
    for i in 1..=60 {
        s.record_attitude(f64::from(i) * 0.125, 1.0, 0.0, true);
    }
    assert_eq!(s.open_task(ATTITUDE), Some(1), "{}", board(&s, ATTITUDE, None));
    s.load_program(load(ATTITUDE, &corrected(ATTITUDE)));
    assert_eq!(s.open_task(ATTITUDE), Some(2));
    s.record_attitude(10.0, 40.0, 0.0, true);
    for i in 1..=60 {
        s.record_attitude(10.0 + f64::from(i) * 0.125, 1.0, 0.0, true);
    }
    assert_eq!(s.open_task(ATTITUDE), None);

    let mut s = session(WORKS, [true, false, false]);
    s.load_program(load(WORKS, WORKS.chapter().template.get()));
    s.burn_ended(&done(true));
    assert_eq!(s.open_task(WORKS), Some(1));
    assert!(!s.long_goal());
}

#[test]
fn the_board_shows_what_the_program_sees() {
    let mut s = session(ATTITUDE, [true, false, false]);
    s.load_program(load(ATTITUDE, ATTITUDE.chapter().template.get()));
    let text = board(&s, ATTITUDE, Some((-100.0, 0.0)));
    // 260 degrees on the compass, 620 with both errors.
    assert!(text.contains("s.angle = +620.0") && text.contains("Kompass: 260.0"), "{text}");
    s.load_program(load(ATTITUDE, &corrected(ATTITUDE)));
    let text = board(&s, ATTITUDE, Some((-100.0, 0.0)));
    assert!(text.contains("s.angle = -100.0"), "{text}");

    let mut s = session(WORKS, [true, false, false]);
    let set_burn = running();
    s.load_program(load(WORKS, WORKS.chapter().template.get()));
    s.set_burn(Some(set_burn), 300.0);
    let text = board(&s, WORKS, None);
    assert!(text.contains("e.temperature = 694"), "{text}");
    assert!(text.contains("Fühler: 294, 302, 304"), "{text}");
    s.load_program(load(WORKS, &corrected(WORKS)));
    s.set_burn(Some(set_burn), 300.0);
    let text = board(&s, WORKS, None);
    assert!(text.contains("e.temperature = 300"), "{text}");
}

#[test]
fn the_program_gets_the_values_through_the_function() {
    let source = with_body_of(&corrected(ATTITUDE), "align", "s.angle");
    let p = load(ATTITUDE, &source);
    for angle in [0.0, 1.0, 90.0, 179.5, 180.0, -0.5, -90.0, -179.5] {
        let is = p.steer(angle, 0.0).unwrap();
        assert!((is - angle).abs() < 1e-9, "{angle}: {is}");
    }
    let broken = load(ATTITUDE, &with_body_of(&source, "shortest_way", "0.0 / 0.0"));
    assert_eq!(broken.steer(1.0, 0.0), None);
    assert!(broken.problem().is_some());
}
