//! Wer aus Gewohnheit deutsch tippt, bekommt den heutigen Namen genannt, und
//! der Bordcomputer versteht beide.

mod common;

use bord::{Context, Conversation, System, Topic, answer};
use common::{problem_in, with_body_of};

use System::{Attitude as L, EmergencyPower as N, Engine as W, ManualControl as H, Scanner as S};

#[test]
fn german_names_are_answered_with_the_english_one() {
    for (system, function, body, advice) in [
        (L, "align", "s.winkel", "s.angle"),
        (L, "align", "-s.drehrate", "s.turn_rate"),
        (L, "align", "winkel", "s.angle"),
        (L, "align", "VOLLE_KRAFT", "FULL_FORCE"),
        (L, "align", "melde!(\"hi\");\n    0.0", "report!"),
        (W, "thrust", "e.tempo", "e.speed"),
        (W, "thrust", "e.temperatur", "e.temperature"),
        (N, "time_left", "ladung / consumption", "charge"),
        (H, "hold", "-drehrate * 1.0 + drehrat", "drehrat"),
        (S, "count", "objekte.len()", "objects"),
    ] {
        let source = with_body_of(system.chapter().template.get(), function, body);
        let f = problem_in(system, &source);
        assert!(f.explanation.contains(advice), "{body}: {f:#?}");
    }
    for (system, old, new_name) in
        [(L, "ausrichten", "align"), (N, "hauptschalter", "main_switch"), (W, "schub", "thrust")]
    {
        let template = system.chapter().template.get();
        let source = template.replace(&format!("pub fn {new_name}("), &format!("pub fn {old}("));
        let f = problem_in(system, &source);
        let hint = format!("{old} heißt jetzt {new_name}");
        assert!(f.explanation.contains(&hint) && f.line.is_some(), "{f:#?}");
    }
}

#[test]
fn questions_work_with_old_and_new_words() {
    let context = Context { system: L, task: Some(0), problem: None };
    for question in [
        "was ist s.angle",
        "was ist s.winkel",
        "Was ist der Winkel?",
        "was ist angle",
        "was ist die Drehrate",
        "was ist turn_rate",
    ] {
        let mut g = Conversation::default();
        g.ask(question, &context);
        let fields = answer(question, &context);
        assert!(
            format!("{:?}", fields.paragraphs).contains(Topic::Fields.entry().title.get()),
            "{question}: {:?}",
            fields.paragraphs
        );
    }
    assert!(format!("{:?}", answer("was macht report!", &context).paragraphs).contains("report!"));
}
