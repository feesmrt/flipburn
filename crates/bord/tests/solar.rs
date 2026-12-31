//! Chapter 7 with a real `rustc`: the three tasks in several correct styles, typical beginner
//! mistakes and their messages, and exercises flown with the player's program.

mod common;

use bord::{Progress, Readout, RunState, Session, System};
use common::{load, problem_in, solar_task, solution};
use mission::{
    Destination, FlightConfig, Systems, Voyage,
    array_control::{ArrayProgram, Flaw, Report},
    flight::Flight,
    power,
};
use sim::{Body, time::from_date};
use std::sync::Arc;

const SOLAR: System = System::Solar;
fn template() -> String {
    SOLAR.chapter().template.pick(lang::Lang::English).to_string()
}

/// The template with the first `n` tasks solved according to the last hint.
fn solved(n: usize) -> String {
    (0..n).fold(template(), |source, i| solar_task(&source, i, solution(SOLAR, i)))
}

/// The chapters before are done, plus the first `n` tasks.
fn session(n: usize) -> Session {
    let mut progress: Progress = [[true; 3]; System::COUNT];
    progress[SOLAR.number()] = [n > 0, n > 1, n > 2];
    Session::with_progress(progress)
}

fn board(s: &Session) -> String {
    let a = Readout {
        system: SOLAR,
        status: Some(&RunState::Running),
        has_program: true,
        ..Readout::default()
    };
    let sheet = s.sheet(&a, 900.0, f64::INFINITY, 12.0, 1.0);
    let text = sheet.lines.iter().map(|z| z.text.as_str()).collect::<Vec<_>>().join(" ");
    let ok = |c: char| c.is_ascii() || "äöüÄÖÜß°×·²„“".contains(c);
    assert!(text.chars().all(ok), "{text}");
    text
}

fn passed() -> Report {
    Report { percent: 100, passed: true, flaw: None }
}

/// Loads `source` with the tasks before `n` solved and expects task `n` to stay open with a
/// message that contains `wanted`.
#[track_caller]
fn refused(n: usize, body: &str, wanted: &str) {
    lang::with(lang::Lang::English, || {
        let mut s = session(n);
        s.load_program(load(SOLAR, &solar_task(&solved(n), n, body)));
        let text = board(&s);
        assert_eq!(s.open_task(SOLAR), Some(n), "{body}\n{text}");
        assert!(text.contains(wanted), "{body}\n{text}");
    });
}

#[track_caller]
fn broken(n: usize, body: &str, title: &str) {
    lang::with(lang::Lang::English, || {
        let p = problem_in(SOLAR, &solar_task(&solved(n), n, body));
        assert!(p.title.contains(title), "{body}\n{p:#?}");
    });
}

#[test]
fn chapter_seven_and_the_template_solves_nothing() {
    assert_eq!((System::COUNT, SOLAR.number()), (7, 6));
    for n in 0..3 {
        let mut s = session(n);
        s.load_program(load(SOLAR, &solved(n)));
        assert_eq!(s.open_task(SOLAR), Some(n), "{}", board(&s));
        // An exercise passed counts only once the values are right.
        s.record_exercise(passed());
        assert_eq!(s.open_task(SOLAR), Some(n));
    }
    let mut s = session(0);
    s.load_program(load(SOLAR, &template()));
    assert!(board(&s).contains("sollte may_open true liefern"), "{}", board(&s));
    let mut s = session(2);
    s.load_program(load(SOLAR, &solved(2)));
    assert!(board(&s).contains("Kein Motor läuft"), "{}", board(&s));
}

#[test]
fn the_last_hints_solve_the_chapter_and_an_exercise_ends_it() {
    let mut s = session(0);
    for n in 1..=3 {
        s.load_program(load(SOLAR, &solved(n)));
    }
    assert_eq!(s.open_task(SOLAR), Some(2), "{}", board(&s));
    assert!(board(&s).contains("Jetzt die Übung"), "{}", board(&s));
    s.record_exercise(Report { percent: 40, passed: false, flaw: Some(Flaw::Lagging) });
    assert_eq!(s.open_task(SOLAR), Some(2));
    assert!(board(&s).contains("kamen nicht nach"), "{}", board(&s));
    s.record_exercise(passed());
    assert!(s.is_done(SOLAR), "{}", board(&s));
    assert_eq!(s.take_solved(), [(SOLAR, 0), (SOLAR, 1), (SOLAR, 2)]);
    assert_eq!(s.message(), Some(SOLAR.chapter().outro.get()));
    // The German template takes the same hints.
    let start = SOLAR.chapter().template.pick(lang::Lang::German).to_string();
    let german = (0..3).fold(start, |a: String, i| solar_task(&a, i, solution(SOLAR, i)));
    let mut s = session(0);
    s.load_program(load(SOLAR, &german));
    assert_eq!(s.open_task(SOLAR), Some(2), "{}", board(&s));
}

#[test]
fn several_styles_are_right() {
    let styles: [&[&str]; 3] = [
        &[
            "match s {\n Situation::Cruise => true,\n Situation::Thrust(g) if g <= 0.05 => true,\n _ => false,\n }",
            "match s {\n Situation::Docking | Situation::Alarm => false,\n Situation::Thrust(g) => !(g > 0.05),\n Situation::Cruise => true,\n }",
            "if let Situation::Thrust(g) = s {\n return g <= 0.05;\n }\n s == Situation::Cruise",
            "use Situation::*;\n match s {\n Cruise => true,\n Thrust(g) => g < 0.050001,\n Docking => false,\n Alarm => false,\n }",
            "let open = match s {\n Situation::Cruise => true,\n Situation::Thrust(g) => { if g > 0.05 { false } else { true } }\n _ => false,\n };\n open",
        ],
        &[
            "        CELL_POWER * self.area * f64::max(f64::cos(self.angle.to_radians()), 0.0)\n            / sun.distance.powi(2) * (1.0 - sun.shadow)",
            "        let c = self.angle.to_radians().cos();\n        if c < 0.0 {\n            return 0.0;\n        }\n        let light = 1.0 - sun.shadow;\n        let d = sun.distance;\n        light * c * self.area * CELL_POWER / d / d",
            "        if self.angle >= 90.0 || self.angle <= -90.0 {\n            0.0\n        } else {\n            408.3 * self.area * (self.angle * 3.141592653589793 / 180.0).cos() * (1.0 - sun.shadow)\n                / (sun.distance * sun.distance)\n        }",
        ],
        &[
            "    for array in arrays.iter_mut() {\n        array.motor = shortest(array.sun - array.turn).max(-15.0).min(15.0);\n    }",
            "    for i in 0..arrays.len() {\n        let mut way = shortest(arrays[i].sun - arrays[i].turn);\n        if way > MOTOR_MAX {\n            way = MOTOR_MAX;\n        } else if way < -MOTOR_MAX {\n            way = -MOTOR_MAX;\n        }\n        arrays[i].motor = way;\n    }",
            "    for a in arrays {\n        let way = (a.sun - a.turn + 180.0).rem_euclid(360.0) - 180.0;\n        a.motor = (way * 0.5).clamp(-MOTOR_MAX, MOTOR_MAX);\n    }",
        ],
    ];
    for (n, bodies) in styles.into_iter().enumerate() {
        for body in bodies {
            let mut s = session(n);
            s.load_program(load(SOLAR, &solar_task(&solved(n), n, body)));
            let text = board(&s);
            if n < 2 {
                assert_eq!(s.open_task(SOLAR), Some(n + 1), "{body}\n{text}");
            } else {
                assert!(text.contains("Jetzt die Übung"), "{body}\n{text}");
                let report = fly(&solar_task(&solved(n), n, body));
                assert!(report.passed, "{body}\n{report:?}");
            }
        }
    }
}

#[test]
fn folding_mistakes_are_named() {
    refused(0, "false", "For Situation::Cruise, may_open should return true");
    refused(0, "true", "While docking the arrays would be in the way");
    refused(
        0,
        "match s {\n Situation::Cruise => true,\n Situation::Thrust(g) => g < 0.05,\n _ => false,\n }",
        "<= means at most",
    );
    refused(
        0,
        "match s {\n Situation::Cruise => true,\n Situation::Thrust(_) => true,\n _ => false,\n }",
        "compare g with 0.05",
    );
    refused(
        0,
        "match s {\n Situation::Docking => false,\n Situation::Thrust(g) => g <= 0.05,\n _ => true,\n }",
        "no rock hits them",
    );
    broken(
        0,
        "match s {\n Cruise => true,\n Docking => false,\n _ => false,\n }",
        "Situation:: is missing",
    );
    broken(0, "match s {\n Situation::Cruise => true,\n }", "A case is missing");
    broken(
        0,
        "match s {\n Situation::Cruise => true,\n Situation::Thrust => true,\n _ => false,\n }",
        "Thrust carries a number",
    );
    broken(0, "true;", "semicolon");
}

#[test]
fn power_mistakes_are_named() {
    let tail = "/ (sun.distance * sun.distance) * (1.0 - sun.shadow)";
    let with = |facing: &str| format!("        CELL_POWER * self.area * {facing} {tail}");
    refused(1, "        0.0", "your program returns 0");
    refused(1, &with("self.angle.cos().max(0.0)"), ".to_radians(), then .cos()");
    refused(1, &with("self.angle.to_radians().cos()"), "add .max(0.0)");
    let cos = "self.angle.to_radians().cos().max(0.0)";
    refused(
        1,
        &format!("        CELL_POWER * self.area * {cos} / (sun.distance * sun.distance)"),
        "The shadow is missing",
    );
    refused(
        1,
        &format!("        CELL_POWER * self.area * {cos} / sun.distance * (1.0 - sun.shadow)"),
        "The distance counts twice",
    );
    refused(1, &format!("        CELL_POWER * self.area {tail}"), "The angle is missing");
    broken(1, &format!("        {};", with(cos).trim()), "semicolon");
    broken(1, "        CELL_POWER * area", "area belongs to something");
    broken(1, "        cos(self.angle)", "cos goes after the number");
    broken(1, "        CELL_POWER * self.area / sun.distance^2", "no ^ for powers");
    broken(1, "        408 * self.area", "");
    // The method without pub, or outside its impl block.
    lang::with(lang::Lang::English, || {
        let private = solved(1).replace("pub fn power", "fn power");
        assert!(problem_in(SOLAR, &private).title.contains("pub is missing"));
        let outside = solved(1)
            .replace("impl Array {\n", "")
            .replace("    }\n}\n\n// 3.", "    }\n\n// 3.")
            .replace("pub fn power(&self, sun: &Sun)", "pub fn power(sun: &Sun)")
            .replace("        0.0\n", "        sun.distance\n");
        let p = problem_in(SOLAR, &outside);
        assert!(p.title.contains("power"), "{p:#?}");
    });
}

#[test]
fn turning_mistakes_are_named() {
    let each = |line: &str| format!("    for array in arrays {{\n        {line}\n    }}");
    refused(2, "", "No motor runs");
    refused(
        2,
        &each("array.motor = shortest(array.turn - array.sun).clamp(-MOTOR_MAX, MOTOR_MAX);"),
        "turns away from the Sun",
    );
    refused(
        2,
        &each("array.motor = (array.sun - array.turn).clamp(-MOTOR_MAX, MOTOR_MAX);"),
        "long way round",
    );
    refused(2, &each("array.motor = shortest(array.sun - array.turn);"), "Faster than MOTOR_MAX");
    refused(
        2,
        &each("array.motor = shortest(array.sun - array.turn).signum() * MOTOR_MAX;"),
        "should stand still",
    );
    refused(
        2,
        &each("array.motor = (shortest(array.sun - array.turn) * 0.05).clamp(-15.0, 15.0);"),
        "too slow",
    );
    refused(
        2,
        "    arrays[0].motor = shortest(arrays[0].sun - arrays[0].turn).clamp(-15.0, 15.0);",
        "Not every motor runs",
    );
    refused(2, &each("let motor = shortest(array.sun - array.turn);"), "No motor runs");
    broken(2, "    for array in arrays.iter() {\n        array.motor = 1.0;\n    }", "only read");
    broken(2, "    arrays.motor = 1.0;", "A list has no motor");
    broken(2, &each("motor = 1.0;"), "motor belongs to something");
}

/// An exercise flown with the program from `source`.
fn fly(source: &str) -> Report {
    fly_with(source, 1, 0.125)
}

fn fly_with(source: &str, warp: u32, frame: f64) -> Report {
    let program = load(SOLAR, source);
    let config = FlightConfig {
        date: from_date(2035, 9, 10),
        g: 0.3,
        destination: Destination::usual(Body::Mars),
    };
    let mut v = Voyage::new(Flight::new(config).unwrap());
    v.start_outage();
    v.set_systems(Some(Systems { arrays: true, ..Systems::default() }));
    v.set_array_program(Some(program as Arc<dyn ArrayProgram>));
    for _ in 0..warp {
        v.faster();
    }
    assert!(v.start_exercise());
    for _ in 0..20_000 {
        v.advance(frame);
        if let Some(report) = v.take_exercise_report() {
            return report;
        }
    }
    panic!("the exercise does not end");
}

#[test]
fn exercises_judge_the_program_whatever_the_frames() {
    let good = solved(3);
    let report = fly(&good);
    assert!(report.passed && report.percent >= 99, "{report:?}");
    assert_eq!(fly_with(&good, 0, 0.0167), report);
    assert_eq!(fly_with(&good, 1, 0.3), report);
    let each = |line: &str| {
        solar_task(&solved(2), 2, &format!("    for array in arrays {{\n        {line}\n    }}"))
    };
    let flaw = |source: &str| fly(source).flaw;
    assert_eq!(flaw(&solved(2)), Some(Flaw::NotTurned));
    assert_eq!(flaw(&template()), Some(Flaw::NotOpen));
    let open_always = template().replacen("    false\n}", "    true\n}", 1);
    assert_eq!(flaw(&open_always), Some(Flaw::OpenInBurn));
    let away = each("array.motor = -shortest(array.sun - array.turn).clamp(-15.0, 15.0);");
    assert_eq!(flaw(&away), Some(Flaw::Away));
    let slow = each("array.motor = (shortest(array.sun - array.turn) * 0.05).clamp(-15.0, 15.0);");
    assert_eq!(flaw(&slow), Some(Flaw::Lagging));
}

#[test]
fn the_battery_drains_without_control_and_fills_with_it() {
    let charge = |source: &str| {
        let program = load(SOLAR, source);
        let config = FlightConfig {
            date: from_date(2035, 9, 10),
            g: 0.3,
            destination: Destination::usual(Body::Mars),
        };
        let mut v = Voyage::new(Flight::new(config).unwrap());
        v.start_outage();
        v.set_systems(Some(Systems { arrays: true, ..Systems::default() }));
        v.set_array_program(Some(program as Arc<dyn ArrayProgram>));
        for _ in 0..3 {
            v.faster();
        }
        while v.clock().elapsed() < 1800.0 {
            v.advance(0.25);
        }
        (v.power().charge() * power::CAPACITY / 3.6e6, v.clock().elapsed())
    };
    // 36 kWh at the start, 30 kW used, and never below 4.5 kWh.
    let (dark, seconds) = charge(&template());
    let left = (36.0 - 30.0 * seconds / 3600.0).max(4.5);
    assert!((dark - left).abs() < 0.1, "{dark} {left}");
    assert!(charge(&solved(3)).0 > 100.0);
}
