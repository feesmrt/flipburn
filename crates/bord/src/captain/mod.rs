//! The player's trade captain: a project of the terminal ([`crate::project`]) with the interface
//! in `api.rs`. The rules of its work are in [`mission::captain`].

pub mod texts;

use crate::project::{self, Kind, Report, machine::Machine};
use lang::Text;
use mission::{
    captain::{self, Order, View, trial},
    station::Site,
    trade::market::{GOODS, Good},
};
use sim::ShipId;
use std::{io, path::Path, sync::Arc};

/// Folder of the project in the program folder.
pub const FOLDER: &str = "captain";
/// The file the ship looks for.
pub const MAIN: &str = "captain.rs";
/// The content of a new `captain.rs`.
pub const TEMPLATE: Text = Text::new(include_str!("template.rs"), include_str!("template_en.rs"));

/// The files the game compiles in front of the program.
const FRAME: &str =
    concat!(include_str!("../frame.rs"), include_str!("api.rs"), include_str!("glue.rs"),);

/// Numbers the program is given.
const INPUTS: usize = 143;

/// What is particular to this project.
pub static KIND: Kind = Kind {
    folder: FOLDER,
    main: MAIN,
    template: TEMPLATE,
    frame: FRAME,
    package: "trade-captain",
    struct_name: "Captain",
    idle: "Order::Wait",
    heading: Text::new("HANDELSKAPITÄN · freiwillig", "TRADE CAPTAIN · optional"),
    passed: Text::new(
        "Probe bestanden. Umschalt+H oder der Knopf hier gibt deinem Kapitän das Schiff.",
        "Trial passed. Shift+H or the button here gives your captain the ship.",
    ),
    too_long: Text::new(
        "Dein Programm wird bei einem Aufruf nicht fertig, wahrscheinlich eine Endlosschleife. \
         step muss jedes Mal sofort antworten: Merk dir in self, wie weit du bist, statt in \
         einer Schleife auf das Schiff zu warten.",
        "Your program does not finish a call, probably an endless loop. step has to answer right \
         away every time: keep in self how far you are instead of waiting for the ship in a loop.",
    ),
    goals: &texts::GOALS,
    inputs: INPUTS,
    outputs: 3,
    try_out,
};

fn try_out(machine: Arc<Machine>, ship: ShipId) -> Report {
    let report = trial::run(machine.clone(), ship);
    if report.failure == Some(trial::Failure::TooMuchWork) {
        machine.overworked();
    }
    Report::Captain(report)
}

/// Opens the captain's project below the program folder, creating what is missing.
///
/// # Errors
///
/// If the folder or a file cannot be written.
pub fn open(programs: &Path, ship: ShipId) -> io::Result<project::Project> {
    project::Project::open_kind(&KIND, programs, ship)
}

/// A built captain and how it did in the trial.
pub type Tried = (Arc<dyn captain::CaptainProgram>, trial::Report);

/// Builds and tries files without a folder; for tests and tools.
///
/// # Errors
///
/// The problem of compiling or loading, and the file of its line.
pub fn build_program(files: &[(&str, &str)], ship: ShipId) -> Result<Tried, project::Refused> {
    let (program, report) = project::build_kind(&KIND, files, ship)?;
    let Report::Captain(report) = report else { unreachable!("the captain's trial") };
    Ok((program, report))
}

fn site_code(site: Option<Site>) -> f64 {
    site.and_then(|s| Site::ALL.iter().position(|&x| x == s)).map_or(0.0, |i| (i + 1) as f64)
}

/// The numbers of the view, in the order the glue reads them.
pub(crate) fn encode(view: &View) -> Vec<f64> {
    let mut n = vec![0.0; INPUTS];
    n[0] = site_code(view.docked);
    n[1] = site_code(view.near);
    n[2] = view.money as f64;
    n[3] = view.debt as f64;
    n[4] = f64::from(view.hold);
    n[5] = view.fuel;
    n[6] = view.tank;
    n[7] = f64::from(view.hull);
    n[8] = view.day;
    n[9] = view.time;
    n[10] = f64::from(u8::from(view.can_dock));
    n[11] = match view.last {
        captain::Last::Nothing => 0.0,
        captain::Last::Running => 1.0,
        captain::Last::Done => 2.0,
        captain::Last::Refused(why) => 2.0 + why.code() as f64,
    };
    for g in 0..GOODS {
        n[13 + g] = f64::from(view.cargo[g]);
    }
    for (p, distance) in view.distance.iter().enumerate() {
        n[19 + p] = distance / 1e3;
    }
    if let Some(quotes) = view.here {
        n[12] = 1.0;
        for (g, q) in quotes.iter().enumerate() {
            let values = [q.buy as f64, q.sell as f64, f64::from(q.stock), f64::from(q.wanted)];
            n[23 + 4 * g..27 + 4 * g].copy_from_slice(&values);
        }
    }
    for (p, row) in view.seen.iter().enumerate() {
        for (g, seen) in row.iter().enumerate() {
            if let Some(s) = seen {
                let i = 47 + 4 * (GOODS * p + g);
                n[i..i + 4].copy_from_slice(&[1.0, s.buy as f64, s.sell as f64, s.days_ago]);
            }
        }
    }
    n
}

/// The order the module answered.
pub(crate) fn decode(out: &[f64]) -> Order {
    let &[kind, a, b] = out else { return Order::Wait };
    let site = Site::ALL.get(a as usize).copied();
    let good = Good::ALL.get(a as usize).copied();
    let tonnes = b as u32;
    match (kind as u32, site, good) {
        (1, Some(site), _) => Order::FlyTo(site),
        (2, ..) => Order::Dock,
        (3, ..) => Order::Undock,
        (4, _, Some(good)) => Order::Buy(good, tonnes),
        (5, _, Some(good)) => Order::Sell(good, tonnes),
        (6, ..) => Order::Refuel,
        _ => Order::Wait,
    }
}
