//! Lexicon, questions, history and input line of the board computer.

mod common;

use bord::{
    Answer, Context, Conversation, HISTORY, INPUT, Paragraph, Problem, Progress, Role, Session,
    System, Topic, answer, compile_for, trick,
};
use std::{fs, process::Command};

fn context(system: System, task: Option<usize>) -> Context<'static> {
    Context { system, task, problem: None }
}

fn warning() -> Context<'static> {
    context(System::EmergencyPower, Some(2))
}

fn everything(reply: &Answer) -> String {
    reply
        .paragraphs
        .iter()
        .map(|a| match a {
            Paragraph::Text(t) | Paragraph::Code(t) => t.as_str(),
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn readable_text(text: &str) -> bool {
    text.chars().all(|c| c.is_ascii() || "äöüÄÖÜß°×·„“".contains(c))
}

const TASKS: usize = System::COUNT * 3;

fn every_task() -> impl Iterator<Item = (System, usize)> {
    System::ALL.into_iter().flat_map(|s| (0..3).map(move |n| (s, n)))
}

/// Every example compiles on its own with a real `rustc`, without any warning
/// except "never used".
#[test]
fn every_example_compiles() {
    for lang in lang::Lang::ALL {
        lang::with(lang, examples_in_one_language);
    }
}

fn examples_in_one_language() {
    let folder = std::env::temp_dir().join(format!(
        "flipburn-lexikon-{}-{}",
        std::process::id(),
        lang::current().code()
    ));
    fs::create_dir_all(&folder).unwrap();
    let mut source =
        "macro_rules! report { ($($t:tt)*) => { let _ = format!($($t)*); } }\n".to_string();
    for (i, topic) in Topic::ALL.into_iter().enumerate() {
        source += &format!("pub mod m{i} {{\n{}\n}}\n", topic.entry().example);
    }
    fs::write(folder.join("beispiele.rs"), source).unwrap();
    let run = Command::new(std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into()))
        .current_dir(&folder)
        .args(["--edition", "2024", "--crate-type", "lib", "--emit", "metadata"])
        .args(["-D", "warnings", "-A", "dead_code", "beispiele.rs"])
        .output()
        .unwrap();
    let _ = fs::remove_dir_all(&folder);
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
}

#[test]
fn entries_are_short_and_readable() {
    for lang in lang::Lang::ALL {
        lang::with(lang, entries_in_one_language);
    }
}

fn entries_in_one_language() {
    for (i, topic) in Topic::ALL.into_iter().enumerate() {
        assert_eq!(topic as usize, i);
        let e = topic.entry();
        assert!(!e.words.get().is_empty());
        for text in [e.title.get(), e.text.get(), e.example.get()] {
            assert!(readable_text(text), "{text}");
        }
        // Sentences end with a period and space or at the end; "!" only in report!.
        let sentences = e.text.get().matches(". ").count() + 1;
        assert!(sentences <= 3, "{}", e.text);
    }
}

/// The last hint without the lead-in, without whitespace.
fn solutions() -> Vec<String> {
    every_task()
        .map(|(s, n)| common::solution(s, n))
        .map(|l| l.chars().filter(|c| !c.is_whitespace()).collect())
        .collect()
}

#[test]
fn nothing_gives_away_a_solution() {
    for lang in lang::Lang::ALL {
        lang::with(lang, hints_in_one_language);
    }
}

fn hints_in_one_language() {
    let mut all_texts: Vec<&str> = Topic::ALL
        .into_iter()
        .flat_map(|t| [t.entry().example.get(), t.entry().text.get()])
        .collect();
    all_texts.extend(every_task().map(|(s, n)| s.chapter().tasks[n].approach_hint.get()));
    let solutions = solutions();
    assert_eq!(solutions.len(), TASKS);
    for text in all_texts {
        let dense: String = text.chars().filter(|c| !c.is_whitespace()).collect();
        for l in &solutions {
            // A bare value such as true or 1.0 is a building block, not a solution.
            let value = l == "true" || l.parse::<f64>().is_ok();
            assert!(value || !dense.contains(l.as_str()), "{l} in {text}");
        }
    }
}

/// The building blocks that occur in this code.
fn blocks_in(code: &str) -> Vec<Topic> {
    use Topic::*;
    let has = |s: &str| code.contains(s);
    let digit_point = code
        .as_bytes()
        .windows(3)
        .any(|w| w[0].is_ascii_digit() && w[1] == b'.' && w[2].is_ascii_digit());
    [
        (IfElse, has("if ")),
        (ElseIf, has("else if")),
        (AndOr, has("&&") || has("||")),
        (Variable, has("let ")),
        (
            Fields,
            code.split(|c: char| !c.is_alphanumeric() && c != '_' && c != '.')
                .any(|w| w.starts_with("s.") || w.starts_with("e.")),
        ),
        (OwnFunction, has("fn ")),
        (Comparison, has(" < ") || has(" > ") || has("==")),
        (Arithmetic, has(" / ") || has(" * ") || has(" - ")),
        (Sign, code.starts_with('-')),
        (Float, digit_point),
        (Bool, code == "true"),
    ]
    .into_iter()
    .filter_map(|(t, there)| there.then_some(t))
    .collect()
}

#[test]
fn every_task_names_what_its_solution_needs() {
    for lang in lang::Lang::ALL {
        lang::with(lang, needs_in_one_language);
    }
}

fn needs_in_one_language() {
    for (system, n) in every_task() {
        let a = &system.chapter().tasks[n];
        assert!(!a.needs.is_empty(), "{}", a.title);
        let solution = common::solution(system, n);
        for t in blocks_in(solution) {
            assert!(a.needs.contains(&t), "{}: {t:?} fehlt ({solution})", a.title);
        }
        assert!(
            readable_text(a.approach_hint.get()) && !a.approach_hint.get().is_empty(),
            "{}",
            a.title
        );
        assert!(a.approach_hint.get().matches(['.', '?']).count() <= 2, "{}", a.approach_hint);
    }
}

#[test]
fn everyday_questions_find_their_topic() {
    use Topic::*;
    for (question, topic) in [
        ("Was ist eine Funktion?", Function),
        ("was heißt der pfeil", Function),
        ("Wie gebe ich eine Antwort zurück?", ReturnValue),
        ("Wann kommt ein Semikolon?", Semicolon),
        ("wozu ist das ; da", Semicolon),
        ("was ist eine Kommazahl", Float),
        ("Was ist true und false?", Bool),
        ("wie teile ich zwei Werte, geteilt?", Arithmetic),
        ("was bedeutet das Vorzeichen", Sign),
        ("Was ist eine Variable?", Variable),
        ("was ist eine varable", Variable),
        ("WAS IST EINE VARIABEL", Variable),
        ("Semikollon", Semicolon),
        ("wozu brauche ich mut", Mut),
        ("wie vergleiche ich zwei zahlen", Comparison),
        ("was macht ==", Comparison),
        ("groesser oder kleiner", Comparison),
        ("größer", Comparison),
        ("Wie geht if-else?", IfElse),
        ("wie mache ich eine bedingung", IfElse),
        ("was ist else if", ElseIf),
        ("was ist &&", AndOr),
        ("zwei Bedingungen gleichzeitig", AndOr),
        ("was bedeutet s.angle", Fields),
        ("kann ich eine eigene Funktion schreiben", OwnFunction),
        ("welche klammern brauche ich", Brackets),
        ("wie kann ich etwas ausgeben", Report),
        ("was ist ein kommentar", Comment),
        ("was ist //", Comment),
    ] {
        let a = answer(question, &warning());
        assert_eq!(
            everything(&a).lines().next(),
            Some(topic.entry().title.get()),
            "{question}: {a:?}"
        );
        assert!(a.paragraphs.iter().any(|a| matches!(a, Paragraph::Code(_))), "{question}");
        assert!(!a.topics.contains(&topic), "{question}");
    }
}

#[test]
fn asking_what_is_needed_names_the_building_blocks() {
    for question in [
        "Was brauche ich?",
        "hilfe",
        "Ich komme nicht weiter",
        "wie fange ich an",
        "ich verstehe das nicht",
        "kannst du mir helfen",
        "was ist zu tun",
    ] {
        let a = answer(question, &warning());
        let text = everything(&a);
        assert!(text.contains("„Warnung“") && text.contains("Vergleich"), "{question}: {text}");
        assert_eq!(a.topics, System::EmergencyPower.chapter().tasks[2].needs);
    }
}

#[test]
fn the_solution_is_never_given() {
    for question in
        ["Was ist die Lösung?", "loesung bitte", "Sag mir den Code", "Was muss ich schreiben?"]
    {
        let text = everything(&answer(question, &warning()));
        assert!(text.contains("Tipp") && !text.contains("hours < 2.0"), "{question}: {text}");
    }
}

#[test]
fn odd_questions_get_an_honest_answer() {
    let lang = "bla ".repeat(5000);
    let emoji = "🚀🚀 ñ 漢字 🤖";
    for question in ["", "   ", "?!?", "qwertz uiop", "Wer bist du?", lang.as_str(), emoji] {
        for k in
            [warning(), context(System::Engine, None), context(System::EmergencyPower, Some(99))]
        {
            let a = answer(question, &k);
            assert!(!a.paragraphs.is_empty() && !a.topics.is_empty(), "{question}");
            assert!(readable_text(&everything(&a)), "{}", everything(&a));
        }
    }
    let a = answer("qwertz uiop", &warning());
    assert!(everything(&a).starts_with("Das weiß ich leider nicht"));
    assert_eq!(a.topics, System::EmergencyPower.chapter().tasks[2].needs);
}

#[test]
fn everything_done_still_answers() {
    let k = context(System::Engine, None);
    assert!(everything(&answer("Was brauche ich?", &k)).contains("alles geschafft"));
    let mut g = Conversation::default();
    let mut session = Session::with_progress([[true; 3]; System::COUNT] as Progress);
    g.ask_what_is_needed(&k);
    g.tip(&mut session, System::Engine);
    assert!(g.lines(System::Engine, 80).iter().any(|z| z.text.contains("keinen Tipp")));
}

fn one_problem() -> Problem {
    let source = common::with_body_of(
        System::EmergencyPower.chapter().template.get(),
        "warning",
        "hours < 2,0",
    );
    match compile_for(System::EmergencyPower, &source) {
        Err(bord::Abort::Problem(f)) => *f,
        other => panic!("{other:?}"),
    }
}

#[test]
fn the_current_error_is_explained() {
    let f = one_problem();
    let k = Context { problem: Some(&f), ..warning() };
    for question in ["Erklär den Fehler", "was mache ich falsch?", "Warum geht das nicht?"] {
        let a = answer(question, &k);
        let text = everything(&a);
        assert!(text.contains("Komma statt Punkt") && text.contains("2,0"), "{question}: {text}");
        assert_eq!(a.topics, [Topic::Float]);
    }
    assert!(everything(&answer("Fehler", &warning())).contains("keinen Fehler"));
}

#[test]
fn input_line_counts_characters() {
    let mut g = Conversation::default();
    g.left();
    g.delete_backward();
    g.delete_forward();
    g.type_text("gröse");
    g.left();
    g.type_text("ß");
    assert_eq!((g.input().as_str(), g.cursor()), ("grösße", 5));
    g.delete_backward();
    g.home();
    g.delete_forward();
    g.type_text("g");
    g.end();
    g.right();
    assert_eq!((g.input().as_str(), g.cursor()), ("gröse", 5));
    g.type_text("\r\nzwei\t");
    assert_eq!(g.input(), "gröse zwei    ");
    g.clear();
    g.type_text(&"ä".repeat(500));
    assert_eq!((g.input().chars().count(), g.cursor()), (INPUT, INPUT));
    g.home();
    g.type_text("x");
    assert_eq!((g.input().chars().count(), g.cursor()), (INPUT, 0));
}

#[test]
fn history_is_per_system_wrapped_and_bounded() {
    let mut g = Conversation::default();
    let k = warning();
    g.type_text("  ");
    g.submit(&k);
    assert!(g.lines(k.system, 40).is_empty());
    g.clear();
    g.type_text("Was ist if else?");
    g.submit(&k);
    assert_eq!((g.input().as_str(), g.cursor()), ("", 0));
    assert!(g.lines(System::Engine, 40).is_empty());
    assert!(g.suggestions(k.system).contains(&Topic::Comparison));
    for column_count in [0, 24, 40] {
        let lines = g.lines(k.system, column_count);
        assert_eq!((lines[0].role, lines[0].text.is_empty()), (Role::Player, false));
        assert!(lines.iter().all(|z| z.text.chars().count() <= column_count.max(10)), "{lines:#?}");
        assert!(lines.iter().any(|z| z.role == Role::BoardComputer));
    }
    // Code keeps its indentation.
    let code: Vec<String> = g
        .lines(k.system, 40)
        .into_iter()
        .filter(|z| z.role == Role::Code)
        .map(|z| z.text)
        .collect();
    assert!(code.contains(&"    if raining {".to_string()), "{code:?}");
    for _ in 0..HISTORY {
        g.explain(Topic::Mut, &k);
    }
    let lines = g.lines(k.system, 200);
    let asking = lines.iter().filter(|z| z.role == Role::Player && !z.text.is_empty()).count();
    assert_eq!(asking, HISTORY / 2);
}

#[test]
fn tips_share_the_counter_of_the_board() {
    let mut g = Conversation::default();
    let mut session = Session::with_progress(Progress::default());
    let system = System::EmergencyPower;
    session.reveal_tip(system);
    g.tip(&mut session, system);
    assert_eq!(session.tip_state(system), Some((0, 2)));
    let has = |g: &Conversation, s: &str| g.lines(system, 200).iter().any(|z| z.text.contains(s));
    assert!(has(&g, "Tipp 2: ") && !has(&g, "Tipp 1: "));
    g.tip(&mut session, system);
    g.tip(&mut session, system);
    assert_eq!(session.tip_state(system), Some((0, 3)));
    assert!(g.lines(system, 200).iter().any(|z| z.role == Role::Code && z.text == "true"));
}

#[test]
fn questions_about_the_controls_get_their_own_answers() {
    let context = Context { system: System::Attitude, task: Some(1), problem: None };
    for (question, part_of) in [
        ("Wie speichere ich?", "Cmd+S"),
        ("wo muss ich das hinschreiben", "zwischen { und }"),
        ("was ist s", "bündeln die Messwerte"),
        ("was ist s.angle", "Werte mit Punkt"),
        ("was bedeutet das &", "darfst sie ansehen"),
        ("brauche ich eine schleife", "von selbst immer wieder"),
        ("hallo", "an Bord"),
        ("elseif", "else if"),
        ("wie oder", "Und, oder"),
        ("wie kann ich einen wert speichern", "Mit let"),
        ("was ist &&", "&& heißt und"),
    ] {
        let text = format!("{:?}", answer(question, &context).paragraphs);
        assert!(text.contains(part_of), "{question}: {text}");
    }
}

#[test]
fn a_solved_task_shows_its_trick_once_and_the_button_goes_back() {
    let system = System::ManualControl;
    let mut progress = Progress::default();
    progress[0] = [true; 3];
    let mut session = Session::with_progress(progress);
    // What was solved earlier does not announce itself.
    assert!(session.take_solved().is_empty());
    session.load_program(common::load(system, &common::solved(system, 1)));
    assert_eq!(session.take_solved(), [(system, 0)]);
    assert!(session.take_solved().is_empty());

    let mut g = Conversation::default();
    g.announce_solved(system, 0);
    let text = |g: &Conversation, s| {
        g.lines(s, 80).into_iter().map(|z| z.text).collect::<Vec<_>>().join("\n")
    };
    assert!(text(&g, system).starts_with("Geschafft!"));
    assert!(text(&g, system).contains("f64::from(left) - f64::from(right)"));
    let k = context(System::EmergencyPower, None);
    for title in ["Warnung", "Restzeit", "Hauptschalter", "Warnung"] {
        let mut g2 = g.clone();
        g2.trick(&session, &k);
        g = g2;
        let t = text(&g, k.system);
        let latest = t.rsplit("Kniff zu ").next().unwrap();
        assert!(latest.starts_with(&format!("„{title}“")), "{title}: {latest}");
    }
}

#[test]
fn tricks_are_only_told_for_solved_tasks() {
    let open_task = |n| everything(&answer("geht das kürzer?", &context(System::ManualControl, n)));
    assert!(open_task(Some(0)).contains("Löse erst"));
    assert!(open_task(Some(2)).contains("-turn_rate") && !open_task(Some(2)).contains("clamp"));
    assert!(open_task(None).contains("clamp"));
    let mut g = Conversation::default();
    g.trick(&Session::default(), &context(System::Engine, Some(0)));
    let lines = g.lines(System::Engine, 80);
    assert!(lines.iter().any(|z| z.text.contains("Löse erst")));
}

#[test]
fn every_trick_is_readable() {
    for lang in lang::Lang::ALL {
        lang::with(lang, tricks_in_one_language);
    }
}

fn tricks_in_one_language() {
    for (system, n) in every_task() {
        let k = trick(system, n).unwrap();
        assert!(
            readable_text(k.title.get())
                && readable_text(k.text.get())
                && k.before_code != k.after_code,
            "{}",
            k.title
        );
    }
}

/// Both versions pass the fixed test values.
#[test]
fn tricks_solve_the_first_two_chapters() {
    for lang in lang::Lang::ALL {
        lang::with(lang, trick_code_in_one_language);
    }
}

fn trick_code_in_one_language() {
    for system in [System::EmergencyPower, System::ManualControl] {
        for (n, name) in common::FUNCTIONS[system.number()].iter().enumerate() {
            let k = trick(system, n).unwrap();
            for body in [k.before_code, k.after_code] {
                let source = common::with_body_of(&common::solved(system, 3), name, body);
                let mut s = Session::with_progress([[true; 3]; System::COUNT]);
                s.load_program(common::load(system, &source));
                let a = bord::Readout {
                    system,
                    status: Some(&bord::RunState::Running),
                    has_program: true,
                    ..Default::default()
                };
                let sheet = s.sheet(&a, 900.0, f64::INFINITY, 12.0, 1.0);
                assert!(!sheet.lines.iter().any(|z| z.text.contains("Achtung")), "{body}");
            }
        }
    }
}
