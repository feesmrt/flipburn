//! Save games: one JSON file per slot and mode. Also saving and restoring the
//! programs of the learning mode, and the final restart from scratch.
//!
//! A save game holds `version`, `mode`, `saved_at`, `flight`, `view` and
//! `learning`. Flight and view are only opaque JSON values here; their content
//! is defined by the caller. A file is checked completely before it counts as
//! usable, and everything is written through a temporary file and a rename.

use crate::{
    Document, PROGRESS_FILE, Progress, System,
    editor::sanitize,
    file::{backup_json, backup_path, read_backup, save_text, write_atomic},
    progress::{is_old_folder, key, program_names},
    save_progress,
};
use lang::{Lang, t};
use serde_json::{Map, Value, json};
use std::{fs, io, path::Path};

/// Changes with the structure of the file.
const VERSION: u64 = 1;
/// How many numbered slots there are.
pub const SLOTS: u8 = 5;

/// Which of the two ways of playing a save belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// Learning mode "system failure".
    Outage,
    /// Free flight.
    Free,
}

impl Mode {
    fn name(self) -> &'static str {
        match self {
            Self::Outage => "systemausfall",
            Self::Free => "frei",
        }
    }
}

/// A place for a save.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot {
    /// The automatic save.
    Auto,
    /// 1 to [`SLOTS`].
    Number(u8),
}

/// Unsaved text in the terminal and the version of the file it is based on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unsaved {
    /// Content of the file the edit started from.
    pub base: String,
    /// The edited text.
    pub text: String,
}

/// One system's program as stored in a save.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProgramText {
    /// Whose program it is.
    pub system: System,
    /// Content of the file; `None`: there is none.
    pub file: Option<String>,
    /// Open changes in the terminal.
    pub unsaved: Option<Unsaved>,
}

/// What only the learning mode has.
#[derive(Clone, Debug, PartialEq)]
pub struct Learning {
    /// Solved tasks.
    pub progress: Progress,
    /// Battery in kWh.
    pub charge: f64,
    /// The tab in the terminal.
    pub active: System,
    /// Every system exactly once.
    pub programs: Vec<ProgramText>,
}

/// The content of one slot.
#[derive(Clone, Debug, PartialEq)]
pub struct SaveGame {
    /// Seconds since 1970.
    pub saved_at: u64,
    /// `None` after a crash.
    pub flight: Option<Value>,
    /// Camera and view settings.
    pub view: Value,
    /// Set exactly for [`Mode::Outage`].
    pub learning: Option<Learning>,
}

/// What [`read_slot`] found.
#[derive(Clone, Debug, PartialEq)]
pub enum SlotState {
    /// No file.
    Empty,
    /// With the reason.
    Unreadable(String),
    /// A valid save.
    Used(Box<SaveGame>),
}

fn invalid(why: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, why)
}

fn file_name(mode: Mode, slot: Slot) -> io::Result<String> {
    let slot = match slot {
        Slot::Auto => "auto".to_string(),
        Slot::Number(n) if (1..=SLOTS).contains(&n) => n.to_string(),
        Slot::Number(n) => {
            return Err(invalid(&t!(
                format!("Platz {n} gibt es nicht"),
                format!("there is no slot {n}")
            )));
        }
    };
    Ok(format!("{}-{slot}.json", mode.name()))
}

/// Every system exactly once: otherwise something would be left over on loading
/// or be written twice.
fn check(learning: &Learning) -> Result<(), &'static str> {
    let complete = learning.programs.len() == System::COUNT
        && System::ALL.iter().all(|&s| learning.programs.iter().any(|p| p.system == s));
    if !complete {
        return Err(t!("die Programme sind unvollständig", "the programs are incomplete"));
    }
    if !learning.charge.is_finite() {
        return Err(t!("die Batterie hat keinen Wert", "the battery has no value"));
    }
    Ok(())
}

fn learning_json(learning: &Learning) -> Value {
    let progress: Map<String, Value> = System::ALL
        .into_iter()
        .map(|s| (key(s).to_string(), learning.progress[s.number()].to_vec().into()))
        .collect();
    let programs: Map<String, Value> = learning
        .programs
        .iter()
        .map(|p| {
            let unsaved = p.unsaved.as_ref().map(|u| json!({ "base": u.base, "text": u.text }));
            (key(p.system).to_string(), json!({ "file": p.file, "unsaved": unsaved }))
        })
        .collect();
    json!({
        "progress": progress,
        "charge": learning.charge,
        "active": key(learning.active),
        "programs": programs,
    })
}

/// A field that must be there, even though it may be `null`.
fn field<'a>(value: &'a Value, name: &str) -> Result<&'a Value, String> {
    value.get(name).ok_or_else(|| t!(format!("„{name}“ fehlt"), format!("\"{name}\" is missing")))
}

fn text(value: &Value, name: &str) -> Result<String, String> {
    let found = field(value, name)?.as_str().map(String::from);
    found.ok_or_else(|| t!(format!("„{name}“ ist kein Text"), format!("\"{name}\" is not text")))
}

fn parse_program(system: System, value: &Value) -> Result<ProgramText, String> {
    let file = match field(value, "file")? {
        Value::Null => None,
        _ => Some(text(value, "file")?),
    };
    let unsaved = match field(value, "unsaved")? {
        Value::Null => None,
        u => Some(Unsaved { base: text(u, "base")?, text: text(u, "text")? }),
    };
    Ok(ProgramText { system, file, unsaved })
}

fn parse_learning(value: &Value) -> Result<Learning, String> {
    let (solved, texts) = (field(value, "progress")?, field(value, "programs")?);
    let mut progress = Progress::default();
    let mut programs = Vec::new();
    if !solved.is_object() || !texts.is_object() {
        return Err(t!("die Programme sind unvollständig", "the programs are incomplete").into());
    }
    for system in System::ALL {
        // If a system is missing altogether, the save is older than its chapter.
        if let Some(tasks) = solved.get(key(system)) {
            progress[system.number()] = serde_json::from_value(tasks.clone())
                .map_err(|_| t!("der Fortschritt stimmt nicht", "the progress is not right"))?;
        }
        programs.push(match texts.get(key(system)) {
            Some(program) => parse_program(system, program)?,
            None => ProgramText { system, file: None, unsaved: None },
        });
    }
    let active = text(value, "active")?;
    let active = System::ALL.into_iter().find(|&s| key(s) == active);
    let learning = Learning {
        progress,
        charge: field(value, "charge")?
            .as_f64()
            .ok_or(t!("die Batterie hat keinen Wert", "the battery has no value"))?,
        active: active.ok_or(t!("der Reiter ist unbekannt", "the tab is unknown"))?,
        programs,
    };
    check(&learning)?;
    Ok(learning)
}

fn other_mode() -> String {
    t!("der Stand gehört zu einem anderen Modus", "the save belongs to another mode").into()
}

fn parse(mode: Mode, bytes: &[u8]) -> Result<SaveGame, String> {
    let json: Value = serde_json::from_slice(bytes).map_err(|_| {
        t!("die Datei ist beschädigt oder unvollständig", "the file is damaged or incomplete")
    })?;
    if field(&json, "version")?.as_u64() != Some(VERSION) {
        return Err(t!(
            "der Stand stammt aus einer anderen Version",
            "the save is from another version"
        )
        .into());
    }
    if field(&json, "mode")?.as_str() != Some(mode.name()) {
        return Err(other_mode());
    }
    let learning = match (mode, field(&json, "learning")?) {
        (Mode::Outage, value) => Some(parse_learning(value)?),
        (Mode::Free, Value::Null) => None,
        (Mode::Free, _) => return Err(other_mode()),
    };
    Ok(SaveGame {
        saved_at: field(&json, "saved_at")?
            .as_u64()
            .ok_or(t!("der Zeitpunkt stimmt nicht", "the time is not right"))?,
        flight: Some(field(&json, "flight")?.clone()).filter(|f| !f.is_null()),
        view: field(&json, "view")?.clone(),
        learning,
    })
}

/// Only a missing file counts as empty.
pub fn read_slot(folder: &Path, mode: Mode, slot: Slot) -> SlotState {
    let name = match file_name(mode, slot) {
        Ok(name) => name,
        Err(e) => return SlotState::Unreadable(e.to_string()),
    };
    match fs::read(folder.join(name)) {
        Ok(bytes) => match parse(mode, &bytes) {
            Ok(game) => SlotState::Used(Box::new(game)),
            Err(why) => SlotState::Unreadable(why),
        },
        Err(e) if e.kind() == io::ErrorKind::NotFound => SlotState::Empty,
        Err(e) => SlotState::Unreadable(t!(
            format!("die Datei lässt sich nicht lesen ({e})"),
            format!("the file cannot be read ({e})")
        )),
    }
}

/// Writes only what [`read_slot`] will read again.
///
/// # Errors
///
/// For a slot number out of range, a save that does not fit the mode or is
/// incomplete, and for I/O failures.
pub fn write_slot(folder: &Path, mode: Mode, slot: Slot, game: &SaveGame) -> io::Result<()> {
    let name = file_name(mode, slot)?;
    if game.learning.is_some() != (mode == Mode::Outage) {
        return Err(invalid(t!(
            "der Stand passt nicht zum Modus",
            "the save does not fit the mode"
        )));
    }
    if let Some(learning) = &game.learning {
        check(learning).map_err(invalid)?;
    }
    let json = json!({
        "version": VERSION,
        "mode": mode.name(),
        "saved_at": game.saved_at,
        "flight": game.flight,
        "view": game.view,
        "learning": game.learning.as_ref().map(learning_json),
    });
    fs::create_dir_all(folder)?;
    write_atomic(&folder.join(name), &json.to_string())
}

/// An empty slot is not an error.
pub fn delete_slot(folder: &Path, mode: Mode, slot: Slot) -> io::Result<()> {
    match fs::remove_file(folder.join(file_name(mode, slot)?)) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

fn read_optional(path: &Path) -> io::Result<Option<Vec<u8>>> {
    match fs::read(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => {
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            Err(io::Error::new(e.kind(), format!("{name}: {e}")))
        }
    }
}

/// The programs of all systems, also those of the locked chapters. Without a
/// document the backup file counts. A file that cannot be read is an error:
/// saved as "no file", loading would delete it.
pub fn collect_programs<'a>(
    folder: &Path,
    documents: impl IntoIterator<Item = (System, &'a Document)>,
) -> io::Result<Vec<ProgramText>> {
    let documents: Vec<(System, &Document)> = documents.into_iter().collect();
    System::ALL
        .into_iter()
        .map(|system| {
            let path = folder.join(system.chapter().file);
            let file = read_optional(&path)?.map(|b| String::from_utf8_lossy(&b).into_owned());
            let unsaved = match documents.iter().find(|d| d.0 == system) {
                Some((_, document)) => document.open_edit(),
                None => read_backup(&path),
            };
            let unsaved = unsaved.map(|(base, text)| Unsaved { base, text });
            Ok(ProgramText { system, file, unsaved })
        })
        .collect()
}

/// What is not UTF-8 is not stored faithfully in the save game: keep it first.
fn keep_foreign_bytes(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if std::str::from_utf8(bytes).is_err() {
        fs::copy(path, path.with_extension("rs.alt"))?;
    }
    Ok(())
}

/// Restores files, backups and progress. Existing [`Document`]s are stale
/// afterwards: create them anew and do not poll them any more, otherwise they
/// overwrite the backups.
///
/// # Errors
///
/// For an incomplete `learning` and for I/O failures.
pub fn restore_programs(folder: &Path, learning: &Learning) -> io::Result<()> {
    check(learning).map_err(invalid)?;
    fs::create_dir_all(folder)?;
    // Look at everything first: if that fails, nothing has been changed yet.
    let mut current = Vec::new();
    for program in &learning.programs {
        let path = folder.join(program.system.chapter().file);
        let file = read_optional(&path)?;
        let backup = read_optional(&backup_path(&path))?;
        current.push((program, path, file, backup));
    }
    // Write first, then remove: if writing breaks off, nothing is gone.
    for (program, path, file, backup) in &current {
        if let Some(text) = &program.file {
            // Unchanged files keep their bytes.
            if file.as_deref().is_none_or(|b| String::from_utf8_lossy(b) != text.as_str()) {
                save_text(path, text)?;
            }
        }
        if let Some(unsaved) = &program.unsaved {
            let json = backup_json(&unsaved.base, &unsaved.text);
            if backup.as_deref() != Some(json.as_bytes()) {
                write_atomic(&backup_path(path), &json)?;
            }
        }
    }
    save_progress(folder, &learning.progress)?;
    for (program, path, file, backup) in &current {
        if let (None, Some(bytes)) = (&program.file, file) {
            keep_foreign_bytes(path, bytes)?;
            fs::remove_file(path)?;
        }
        if program.unsaved.is_none() && backup.is_some() {
            fs::remove_file(backup_path(path))?;
        }
    }
    Ok(())
}

/// Nothing solved and nothing of one's own written.
pub fn is_untouched(learning: &Learning) -> bool {
    learning.progress == Progress::default()
        && learning.programs.iter().all(|p| {
            let template = p.system.chapter().template;
            let own = p.file.as_deref().filter(|f| !f.trim().is_empty());
            let is_template = |f| {
                let f = sanitize(f);
                Lang::ALL.into_iter().any(|l| sanitize(template.pick(l)) == f)
            };
            p.unsaved.is_none() && own.is_none_or(is_template)
        })
}

/// How long ago the save was made; both times in seconds since 1970.
pub fn age(saved_at: u64, now: u64) -> String {
    match now.saturating_sub(saved_at) {
        0..60 => t!("gerade eben", "just now").into(),
        s @ 60..3600 => t!(format!("vor {} min", s / 60), format!("{} min ago", s / 60)),
        s @ 3600..86_400 => t!(format!("vor {} h", s / 3600), format!("{} h ago", s / 3600)),
        s @ 86_400..172_800 => {
            t!(format!("vor {} Tag", s / 86_400), format!("{} day ago", s / 86_400))
        }
        s => t!(format!("vor {} Tagen", s / 86_400), format!("{} days ago", s / 86_400)),
    }
}

/// Removes what is there. An error is noted, the first one wins.
fn remove(path: &Path, failed: &mut io::Result<()>) {
    // A symbolic link is removed itself, never its target.
    if let Err(e) = fs::remove_file(path)
        && e.kind() != io::ErrorKind::NotFound
        && failed.is_ok()
    {
        *failed = Err(io::Error::new(e.kind(), format!("{}: {e}", path.display())));
    }
}

fn erase_programs(folder: &Path, failed: &mut io::Result<()>) {
    for name in program_names(folder) {
        remove(&folder.join(name), failed);
    }
    // Left over from a crash in the middle of writing: `<name>.<number>.tmp`.
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        if entry.file_name().to_str().is_some_and(is_leftover) {
            remove(&entry.path(), failed);
        }
    }
}

fn is_leftover(name: &str) -> bool {
    let Some((name, number)) = name.strip_suffix(".tmp").and_then(|n| n.rsplit_once('.')) else {
        return false;
    };
    let program = name.strip_suffix(".sicherung").unwrap_or(name);
    number.parse::<u32>().is_ok()
        && (name == PROGRESS_FILE || System::ALL.iter().any(|s| s.chapter().file == program))
}

/// Deletes programs, backups and progress for good, also in the `alt-…`
/// folders. Known names only.
///
/// The order matters if it breaks off: first the old folders and the old German
/// names (otherwise the next start would convert them to the new ones), the
/// progress last. So at most progress without code remains, and the next attempt
/// cleans up; the other way round, chapter 1 would be left with old code.
///
/// # Errors
///
/// The first failure; the remaining files are still tried.
pub fn erase(folder: &Path) -> io::Result<()> {
    let entries = match fs::read_dir(folder) {
        Ok(entries) => entries,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e),
    };
    let mut failed = Ok(());
    for entry in entries.flatten() {
        // `file_type` does not follow a link.
        let is_folder = entry.file_type().is_ok_and(|t| t.is_dir());
        if is_folder && entry.file_name().to_str().is_some_and(is_old_folder) {
            let old = entry.path();
            erase_programs(&old, &mut failed);
            remove(&old.join(PROGRESS_FILE), &mut failed);
            // Succeeds only if nothing of the player's own is left in it.
            let _ = fs::remove_dir(old);
        }
    }
    erase_programs(folder, &mut failed);
    // The docking project is the player's own work in several files: it moves aside.
    if folder.join(crate::docking::FOLDER).is_dir() {
        let now = std::time::UNIX_EPOCH.elapsed().map_or(0, |d| d.as_secs());
        let moved = crate::progress::old_folder(folder, now)
            .and_then(|target| crate::docking::project::set_aside(folder, &target));
        if failed.is_ok() {
            failed = moved;
        }
    }
    remove(&folder.join(PROGRESS_FILE), &mut failed);
    failed
}
