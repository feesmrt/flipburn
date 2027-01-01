//! The English version: complete, without German leftovers, and switching in the
//! middle of the game.

mod common;

use bord::{
    Abort, BoardComputer, Context, Conversation, Document, PROGRESS_FILE, Progress, Readout,
    RunState, Session, System, TEMPLATE, Topic, answer, compile_for, migrate, saves, trick,
};
use common::{
    COMPASS_FIX, SENSOR_FIX, WORTH_FIX, german_leftover, load, solar_task, solution, with_body_of,
};
use lang::{Lang, Text};
use std::{
    fs,
    path::PathBuf,
    time::{Duration, Instant},
};

const EN: Lang = Lang::English;
const DE: Lang = Lang::German;

struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let path =
            std::env::temp_dir().join(format!("flipburn-english-{name}-{}", std::process::id()));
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

/// Every fixed text of the tables.
fn all_texts() -> Vec<Text> {
    let mut texts = vec![TEMPLATE];
    for system in System::ALL {
        let c = system.chapter();
        texts.extend([c.name, c.template, c.intro, c.outro, c.done_text]);
        for (n, task) in c.tasks.iter().enumerate() {
            texts.extend([task.title, task.instruction, task.approach_hint]);
            texts.extend(task.tips);
            let k = trick(system, n).unwrap();
            texts.extend([k.title, k.text]);
        }
    }
    for topic in Topic::ALL {
        let e = topic.entry();
        texts.extend([e.title, e.text, e.example]);
    }
    texts
}

/// What may be the same in both languages: technical terms and pure code.
const SAME: &[&str] = &[
    "Scanner",
    "Variable (let)",
    "else if",
    "charge / consumption",
    "hours < 2.0",
    "if left == right { 0.0 } else if left { 1.0 } else { -1.0 }",
    "-turn_rate",
    "if lever < 0.0 { 0.0 } else if lever > 1.0 { 1.0 } else { lever }",
    "let force = s.angle * 0.1 - s.turn_rate * 0.5;\nforce",
];

#[test]
fn every_text_is_translated() {
    for text in all_texts() {
        // Examples without comment and string are pure code.
        let code_only = text.de.starts_with("fn ") || text.de.starts_with("struct ");
        if text.de == text.en {
            assert!(SAME.contains(&text.de) || code_only, "nicht übersetzt: {}", text.de);
        }
    }
}

#[test]
fn english_texts_have_no_german_left() {
    for text in all_texts() {
        assert_eq!(german_leftover(text.en), None, "{}", text.en);
        let ok = |c: char| c.is_ascii() || c == '°';
        assert!(text.en.chars().all(ok), "{}", text.en);
    }
}

fn without_comments(source: &str) -> Vec<String> {
    source.lines().map(|l| l.split("//").next().unwrap_or("").trim_end().to_string()).collect()
}

/// Same code, same number of lines: the cursor stays where it is when swapped.
#[test]
fn templates_differ_only_in_their_comments() {
    for system in System::ALL {
        let t = system.chapter().template;
        assert_eq!(without_comments(t.de), without_comments(t.en), "{:?}", system);
        for line in t.en.lines() {
            assert!(line.chars().count() <= 70, "{line}");
        }
    }
}

#[test]
fn examples_and_tips_share_their_code() {
    for system in System::ALL {
        for task in system.chapter().tasks {
            let tip = task.tips[2];
            let de = tip.de.split_once("durch: ").map_or(tip.de, |(_, c)| c);
            let en = tip.en.split_once("with: ").map_or(tip.en, |(_, c)| c);
            assert_eq!(de, en);
        }
    }
}

/// Everything the session writes on the board, in both views.
fn board(s: &Session, system: System, status: Option<&RunState>, out: &mut Vec<String>) {
    for terminal in [false, true] {
        for has_program in [false, true] {
            for values in [None, Some((-170.0, 0.5))] {
                let a =
                    Readout { system, status, has_program, values, terminal, ..Readout::default() };
                let sheet = s.sheet(&a, 900.0, f64::INFINITY, 12.0, 1.0);
                out.extend(sheet.lines.into_iter().map(|l| l.text));
            }
        }
    }
    out.extend(s.message().map(String::from));
    out.push(bord::status_word(status).0.into());
}

const QUESTIONS: &[&str] = &[
    "",
    "What do I need?",
    "just give me the code",
    "can this be shorter",
    "what am I doing wrong",
    "why doesn't it work",
    "how do I save",
    "where do I write it",
    "what is &",
    "do I need a loop",
    "what is rust",
    "hello",
    "qwertz uiop",
];

fn talk(g: &mut Conversation, s: &mut Session, k: &Context) {
    g.ask_what_is_needed(k);
    for question in QUESTIONS {
        g.ask(question, k);
    }
    g.explain_problem(k);
    for _ in 0..4 {
        g.tip(s, k.system);
        g.trick(s, k);
    }
}

fn check_lines(lines: &[String]) {
    let wrong: Vec<&String> = lines
        .iter()
        .filter(|l| {
            german_leftover(l).is_some() || !l.chars().all(|c| c.is_ascii() || "°×·".contains(c))
        })
        .collect();
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// The bodies with which one task after the other succeeds, each with a wrong
/// one before.
fn steps(system: System) -> Vec<(&'static str, &'static str)> {
    let names = match system {
        System::EmergencyPower => ["main_switch", "time_left", "warning"],
        System::ManualControl => ["turn", "hold", "throttle"],
        System::Attitude => ["align", "shortest_way", "align"],
        System::Engine => ["thrust", "mean", "thrust"],
        System::Scanner => ["count", "nearby", "nearest"],
        System::Defence => ["on_course", "most_urgent", "aim"],
        System::Solar => ["may_open", "power", "steer"],
        System::Tractor => ["choose", "pull", "worth_it"],
    };
    let right = |n| match (system, n) {
        (System::Attitude, 1) => COMPASS_FIX,
        (System::Engine, 1) => SENSOR_FIX,
        (System::Tractor, 2) => WORTH_FIX,
        _ => solution(system, n),
    };
    (0..3).map(|n| (names[n], right(n))).collect()
}

/// A complete run: every line that session and conversation deliver.
#[test]
fn a_whole_playthrough_in_english_has_no_german() {
    lang::with(EN, || {
        let mut lines = Vec::new();
        let mut s = Session::with_progress(Progress::default());
        let mut g = Conversation::default();
        for system in System::ALL {
            let mut source = system.chapter().template.get().to_string();
            for (n, (name, body)) in steps(system).into_iter().enumerate() {
                let k = Context { system, task: s.open_task(system), problem: None };
                board(&s, system, Some(&RunState::Compiled), &mut lines);
                talk(&mut g, &mut s, &k);
                board(&s, system, Some(&RunState::Running), &mut lines);
                // First the unchanged template, then the solution.
                s.load_program(load(system, &source));
                board(&s, system, Some(&RunState::Running), &mut lines);
                source = match system {
                    System::Solar => solar_task(&source, n, body),
                    _ => with_body_of(&source, name, body),
                };
                s.load_program(load(system, &source));
                board(&s, system, Some(&RunState::Running), &mut lines);
                // What only succeeds in flight.
                match (system, n) {
                    (System::Attitude, 0) => s.record_attitude(1.0, 30.0, 2.0, true),
                    (System::Attitude, 2) => {
                        for i in 0..100 {
                            let angle = if i == 0 { 30.0 } else { 0.0 };
                            s.record_attitude(2.0 + f64::from(i) * 0.1, angle, 0.0, true);
                        }
                    }
                    (System::ManualControl, 1) => {
                        s.record_rotation(1.0, 3.0, true, true);
                        for i in 0..40 {
                            s.record_rotation(1.1 + f64::from(i) * 0.1, 0.0, true, false);
                        }
                    }
                    _ => {}
                }
                if system == System::Defence && n == 2 {
                    practices(&mut s, &mut lines);
                }
                if system == System::Tractor && n == 1 {
                    trials(&mut s, &mut lines);
                }
                if system == System::Solar && n == 2 {
                    exercises(&mut s, &mut lines);
                }
                if system == System::Engine && n != 1 {
                    engine_flight(&mut s, &source, &mut lines);
                }
                if system == System::Scanner {
                    let objects = ["Earth", "Moon"].iter().zip([0.04, 0.35]);
                    s.set_objects(
                        objects
                            .map(|(&name, distance)| bord::Object { name: name.into(), distance })
                            .collect(),
                    );
                    board(&s, system, Some(&RunState::Running), &mut lines);
                }
                assert!(s.is_solved(system, n), "{system:?} {n}");
                for (solved, number) in s.take_solved() {
                    g.announce_solved(solved, number);
                }
                board(&s, system, Some(&RunState::Running), &mut lines);
                while s.message().is_some() {
                    lines.extend(s.message().map(String::from));
                    s.dismiss_message();
                }
                s.tick(10.0);
            }
            board(&s, system, None, &mut lines);
            let k = Context { system, task: None, problem: None };
            talk(&mut g, &mut s, &k);
            for topic in Topic::ALL {
                g.explain(topic, &k);
                lines.extend(g.lines(system, 60).into_iter().map(|l| l.text));
            }
            lines.extend(g.suggestions(system).iter().map(|t| t.entry().title.to_string()));
        }
        let missing = RunState::MissingTool(bord::Missing::Rustc, "install".into());
        board(&s, System::Engine, Some(&missing), &mut lines);
        for seconds in [0, 100, 4000, 90_000, 900_000] {
            lines.push(saves::age(0, seconds));
        }
        check_lines(&lines);
    });
}

/// A trial of the beam running, one failed for every reason and one passed.
fn trials(s: &mut Session, lines: &mut Vec<String>) {
    use mission::mining::{TrialFlaw, TrialReport};
    let system = System::Tractor;
    s.set_trial(true);
    board(s, system, Some(&RunState::Running), lines);
    for flaw in [TrialFlaw::NeverPulled, TrialFlaw::TooFast, TrialFlaw::Missed] {
        s.record_trial(TrialReport {
            loaded: 2,
            wanted: 6,
            bounced: 1,
            passed: false,
            flaw: Some(flaw),
        });
        board(s, system, Some(&RunState::Running), lines);
    }
    s.record_trial(TrialReport { loaded: 6, wanted: 6, bounced: 0, passed: true, flaw: None });
}

/// An exercise in every phase, one failed for every reason and one passed.
fn exercises(s: &mut Session, lines: &mut Vec<String>) {
    use mission::array_control::{Flaw, Phase, Report};
    let system = System::Solar;
    for phase in [Phase::Start, Phase::Roll, Phase::Shadow, Phase::Burn] {
        s.set_exercise(Some((phase, 40)));
        board(s, system, Some(&RunState::Running), lines);
    }
    s.set_exercise(None);
    for flaw in [Flaw::NotOpen, Flaw::OpenInBurn, Flaw::NotTurned, Flaw::Away, Flaw::Lagging] {
        s.record_exercise(Report { percent: 40, passed: false, flaw: Some(flaw) });
        board(s, system, Some(&RunState::Running), lines);
    }
    s.record_exercise(Report { percent: 99, passed: true, flaw: None });
}

/// A practice running, one failed for every reason and one passed.
fn practices(s: &mut Session, lines: &mut Vec<String>) {
    use mission::defence::{DrillReport, Flaw};
    let system = System::Defence;
    s.set_drill(Some((9, 100)));
    board(s, system, Some(&RunState::Running), lines);
    for flaw in [
        Flaw::NoTarget,
        Flaw::Passing,
        Flaw::Order,
        Flaw::NoLead,
        Flaw::BadLead,
        Flaw::NoFire,
        Flaw::Hits,
    ] {
        s.record_drill(DrillReport { hull: 40, hits: 5, passed: false, flaw: Some(flaw) });
        board(s, system, Some(&RunState::Running), lines);
    }
    s.record_drill(DrillReport { hull: 94, hits: 1, passed: true, flaw: None });
}

/// A run with too much thrust and, with the program from `source`, a good one.
fn engine_flight(s: &mut Session, source: &str, lines: &mut Vec<String>) {
    use mission::{Flight, FlightConfig, Systems, Voyage, burn};
    let everything = Systems {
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
    let hot = with_body_of(source, "thrust", "1.0");
    let weak = with_body_of(source, "thrust", "if e.speed < 2.0 { 0.2 } else { 0.0 }");
    let long = s.long_goal();
    for code in [hot, weak, source.to_string()] {
        let date = sim::time::from_date(2035, 9, 10);
        let config = FlightConfig {
            date,
            g: 0.3,
            destination: mission::Destination::usual(sim::Body::Mars),
        };
        let mut v = Voyage::new(Flight::new(config).unwrap());
        v.start_outage();
        v.set_systems(Some(everything));
        let program = load(System::Engine, &code);
        s.load_program(program.clone());
        v.set_engine_program(Some(program as std::sync::Arc<dyn burn::Program>), long);
        v.ignite();
        let end = v.clock().elapsed() + 600.0;
        while v.clock().elapsed() < end && v.engine().burning().is_some() {
            v.advance(0.5);
            for run in v.take_burns() {
                s.burn_ended(&run);
            }
            s.set_burn(v.engine().burning(), v.engine().temperature());
            board(s, System::Engine, Some(&RunState::Running), lines);
        }
        board(s, System::Engine, Some(&RunState::Running), lines);
        s.new_attempt();
    }
}

/// A table of English questions as beginners type them.
#[test]
fn english_questions_find_their_topic() {
    use Topic::*;
    let table = [
        ("What is a function?", Function),
        ("what's a function", Function),
        ("whats a funtion", Function),
        ("what does the arrow mean", Function),
        ("what does -> mean", Function),
        ("what are parameters", Function),
        ("how do I return a value", ReturnValue),
        ("how do I give back the result", ReturnValue),
        ("what is a return value", ReturnValue),
        ("what is the last line for", ReturnValue),
        ("when do I need a semicolon", Semicolon),
        ("what is the ; for", Semicolon),
        ("semicollon", Semicolon),
        ("what are semicolons", Semicolon),
        ("what is a decimal number", Float),
        ("what is f64", Float),
        ("do I need a decimal point", Float),
        ("how do I write a number with a point", Float),
        ("what is a whole number", Float),
        ("what is true and false", Bool),
        ("what is a bool", Bool),
        ("whats a boolean", Bool),
        ("how do I divide two numbers", Arithmetic),
        ("how do I add two numbers", Arithmetic),
        ("how can I multiply", Arithmetic),
        ("how do I do math", Arithmetic),
        ("what does the sign mean", Sign),
        ("how do I flip the direction", Sign),
        ("what is a negative number", Sign),
        ("what is a variable", Variable),
        ("what's a variabel", Variable),
        ("what are variables", Variable),
        ("what does let do", Variable),
        ("how do I save a value", Variable),
        ("how do I remember a result", Variable),
        ("what is mut", Mut),
        ("how do I change a value", Mut),
        ("how do I compare two numbers", Comparison),
        ("what does == mean", Comparison),
        ("how do I check if something is greater than 3", Comparison),
        ("what is less than", Comparison),
        ("how does if else work", IfElse),
        ("how do I write a condition", IfElse),
        ("how do I use if", IfElse),
        ("what is else if", ElseIf),
        ("what is elif in rust", ElseIf),
        ("I have three cases", ElseIf),
        ("what is &&", AndOr),
        ("how do I check two conditions", AndOr),
        ("what is and or", AndOr),
        ("what is s.angle", Fields),
        ("what is the turn rate", Fields),
        ("how do I read a sensor", Fields),
        ("can I write my own function", OwnFunction),
        ("how do I make a helper function", OwnFunction),
        ("which brackets do I need", Brackets),
        ("what are curly braces", Brackets),
        ("what are parentheses", Brackets),
        ("how can I print something", Report),
        ("how do I show a message", Report),
        ("what is a comment", Comment),
        ("what is //", Comment),
        ("what is a list", List),
        ("what are square brackets", List),
        ("what is a for loop", Loops),
        ("how do I go through all items with for in", Loops),
        ("what is an option", Optional),
        ("what does none mean", Optional),
        ("how do I find the bug", Debugging),
        ("how does debugging work", Debugging),
    ];
    assert!(table.len() >= 60);
    lang::with(EN, || {
        let k = Context { system: System::Scanner, task: Some(2), problem: None };
        let mut wrong = Vec::new();
        for (question, topic) in table {
            let a = answer(question, &k);
            let first = match &a.paragraphs[0] {
                bord::Paragraph::Text(t) | bord::Paragraph::Code(t) => t.clone(),
            };
            if first != topic.entry().title.en {
                wrong.push(format!("{question}: {first} statt {}", topic.entry().title.en));
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    });
}

/// Questions that do not lead into the lexicon.
#[test]
fn english_questions_about_everything_else() {
    lang::with(EN, || {
        let k = Context { system: System::Attitude, task: Some(1), problem: None };
        for (question, part) in [
            ("How do I save?", "Cmd+S"),
            ("how can i save my code", "Cmd+S"),
            ("how do I run it", "Cmd+S"),
            ("where do I write it", "between { and }"),
            ("where should I put the code", "between { and }"),
            ("what is s", "readings the ship gives you"),
            ("what does the & mean", "may look at them"),
            ("do I need a loop", "again and again"),
            ("what is rust", "programming language"),
            ("just give me the code", "will not give away"),
            ("whats the solution", "will not give away"),
            ("what should I write", "will not give away"),
            ("can this be shorter", "Neat trick"),
            ("is there a neater way", "Neat trick"),
            ("why doesn't it work", "do not see an error"),
            ("why doesnt it work", "do not see an error"),
            ("it is not working", "do not see an error"),
            ("what am I doing wrong", "do not see an error"),
            ("What do I need?", "you need"),
            ("help", "you need"),
            ("I'm stuck", "you need"),
            ("how do I start", "you need"),
            ("i dont understand", "you need"),
            ("what should I do now", "you need"),
            ("no idea", "you need"),
            ("what do I have to do for this task", "you need"),
            ("how do I make the warning", "you need"),
            ("can you explain that", "you need"),
            ("how do I test my program", "Cmd+S"),
            ("hi", "on board"),
            ("thank you", "on board"),
            ("", "Ask me something"),
            ("qwertz uiop", "I do not know that"),
        ] {
            let text = format!("{:?}", answer(question, &k).paragraphs);
            assert!(text.contains(part), "{question}: {text}");
        }
    });
}

fn source_with(body: &str) -> String {
    with_body_of(System::EmergencyPower.chapter().template.get(), "warning", body)
}

/// Message, board and finding follow the switch.
#[test]
fn switching_translates_what_the_session_holds() {
    let system = System::EmergencyPower;
    let mut s = Session::with_progress(Progress::default());
    let mut source = system.chapter().template.de.to_string();
    source = with_body_of(&source, "main_switch", "true");
    source = with_body_of(&source, "time_left", "charge * consumption");
    s.load_program(load(system, &source));
    let lines = |s: &Session| {
        let mut out = Vec::new();
        board(s, system, Some(&RunState::Running), &mut out);
        out.join("\n")
    };
    for (lang, finding, message) in [
        (DE, "sollte 4.0 liefern", system.chapter().intro.de),
        (EN, "should return 4.0", system.chapter().intro.en),
        (DE, "sollte 4.0 liefern", system.chapter().intro.de),
    ] {
        lang::with(lang, || {
            let text = lines(&s).replace('\n', " ");
            assert!(text.contains(finding), "{text}");
            assert_eq!(s.message(), Some(message));
        });
    }
}

fn wait(computer: &mut BoardComputer, done: impl Fn(&RunState) -> bool) -> RunState {
    let end = Instant::now() + Duration::from_secs(60);
    loop {
        computer.poll();
        let status = computer.status();
        if done(&status) {
            return status;
        }
        assert!(Instant::now() < end, "{status:?}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn switching_explains_the_error_again_and_keeps_the_running_program() {
    let system = System::EmergencyPower;
    let dir = Folder::new("computer");
    let mut computer = BoardComputer::for_system(system, &dir.0).unwrap();
    wait(&mut computer, |s| *s == RunState::Running);
    let generation = computer.generation();
    let broken = source_with("hours < 2,0");
    fs::write(computer.file(), &broken).unwrap();
    computer.source_saved(&broken);
    let problem = |s: &RunState| matches!(s, RunState::Problem(_));
    let RunState::Problem(german) = wait(&mut computer, problem) else { unreachable!() };
    assert_eq!(german.title, "Komma statt Punkt");
    lang::with(EN, || {
        computer.language_changed();
        let RunState::Problem(english) = computer.status() else { panic!() };
        assert_eq!(english.title, "Comma instead of point");
        assert_eq!((english.line, &english.original), (german.line, &german.original));
        // The change is reported exactly once.
        assert!(computer.poll());
        assert!(!computer.poll());
    });
    // Without the call, `poll` catches up and reports the change.
    assert!(computer.poll());
    let RunState::Problem(again) = computer.status() else { panic!() };
    assert_eq!(again, german);
    assert_eq!(computer.generation(), generation);
    assert!(computer.program().is_some_and(|p| p.main_switch() == Some(false)));
}

#[test]
fn switching_explains_a_crash_again() {
    let program = load(System::EmergencyPower, &source_with("panic!(\"nein\")"));
    assert_eq!(program.warning(1.0), None);
    assert_eq!(program.problem().unwrap().title, "Programm abgebrochen (panic)");
    lang::with(EN, || assert_eq!(program.problem().unwrap().title, "Program stopped (panic)"));
}

#[test]
fn switching_swaps_only_an_untouched_template() {
    let system = System::EmergencyPower;
    let template = system.chapter().template;
    let dir = Folder::new("document");
    let file = dir.0.join(system.chapter().file);
    let read = || fs::read_to_string(&file).unwrap();
    fs::write(&file, template.de.replace('\n', "\r\n")).unwrap();
    let mut document = Document::with_template(&file, template);
    lang::with(EN, || {
        assert_eq!(document.follow_language(), Ok(true));
        assert_eq!(read(), template.en);
        assert_eq!(document.editor.text(), template.en);
        assert!(!document.is_unsaved());
        assert_eq!(document.follow_language(), Ok(false));
    });
    assert_eq!(document.follow_language(), Ok(true));
    assert_eq!(read(), template.de);
    // One changed character: untouched.
    let own = template.de.replace("false", "true");
    fs::write(&file, &own).unwrap();
    lang::with(EN, || assert_eq!(document.follow_language(), Ok(false)));
    assert_eq!(read(), own);
    // Unsaved text: untouched.
    fs::write(&file, template.de).unwrap();
    document.sync();
    document.editor.type_text("x");
    lang::with(EN, || assert_eq!(document.follow_language(), Ok(false)));
    assert_eq!(read(), template.de);
    // Conflict: untouched.
    fs::write(&file, &own).unwrap();
    lang::with(EN, || assert_eq!(document.follow_language(), Ok(false)));
    assert!(document.has_conflict());
}

#[test]
fn opening_and_creating_use_the_current_language() {
    let system = System::ManualControl;
    let template = system.chapter().template;
    let dir = Folder::new("open");
    let file = dir.0.join(system.chapter().file);
    lang::with(EN, || {
        BoardComputer::for_system(system, &dir.0).unwrap();
        assert_eq!(fs::read_to_string(&file).unwrap(), template.en);
    });
    let mut document = Document::with_template(&file, template);
    assert_eq!(fs::read_to_string(&file).unwrap(), template.de);
    lang::with(EN, || {
        document.reset_to_template();
        assert_eq!(document.editor.text(), template.en);
    });
}

#[cfg(unix)]
#[test]
fn a_failed_swap_changes_nothing() {
    use std::os::unix::fs::PermissionsExt;
    let system = System::EmergencyPower;
    let template = system.chapter().template;
    let dir = Folder::new("locked");
    let file = dir.0.join(system.chapter().file);
    fs::write(&file, template.de).unwrap();
    let mut document = Document::with_template(&file, template);
    let lock = |mode| fs::set_permissions(&dir.0, fs::Permissions::from_mode(mode)).unwrap();
    lock(0o500);
    lang::with(EN, || {
        let error = document.follow_language().unwrap_err();
        assert!(error.starts_with("Saving failed"), "{error}");
    });
    lock(0o700);
    assert_eq!(fs::read_to_string(&file).unwrap(), template.de);
    assert_eq!(document.editor.text(), template.de);
    assert!(!document.is_unsaved());
}

#[test]
fn both_templates_count_as_untouched() {
    for lang in Lang::ALL {
        let programs = System::ALL
            .into_iter()
            .map(|system| saves::ProgramText {
                system,
                file: Some(system.chapter().template.pick(lang).into()),
                unsaved: None,
            })
            .collect();
        let learning = saves::Learning {
            progress: Progress::default(),
            charge: 1.0,
            active: System::EmergencyPower,
            programs,
        };
        for current in Lang::ALL {
            lang::with(current, || assert!(saves::is_untouched(&learning)));
        }
    }
}

#[test]
fn migration_speaks_the_current_language() {
    let dir = Folder::new("migration");
    let old = include_str!("legacy/triebwerk.rs");
    fs::write(dir.0.join("triebwerk.rs"), old).unwrap();
    fs::write(dir.0.join(PROGRESS_FILE), r#"{"triebwerk":[true,true,false]}"#).unwrap();
    lang::with(EN, || {
        let mut progress = bord::load_progress(&dir.0);
        let notices = migrate(&dir.0, &mut progress);
        check_lines(&notices);
        assert!(notices.iter().any(|n| n.contains("task 2 is open")), "{notices:?}");
        let new = fs::read_to_string(dir.0.join("engine.rs")).unwrap();
        assert!(new.contains("mean is another word for average."), "{new}");
    });
}

#[test]
fn english_errors_have_no_german() {
    lang::with(EN, || {
        let mut lines = Vec::new();
        for body in ["hours < 2,0", "hours < 2.0;", "", "1", "drehrat", "if hours < 2.0 { true }"] {
            let Err(Abort::Problem(f)) = compile_for(System::EmergencyPower, &source_with(body))
            else {
                panic!("{body}")
            };
            lines.extend([f.title, f.explanation]);
        }
        let Err(Abort::Problem(f)) = compile_for(System::EmergencyPower, &source_with("1,000.0"))
        else {
            panic!()
        };
        assert_eq!(f.title, "No commas in numbers", "{f:?}");
        lines.extend([f.title, f.explanation]);
        check_lines(&lines);
    });
}
