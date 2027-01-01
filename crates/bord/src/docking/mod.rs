//! The player's own docking program: a project of the terminal ([`crate::project`]) with the
//! interface in `api.rs`. The rules of its flight are in [`mission::docking::program`].

pub mod texts;

use crate::project::{self, Kind, Report, machine::Machine as Compiled};
use lang::{Text, t};
use mission::docking::{program::DockingProgram, trial};
use sim::ShipId;
use std::{io, path::Path, sync::Arc};

pub use crate::project::machine::{MEMORY, Machine};
pub use crate::project::{MAX_FILES, State, file_name, reason};

/// Folder of the project in the program folder.
pub const FOLDER: &str = "docking";
/// The file the ship looks for.
pub const MAIN: &str = "docking.rs";
/// The content of a new `docking.rs`.
pub const TEMPLATE: Text = Text::new(include_str!("template.rs"), include_str!("template_en.rs"));

/// The files the game compiles in front of the program.
const FRAME: &str =
    concat!(include_str!("../frame.rs"), include_str!("api.rs"), include_str!("glue.rs"),);

/// What is particular to this project.
pub static KIND: Kind = Kind {
    folder: FOLDER,
    main: MAIN,
    template: TEMPLATE,
    frame: FRAME,
    package: "docking-program",
    struct_name: "DockingPilot",
    idle: "Order::Nothing",
    heading: Text::new("ANDOCKPROGRAMM · freiwillig", "DOCKING PROGRAM · optional"),
    passed: Text::new(
        "Probe bestanden. Im Andockmodus gibt die Taste 8 deinem Programm das Steuer.",
        "Trial passed. In docking mode the key 8 gives your program the controls.",
    ),
    too_long: Text::new(
        "Dein Programm wird bei einem Aufruf nicht fertig, wahrscheinlich eine Endlosschleife. \
         step wird achtmal in der Sekunde gefragt und muss jedes Mal sofort antworten: Merk dir \
         in self, wie weit du bist, statt in einer Schleife zu warten.",
        "Your program does not finish a call, probably an endless loop. step is asked eight \
         times a second and has to answer right away: keep in self how far you are instead of \
         waiting in a loop.",
    ),
    goals: &texts::GOALS,
    inputs: 16,
    outputs: 8,
    try_out,
};

fn try_out(machine: Arc<Compiled>, ship: ShipId) -> Report {
    let report = trial::run(machine.as_ref(), ship);
    if report.approaches.iter().any(|a| a.failure == Some(trial::Failure::TooMuchWork)) {
        machine.overworked();
    }
    Report::Docking(report)
}

/// The docking project.
pub type Project = project::Project;

impl project::Project {
    /// Opens the docking project below the program folder, creating the folder, the template and
    /// the stub for the player's own editor where they are missing.
    ///
    /// # Errors
    ///
    /// If the folder or a file cannot be written.
    pub fn open(programs: &Path, ship: ShipId) -> io::Result<Self> {
        Self::open_kind(&KIND, programs, ship)
    }
}

/// A built program and how it did in the trial.
pub type Tried = (Arc<dyn DockingProgram>, trial::Report);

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
    let Report::Docking(report) = report else {
        return Err((
            crate::Abort::Problem(Box::new(crate::Problem::new(
                t!("Kein Andockprogramm", "Not a docking program"),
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
