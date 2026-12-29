//! Was schon geschafft ist, in `fortschritt.json` neben den Programmen.

use crate::System;
use serde_json::{Map, Value};
use std::{fs, io, path::Path};

pub const PROGRESS_FILE: &str = "fortschritt.json";

/// Geschaffte Aufgaben je System, in der Reihenfolge von [`System::ALL`].
pub type Progress = [[bool; 3]; System::COUNT];

pub(crate) fn key(system: System) -> &'static str {
    system.chapter().file.trim_end_matches(".rs")
}

/// So hießen die Schlüssel früher.
fn old_key(system: System) -> Option<&'static str> {
    crate::migration::old_file(system).map(|d| d.trim_end_matches(".rs"))
}

/// Fehlt die Datei oder stört etwas darin, gilt: noch nichts geschafft.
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

/// Über eine Temp-Datei und Umbenennen: nie halb geschrieben.
pub fn save_progress(folder: &Path, progress: &Progress) -> io::Result<()> {
    let json: Map<String, Value> = System::ALL
        .into_iter()
        .map(|s| (key(s).to_string(), progress[s.number()].to_vec().into()))
        .collect();
    crate::file::write_atomic(&folder.join(PROGRESS_FILE), &Value::Object(json).to_string())
}

/// Alle Namen, unter denen in `folder` Programme des Spielers liegen können:
/// die alten deutschen zuerst, je Name die Datei zuletzt.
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

/// Ein Ordner, den [`start_over`] anlegt: `alt-<Zahl>` oder `alt-<Zahl>-<Zahl>`.
pub(crate) fn is_old_folder(name: &str) -> bool {
    let number = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    name.strip_prefix("alt-").is_some_and(|rest| match rest.split_once('-') {
        Some((time, count)) => number(time) && number(count),
        None => number(rest),
    })
}

/// Von vorn: Programme, Sicherungen und Fortschritt wandern nach
/// `alt-<Zeit>`, gelöscht wird nichts. Liefert den Ordner, falls es etwas gab.
pub fn start_over(folder: &Path, timestamp: u64) -> io::Result<Option<std::path::PathBuf>> {
    let names: Vec<String> = program_names(folder)
        .into_iter()
        .chain([PROGRESS_FILE.to_string()])
        .filter(|n| folder.join(n).exists())
        .collect();
    if names.is_empty() {
        return Ok(None);
    }
    // Ein vorhandener Ordner wird nie beschrieben.
    let mut number = 0;
    let target = loop {
        let suffix = if number == 0 { String::new() } else { format!("-{number}") };
        let target = folder.join(format!("alt-{timestamp}{suffix}"));
        match fs::create_dir(&target) {
            Ok(()) => break target,
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => number += 1,
            Err(e) => return Err(e),
        }
    };
    for name in names {
        fs::rename(folder.join(&name), target.join(&name))?;
    }
    Ok(Some(target))
}
