//! Chapters 1 and 2 with a real `rustc`: solvable with the last hint, typical
//! mistakes are named, nothing gets lost.

mod common;

use bord::{
    Abort, Document, PROGRESS_FILE, Progress, Readout, RunState, Session, System, compile_for,
    load_progress, save_progress, start_over,
};
use common::{FUNCTIONS, load, solved, with_body_of};
use sim::Helm;
use std::{fs, path::PathBuf};

const NOT: System = System::EmergencyPower;
const HAND: System = System::ManualControl;

struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let path =
            std::env::temp_dir().join(format!("flipburn-kapitel-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn board(session: &Session, system: System) -> String {
    let a = Readout {
        system,
        status: Some(&RunState::Running),
        has_program: true,
        ..Readout::default()
    };
    let sheet = session.sheet(&a, 900.0, f64::INFINITY, 12.0, 1.0);
    let ok = |c: char| c.is_ascii() || "äöüÄÖÜß°×·„“".contains(c);
    let text: Vec<&str> = sheet.lines.iter().map(|z| z.text.as_str()).collect();
    assert!(text.iter().all(|z| z.chars().all(ok)), "{text:?}");
    text.join(" ")
}

#[test]
fn the_fresh_templates_compile_and_solve_nothing() {
    let mut s = Session::default();
    for system in System::ALL {
        s.load_program(load(system, system.chapter().template.get()));
        assert_eq!(s.open_task(system), Some(0), "{system:?}");
    }
}

#[test]
fn every_task_is_solved_by_its_last_hint_one_after_another() {
    let mut s = Session::with_progress(Progress::default());
    assert_eq!(s.message(), Some(NOT.chapter().intro.get()));
    s.dismiss_message();
    assert!(!s.is_unlocked(HAND));
    for n in 1..=3 {
        s.load_program(load(NOT, &solved(NOT, n)));
        assert_eq!(s.open_task(NOT), (n < 3).then_some(n), "{}", board(&s, NOT));
    }
    assert!(s.is_done(NOT) && s.is_unlocked(HAND) && !s.is_unlocked(System::Attitude));
    assert_eq!(s.message(), Some(NOT.chapter().outro.get()));
    s.dismiss_message();
    assert_eq!(s.message(), Some(HAND.chapter().intro.get()));
    s.dismiss_message();

    s.load_program(load(HAND, &solved(HAND, 1)));
    assert_eq!(s.open_task(HAND), Some(1));
    // The calculation is right, it only counts as solved in flight.
    s.load_program(load(HAND, &solved(HAND, 2)));
    assert_eq!(s.open_task(HAND), Some(1));
    assert!(board(&s, HAND).contains("Jetzt im Flug: Esc, A, dann H"), "{}", board(&s, HAND));
    // Already turned, H on, two seconds at rest.
    s.record_rotation(0.0, 2.0, true, false);
    for i in 1..=20 {
        s.record_rotation(f64::from(i) * 0.125, 0.05, true, false);
    }
    assert_eq!(s.open_task(HAND), Some(2), "{}", board(&s, HAND));
    s.load_program(load(HAND, &solved(HAND, 3)));
    assert!(s.is_done(HAND) && s.is_unlocked(System::Attitude));
    assert_eq!(s.message(), Some(HAND.chapter().outro.get()));
}

#[test]
fn braking_needs_h_a_turn_and_two_quiet_seconds() {
    let done = |follow: &[(f64, bool, bool)]| {
        let mut s = Session::with_progress([
            [true; 3],
            [true, false, false],
            [false; 3],
            [false; 3],
            [false; 3],
            [false; 3],
            [false; 3],
            [false; 3],
        ]);
        s.load_program(load(HAND, &solved(HAND, 2)));
        let mut time_at = 0.0;
        for &(rotation, hold, key_down) in follow {
            for _ in 0..24 {
                time_at += 0.125;
                s.record_rotation(time_at, rotation, hold, key_down);
            }
        }
        s.is_solved(HAND, 1)
    };
    assert!(done(&[(3.0, true, false), (0.0, true, false)]));
    // A held while H is already on.
    assert!(done(&[(3.0, true, true), (0.0, true, false)]));
    assert!(!done(&[(3.0, false, false), (0.0, false, false)]), "without H");
    assert!(!done(&[(0.5, true, false), (0.0, true, false)]), "turned too little");
    assert!(!done(&[(3.0, true, false), (0.2, true, false)]), "not at rest");
    assert!(!done(&[(3.0, true, false), (3.0, false, false), (0.0, true, false)]), "H off");
    assert!(!done(&[(3.0, true, false), (0.0, true, true)]), "key held");
}

/// The board when the tasks before are solved and this one has the body.
fn with(system: System, number: usize, body: &str) -> (bool, String) {
    let source = with_body_of(&solved(system, number), FUNCTIONS[system.number()][number], body);
    let mut progress = Progress::default();
    progress[0] = [system == HAND; 3];
    progress[system.number()].iter_mut().take(number).for_each(|g| *g = true);
    let mut s = Session::with_progress(progress);
    s.load_program(load(system, &source));
    let succeeded = s.is_solved(system, number) || board(&s, system).contains("Jetzt im Flug");
    (succeeded, board(&s, system))
}

#[test]
fn wrong_answers_are_named_with_their_values() {
    let wrong = [
        (NOT, 0, "false", "main_switch() sollte true liefern, dein Programm liefert false."),
        (
            NOT,
            1,
            "charge * consumption",
            "time_left(12.0, 3.0) sollte 4.0 liefern, dein Programm liefert 36.0.",
        ),
        (
            NOT,
            1,
            "consumption / charge",
            "time_left(12.0, 3.0) sollte 4.0 liefern, dein Programm liefert 0.25.",
        ),
        (NOT, 2, "hours > 2.0", "warning(0.5) sollte true liefern"),
        (NOT, 2, "true", "warning(2.1) sollte false liefern"),
        (
            HAND,
            0,
            "if left { -1.0 } else if right { 1.0 } else { 0.0 }",
            "turn(true, false) sollte 1.0 liefern, dein Programm liefert -1.0.",
        ),
        (
            HAND,
            0,
            "if left { 1.0 } else if right { -1.0 } else { 0.0 }",
            "turn(true, true) sollte 0.0 liefern, dein Programm liefert 1.0.",
        ),
        (
            HAND,
            1,
            "turn_rate",
            "hold(5.0) sollte eine Zahl unter 0.0 liefern, dein Programm liefert 5.0.",
        ),
        (HAND, 1, "-1.0", "hold(-5.0) sollte eine Zahl über 0.0 liefern"),
        (HAND, 2, "lever", "throttle(-0.5) sollte 0.0 liefern, dein Programm liefert -0.5."),
        (HAND, 2, "if lever < 0.0 { 0.0 } else { lever }", "throttle(1.5) sollte 1.0 liefern"),
    ];
    for (system, number, body, message) in wrong {
        let (succeeded, text) = with(system, number, body);
        // The board wraps, so compare without line breaks.
        assert!(!succeeded && text.contains(message), "{body}: {text}");
    }
}

#[test]
fn other_right_answers_count_too() {
    let correct = [
        (NOT, 2, "hours <= 2.0"),
        (NOT, 2, "if hours < 2.0 { true } else { false }"),
        (NOT, 1, "let h = charge / consumption;\n    h"),
        (HAND, 0, "if left && !right { 1.0 } else if right && !left { -1.0 } else { 0.0 }"),
        (HAND, 1, "if turn_rate > 0.0 { -1.0 } else if turn_rate < 0.0 { 1.0 } else { 0.0 }"),
        (HAND, 1, "-turn_rate * 0.2"),
        (HAND, 2, "lever.clamp(0.0, 1.0)"),
    ];
    for (system, number, body) in correct {
        let (succeeded, text) = with(system, number, body);
        assert!(succeeded, "{body}: {text}");
    }
}

#[test]
fn solved_tasks_stay_solved_and_say_when_the_code_broke() {
    let mut s = Session::default();
    s.load_program(load(NOT, &solved(NOT, 3)));
    s.load_program(load(NOT, &with_body_of(&solved(NOT, 3), "time_left", "7.0")));
    assert!(s.is_done(NOT));
    let text = board(&s, NOT);
    assert!(text.contains("Achtung: time_left(12.0, 3.0) sollte 4.0"), "{text}");
}

#[test]
fn missing_and_mistyped_functions_are_named() {
    let problem = |system, source: &str| match compile_for(system, source) {
        Err(Abort::Problem(f)) => *f,
        other => panic!("{source}\n{:?}", other.map(|w| w.len())),
    };
    for system in [NOT, HAND] {
        for name in FUNCTIONS[system.number()] {
            let template = system.chapter().template.get();
            let renamed = template.replace(&format!("pub fn {name}("), &format!("pub fn {name}x("));
            let f = problem(system, &renamed);
            assert_eq!(f.title, format!("Die Funktion {name} fehlt"), "{f:#?}");
            assert!(f.explanation.contains(&format!("pub fn {name}(")), "{f:#?}");
            let private_item = template.replace(&format!("pub fn {name}("), &format!("fn {name}("));
            assert_eq!(problem(system, &private_item).title, format!("Vor {name} fehlt pub"));
        }
    }
    let different =
        NOT.chapter().template.get().replace("charge: f64, consumption: f64", "charge: f64");
    let f = problem(NOT, &different);
    assert_eq!(f.title, "time_left sieht anders aus als erwartet", "{f:#?}");
    assert!(f.line.is_some() && !f.explanation.contains("align"), "{f:#?}");

    let f = problem(NOT, &with_body_of(NOT.chapter().template.get(), "main_switch", "True"));
    assert!(f.explanation.contains("klein"), "{f:#?}");
    let f = problem(NOT, &with_body_of(NOT.chapter().template.get(), "main_switch", "1"));
    assert_eq!(f.title, "Hier wird true oder false gebraucht", "{f:#?}");
    let f = problem(
        NOT,
        &with_body_of(NOT.chapter().template.get(), "warning", "if hours < 2.0 { true }"),
    );
    assert!(f.explanation.contains("else { false }"), "{f:#?}");
    let f = problem(HAND, &with_body_of(HAND.chapter().template.get(), "hold", "-drehrat"));
    assert!(!f.explanation.contains("s.") && f.line.is_some(), "{f:#?}");
}

#[test]
fn a_panic_names_the_line_of_its_own_file() {
    let source = with_body_of(HAND.chapter().template.get(), "hold", "panic!(\"nein\")");
    let program = load(HAND, &source);
    assert_eq!(program.brake(1.0), None);
    let f = program.problem().unwrap();
    assert_eq!(f.source.as_deref(), Some("    panic!(\"nein\")"), "{f:#?}");
    // Numbers without a value only cripple this program.
    let program = load(HAND, &with_body_of(HAND.chapter().template.get(), "throttle", "0.0 / 0.0"));
    assert_eq!(program.lever(0.5), None);
    let f = program.problem().unwrap();
    assert!(f.original.contains("throttle(0.5)"), "{f:#?}");
    // A program only answers for its system.
    assert_eq!(load(NOT, NOT.chapter().template.get()).brake(1.0), None);
}

#[test]
fn progress_survives_and_a_broken_file_starts_over() {
    let dir = Folder::new("stand");
    assert_eq!(load_progress(&dir.0), Progress::default());
    let progress = [
        [true, true, true],
        [true, false, false],
        [false, true, false],
        [true, false, false],
        [false, false, true],
        [true, true, false],
        [false, true, true],
        [true, false, true],
    ];
    save_progress(&dir.0, &progress).unwrap();
    assert_eq!(load_progress(&dir.0), progress);
    assert_eq!(Session::with_progress(progress).progress(), progress);
    for broken in ["", "{", "[1, 2]", "{\"notstrom\": \"ja\"}"] {
        fs::write(dir.0.join(PROGRESS_FILE), broken).unwrap();
        assert_eq!(load_progress(&dir.0), Progress::default(), "{broken}");
    }
    let names: Vec<_> = fs::read_dir(&dir.0).unwrap().map(|e| e.unwrap().file_name()).collect();
    assert_eq!(names, [PROGRESS_FILE], "no leftovers");
}

#[test]
fn starting_over_moves_and_never_deletes() {
    let dir = Folder::new("neu");
    assert_eq!(start_over(&dir.0, 7).unwrap(), None);
    for (name, content) in
        [("emergency_power.rs", "a"), (PROGRESS_FILE, "{}"), ("eigenes.txt", "b")]
    {
        fs::write(dir.0.join(name), content).unwrap();
    }
    let old = start_over(&dir.0, 7).unwrap().unwrap();
    assert_eq!(fs::read_to_string(old.join("emergency_power.rs")).unwrap(), "a");
    assert!(!dir.0.join(PROGRESS_FILE).exists() && dir.0.join("eigenes.txt").exists());
    // At the same time once more: a second folder.
    fs::write(dir.0.join("emergency_power.rs"), "c").unwrap();
    let second_one = start_over(&dir.0, 7).unwrap().unwrap();
    assert_ne!(old, second_one);
    assert_eq!(fs::read_to_string(old.join("emergency_power.rs")).unwrap(), "a");
}

#[test]
fn unsaved_text_comes_back_and_saving_removes_the_backup() {
    let dir = Folder::new("sicherung");
    let file = dir.0.join("emergency_power.rs");
    let backup_path = dir.0.join("emergency_power.rs.sicherung");
    fs::write(&file, "fn a() {}\n").unwrap();
    let open_file = || Document::with_template(&file, NOT.chapter().template);
    let mut t = open_file();
    t.editor.type_text("// neu");
    t.back_up();
    assert!(backup_path.exists());
    let text = t.editor.text();
    drop(t);

    let mut t = open_file();
    assert!(t.is_unsaved() && !t.has_conflict());
    assert_eq!(t.editor.text(), text);
    assert_eq!(fs::read_to_string(&file).unwrap(), "fn a() {}\n");
    t.save().unwrap();
    assert!(!backup_path.exists() && !t.is_unsaved());
    assert_eq!(fs::read_to_string(&file).unwrap(), text);
}

#[test]
fn a_backup_never_silently_beats_a_file_changed_outside() {
    let dir = Folder::new("konflikt");
    let file = dir.0.join("emergency_power.rs");
    fs::write(&file, "alt\n").unwrap();
    let open_file = || Document::with_template(&file, NOT.chapter().template);
    let mut t = open_file();
    t.editor.type_text("meins ");
    t.back_up();
    drop(t);
    fs::write(&file, "außen\n").unwrap();

    let mut t = open_file();
    assert!(t.has_conflict() && t.is_unsaved());
    assert!(t.editor.text().contains("meins"));
    assert!(t.save().is_err());
    assert_eq!(fs::read_to_string(&file).unwrap(), "außen\n");
    // The question is still there at the next start.
    t.back_up();
    drop(t);
    let mut t = open_file();
    assert!(t.has_conflict());
    t.take_external();
    assert_eq!(t.editor.text(), "außen\n");
    t.back_up();
    assert!(!dir.0.join("emergency_power.rs.sicherung").exists());

    // A broken backup does no harm.
    fs::write(dir.0.join("emergency_power.rs.sicherung"), "{").unwrap();
    let t = open_file();
    assert!(!t.is_unsaved() && !t.has_conflict());
}
