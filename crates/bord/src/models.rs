//! Model programs for all chapters and projects, for the test game (argument `test`): with them
//! every system of the ship works at once.

use crate::{PROGRESS_FILE, System, autopilot, captain, docking, save_progress};
use std::{fs, io, path::Path};

/// The solved file of a chapter.
fn chapter(system: System) -> &'static str {
    match system {
        System::EmergencyPower => include_str!("../models/emergency_power.rs"),
        System::ManualControl => include_str!("../models/manual_control.rs"),
        System::Attitude => include_str!("../models/attitude.rs"),
        System::Engine => include_str!("../models/engine.rs"),
        System::Scanner => include_str!("../models/scanner.rs"),
        System::Defence => include_str!("../models/defence.rs"),
        System::Solar => include_str!("../models/solar.rs"),
        System::Tractor => include_str!("../models/tractor.rs"),
    }
}

/// Folder, file and model of the three projects.
const PROJECTS: [(&str, &str, &str); 3] = [
    (docking::FOLDER, docking::MAIN, include_str!("../models/docking.rs")),
    (captain::FOLDER, captain::MAIN, include_str!("../models/captain.rs")),
    (autopilot::FOLDER, autopilot::MAIN, include_str!("../models/autopilot.rs")),
];

/// Fills `folder` with the model programs and the progress of a finished story, unless there is a
/// progress already: then it stays as it is, with whatever has been changed in it. Returns whether
/// it has written.
pub fn set_up(folder: &Path) -> io::Result<bool> {
    if folder.join(PROGRESS_FILE).exists() {
        return Ok(false);
    }
    fs::create_dir_all(folder)?;
    for system in System::ALL {
        fs::write(folder.join(system.chapter().file), chapter(system))?;
    }
    for (name, file, source) in PROJECTS {
        fs::create_dir_all(folder.join(name))?;
        fs::write(folder.join(name).join(file), source)?;
    }
    // Last: a folder that was only half filled is filled again.
    save_progress(folder, &[[true; 3]; System::COUNT])?;
    Ok(true)
}
