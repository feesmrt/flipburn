//! Chapter 4 with a real `rustc` on the real ship: solvable with the last hint,
//! typical mistakes are explained with numbers.

mod common;

use bord::{
    Abort, PROGRESS_FILE, Progress, Readout, RunState, Session, System, compile_for, load_progress,
};
use common::{SENSOR_FIX, load, solution, with_body_of};
use mission::{
    Flight, FlightConfig, Systems, Voyage,
    burn::{self, Burn, End},
};
use sim::{Body, time::from_date};
use std::{fs, sync::Arc};

const WORKS: System = System::Engine;
const EVERYTHING: Systems = Systems {
    yaw: true,
    thrusters: true,
    hold: true,
    throttle: true,
    boost: true,
    aim: true,
    engine: true,
    drill: false,
    guns: false,
    arrays: false,
    repaired: false,
};

/// With the sensor corrected.
fn code(body: &str) -> String {
    let source = with_body_of(WORKS.chapter().template.get(), "mean", SENSOR_FIX);
    with_body_of(&source, "thrust", body)
}

fn voyage() -> Voyage {
    let config = FlightConfig {
        date: from_date(2035, 9, 10),
        g: 0.3,
        destination: mission::Destination::usual(Body::Mars),
    };
    let mut v = Voyage::new(Flight::new(config).unwrap());
    v.start_outage();
    v.set_systems(Some(EVERYTHING));
    v
}

/// With the sabotaged sensor of the template: task 2 stays open.
fn raw_body(body: &str) -> String {
    with_body_of(WORKS.chapter().template.get(), "thrust", body)
}

/// The first `n` tasks are done.
fn session(n: usize) -> Session {
    let mut progress: Progress = [[true; 3]; System::COUNT];
    progress[WORKS.number()] = [n > 0, n > 1, n > 2];
    Session::with_progress(progress)
}

fn board(s: &Session) -> String {
    let a = Readout {
        system: WORKS,
        status: Some(&RunState::Running),
        has_program: true,
        ..Readout::default()
    };
    let sheet = s.sheet(&a, 900.0, f64::INFINITY, 12.0, 1.0);
    sheet.lines.iter().map(|z| z.text.as_str()).collect::<Vec<_>>().join(" ")
}

/// Ignites and, as in the game, lets at most `seconds` of flight time pass.
fn burn_run(s: &mut Session, v: &mut Voyage, source: &str, seconds: f64) -> Option<Burn> {
    let program = load(WORKS, source);
    s.load_program(program.clone());
    v.set_engine_program(Some(program as Arc<dyn burn::Program>), s.long_goal());
    v.ignite();
    assert!(v.engine().burning().is_some(), "{:?}", v.hint());
    let end = v.clock().elapsed() + seconds;
    let mut last = None;
    while v.clock().elapsed() < end && v.engine().burning().is_some() {
        v.advance(0.125);
        for run in v.take_burns() {
            s.burn_ended(&run);
            last = Some(run);
        }
        s.set_burn(v.engine().burning(), v.engine().temperature());
    }
    last
}

/// Cools until it may be ignited again.
fn wait_for(v: &mut Voyage) {
    while v.engine().temperature() > 30.0 {
        v.advance(0.25);
    }
}

#[test]
fn the_template_compiles_runs_cold_and_solves_nothing() {
    let (mut s, mut v) = (session(0), voyage());
    assert!(burn_run(&mut s, &mut v, WORKS.chapter().template.get(), 30.0).is_none());
    assert_eq!(s.open_task(WORKS), Some(0));
    assert!(board(&s).contains("gibt gerade keinen Schub"), "{}", board(&s));
    v.ignite();
    let run = v.take_burns()[0];
    assert_eq!((run.end, run.gained), (Some(End::Abort), 0.0));
    s.burn_ended(&run);
    assert!(board(&s).contains("Abgebrochen bei 0,0 von 44 m/s"), "{}", board(&s));
}

#[test]
fn every_task_is_solved_by_its_last_hint_one_after_another() {
    let (mut s, mut v) = (session(0), voyage());
    // Task 1: already in flight from 5 m/s; without cutting off, the safety
    // shutdown protects.
    let run = burn_run(&mut s, &mut v, &raw_body(solution(WORKS, 0)), 60.0).unwrap();
    assert_eq!(s.open_task(WORKS), Some(1));
    assert_eq!(run.end, Some(End::Overheat));
    assert!((run.seconds() - 24.875).abs() < 1e-9, "{}", run.seconds());
    let text = board(&s);
    assert!(text.contains("Schutzabschaltung bei 1000 °C nach 24,9 s."), "{text}");
    assert!(text.contains("29,2 m/s über dem Ziel"), "{text}");

    // Task 2: the debugging task, solved already on saving.
    let sensor_mean = with_body_of(WORKS.chapter().template.get(), "mean", solution(WORKS, 1));
    s.load_program(load(WORKS, &sensor_mean));
    assert_eq!(s.open_task(WORKS), Some(2), "{}", board(&s));

    wait_for(&mut v);
    let run = burn_run(&mut s, &mut v, &code(solution(WORKS, 2)), 120.0).unwrap();
    assert_eq!(run.end, Some(End::Done), "{run:?}");
    assert!(run.over() <= 0.4 && run.goal == 147.0, "{run:?}");
    assert!(run.seconds() <= 90.0 && run.peak < 910.0, "{run:?}");
    assert!(s.is_done(WORKS));
    assert!(board(&s).contains("Ziel erreicht"), "{}", board(&s));
    println!("Task 3: {run:?}, {} s", run.seconds());
}

#[test]
fn typical_mistakes_fail_with_numbers() {
    // Full thrust all the time and merely cutting off overheat in task 3.
    for body in ["1.0", "if e.speed < e.goal { 1.0 } else { 0.0 }"] {
        let (mut s, mut v) = (session(2), voyage());
        let run = burn_run(&mut s, &mut v, &code(body), 120.0).unwrap();
        assert_eq!(run.end, Some(End::Overheat), "{body}");
        assert_eq!(s.open_task(WORKS), Some(2));
        let text = board(&s);
        assert!(text.contains("nach 24,9 s. Erreicht waren 73,2 von 147 m/s"), "{text}");
        // It only ignites again below 600 °C.
        v.ignite();
        assert_eq!(v.hint(), Some(mission::voyage::HOT_HINT));
        assert!(v.engine().burning().is_none());
    }
    // Cut off too late does not count.
    let (mut s, mut v) = (session(2), voyage());
    let body = "if e.speed < e.goal + 14.0 && e.temperature < 900.0 { 1.0 } \
                 else if e.speed < e.goal + 14.0 { 0.6 } else { 0.0 }";
    let run = burn_run(&mut s, &mut v, &code(body), 120.0).unwrap();
    assert_eq!((run.end, s.open_task(WORKS)), (Some(End::Done), Some(2)), "{run:?}");
    assert!(board(&s).contains("m/s über dem Ziel abgeschaltet"), "{}", board(&s));
    // A remainder of thrust: it never ends by itself.
    let (mut s, mut v) = (session(1), voyage());
    let body = "if e.speed < e.goal { 1.0 } else { 0.1 }";
    assert!(burn_run(&mut s, &mut v, &raw_body(body), 40.0).is_none());
    assert!(board(&s).contains("m/s über dem Ziel. Komma bricht ab."), "{}", board(&s));
    // NaN is not thrust and only cripples this program.
    let (mut s, mut v) = (session(0), voyage());
    assert!(burn_run(&mut s, &mut v, &code("0.0 / 0.0"), 5.0).is_none());
    assert_eq!(v.engine().burning().unwrap().gained, 0.0);
}

#[test]
fn a_short_burn_never_counts_for_the_far_goal() {
    let (mut s, mut v) = (session(1), voyage());
    let short = "if e.speed < e.goal { 1.0 } else { 0.0 }";
    let run = burn_run(&mut s, &mut v, &raw_body(short), 60.0).unwrap();
    assert_eq!((run.end, run.long, s.open_task(WORKS)), (Some(End::Done), false, Some(1)));
    s.load_program(load(WORKS, &code(short)));
    assert_eq!(s.open_task(WORKS), Some(2));
    s.burn_ended(&run);
    assert_eq!(s.open_task(WORKS), Some(2));
}

#[test]
fn other_right_answers_count_too() {
    for body in [
        "if e.speed >= e.goal { 0.0 } else { 0.7 }",
        "if e.speed < e.goal && e.temperature < 950.0 { 1.0 } else { 0.0 }",
    ] {
        let (mut s, mut v) = (session(2), voyage());
        let run = burn_run(&mut s, &mut v, &code(body), 120.0).unwrap();
        assert!(s.is_done(WORKS) && run.seconds() <= 90.0, "{body}: {run:?}");
    }
    // A function of one's own may also stand outside.
    let source = format!(
        "{}\nfn cool(e: &Engine) -> bool {{\n    e.temperature < 900.0\n}}\n",
        code("if e.speed < e.goal && cool(e) { 1.0 } else { 0.0 }")
    );
    let (mut s, mut v) = (session(2), voyage());
    burn_run(&mut s, &mut v, &source, 120.0).unwrap();
    assert!(s.is_done(WORKS));
}

#[test]
fn mistakes_in_the_code_are_named() {
    let problem = |source: &str| match compile_for(WORKS, source) {
        Err(Abort::Problem(f)) => *f,
        other => panic!("{source}\n{:?}", other.map(|w| w.len())),
    };
    let f = problem(&code("tempo"));
    assert!(f.explanation.contains("e.speed") && f.line.is_some(), "{f:#?}");
    let f = problem(&code("e.druck"));
    assert!(f.explanation.contains("e.temperature"), "{f:#?}");
    let f = problem(&code("e.tempo"));
    assert!(f.explanation.contains("Schreibe e.speed"), "{f:#?}");
    let f = problem(&WORKS.chapter().template.get().replace("pub fn thrust(", "pub fn schubb("));
    assert_eq!(f.title, "Die Funktion thrust fehlt", "{f:#?}");
    let f = problem(&code("if e.speed < e.goal { 1 } else { 0.0 }"));
    assert!(f.line.is_some(), "{f:#?}");
}

#[test]
fn the_texts_fit_and_old_progress_is_still_read() {
    let ok = |c: char| c.is_ascii() || "äöüÄÖÜß°×·„“".contains(c);
    let chapter = WORKS.chapter();
    let mut all_texts = vec![chapter.intro, chapter.outro, chapter.done_text, chapter.template];
    for a in chapter.tasks {
        all_texts.extend([a.title, a.instruction].into_iter().chain(a.tips));
    }
    for text in all_texts {
        for lang in lang::Lang::ALL {
            let text = text.pick(lang);
            assert!(text.chars().all(|c| ok(c) || c == '\n'), "{text}");
        }
    }
    let dir = std::env::temp_dir().join(format!("flipburn-alt-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let old = r#"{"notstrom":[true,true,true],"handsteuerung":[true,true,true],
        "lageregelung":[true,true,true]}"#;
    fs::write(dir.join(PROGRESS_FILE), old).unwrap();
    let progress = load_progress(&dir);
    fs::remove_dir_all(&dir).unwrap();
    assert_eq!(
        progress,
        [
            [true; 3], [true; 3], [true; 3], [false; 3], [false; 3], [false; 3], [false; 3],
            [false; 3],
        ]
    );
    let s = Session::with_progress(progress);
    assert_eq!((s.current(), s.message()), (WORKS, Some(chapter.intro.get())));
}

#[test]
fn both_versions_of_each_trick_solve_the_task() {
    // The debugging task (task 2) needs no flight.
    for n in [0, 2] {
        let k = bord::trick(WORKS, n).unwrap();
        for body in [k.before_code, k.after_code] {
            let (mut s, mut v) = (session(n), voyage());
            burn_run(&mut s, &mut v, &code(body), 120.0);
            assert!(s.is_solved(WORKS, n), "{body}: {}", board(&s));
        }
    }
    let k = bord::trick(WORKS, 1).unwrap();
    for body in [k.before_code, k.after_code] {
        let mut s = session(1);
        s.load_program(load(WORKS, &with_body_of(WORKS.chapter().template.get(), "mean", body)));
        assert!(s.is_solved(WORKS, 1), "{body}: {}", board(&s));
    }
}
