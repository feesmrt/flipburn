//! The player's own autopilot: a project of the terminal ([`crate::project`]) with the interface
//! in `api.rs`. The rules of its flight are in [`mission::autopilot`].

pub mod texts;

use crate::project::{self, Kind, Report, machine::Machine as Compiled};
use lang::{Text, t};
use mission::autopilot::{
    ARRIVE_DISTANCE, ARRIVE_SPEED, AutopilotProgram, LONGEST, Order, SHORTEST, View, trial,
};
use sim::{G0, ShipId, Vec3};
use std::{io, path::Path, sync::Arc};

/// Folder of the project in the program folder.
pub const FOLDER: &str = "autopilot";
/// The file the ship looks for.
pub const MAIN: &str = "autopilot.rs";
/// The content of a new `autopilot.rs`.
pub const TEMPLATE: Text = Text::new(include_str!("template.rs"), include_str!("template_en.rs"));

/// The files the game compiles in front of the program.
const FRAME: &str =
    concat!(include_str!("../frame.rs"), include_str!("api.rs"), include_str!("glue.rs"),);

/// Numbers the module is given.
const INPUTS: usize = 31;
/// Numbers it answers with.
const OUTPUTS: usize = 6;

/// What is particular to this project.
pub static KIND: Kind = Kind {
    folder: FOLDER,
    main: MAIN,
    template: TEMPLATE,
    frame: FRAME,
    package: "autopilot-program",
    struct_name: "Autopilot",
    idle: "Order::Coast { seconds: 60.0 }",
    heading: Text::new("AUTOPILOT · freiwillig", "AUTOPILOT · optional"),
    passed: Text::new(
        "Probe bestanden. Schalte unten auf den eigenen Autopiloten: Dann fliegt er bei Enter und \
         für den Kapitän.",
        "Trial passed. Switch to your own autopilot below: then it flies on Enter and for the \
         captain.",
    ),
    too_long: Text::new(
        "Dein Programm wird bei einem Aufruf nicht fertig, wahrscheinlich eine Endlosschleife. \
         step muss gleich antworten: Wie lange eine Order gilt, sagst du mit seconds, statt in \
         einer Schleife zu warten.",
        "Your program does not finish a call, probably an endless loop. step has to answer right \
         away: you say with seconds how long an order holds instead of waiting in a loop.",
    ),
    goals: &texts::GOALS,
    inputs: INPUTS,
    outputs: OUTPUTS,
    try_out,
};

/// The numbers of `view`, as `glue.rs` reads them.
pub(crate) fn encode(view: &View) -> [f64; INPUTS] {
    let mut n = [0.0; INPUTS];
    let mut put = |at: usize, v: Vec3| n[at..at + 3].copy_from_slice(&[v.x, v.y, v.z]);
    put(0, view.pos);
    put(3, view.velocity);
    put(6, view.gravity);
    put(9, view.gravity_there);
    if let Some(obstacle) = view.obstacle {
        put(18, obstacle.pos);
        put(28, obstacle.velocity);
    }
    if let Some(Order::Burn { along, .. }) = view.last {
        put(23, along);
    }
    n[12] = view.max_g;
    n[13] = view.fuel;
    n[14] = view.delta_v;
    n[15] = view.turn_seconds;
    n[16] = view.time;
    if let Some(obstacle) = view.obstacle {
        n[17] = 1.0;
        n[21] = obstacle.radius;
    }
    match view.last {
        Some(Order::Burn { g, seconds, .. }) => (n[22], n[26], n[27]) = (1.0, g, seconds),
        Some(Order::Coast { seconds }) => (n[22], n[27]) = (2.0, seconds),
        Some(Order::Arrived) | None => {}
    }
    n
}

/// The order of the numbers `glue.rs` wrote.
pub(crate) fn decode(out: &[f64]) -> Order {
    let &[kind, x, y, z, g, seconds] = out else { return Order::Coast { seconds: SHORTEST } };
    if kind == 1.0 {
        Order::Burn { along: Vec3::new(x, y, z), g, seconds }
    } else if kind == 3.0 {
        Order::Arrived
    } else {
        Order::Coast { seconds }
    }
}

// What the program is told in `api.rs` are the game's own values.
const _: () = {
    assert!(ARRIVE_DISTANCE == 2000.0 && ARRIVE_SPEED == 5.0);
    assert!(SHORTEST == 1.0 && LONGEST == 3600.0);
    assert!(G0 == 9.80665);
};

fn try_out(machine: Arc<Compiled>, ship: ShipId) -> Report {
    let report = trial::run(machine.as_ref(), ship);
    if report.failure == Some(trial::Failure::TooMuchWork) {
        machine.overworked();
    }
    Report::Autopilot(report)
}

/// The autopilot project.
pub type Project = project::Project;

/// A built program and how it did in the trial.
pub type Tried = (Arc<dyn AutopilotProgram>, trial::Report);

/// Opens the autopilot project below the program folder, creating the folder, the template and
/// the stub for the player's own editor where they are missing.
///
/// # Errors
///
/// If the folder or a file cannot be written.
pub fn open(programs: &Path, ship: ShipId) -> io::Result<Project> {
    Project::open_kind(&KIND, programs, ship)
}

/// Builds and tries files without a folder, as the background thread does; for tests and tools.
///
/// # Errors
///
/// The problem of compiling or loading, and the file of its line.
pub fn build_program(
    files: &[(&str, &str)],
    ship: ShipId,
) -> Result<Tried, crate::project::Refused> {
    let (program, report) = project::build_kind(&KIND, files, ship)?;
    let Report::Autopilot(report) = report else {
        return Err((
            crate::Abort::Problem(Box::new(crate::Problem::new(
                t!("Kein Autopilot", "Not an autopilot"),
                None,
                "",
                "",
                "",
            ))),
            None,
        ));
    };
    Ok((program, report))
}
