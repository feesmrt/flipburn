//! What has been solved, in `fortschritt.json` next to the programs.
//!
//! The JSON has one key per system (the file name without `.rs`) with three
//! booleans. Keys under the former German names are still read.

use crate::System;
use serde_json::{Map, Value};
use std::{fs, io, path::Path};

/// Name of the progress file in the program folder.
pub const PROGRESS_FILE: &str = "fortschritt.json";

/// Solved tasks per system, in the order of [`System::ALL`].
pub type Progress = [[bool; 3]; System::COUNT];

pub(crate) fn key(system: System) -> &'static str {
    system.chapter().file.trim_end_matches(".rs")
}

/// What the keys used to be called.
fn old_key(system: System) -> Option<&'static str> {
    crate::migration::old_file(system).map(|d| d.trim_end_matches(".rs"))
}

/// If the file is missing or something in it is off, the rule is: nothing solved
/// yet.
pub fn load_progress(folder: &Path) -> Progress {
    let mut progress = Progress::default();
    let json: Value = fs::read(folder.join(PROGRESS_FILE))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or(Value::Null);
    for system in System::ALL {
        for (i, solved) in progress[system.number()].iter_mut().enumerate() {
            let old = old_key(system).and_then(|a| json[a][i].as_bool());
            *solved = json[key(system)][i].as_bool().or(old).unwrap_or(false);
        }
    }
    progress
}

/// Via a temporary file and a rename: never half written.
pub fn save_progress(folder: &Path, progress: &Progress) -> io::Result<()> {
    let json: Map<String, Value> = System::ALL
        .into_iter()
        .map(|s| (key(s).to_string(), progress[s.number()].to_vec().into()))
        .collect();
    crate::file::write_atomic(&folder.join(PROGRESS_FILE), &Value::Object(json).to_string())
}

/// All names under which the player's programs may lie in `folder`: the old
/// German ones first, per name the file itself last.
pub(crate) fn program_names(folder: &Path) -> Vec<String> {
    let old = System::ALL.into_iter().filter_map(crate::migration::old_file);
    old.chain(System::ALL.into_iter().map(|s| s.chapter().file))
        .flat_map(|d| {
            let variants = [format!("{d}.sicherung"), format!("{d}.alt")];
            variants
                .into_iter()
                .chain(crate::migration::kept_files(folder, d))
                .chain([d.to_string()])
        })
        .collect()
}

/// A folder that [`start_over`] creates: `alt-<number>` or
/// `alt-<number>-<number>`.
pub(crate) fn is_old_folder(name: &str) -> bool {
    let number = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    name.strip_prefix("alt-").is_some_and(|rest| match rest.split_once('-') {
        Some((time, count)) => number(time) && number(count),
        None => number(rest),
    })
}

/// From the beginning: programs, backups and progress move to `alt-<time>`,
/// nothing is deleted. Returns the folder, if there was anything.
pub fn start_over(folder: &Path, timestamp: u64) -> io::Result<Option<std::path::PathBuf>> {
    let names: Vec<String> = program_names(folder)
        .into_iter()
        .chain([PROGRESS_FILE.to_string()])
        .filter(|n| folder.join(n).exists())
        .collect();
    if names.is_empty() && !folder.join(crate::docking::FOLDER).is_dir() {
        return Ok(None);
    }
    let target = old_folder(folder, timestamp)?;
    for name in names {
        fs::rename(folder.join(&name), target.join(&name))?;
    }
    crate::docking::project::set_aside(folder, &target)?;
    Ok(Some(target))
}

/// A new `alt-…` folder below `folder`.
pub(crate) fn old_folder(folder: &Path, timestamp: u64) -> io::Result<std::path::PathBuf> {
    // An existing folder is never written into.
    let mut number = 0;
    loop {
        let suffix = if number == 0 { String::new() } else { format!("-{number}") };
        let target = folder.join(format!("alt-{timestamp}{suffix}"));
        match fs::create_dir(&target) {
            Ok(()) => return Ok(target),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => number += 1,
            Err(e) => return Err(e),
        }
    }
}
