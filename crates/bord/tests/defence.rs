//! Chapter 6 with a real `rustc`: the three tasks in several correct styles, typical beginner
//! mistakes and their messages, and practices against rocks flown with the player's program.

mod common;

use bord::{Progress, Readout, RunState, Session, System};
use common::{load, solution, with_body_of};
use mission::{
    Destination, FlightConfig, Voyage,
    defence::{DrillReport, Flaw},
    flight::Flight,
};
use sim::{Body, time::from_date};

const GUNS: System = System::Defence;
const NAMES: [&str; 3] = ["on_course", "most_urgent", "aim"];

fn template() -> String {
    GUNS.chapter().template.get().to_string()
}

/// The template with the first `n` tasks solved according to the last hint.
fn solved(n: usize) -> String {
    let mut source = template();
    for (i, name) in NAMES.iter().enumerate().take(n) {
        source = with_body_of(&source, name, solution(GUNS, i));
    }
    source
}

/// The chapters before are done, plus the first `n` tasks.
fn session(n: usize) -> Session {
    let mut progress: Progress = [[true; 3]; System::COUNT];
    progress[GUNS.number()] = [n > 0, n > 1, n > 2];
    Session::with_progress(progress)
}

fn board(s: &Session) -> String {
    let a = Readout {
        system: GUNS,
        status: Some(&RunState::Running),
        has_program: true,
        ..Readout::default()
    };
    let sheet = s.sheet(&a, 900.0, f64::INFINITY, 12.0, 1.0);
    let text = sheet.lines.iter().map(|z| z.text.as_str()).collect::<Vec<_>>().join(" ");
    let ok = |c: char| c.is_ascii() || "äöüÄÖÜß°×·„“".contains(c);
    assert!(text.chars().all(ok), "{text}");
    text
}

fn passed() -> DrillReport {
    DrillReport { hull: 100, hits: 0, passed: true, flaw: None }
}

#[test]
fn the_defence_is_chapter_six_and_the_template_solves_nothing() {
    assert_eq!((System::COUNT, GUNS.number()), (6, 5));
    let mut s = session(0);
    s.load_program(load(GUNS, &template()));
    assert_eq!(s.open_task(GUNS), Some(0));
    let text = board(&s);
    assert!(text.contains("sollte on_course true liefern"), "{text}");
    // The template of each later task solves it no more than the first.
    for n in [1, 2] {
        let mut s = session(n);
        s.load_program(load(GUNS, &solved(n)));
        assert_eq!(s.open_task(GUNS), Some(n), "{}", board(&s));
        // A practice passed counts only once the numbers are right.
        s.record_drill(passed());
        assert_eq!(s.open_task(GUNS), Some(n));
    }
}

#[test]
fn the_last_hints_solve_the_chapter_and_a_practice_ends_it() {
    let mut s = session(0);
    for n in 1..=3 {
        s.load_program(load(GUNS, &solved(n)));
    }
    assert_eq!(s.open_task(GUNS), Some(2), "{}", board(&s));
    assert!(board(&s).contains("Jetzt die Probe"), "{}", board(&s));
    let lost = DrillReport { hull: 40, hits: 6, passed: false, flaw: Some(Flaw::NoLead) };
    s.record_drill(lost);
    assert_eq!(s.open_task(GUNS), Some(2));
    let text = board(&s);
    assert!(text.contains("nicht bestanden") && text.contains("ohne Vorhalt"), "{text}");
    s.record_drill(passed());
    assert_eq!(s.open_task(GUNS), None);
    assert!(s.is_done(GUNS));
    assert_eq!(s.take_solved(), [(GUNS, 0), (GUNS, 1), (GUNS, 2)]);
    assert_eq!(s.message(), Some(GUNS.chapter().outro.get()));
}

#[test]
fn several_styles_are_right() {
    let styles: [&[&str]; 3] = [
        &[
            "if let Some(m) = r.miss {\n        return m < 50.0;\n    }\n    false",
            "match r.miss {\n        Some(m) if m < 50.0 => true,\n        _ => false,\n    }",
            "r.miss.is_some_and(|m| m <= 50.0)",
            "r.miss.map_or(false, |m| m < 50.0)",
            "r.miss.is_some() && r.miss.unwrap() < 50.0",
            "r.miss.unwrap_or(1000.0) < 50.0",
        ],
        &[
            "rocks\n        .iter()\n        .enumerate()\n        .filter(|(_, r)| on_course(r))\n        .min_by(|a, b| a.1.time.total_cmp(&b.1.time))\n        .map(|(i, _)| i)",
            "let mut best: Option<usize> = None;\n    for (index, r) in rocks.iter().enumerate() {\n        if !on_course(r) {\n            continue;\n        }\n        match best {\n            Some(b) if rocks[b].time <= r.time => {}\n            _ => best = Some(index),\n        }\n    }\n    best",
            "let mut best = None;\n    let mut soonest = 1.0e9;\n    let mut index = 0;\n    while index < rocks.len() {\n        if on_course(&rocks[index]) && rocks[index].time < soonest {\n            best = Some(index);\n            soonest = rocks[index].time;\n        }\n        index += 1;\n    }\n    best",
        ],
        &[
            "let t = r.distance / SHOT_SPEED;\n    r.position + r.velocity * t",
            "r.position + (r.distance / 1500.0) * r.velocity",
            // Better: the time worked out again for the new place, several times.
            "let mut t = r.distance / SHOT_SPEED;\n    for _ in 0..5 {\n        t = (r.position + r.velocity * t).length() / SHOT_SPEED;\n    }\n    r.position + r.velocity * t",
            // With the speed of the round along its way, as a player who has read the physics.
            "let p = r.position;\n    let v = r.velocity;\n    let a = SHOT_SPEED * SHOT_SPEED - (v.x * v.x + v.y * v.y + v.z * v.z);\n    let b = p.x * v.x + p.y * v.y + p.z * v.z;\n    let t = (b + (b * b + a * r.distance * r.distance).sqrt()) / a;\n    p + v * t",
        ],
    ];
    for (n, bodies) in styles.into_iter().enumerate() {
        for body in bodies {
            let mut s = session(n);
            s.load_program(load(GUNS, &with_body_of(&solved(n), NAMES[n], body)));
            if n == 2 {
                assert!(board(&s).contains("Jetzt die Probe"), "{body}: {}", board(&s));
                s.record_drill(passed());
            }
            assert!(s.is_solved(GUNS, n), "{body}: {}", board(&s));
        }
    }
}

#[test]
fn mistakes_are_answered_with_what_went_wrong() {
    let wrong = [
        // A wrong comparison sign.
        (
            0,
            "match r.miss {\n        Some(m) => m > 50.0,\n        None => false,\n    }",
            "sollte on_course true liefern",
        ),
        // `None` sorts before every number.
        (0, "r.miss < Some(50.0)", "Er kommt nie näher"),
        // The empty box answered with yes.
        (
            0,
            "match r.miss {\n        Some(m) => m < 50.0,\n        None => true,\n    }",
            "Er kommt nie näher",
        ),
        // The first instead of the soonest.
        (
            1,
            "for index in 0..rocks.len() {\n        if on_course(&rocks[index]) {\n            return Some(index);\n        }\n    }\n    None",
            "Gesucht ist das kleinste time",
        ),
        // The soonest, coming or not.
        (
            1,
            "let mut best = None;\n    let mut soonest = f64::INFINITY;\n    for index in 0..rocks.len() {\n        if rocks[index].time < soonest {\n            best = Some(index);\n            soonest = rocks[index].time;\n        }\n    }\n    best",
            "ist nicht auf Kurs",
        ),
        // Only one of the two places fixed.
        (
            1,
            "let mut best = None;\n    let mut soonest = 0.0;\n    for index in 0..rocks.len() {\n        let r = &rocks[index];\n        if on_course(r) && r.time < soonest {\n            best = Some(index);\n            soonest = r.time;\n        }\n    }\n    best",
            "dein Programm findet ihn nicht",
        ),
        // No lead.
        (2, "r.position", "Du zielst dorthin, wo er jetzt ist"),
        // The wrong sign.
        (2, "r.position - r.velocity * (r.distance / SHOT_SPEED)", "Du zielst hinter ihn"),
        // The distance taken as the time.
        (2, "r.position + r.velocity * r.distance", "Viel zu weit voraus"),
        // The time upside down.
        (2, "r.position + r.velocity * (SHOT_SPEED / r.distance)", "aim sollte etwa"),
    ];
    for (n, body, message) in wrong {
        let mut s = session(n);
        s.load_program(load(GUNS, &with_body_of(&solved(n), NAMES[n], body)));
        let text = board(&s);
        assert!(s.open_task(GUNS) == Some(n) && text.contains(message), "{body}: {text}");
    }
}

#[test]
fn mistakes_the_compiler_finds_are_explained() {
    for (n, body, message) in [
        (0, "r.miss < 50.0", "miss ist eine Schachtel"),
        (0, "match r.miss {\n        Some(m) => m < 50.0,\n    }", "Ein Fall fehlt"),
        (
            1,
            "for index in 0..rocks.len() {\n        if on_course(&rocks[index]) {\n            return index;\n        }\n    }\n    None",
            "Da fehlt Some",
        ),
        (2, "r.position.x + r.velocity.x", "Gefragt ist ein Vector"),
        (
            2,
            "Vector {\n        x: r.position.x,\n        y: r.position.y,\n    }",
            "fehlt eine Zahl",
        ),
    ] {
        let source = with_body_of(&solved(n), NAMES[n], body);
        let problem = common::problem_in(GUNS, &source);
        assert!(problem.title.contains(message), "{body}: {problem:?}");
    }
}

#[test]
fn an_endless_loop_stops_with_a_message() {
    for (n, body) in [
        (0, "loop {}"),
        (
            1,
            "let mut index = 0;\n    while index < rocks.len() {\n        if on_course(&rocks[index]) {\n            index += 1;\n        }\n    }\n    None",
        ),
        (2, "let mut t = 0.0;\n    while t < 1.0 {\n        t *= 2.0;\n    }\n    r.position"),
    ] {
        let mut s = session(n);
        let program = load(GUNS, &with_body_of(&solved(n), NAMES[n], body));
        s.load_program(program.clone());
        let problem = program.problem().expect(body);
        assert!(problem.explanation.contains("Endlosschleife"), "{body}: {problem:?}");
        assert_eq!(s.open_task(GUNS), Some(n), "{body}");
    }
    // Indexing past the end.
    let mut s = session(1);
    let program =
        load(GUNS, &with_body_of(&solved(1), "most_urgent", "Some(rocks[99].time as usize)"));
    s.load_program(program.clone());
    assert!(program.problem().is_some());
}

/// A practice with this program, flown in frames of `frame` seconds.
fn practice(source: &str, number: u64, frame: f64) -> (DrillReport, u64) {
    let config = FlightConfig {
        date: from_date(2035, 9, 10),
        g: 0.3,
        destination: Destination::usual(Body::Mars),
    };
    let mut v = Voyage::new(Flight::new(config).unwrap());
    v.start_outage();
    let program = load(GUNS, source);
    v.start_drill(number, Some(program.clone()));
    for i in 0..(400.0 / frame) as u64 {
        // The time warp cannot be raised while rocks are coming.
        v.faster();
        v.advance(frame);
        if let Some(report) = v.take_drill_report() {
            assert!(program.problem().is_none(), "{:?}", program.problem());
            return (report, i);
        }
    }
    panic!("practice {number} does not end");
}

/// Practices `0..count`, on all cores: how many were passed and the flaws named.
fn practices(source: &str, count: u64) -> (u64, Vec<Flaw>) {
    let cores = std::thread::available_parallelism().map_or(1, |n| n.get() as u64);
    let reports: Vec<DrillReport> = std::thread::scope(|scope| {
        let threads: Vec<_> = (0..cores)
            .map(|c| {
                let numbers = (c..count).step_by(cores as usize);
                scope
                    .spawn(move || numbers.map(|n| practice(source, n, 0.25).0).collect::<Vec<_>>())
            })
            .collect();
        threads.into_iter().flat_map(|t| t.join().expect("practice")).collect()
    });
    let passed = reports.iter().filter(|r| r.passed).count() as u64;
    (passed, reports.iter().filter_map(|r| r.flaw).collect())
}

#[test]
fn the_simple_solution_survives_the_practice() {
    let (passed, flaws) = practices(&solved(3), 100);
    println!("simple: {passed}/100, {flaws:?}");
    assert!(passed >= 97, "{passed}");
}

#[test]
fn without_lead_the_practice_fails_and_says_so() {
    let source = with_body_of(&solved(2), "aim", "r.position");
    let (passed, flaws) = practices(&source, 100);
    let named = flaws.iter().filter(|&&f| f == Flaw::NoLead).count();
    println!("no lead: {passed}/100, named {named}");
    assert!(passed <= 8 && named >= 85, "{passed} {named}");
}

#[test]
fn a_practice_is_the_same_at_every_frame_rate() {
    // 64 ticks a second: these frames end on different ticks.
    let source = solved(3);
    let first = practice(&source, 7, 1.0 / 144.0).0;
    for frame in [1.0 / 30.0, 0.1, 0.7] {
        assert_eq!(practice(&source, 7, frame).0, first, "{frame}");
    }
}

/// Who had finished chapter 5 before there was a chapter 6 goes on with it.
#[test]
fn a_learner_at_the_end_of_chapter_five_goes_on_with_six() {
    let folder = std::env::temp_dir().join(format!("flipburn-defence-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let done = "[true,true,true]";
    let keys = ["emergency_power", "manual_control", "attitude", "engine", "scanner"];
    let json: Vec<String> = keys.iter().map(|k| format!("\"{k}\":{done}")).collect();
    std::fs::write(folder.join(bord::PROGRESS_FILE), format!("{{{}}}", json.join(","))).unwrap();
    let s = Session::with_progress(bord::load_progress(&folder));
    std::fs::remove_dir_all(&folder).unwrap();
    assert_eq!(s.current(), GUNS);
    assert!(s.is_unlocked(GUNS) && !s.is_done(GUNS));
    assert_eq!(s.open_task(GUNS), Some(0));
    assert!(s.is_done(System::Scanner));
}
