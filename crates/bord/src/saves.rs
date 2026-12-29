//! Spielstände: eine JSON-Datei je Platz und Modus. Dazu die Programme des
//! Lernmodus mitsichern und zurückholen, und der endgültige Neustart.
//!
//! Der Flug und die Ansicht sind hier nur undurchsichtige JSON-Werte.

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

/// Ändert sich mit dem Aufbau der Datei.
const VERSION: u64 = 1;
/// So viele nummerierte Plätze gibt es.
pub const SLOTS: u8 = 5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// Lernmodus „Systemausfall“.
    Outage,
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot {
    Auto,
    /// 1 bis [`SLOTS`].
    Number(u8),
}

/// Ungespeicherter Text im Terminal und der Stand der Datei, auf dem er beruht.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unsaved {
    pub base: String,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProgramText {
    pub system: System,
    /// Inhalt der Datei; `None`: Es gibt keine.
    pub file: Option<String>,
    pub unsaved: Option<Unsaved>,
}

/// Was nur der Lernmodus hat.
#[derive(Clone, Debug, PartialEq)]
pub struct Learning {
    pub progress: Progress,
    /// Batterie in kWh.
    pub charge: f64,
    /// Der Reiter im Terminal.
    pub active: System,
    /// Jedes System genau einmal.
    pub programs: Vec<ProgramText>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SaveGame {
    /// Sekunden seit 1970.
    pub saved_at: u64,
    /// `None` nach einem Absturz.
    pub flight: Option<Value>,
    pub view: Value,
    pub learning: Option<Learning>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum SlotState {
    Empty,
    /// Mit dem Grund.
    Unreadable(String),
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

/// Jedes System genau einmal: Sonst bliebe beim Laden etwas stehen oder würde
/// zweimal geschrieben.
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

/// Ein Feld, das da sein muss, auch wenn es `null` sein darf.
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
        // Fehlt ein System ganz, ist der Stand älter als sein Kapitel.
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

/// Nur eine fehlende Datei ist leer.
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

/// Schreibt nur, was [`read_slot`] auch wieder liest.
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

/// Ein leerer Platz ist kein Fehler.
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

/// Die Programme aller Systeme, auch die der gesperrten Kapitel. Ohne Dokument
/// zählt die Sicherungsdatei. Eine Datei, die sich nicht lesen lässt, ist ein
/// Fehler: Als „keine Datei“ gesichert, würde Laden sie löschen.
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

/// Was kein UTF-8 ist, steht im Spielstand nicht getreu: vorher aufheben.
fn keep_foreign_bytes(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if std::str::from_utf8(bytes).is_err() {
        fs::copy(path, path.with_extension("rs.alt"))?;
    }
    Ok(())
}

/// Stellt Dateien, Sicherungen und Fortschritt her. Vorhandene
/// [`Document`]s sind danach veraltet: neu anlegen, nicht mehr abfragen, sonst
/// überschreiben sie die Sicherungen.
pub fn restore_programs(folder: &Path, learning: &Learning) -> io::Result<()> {
    check(learning).map_err(invalid)?;
    fs::create_dir_all(folder)?;
    // Erst alles ansehen: Scheitert das, ist noch nichts verändert.
    let mut current = Vec::new();
    for program in &learning.programs {
        let path = folder.join(program.system.chapter().file);
        let file = read_optional(&path)?;
        let backup = read_optional(&backup_path(&path))?;
        current.push((program, path, file, backup));
    }
    // Erst schreiben, dann entfernen: Bricht das Schreiben ab, ist nichts weg.
    for (program, path, file, backup) in &current {
        if let Some(text) = &program.file {
            // Unveränderte Dateien behalten ihre Bytes.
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

/// Weder etwas geschafft noch etwas Eigenes geschrieben.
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

/// Wie lange der Stand her ist; beide Zeiten in Sekunden seit 1970.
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

/// Entfernt, was da ist. Ein Fehler wird gemerkt, der erste gewinnt.
fn remove(path: &Path, failed: &mut io::Result<()>) {
    // Eine Verknüpfung wird selbst entfernt, nie ihr Ziel.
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
    // Reste eines Absturzes mitten im Schreiben: `<Name>.<Zahl>.tmp`.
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

/// Löscht Programme, Sicherungen und Fortschritt endgültig, auch in den
/// `alt-…`-Ordnern. Nur bekannte Namen.
///
/// Reihenfolge für den Abbruch: erst die alten Ordner und die alten deutschen
/// Namen (sonst stellte der nächste Start sie auf die neuen um), der
/// Fortschritt zuletzt. So bleibt höchstens Fortschritt ohne Code, und der
/// nächste Versuch räumt auf; andersherum stünde Kapitel 1 mit altem Code da.
pub fn erase(folder: &Path) -> io::Result<()> {
    let entries = match fs::read_dir(folder) {
        Ok(entries) => entries,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e),
    };
    let mut failed = Ok(());
    for entry in entries.flatten() {
        // `file_type` folgt keiner Verknüpfung.
        let is_folder = entry.file_type().is_ok_and(|t| t.is_dir());
        if is_folder && entry.file_name().to_str().is_some_and(is_old_folder) {
            let old = entry.path();
            erase_programs(&old, &mut failed);
            remove(&old.join(PROGRESS_FILE), &mut failed);
            // Gelingt nur, wenn nichts Eigenes mehr darin liegt.
            let _ = fs::remove_dir(old);
        }
    }
    erase_programs(folder, &mut failed);
    remove(&folder.join(PROGRESS_FILE), &mut failed);
    failed
}
