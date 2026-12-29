//! Die Tafel: Alles passt hinein, und das Richtige steht darauf.

mod common;

use bord::{
    ATTITUDE, Missing, Problem, Readout, RunState, Session, Sheet, System, Tone, open_command,
    status_word,
};
use mission::layout::Layout;
use std::path::Path;

/// Wie in `game`: Innenrand, Titelzeile und Knöpfe gehen von der Tafel ab.
fn area_of(window: [f64; 2]) -> (f64, f64, f64, f64) {
    let l = Layout::new(window);
    let [w, h] = l.board().size;
    let s = l.scale;
    (w - 20.0 * s, h - bord::MARGIN * s, l.font(12.5), s)
}

fn sheet(session: &Session, a: &Readout, window: [f64; 2]) -> Sheet {
    let (w, h, font_px, s) = area_of(window);
    session.sheet(a, w, h, font_px, s)
}

fn text(sheet: &Sheet) -> String {
    sheet.lines.iter().map(|z| z.text.as_str()).collect::<Vec<_>>().join("\n")
}

/// Aufgaben 1 und 2 geschafft.
fn third() -> Session {
    let mut progress = bord::Progress::default();
    progress[System::Attitude.number()] = [true, true, false];
    let mut s = Session::with_progress(progress);
    assert!(s.attitude_solved(1) && !s.attitude_solved(2));
    s.record_attitude(0.0, 40.0, 2.0, true);
    s.tick(10.0);
    for _ in 0..5 {
        s.reveal_tip(System::Attitude);
    }
    assert_eq!(s.next_tip(System::Attitude), None);
    s
}

fn problem() -> Problem {
    Problem {
        title: "Ganze Zahl statt Kommazahl".into(),
        line: Some(27),
        source: Some(
            "    if s.angle > 0.0 { 1 } else { -1.0 } // eine ziemlich lange Zeile".into(),
        ),
        explanation: "Rust unterscheidet ganze Zahlen (1) und Kommazahlen (1.0). Hier wird eine \
                      Kommazahl gebraucht: Schreibe 1.0 (mit Punkt, nicht mit Komma)."
            .into(),
        original: "E0308 mismatched types: expected `f64`, found integer ".repeat(5),
        topic: None,
    }
}

#[test]
fn everything_stays_inside() {
    for lang in lang::Lang::ALL {
        lang::with(lang, everything_stays_inside_in_one_language);
    }
}

fn everything_stays_inside_in_one_language() {
    let states = [
        RunState::Running,
        RunState::Compiled,
        RunState::Problem(problem()),
        RunState::Crashed(problem()),
        RunState::MissingTool(
            Missing::Rustc,
            "curl --proto '=https' -sSf https://sh.rustup.rs | sh".into(),
        ),
    ];
    let file = "/Users/jemand/Projekte/ein/ziemlich/langer/pfad/flipburn/programme/attitude.rs";
    let message = "Winkel: 12.0 ".repeat(30);
    let mut done = third();
    for i in 0..60 {
        done.record_attitude(1.0 + f64::from(i) * 0.125, 1.0, 0.0, true);
    }
    assert!(done.attitude_solved(2));
    for session in [Session::default(), third(), done] {
        for status in states.iter().map(Some).chain([None]) {
            for window in [
                [1280.0, 720.0],
                [1440.0, 900.0],
                [2560.0, 1440.0],
                [1024.0, 640.0],
                [800.0, 900.0],
                [700.0, 520.0],
            ] {
                let a = Readout {
                    status,
                    folder_problem: Some("Permission denied (os error 13)"),
                    has_program: true,
                    values: Some((-179.9, -10.0)),
                    message: Some(&message),
                    file,
                    ..Readout::default()
                };
                let (w, h, ..) = area_of(window);
                let s = sheet(&session, &a, window);
                assert!(s.height() <= h && s.font_px >= 9.5, "{window:?} {status:?}");
                for z in &s.lines {
                    assert!(z.width(s.font_px) <= w + 1e-6, "{window:?} {z:?}");
                }
                // Abgeschnitten wird nur im winzigen Fenster.
                assert!(s.shortened <= 4 || window[1] < 640.0, "{window:?} {status:?}");
            }
        }
    }
}

#[test]
fn shows_tips_in_full_at_the_start_window() {
    let a = Readout {
        status: Some(&RunState::Running),
        has_program: true,
        values: Some((12.0, -0.5)),
        file: "programme/attitude.rs",
        ..Readout::default()
    };
    let s = sheet(&third(), &a, [1280.0, 720.0]);
    assert_eq!(s.shortened, 0, "{}", text(&s));
    let all = text(&s);
    for part in
        ["Aufgabe 3 von 3: Anhalten", "Tipp 1:", "Tipp 2:", "Tipp 3:", "[x] Sabotage im Kompass"]
    {
        assert!(all.contains(part), "{all}");
    }
    assert!(all.contains("s.angle = +12.0") && all.contains("s.turn_rate = -0.50"), "{all}");
    let code: Vec<_> = s.lines.iter().filter(|z| z.tone == Tone::Code).map(|z| &z.text).collect();
    assert!(code.iter().any(|c| *c == "force"), "{code:?}");
    assert!(
        code.iter().any(|c| *c == "let force = s.angle * 0.1 - s.turn_rate * 0.5;"),
        "{code:?}"
    );
}

#[test]
fn tips_count_per_task_and_success_is_shown() {
    let mut s = Session::default();
    let a = Readout { status: Some(&RunState::Running), has_program: true, ..Readout::default() };
    let window = [1280.0, 720.0];
    assert!(!text(&sheet(&s, &a, window)).contains("Tipp 1"));
    assert_eq!(s.next_tip(System::Attitude), Some(1));
    s.reveal_tip(System::Attitude);
    assert_eq!(s.next_tip(System::Attitude), Some(2));
    assert!(text(&sheet(&s, &a, window)).contains("Tipp 1:"));

    s.record_attitude(0.0, 40.0, 2.0, true);
    let all = text(&sheet(&s, &a, window));
    assert!(all.contains("GESCHAFFT: Lebenszeichen!"), "{all}");
    // Die nächste Aufgabe beginnt ohne Tipps.
    assert!(!all.contains("Tipp 1:") && s.next_tip(System::Attitude) == Some(1), "{all}");
    s.tick(10.0);
    assert!(!text(&sheet(&s, &a, window)).contains("GESCHAFFT"));

    // Aufgabe 2 gilt, sobald die Fehlersuche berichtigt ist.
    let system = System::Attitude;
    let compass = "if degrees > 180.0 { degrees - 360.0 } else { degrees }";
    let source = common::with_body_of(system.chapter().template.get(), "shortest_way", compass);
    s.load_program(common::load(system, &source));
    s.record_attitude(0.125, -40.0, -2.0, true);
    for i in 0..60 {
        s.record_attitude(1.0 + f64::from(i) * 0.125, 1.0, 0.0, true);
    }
    let all = text(&sheet(&s, &a, window));
    assert!(all.contains("Glückwunsch") && all.contains("GESCHAFFT: Anhalten!"), "{all}");
    assert_eq!(s.next_tip(System::Attitude), None);
}

#[test]
fn errors_replace_tips_and_silence_is_named() {
    let mut s = Session::default();
    s.reveal_tip(System::Attitude);
    let status = RunState::Problem(problem());
    let a = Readout { status: Some(&status), values: Some((90.0, 0.0)), ..Readout::default() };
    let all = text(&sheet(&s, &a, [1280.0, 720.0]));
    assert!(all.contains("Zeile 27: Ganze Zahl") && !all.contains("Tipp 1:"), "{all}");
    assert!(all.contains("Kein Programm antwortet") && all.contains("..."), "{all}");
    assert_eq!(status_word(Some(&status)), ("FEHLER", Tone::Problem));

    let none =
        RunState::MissingTool(Missing::Target, "rustup target add wasm32-unknown-unknown".into());
    let a = Readout { status: Some(&none), ..Readout::default() };
    let all = text(&sheet(&s, &a, [1280.0, 720.0]));
    assert!(all.contains("rustup target add wasm32-unknown-unknown"), "{all}");

    s.notice("Editor ließ sich nicht öffnen".into());
    assert!(text(&sheet(&s, &a, [1280.0, 720.0])).contains("Editor ließ"));
    s.tick(100.0);
    assert!(!text(&sheet(&s, &a, [1280.0, 720.0])).contains("Editor ließ"));
}

#[test]
fn texts_fit_the_font() {
    for lang in lang::Lang::ALL {
        lang::with(lang, texts_fit_the_font_in_one_language);
    }
}

fn texts_fit_the_font_in_one_language() {
    let a = Readout { status: Some(&RunState::Compiled), ..Readout::default() };
    let mut s = Session::default();
    for _ in 0..ATTITUDE[0].tips.len() {
        s.reveal_tip(System::Attitude);
    }
    for sheet in [sheet(&s, &a, [1280.0, 720.0]), sheet(&third(), &a, [1280.0, 720.0])] {
        let ok = |c: char| c.is_ascii() || "äöüÄÖÜß°×·„“".contains(c);
        assert!(text(&sheet).chars().all(|c| ok(c) || c == '\n'), "{}", text(&sheet));
    }
}

#[test]
fn opens_the_file_without_a_shell() {
    let file = Path::new("a b/attitude.rs");
    let (program, args) = open_command("macos", file);
    assert_eq!((program, args), ("open", vec!["-t".as_ref(), file.as_os_str()]));
    assert_eq!(open_command("windows", file), ("notepad", vec![file.as_os_str()]));
    assert_eq!(open_command("linux", file), ("xdg-open", vec![file.as_os_str()]));
}

#[test]
fn in_the_terminal_the_error_comes_first_without_code_and_path() {
    let f = Problem {
        title: "Ein Semikolon fehlt".into(),
        line: Some(3),
        source: Some("let a = 1.0".into()),
        explanation: "Am Ende fehlt ein „;“.".into(),
        original: "expected `;`".into(),
        topic: None,
    };
    let status = RunState::Problem(f);
    let a =
        Readout { status: Some(&status), has_program: true, terminal: true, ..Readout::default() };
    let s = sheet(&Session::default(), &a, [1280.0, 720.0]);
    assert_eq!(s.lines[0].text, "Zeile 3: Ein Semikolon fehlt", "{}", text(&s));
    assert!(!text(&s).contains("let a = 1.0"));
}

#[test]
fn every_chapter_fits_with_all_hints() {
    for lang in lang::Lang::ALL {
        lang::with(lang, every_chapter_fits_with_all_hints_in_one_language);
    }
}

fn every_chapter_fits_with_all_hints_in_one_language() {
    let finding = "report!-Ausgabe ".repeat(30);
    for system in System::ALL {
        // Die Kapitel davor sind geschafft, dann je eine Aufgabe mehr.
        for done in 0..=3 {
            let mut progress = bord::Progress::default();
            progress.iter_mut().take(system.number()).for_each(|s| *s = [true; 3]);
            progress[system.number()].iter_mut().take(done).for_each(|g| *g = true);
            let mut session = Session::with_progress(progress);
            for _ in 0..3 {
                session.reveal_tip(system);
            }
            for window in [[1280.0, 720.0], [1024.0, 640.0], [700.0, 520.0]] {
                let a = Readout {
                    system,
                    status: Some(&RunState::Running),
                    has_program: true,
                    message: Some(&finding),
                    file: "programme/manual_control.rs",
                    ..Readout::default()
                };
                let (w, h, ..) = area_of(window);
                let s = sheet(&session, &a, window);
                assert!(s.height() <= h, "{system:?} {done} {window:?}");
                assert!(s.lines.iter().all(|z| z.width(s.font_px) <= w + 1e-6));
                let number = done + 1;
                let title =
                    lang::t!(format!("Aufgabe {number} von 3"), format!("Task {number} of 3"));
                assert_eq!(text(&s).contains(&title), done < 3, "{}", text(&s));
                // Ab der Startgröße steht ohne eigene Ausgaben alles da.
                if window[0] >= 1280.0 {
                    let s = sheet(&session, &Readout { message: None, ..a }, window);
                    assert_eq!(s.shortened, 0, "{system:?} {done} {}", text(&s));
                }
            }
        }
    }
}
