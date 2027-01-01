//! Chapter 8 with a real `rustc`: the three tasks, typical mistakes and their messages, trials
//! flown with the player's program and the program behind the beam.

mod common;

use bord::{Progress, Readout, RunState, Session, System};
use common::{load, problem_in, solution, with_body_of};
use mission::{
    Destination, FlightConfig, Voyage,
    flight::Flight,
    mining::{BeamProgram, HoldView, PieceView, TrialFlaw, TrialReport},
};
use sim::{Body, mining::Kind, time::from_date};
use std::sync::Arc;

const TRACTOR: System = System::Tractor;
const NAMES: [&str; 3] = ["choose", "pull", "worth_it"];

fn template() -> String {
    TRACTOR.chapter().template.pick(lang::Lang::English).to_string()
}

/// `source` with the function of task `n` given this body.
fn task(source: &str, n: usize, body: &str) -> String {
    with_body_of(source, NAMES[n], body)
}

/// The template with the first `n` tasks solved according to the last hint.
fn solved(n: usize) -> String {
    (0..n).fold(template(), |source, i| task(&source, i, solution(TRACTOR, i)))
}

fn session(n: usize) -> Session {
    let mut progress: Progress = [[true; 3]; System::COUNT];
    progress[TRACTOR.number()] = [n > 0, n > 1, n > 2];
    Session::with_progress(progress)
}

fn board(s: &Session) -> String {
    let a = Readout {
        system: TRACTOR,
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

fn passed() -> TrialReport {
    TrialReport { loaded: 6, wanted: 6, bounced: 0, passed: true, flaw: None }
}

/// Loads the chapter with the tasks before `n` solved and expects task `n` to stay open with a
/// message that contains `wanted`.
#[track_caller]
fn refused(n: usize, body: &str, wanted: &str) {
    lang::with(lang::Lang::English, || {
        let mut s = session(n);
        s.load_program(load(TRACTOR, &task(&solved(n), n, body)));
        let text = board(&s);
        assert_eq!(s.open_task(TRACTOR), Some(n), "{body}\n{text}");
        assert!(text.contains(wanted), "{body}\n{text}");
    });
}

#[test]
fn chapter_eight_and_the_template_solves_nothing() {
    assert_eq!((System::COUNT, TRACTOR.number()), (8, 7));
    for n in 0..3 {
        let mut s = session(n);
        s.load_program(load(TRACTOR, &solved(n)));
        assert_eq!(s.open_task(TRACTOR), Some(n), "{}", board(&s));
        // A trial passed counts only once the values are right.
        if n != 1 {
            s.record_trial(passed());
            assert_eq!(s.open_task(TRACTOR), Some(n));
        }
    }
}

#[test]
fn the_model_solution_solves_the_chapter_with_a_trial() {
    let mut s = session(0);
    s.load_program(load(TRACTOR, &solved(3)));
    assert_eq!(s.open_task(TRACTOR), Some(1), "{}", board(&s));
    assert!(board(&s).contains("Jetzt die Probe"), "{}", board(&s));
    s.record_trial(TrialReport {
        loaded: 1,
        wanted: 6,
        bounced: 1,
        passed: false,
        flaw: Some(TrialFlaw::TooFast),
    });
    assert_eq!(s.open_task(TRACTOR), Some(1));
    assert!(board(&s).contains("zu schnell an"), "{}", board(&s));
    s.record_trial(passed());
    assert!(s.is_done(TRACTOR), "{}", board(&s));
    assert_eq!(s.take_solved(), [(TRACTOR, 0), (TRACTOR, 1), (TRACTOR, 2)]);
    // The German template takes the same hints.
    let start = TRACTOR.chapter().template.pick(lang::Lang::German).to_string();
    let german = (0..3).fold(start, |a, i| task(&a, i, solution(TRACTOR, i)));
    let mut s = session(0);
    s.load_program(load(TRACTOR, &german));
    assert_eq!(s.open_task(TRACTOR), Some(1), "{}", board(&s));
}

#[test]
fn typical_mistakes_are_told_apart() {
    // The nearest, whatever its speed.
    refused(
        0,
        "let mut best = None;\nlet mut nearest = RANGE + 1.0;\nfor index in 0..pieces.len() {\n    \
         if pieces[index].distance < nearest {\n        best = Some(index);\n        nearest = \
         pieces[index].distance;\n    }\n}\nbest",
        "should return Some(2), but yours returns Some(0)",
    );
    // The first, not the nearest.
    refused(0, "if pieces.is_empty() { None } else { Some(0) }", "should return Some(1)");
    refused(1, "-1.0", "has to be pulled in");
    refused(1, "1.0", "has to brake");
    // Only one of the two places put right.
    refused(
        2,
        "if p.mass > hold.free {\n    return false;\n}\nlet nearly_full = hold.free < 10.0;\n\
         !nearly_full || p.value() < 80.0 * p.mass",
        "worth_it should return",
    );
    refused(
        2,
        "if p.mass > hold.free {\n    return false;\n}\nlet nearly_full = hold.load < 10.0;\n\
         !nearly_full || p.value() >= 80.0 * p.mass",
        "worth_it should return",
    );
    lang::with(lang::Lang::English, || {
        let endless = task(&template(), 0, "loop {}");
        let program = load(TRACTOR, &endless);
        let mut s = session(0);
        s.load_program(program.clone());
        assert!(program.problem().is_some_and(|p| p.explanation.contains("endless loop")));
        let p = problem_in(TRACTOR, &task(&template(), 1, "memory = 1.0;\n    1.0"));
        assert!(!p.title.is_empty());
    });
}

/// A trial flown with the program from `source`.
fn fly(source: &str, frame: f64) -> TrialReport {
    let program = load(TRACTOR, source);
    let config = FlightConfig {
        date: from_date(2035, 9, 10),
        g: 0.3,
        destination: Destination::usual(Body::Mars),
    };
    let mut v = Voyage::new(Flight::new(config).unwrap());
    v.start_outage();
    assert!(v.start_beam_trial(3, program as Arc<dyn BeamProgram>));
    for _ in 0..60_000 {
        v.advance(frame);
        if let Some(report) = v.take_trial_report() {
            assert_eq!(v.defence().hull(), 100, "a trial costs nothing");
            assert_eq!(v.loose(), [0.0; 3], "and brings nothing");
            return report;
        }
    }
    panic!("the trial does not end");
}

#[test]
fn trials_judge_the_program_whatever_the_frames() {
    let good = solved(2);
    let report = fly(&good, 0.25);
    assert!(report.passed, "{report:?}");
    assert_eq!(fly(&good, 0.11), report);
    assert_eq!(fly(&solved(3), 0.25), report);
    let full = task(&solved(1), 1, "1.0");
    assert_eq!(fly(&full, 0.25).flaw, Some(TrialFlaw::TooFast));
    assert_eq!(fly(&template(), 0.25).flaw, Some(TrialFlaw::NeverPulled));
    let weak = task(&solved(1), 1, "(0.3 - p.speed).clamp(-1.0, 1.0)");
    assert_eq!(fly(&weak, 0.25).flaw, Some(TrialFlaw::Missed));
}

/// The program behind the beam: only what is worth it reaches `choose`, and `pull` keeps its
/// memory.
#[test]
fn the_program_flies_the_beam() {
    let program = load(TRACTOR, &solved(3));
    let piece = |id, distance, price| PieceView {
        id,
        distance,
        speed: 0.5,
        mass: 1.0,
        price,
        kind: Kind::Ice,
    };
    let pieces = [piece(1, 50.0, 40.0), piece(2, 300.0, 90.0)];
    let roomy = HoldView { free: 30.0, load: 30.0 };
    let tight = HoldView { free: 5.0, load: 55.0 };
    assert_eq!(program.choose(&pieces, roomy), Some(0));
    assert_eq!(program.choose(&pieces, tight), Some(1));
    assert_eq!(program.choose(&pieces, HoldView { free: 0.5, load: 59.5 }), None);
    let (pull, memory) = program.pull(&pieces[1], Default::default()).unwrap();
    assert_eq!(memory.distance, 300.0);
    assert_eq!(pull, 1.0);
    // 5 m closer an eighth of a second later: 40 m/s, brake.
    let (pull, _) = program.pull(&piece(2, 295.0, 90.0), memory).unwrap();
    assert_eq!(pull, -1.0);
}

#[test]
fn progress_from_before_the_beam_loads() {
    let folder = std::env::temp_dir().join(format!("flipburn-progress-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let mut before: bord::Progress = [[true; 3]; System::COUNT];
    bord::save_progress(&folder, &before).unwrap();
    let file = folder.join(bord::PROGRESS_FILE);
    let text = std::fs::read_to_string(&file).unwrap();
    let mut json: serde_json::Value = serde_json::from_str(&text).unwrap();
    // Chapter 8 was not there.
    let map = json.as_object_mut().unwrap();
    let count = map.len();
    map.remove("traktorstrahl");
    map.remove("tractor");
    assert_eq!(map.len(), count - 1, "{text}");
    std::fs::write(&file, json.to_string()).unwrap();
    before[System::Tractor.number()] = [false; 3];
    assert_eq!(bord::load_progress(&folder), before);
    std::fs::remove_dir_all(&folder).unwrap();
}
