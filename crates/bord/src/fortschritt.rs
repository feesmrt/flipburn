//! Was schon geschafft ist, in `fortschritt.json` neben den Programmen.

use crate::System;
use serde_json::{Map, Value};
use std::{fs, io, path::Path};

pub const FORTSCHRITT: &str = "fortschritt.json";

/// Geschaffte Aufgaben je System, in der Reihenfolge von [`System::ALLE`].
pub type Stand = [[bool; 3]; System::ANZAHL];

fn schluessel(system: System) -> &'static str {
    system.kapitel().datei.trim_end_matches(".rs")
}

/// Fehlt die Datei oder stört etwas darin, gilt: noch nichts geschafft.
pub fn lade_stand(ordner: &Path) -> Stand {
    let mut stand = Stand::default();
    let json: Value = fs::read(ordner.join(FORTSCHRITT))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or(Value::Null);
    for system in System::ALLE {
        for (i, geschafft) in stand[system.nummer()].iter_mut().enumerate() {
            *geschafft = json[schluessel(system)][i].as_bool().unwrap_or(false);
        }
    }
    stand
}

/// Über eine Temp-Datei und Umbenennen: nie halb geschrieben.
pub fn speichere_stand(ordner: &Path, stand: &Stand) -> io::Result<()> {
    let json: Map<String, Value> = System::ALLE
        .into_iter()
        .map(|s| (schluessel(s).to_string(), stand[s.nummer()].to_vec().into()))
        .collect();
    crate::datei::schreibe_ganz(&ordner.join(FORTSCHRITT), &Value::Object(json).to_string())
}

/// Von vorn: Programme, Sicherungen und Fortschritt wandern nach
/// `alt-<zeit>`, gelöscht wird nichts. Liefert den Ordner, falls es etwas gab.
pub fn neu_beginnen(ordner: &Path, zeit: u64) -> io::Result<Option<std::path::PathBuf>> {
    let namen: Vec<String> = System::ALLE
        .into_iter()
        .map(|s| s.kapitel().datei)
        .flat_map(|d| [d.to_string(), format!("{d}.sicherung"), format!("{d}.alt")])
        .chain([FORTSCHRITT.to_string()])
        .filter(|n| ordner.join(n).exists())
        .collect();
    if namen.is_empty() {
        return Ok(None);
    }
    // Ein vorhandener Ordner wird nie beschrieben.
    let mut nummer = 0;
    let ziel = loop {
        let zusatz = if nummer == 0 { String::new() } else { format!("-{nummer}") };
        let ziel = ordner.join(format!("alt-{zeit}{zusatz}"));
        match fs::create_dir(&ziel) {
            Ok(()) => break ziel,
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => nummer += 1,
            Err(e) => return Err(e),
        }
    };
    for name in namen {
        fs::rename(ordner.join(&name), ziel.join(&name))?;
    }
    Ok(Some(ziel))
}
