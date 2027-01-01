//! The docking program: a model solution docks at every port with every ship, typical wrong ones
//! fail the trial with a reason, and a program that hangs, panics or hoards memory ends with a
//! message. Each with a real `rustc`.

use bord::{
    Abort,
    docking::{MAIN, Project, State, TEMPLATE, project::build_program},
};
use mission::docking::{
    program::DockingProgram,
    trial::{self, Failure, Report, STARTS, Start},
};
use sim::{ShipId, Vec3};
use std::sync::Arc;

const MODEL: &str = include_str!("common/docker.rs");
const SHIPS: [ShipId; 4] = [ShipId::Swift, ShipId::Kestrel, ShipId::Heron, ShipId::Albatross];

fn build(source: &str) -> (Arc<dyn DockingProgram>, Report) {
    build_program(&[(MAIN, source)], ShipId::Kestrel).map_err(problem).unwrap()
}

fn problem((abort, file): (Abort, Option<String>)) -> String {
    match abort {
        Abort::Problem(p) => {
            format!("{file:?}:{:?} {} {} {}", p.line, p.title, p.explanation, p.original)
        }
        other => format!("{other:?}"),
    }
}

/// A template with this as the whole body of `step`.
fn with_step(body: &str) -> String {
    let template = TEMPLATE.get();
    let start = template.find("        match self.task {").unwrap();
    let end = template[start..].find("\n        }\n").unwrap() + start + "\n        }\n".len();
    format!("{}        {body}\n{}", &template[..start], &template[end..])
}

#[test]
fn the_model_solution_docks_at_every_port_with_every_ship() {
    let (program, report) = build(MODEL);
    assert!(report.passed(), "{:?}", report.first_failure());
    assert_eq!(report.milestones(), [true; 3]);
    for ship in SHIPS {
        let report = trial::run(program.as_ref(), ship);
        assert!(report.passed(), "{ship:?} {:?}", report.approaches);
        // Every port of both kinds of station, from further places as well.
        for start in STARTS {
            for port in 0..start.site.ports().len() {
                for (pos, degrees) in
                    [(Vec3::new(12.0, 70.0, 9.0), 90.0), (Vec3::new(-40.0, 200.0, -30.0), -150.0)]
                {
                    let tilt = (start.tilt.0, degrees);
                    let start = Start { port, pos, tilt, ..start };
                    let approach = trial::approach(program.as_ref(), ship, &start);
                    assert_eq!(approach.failure, None, "{ship:?} {start:?}");
                }
            }
        }
    }
}

#[test]
fn the_template_compiles_and_does_nothing() {
    for source in [TEMPLATE.de, TEMPLATE.en] {
        let (_, report) = build(source);
        assert!(!report.passed());
        assert!(matches!(report.first_failure(), Some((1, Failure::TimedOut(_)))), "{report:?}");
        assert_eq!(report.milestones(), [false; 3]);
    }
}

#[test]
fn the_two_templates_are_the_same_code() {
    let code = |t: &str| {
        t.lines().filter(|l| !l.trim_start().starts_with("//")).collect::<Vec<_>>().join("\n")
    };
    assert_eq!(code(TEMPLATE.de), code(TEMPLATE.en));
}

#[test]
fn typical_wrong_solutions_fail_with_a_reason() {
    let fails = |body: &str| build(&with_step(body)).1.first_failure().unwrap().1;
    // Straight ahead at full push, without a thought of the speed.
    let fast = fails("Order::Steer { turn: [0.0; 3], push: [0.0, -1.0, 0.0], thrust: 0.0 }");
    assert!(matches!(fast, Failure::Fast(_) | Failure::Station | Failure::Aside(_)), "{fast:?}");
    // Slowly ahead, but nothing is turned and nothing centred.
    let blind = fails(
        "Order::Steer { turn: [0.0; 3], push: [0.0, ((-0.2 - ship.velocity.y) * \
         8.0).clamp(-1.0, 1.0), 0.0], thrust: 0.0 }",
    );
    assert!(matches!(blind, Failure::Aside(_) | Failure::Station), "{blind:?}");
    // Centred, but too fast at the port.
    let model = MODEL.replace("clamp(0.1, 0.2)", "clamp(0.6, 0.8)");
    let hasty = build(&model).1.first_failure().unwrap().1;
    assert!(matches!(hasty, Failure::Fast(_)), "{hasty:?}");
    // Never turns: arrives tilted.
    let model = MODEL.replace("let turn = [", "let turn = [0.0; 3]; let _unused = [");
    let model = model
        .replace("let lined = ship.angle < 2.0 && ship.rates.length() < 0.2;", "let lined = true;");
    let tilted = build(&model).1.first_failure().unwrap().1;
    assert!(matches!(tilted, Failure::Tilted(_)), "{tilted:?}");
}

#[test]
fn only_the_milestones_reached_are_ticked() {
    // Only turns: the first milestone, and never in front of the port.
    let turning = with_step(
        "let stick = |turn: f64, rate: f64| (((turn * 0.3).clamp(-0.8, 0.8) - rate) * \
         4.0).clamp(-1.0, 1.0); Order::Steer { turn: [stick(ship.turn.x, ship.rates.x), \
         stick(ship.turn.y, ship.rates.y), stick(ship.turn.z, ship.rates.z)], push: [0.0; 3], \
         thrust: 0.0 }",
    );
    assert_eq!(build(&turning).1.milestones(), [true, false, false]);
}

/// What the terminal says after a program with this `step` has been tried.
fn told(name: &str, body: &str) -> (String, Option<u32>) {
    let programs =
        std::env::temp_dir().join(format!("flipburn-told-{name}-{}", std::process::id()));
    let mut project = Project::open(&programs, ShipId::Kestrel).unwrap();
    std::fs::write(project.path(), with_step(body)).unwrap();
    project.saved();
    let start = std::time::Instant::now();
    while project.translating() {
        project.poll(ShipId::Kestrel);
        assert!(start.elapsed().as_secs() < 60, "building does not end");
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let state = project.state();
    std::fs::remove_dir_all(programs).unwrap();
    match state {
        State::Problem(problem, _) => (problem.title, problem.line),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_program_that_hangs_panics_or_hoards_ends_with_a_reason() {
    for (name, body, title) in [
        ("loop", "loop {}", "Programm läuft zu lange"),
        ("panic", "panic!(\"nein\")", "Programm abgebrochen (panic)"),
        (
            "memory",
            "let v = vec![1u8; 4 << 20]; std::hint::black_box(&v); Order::Nothing",
            "Zu viel Speicher",
        ),
        (
            "number",
            "Order::Steer { turn: [ship.time / 0.0 * 0.0; 3], push: [0.0; 3], thrust: 0.0 }",
            "Keine gültige Zahl",
        ),
    ] {
        let (_, report) = build(&with_step(body));
        assert_eq!(report.first_failure(), Some((1, Failure::Program)), "{body}");
        let (told, line) = told(name, body);
        assert_eq!(told, title, "{body}");
        assert_eq!(line.is_some(), name == "panic", "{body}");
    }
}

#[test]
fn compiler_errors_name_the_file_and_the_line() {
    let main = format!("mod helpers;\n{}", TEMPLATE.get());
    let helper = "use crate::*;\n\npub fn f() -> f64 {\n    1\n}\n";
    let Err((Abort::Problem(p), file)) =
        build_program(&[(MAIN, &main), ("helpers.rs", helper)], ShipId::Kestrel)
    else {
        panic!("should not compile")
    };
    assert_eq!((file.as_deref(), p.line), (Some("helpers.rs"), Some(4)), "{p:?}");
    let source = with_step("match self.task { Task::Align => Order::Nothing }");
    let Err((Abort::Problem(p), file)) = build_program(&[(MAIN, &source)], ShipId::Kestrel) else {
        panic!("should not compile")
    };
    assert_eq!((p.title.as_str(), file.as_deref()), ("Ein Fall fehlt", Some(MAIN)), "{p:?}");
}

#[test]
fn compiling_twice_gives_the_same_program() {
    assert_eq!(build(MODEL).0.fingerprint(), build(MODEL).0.fingerprint());
    assert_ne!(build(MODEL).0.fingerprint(), build(TEMPLATE.get()).0.fingerprint());
}

#[test]
fn the_last_hints_put_together_pass_the_trial() {
    use bord::docking::texts::GOALS;
    let code = |goal: usize| GOALS[goal].tips[2].de.to_string();
    // The pieces of the three hints, as a beginner would put them into the template.
    let (one, two, three) = (code(0), code(1), code(2));
    let stick = one.split("// in step:").next().unwrap();
    let turn = one.split("// in step:\n").nth(1).unwrap().split("// Task::Align:").next().unwrap();
    let align_end = one.split("// and before it:\n").nth(1).unwrap();
    let align =
        one.split("// Task::Align:\n").nth(1).unwrap().split("// and before it:").next().unwrap();
    let push = two.split("// Task::Hold:").next().unwrap();
    let hold = two.split("// Task::Hold:\n").nth(1).unwrap();
    let last = three.split("// Task::Push:\n").nth(1).unwrap();
    let body = format!(
        "{turn}match self.task {{ Task::Align => {{ {align_end}\n{align} }} \
         Task::Hold => {{ {hold} }} Task::Push => {{ {last} }} }}"
    );
    let source = format!("{}\n{stick}\n{push}", with_step(&body));
    let (_, report) = build(&source);
    assert!(report.passed(), "{:?}", report.approaches);
}
