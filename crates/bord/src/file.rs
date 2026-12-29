//! The file behind the terminal: keeping it in step with what happens outside
//! the game, and saving without ever losing a version.
//!
//! [`Document`] holds the editor, the last known content on disk and, if both
//! sides changed, the external version until the player decides. Unsaved text
//! is backed up next to the file (`<name>.sicherung`, JSON with the keys
//! `basis` and `text`); writes go through a temporary file and a rename.

use crate::{Editor, System, TEMPLATE, editor::sanitize};
use lang::{Lang, Text, t};
use serde_json::Value;
use std::{
    fs, io,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

/// How often it checks whether the file has changed.
const TICK: Duration = Duration::from_millis(250);
/// Unsaved text is backed up at most this often.
const BACKUP_EVERY: Duration = Duration::from_millis(500);

/// One player file as open in the terminal.
pub struct Document {
    /// The text being edited, with cursor and undo history.
    pub editor: Editor,
    path: PathBuf,
    template: Text,
    /// The text stored in the backup file, if there is one.
    backed_up: Option<Vec<char>>,
    last_backup: Option<Instant>,
    /// The last known content on disk.
    on_disk: Vec<char>,
    /// Changed outside while unsaved text exists here.
    external: Option<Vec<char>>,
    last_read: Option<Instant>,
}

fn read_text(path: &Path) -> Option<Vec<char>> {
    let text = sanitize(&String::from_utf8_lossy(&fs::read(path).ok()?));
    // While being overwritten the file is briefly empty.
    text.iter().any(|c| !c.is_whitespace()).then_some(text)
}

/// Unsaved text goes next to the file, together with the version of the file it
/// is based on.
pub(crate) fn backup_path(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(".sicherung");
    name.into()
}

/// Content of the backup file.
pub(crate) fn backup_json(base: &str, text: &str) -> String {
    serde_json::json!({ "basis": base, "text": text }).to_string()
}

/// Base and text from the backup file next to `path`, if it is usable.
pub(crate) fn read_backup(path: &Path) -> Option<(String, String)> {
    let bytes = fs::read(backup_path(path)).ok()?;
    let json: Value = serde_json::from_slice(&bytes).ok()?;
    Some((json["basis"].as_str()?.into(), json["text"].as_str()?.into()))
}

/// Via a temporary file next to the target and a rename.
pub(crate) fn write_atomic(target: &Path, text: &str) -> io::Result<()> {
    let mut temp = target.as_os_str().to_owned();
    temp.push(format!(".{}.tmp", std::process::id()));
    let temp = PathBuf::from(temp);
    let result = fs::write(&temp, text).and_then(|()| fs::rename(&temp, target));
    if result.is_err() {
        // If it never came into being there is nothing to clean up.
        let _ = fs::remove_file(&temp);
    }
    result
}

/// Via a temporary file and a rename, so the file is never half written. Follows
/// a symbolic link; a file that is not valid UTF-8 is first copied to `.rs.alt`.
pub(crate) fn save_text(path: &Path, text: &str) -> io::Result<()> {
    let target = fs::canonicalize(path).unwrap_or_else(|_| path.into());
    // What is not UTF-8 could not be written back faithfully from here.
    if fs::read(&target).is_ok_and(|b| std::str::from_utf8(&b).is_err()) {
        fs::copy(&target, target.with_extension("rs.alt"))?;
    }
    write_atomic(&target, text)
}

impl Document {
    /// Opens the attitude control file.
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self::with_template(path, TEMPLATE)
    }

    /// Opens a file; `template` supplies the content while the file is missing
    /// or empty, without creating it. Restores a backup of unsaved text.
    pub fn with_template(path: impl Into<PathBuf>, template: Text) -> Self {
        let path = path.into();
        let on_disk = read_text(&path).unwrap_or_else(|| sanitize(template.get()));
        let mut editor = Editor::new(&on_disk.iter().collect::<String>());
        editor.go_to_task_function();
        let mut terminal = Self {
            editor,
            path,
            template,
            backed_up: None,
            last_backup: None,
            on_disk,
            external: None,
            last_read: None,
        };
        terminal.restore_backup();
        // If writing fails, the old template stays; it is just as valid.
        let _ = terminal.follow_language();
        terminal
    }

    /// After switching the language: an unchanged template of the other language
    /// is replaced by that of the current one and saved. Own code, even a single
    /// changed character, unsaved text and conflicts stay as they are. `true`
    /// if it was replaced.
    ///
    /// # Errors
    ///
    /// A message for the player if writing fails; terminal and file then stay
    /// unchanged.
    pub fn follow_language(&mut self) -> Result<bool, String> {
        self.sync();
        if self.is_unsaved() || self.has_conflict() {
            return Ok(false);
        }
        let wanted = self.template.get();
        let other_template = Lang::ALL.into_iter().any(|l| {
            let template = self.template.pick(l);
            template != wanted && sanitize(template) == self.on_disk
        });
        if !other_template {
            return Ok(false);
        }
        // A missing file is not created here.
        if self.path.exists() {
            save_text(&self.path, wanted).map_err(|e| save_error(&e))?;
        }
        self.editor.replace_all(wanted);
        self.on_disk = self.editor.chars().to_vec();
        self.editor.go_to_task_function();
        Ok(true)
    }

    /// Brings back unsaved text from last time. If the file has changed in the
    /// meantime, the player has to decide.
    fn restore_backup(&mut self) {
        let Some((base, text)) = read_backup(&self.path) else { return };
        let (base, text) = (sanitize(&base), sanitize(&text));
        self.backed_up = Some(text.clone());
        if text == self.on_disk {
            self.back_up();
            return;
        }
        // Undo leads back to the content of the file.
        self.editor.replace_all(&text.iter().collect::<String>());
        if base != self.on_disk {
            self.external = Some(std::mem::replace(&mut self.on_disk, base));
        }
    }

    /// Writes unsaved text to the backup file, or removes the backup once there
    /// is nothing left to secure.
    pub fn back_up(&mut self) {
        self.last_backup = Some(Instant::now());
        let backup = backup_path(&self.path);
        if !self.is_unsaved() {
            if self.backed_up.is_some() {
                // If it is already gone there is nothing to do.
                let _ = fs::remove_file(backup);
                self.backed_up = None;
            }
            return;
        }
        if self.backed_up.as_deref() == Some(self.editor.chars()) {
            return;
        }
        let text = self.editor.text();
        let base: String = self.on_disk.iter().collect();
        let json = backup_json(&base, &text);
        // If it fails, the text stays in the terminal; the next tick tries again.
        if write_atomic(&backup, &json).is_ok() {
            self.backed_up = Some(self.editor.chars().to_vec());
        }
    }

    /// The editor text differs from the file on disk.
    pub fn is_unsaved(&self) -> bool {
        self.editor.chars() != self.on_disk
    }

    /// For save games: base and text while something is open. A conflict counts
    /// even when the text happens to equal the base.
    pub(crate) fn open_edit(&self) -> Option<(String, String)> {
        let open = self.is_unsaved() || self.has_conflict();
        open.then(|| (self.on_disk.iter().collect(), self.editor.text()))
    }

    /// The player has to decide which version counts.
    pub fn has_conflict(&self) -> bool {
        self.external.is_some()
    }

    /// Once per frame: looks at the file and backs up unsaved text, each at its
    /// own interval.
    pub fn poll(&mut self) {
        if self.last_read.is_none_or(|t| t.elapsed() >= TICK) {
            self.sync();
        }
        if self.last_backup.is_none_or(|t| t.elapsed() >= BACKUP_EVERY) {
            self.back_up();
        }
    }

    /// Reads the file now. An outside change is taken over if nothing is unsaved
    /// here, otherwise it becomes a conflict.
    pub fn sync(&mut self) {
        self.last_read = Some(Instant::now());
        let Some(disk) = read_text(&self.path) else { return };
        if disk == self.editor.chars() {
            (self.on_disk, self.external) = (disk, None);
        } else if disk == self.on_disk {
            self.external = None;
        } else if self.external.is_none() && !self.is_unsaved() {
            self.editor.replace_all(&disk.iter().collect::<String>());
            self.on_disk = disk;
        } else {
            self.external = Some(disk);
        }
    }

    /// Conflict: the text in the terminal counts; it still has to be saved.
    pub fn keep_mine(&mut self) {
        if let Some(external) = self.external.take() {
            self.on_disk = external;
        }
    }

    /// Conflict: the version from outside counts; undo brings back your own.
    pub fn take_external(&mut self) {
        if let Some(external) = self.external.take() {
            self.editor.replace_all(&external.iter().collect::<String>());
            self.on_disk = external;
        }
    }

    /// Saves and returns the saved text.
    ///
    /// # Errors
    ///
    /// A message for the player if there is an undecided conflict or writing
    /// fails.
    pub fn save(&mut self) -> Result<String, String> {
        self.sync();
        if self.has_conflict() {
            return Err(t!(
                "Nicht gespeichert: Die Datei wurde außerhalb geändert. Entscheide erst, welcher \
                 Stand gilt.",
                "Not saved: the file was changed outside the game. First decide which version \
                 counts."
            )
            .into());
        }
        let text = self.editor.text();
        save_text(&self.path, &text).map_err(|e| save_error(&e))?;
        self.on_disk = self.editor.chars().to_vec();
        self.back_up();
        Ok(text)
    }

    /// Replaces the text with the template, as one undoable step. Does not save.
    pub fn reset_to_template(&mut self) {
        self.editor.replace_all(self.template.get());
    }
}

fn save_error(e: &io::Error) -> String {
    t!(
        format!(
            "Speichern ging nicht ({e}). Dein Text bleibt im Terminal. Ist die Datei \
             schreibgeschützt oder von einem anderen Programm gesperrt?"
        ),
        format!(
            "Saving failed ({e}). Your text stays in the terminal. Is the file read-only or \
             locked by another program?"
        )
    )
}

/// Brings the function of the open task into view: when the terminal opens, when
/// the tab changes and when a new task comes up.
#[derive(Default)]
pub struct Jump {
    shown: Option<(System, Option<usize>)>,
}

impl Jump {
    /// After opening or switching nothing counts as shown.
    pub fn reset(&mut self) {
        self.shown = None;
    }

    /// Once per frame. A new task does not take the cursor away from someone who
    /// is typing or has selected something.
    pub fn follow(&mut self, system: System, task: Option<usize>, path: &mut Document) {
        let current = Some((system, task));
        if self.shown == current {
            return;
        }
        let elsewhere = self.shown.is_none_or(|g| g.0 != system);
        self.shown = current;
        let Some(number) = task else { return };
        if path.editor.selection().is_none() && (elsewhere || !path.is_unsaved()) {
            path.editor.go_to_function(system.chapter().tasks[number].function);
        }
    }
}
