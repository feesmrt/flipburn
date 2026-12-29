//! Kapitel 5 mit echtem `rustc`: Listen an das Programm, feste Testlisten,
//! Verweise auf Fremdes und die Tafel am echten Himmel.

mod common;

use bord::{Object, Progress, Readout, RunState, Session, System};
use common::{load, solution, with_body_of};

const SCAN: System = System::Scanner;
const NAMES: [&str; 3] = ["count", "nearby", "nearest"];

fn o(name: &str, distance: f64) -> Object {
    Object { name: name.into(), distance }
}

/// Die Vorlage, die ersten `n` Aufgaben gelöst.
fn solved(n: usize) -> String {
    let mut source = SCAN.chapter().template.get().to_string();
    for (i, name) in NAMES.iter().enumerate().take(n) {
        source = with_body_of(&source, name, solution(SCAN, i));
    }
    source
}

/// Die Kapitel davor sind geschafft, dazu die ersten `n` Aufgaben.
fn session(n: usize) -> Session {
    let mut progress: Progress = [[true; 3]; System::COUNT];
    progress[SCAN.number()] = [n > 0, n > 1, n > 2];
    Session::with_progress(progress)
}

fn board(s: &Session) -> String {
    let a = Readout {
        system: SCAN,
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

#[test]
fn the_scanner_is_chapter_five_and_the_template_solves_nothing() {
    assert_eq!((System::COUNT, SCAN.number()), (5, 4));
    let mut s = session(0);
    s.load_program(load(SCAN, SCAN.chapter().template.get()));
    assert_eq!(s.open_task(SCAN), Some(0));
    let text = board(&s);
    assert!(
        text.contains(
            "Bei Erde 0.04, Mond 0.35, Mars 78.0 sollte count 3 liefern, dein \
                       Programm liefert 0."
        ),
        "{text}"
    );
}

#[test]
fn every_task_is_solved_by_its_last_hint_one_after_another() {
    let mut s = session(0);
    for n in 1..=3 {
        s.load_program(load(SCAN, &solved(n)));
        assert_eq!(s.open_task(SCAN), (n < 3).then_some(n), "{}", board(&s));
    }
    assert_eq!(s.take_solved(), [(SCAN, 0), (SCAN, 1), (SCAN, 2)]);
    assert_eq!(s.message(), Some(SCAN.chapter().outro.get()));
    s.dismiss_message();
    assert_eq!(s.message(), None);
}

#[test]
fn wrong_answers_name_the_list() {
    let wrong = [
        (0, "2", "Bei Erde 0.04, Mond 0.35, Mars 78.0 sollte count 3 liefern"),
        (0, "3", "Bei Mond 0.35 sollte count 1 liefern, dein Programm liefert 3."),
        (
            1,
            "objects.len()",
            "Bei Erde 0.04, Mond 0.35, Mars 78.0 sollte nearby 2 liefern, dein Programm liefert 3.",
        ),
        // Genau 1.0 ist nicht unter 1.0.
        (
            1,
            "objects.iter().filter(|o| o.distance <= 1.0).count()",
            "Sonde 1.0 sollte nearby 0 liefern, dein Programm liefert 1.",
        ),
        (
            2,
            "None",
            "Bei Erde 0.04, Mond 0.35, Mars 78.0 sollte nearest Erde liefern, dein Programm \
             liefert None.",
        ),
        (2, "objects.first()", "sollte nearest Erde liefern, dein Programm liefert Mars."),
    ];
    for (n, body, message) in wrong {
        let mut s = session(n);
        s.load_program(load(SCAN, &with_body_of(&solved(n), NAMES[n], body)));
        let text = board(&s);
        assert!(s.open_task(SCAN) == Some(n) && text.contains(message), "{body}: {text}");
    }
}

#[test]
fn returning_at_the_first_hit_is_explained() {
    for (n, body) in [
        (1, "for object in objects {\n if object.distance < 1.0 {\n return 1;\n }\n }\n 0"),
        (2, "for object in objects {\n return Some(object);\n }\n None"),
    ] {
        let mut s = session(n);
        s.load_program(load(SCAN, &with_body_of(&solved(n), NAMES[n], body)));
        let text = board(&s);
        assert!(text.contains("return beendet die Funktion sofort"), "{body}: {text}");
    }
    // Richtig gerechnet oder ohne Schleife: kein Hinweis.
    let mut s = session(1);
    s.load_program(load(SCAN, &with_body_of(&solved(1), "nearby", "return 0;")));
    assert!(!board(&s).contains("return beendet"));
}

#[test]
fn a_reference_to_something_else_never_crashes() {
    let foreign = "Some(Box::leak(Box::new(Object { name: String::new(), distance: 0.0 })))";
    let mut s = session(2);
    s.load_program(load(SCAN, &with_body_of(&solved(2), "nearest", foreign)));
    let text = board(&s);
    assert!(text.contains("liefert etwas, das nicht in der Liste steht."), "{text}");
}

#[test]
fn an_index_behind_a_short_list_names_the_panic() {
    let p =
        load(SCAN, &with_body_of(SCAN.chapter().template.get(), "nearby", "objects[1].name.len()"));
    assert_eq!(p.nearby(&[o("Mond", 0.35)]), None);
    let f = p.problem().unwrap();
    assert!(f.explanation.contains("hinter das Ende einer Liste") && f.line.is_some(), "{f:#?}");
}

#[test]
fn lists_arrive_as_they_are_and_answers_are_never_mixed_up() {
    let source = with_body_of(
        &solved(3),
        "count",
        "for o in objects {\n report!(\"{}={}\", o.name, o.distance);\n }\n objects.len()",
    );
    let p = load(SCAN, &source);
    let one = [o("Äöü ß", 2.5)];
    assert_eq!(p.count(&one), Some(1));
    assert_eq!(p.message().as_deref(), Some("Äöü ß=2.5"));
    // Gleich lang, anderer Inhalt: nicht aus dem Cache.
    let a = [o("A", 5.0), o("B", 0.5)];
    let b = [o("A", 0.5), o("B", 5.0)];
    for _ in 0..3 {
        assert_eq!(p.nearest(&a), Some(Some(1)));
        assert_eq!(p.nearest(&b), Some(Some(0)));
        assert_eq!(p.nearest(&[]), Some(None));
        assert_eq!((p.nearby(&a), p.count(&[])), (Some(1), Some(0)));
    }
    // Zu lange Listen und Namen werden gekürzt.
    let many: Vec<Object> = (0..1000).map(|i| o(&"ü".repeat(100), f64::from(i))).collect();
    assert_eq!(p.count(&many), Some(bord::MAX_OBJECTS));
    assert_eq!(p.message().unwrap().split('=').next(), Some("ü".repeat(16).as_str()));
    assert_eq!(p.nearest(&many), Some(Some(0)));
    for i in 0..300 {
        assert_eq!(p.nearby(&[o("x", f64::from(i % 3))]), Some(usize::from(i % 3 == 0)));
    }
    assert_eq!(p.problem(), None);
}

#[test]
fn the_board_shows_the_sky_and_then_the_answers() {
    let sky = vec![o("Sonne", 149.6), o("Erde", 0.0004), o("Mond", 0.3781)];
    let mut s = session(0);
    s.set_objects(sky.clone());
    let text = board(&s);
    assert!(text.contains("Sonne 149.6") && text.contains("Erde 0.0004"), "{text}");
    assert!(!text.contains("count:"), "{text}");
    s.load_program(load(SCAN, &solved(1)));
    let text = board(&s);
    assert!(text.contains("count: 3") && !text.contains("nearby:"), "{text}");
    s.load_program(load(SCAN, &solved(3)));
    let text = board(&s);
    assert!(text.contains("nearby: 2") && text.contains("nearest: Erde"), "{text}");
    s.set_objects(vec![o("Mars", 3.0)]);
    let text = board(&s);
    assert!(text.contains("count: 1") && text.contains("nearest: Mars"), "{text}");
}

#[test]
fn both_versions_of_each_trick_solve_the_task() {
    for (n, name) in NAMES.iter().enumerate() {
        let k = bord::trick(SCAN, n).unwrap();
        for body in [k.before_code, k.after_code] {
            let mut s = session(n);
            s.load_program(load(SCAN, &with_body_of(&solved(n), name, body)));
            assert!(s.is_solved(SCAN, n), "{body}: {}", board(&s));
        }
    }
}

#[test]
fn the_texts_fit() {
    let ok = |c: char| c.is_ascii() || "äöüÄÖÜß°×·„“".contains(c);
    for system in System::ALL {
        let k = system.chapter();
        let mut all_texts = vec![k.intro, k.outro, k.done_text, k.template];
        for a in k.tasks {
            all_texts.extend([a.title, a.instruction, a.approach_hint].into_iter().chain(a.tips));
        }
        for text in all_texts {
            for lang in lang::Lang::ALL {
                let text = text.pick(lang);
                assert!(text.chars().all(|c| ok(c) || c == '\n'), "{text}");
            }
        }
    }
    for lang in lang::Lang::ALL {
        for line in SCAN.chapter().template.pick(lang).lines() {
            assert!(line.chars().count() <= 58, "{line}");
        }
    }
}
