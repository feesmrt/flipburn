//! Die Datei hinter dem Terminal: abgleichen mit dem, was außerhalb passiert,
//! und speichern, ohne dass dabei ein Stand verloren geht.

use crate::{Editor, System, TEMPLATE, editor::sanitize};
use serde_json::Value;
use std::{
    fs, io,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

/// So oft wird nachgesehen, ob sich die Datei geändert hat.
const TICK: Duration = Duration::from_millis(250);
/// Höchstens so oft wird Ungespeichertes gesichert.
const BACKUP_EVERY: Duration = Duration::from_millis(500);

pub struct Document {
    pub editor: Editor,
    path: PathBuf,
    template: &'static str,
    /// Stand des Texts in der Sicherungsdatei, falls es eine gibt.
    backed_up: Option<Vec<char>>,
    last_backup: Option<Instant>,
    /// Der zuletzt bekannte Stand auf der Platte.
    on_disk: Vec<char>,
    /// Außen geändert, während hier Ungespeichertes liegt.
    external: Option<Vec<char>>,
    last_read: Option<Instant>,
}

fn read_text(path: &Path) -> Option<Vec<char>> {
    let text = sanitize(&String::from_utf8_lossy(&fs::read(path).ok()?));
    // Beim Überschreiben ist die Datei kurz leer.
    text.iter().any(|c| !c.is_whitespace()).then_some(text)
}

/// Ungespeichertes landet daneben, mit dem Stand der Datei, auf dem es beruht.
fn backup_path(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(".sicherung");
    name.into()
}

/// Über eine Temp-Datei daneben und Umbenennen.
pub(crate) fn write_atomic(target: &Path, text: &str) -> io::Result<()> {
    let mut temp = target.as_os_str().to_owned();
    temp.push(format!(".{}.tmp", std::process::id()));
    let temp = PathBuf::from(temp);
    let result = fs::write(&temp, text).and_then(|()| fs::rename(&temp, target));
    if result.is_err() {
        // Ist sie nie entstanden, gibt es nichts aufzuräumen.
        let _ = fs::remove_file(&temp);
    }
    result
}

/// Über eine Temp-Datei daneben und Umbenennen: Die Datei ist nie halb.
fn save_text(path: &Path, text: &str) -> io::Result<()> {
    let target = fs::canonicalize(path).unwrap_or_else(|_| path.into());
    // Was kein UTF-8 ist, ließe sich hier nicht getreu zurückschreiben.
    if fs::read(&target).is_ok_and(|b| std::str::from_utf8(&b).is_err()) {
        fs::copy(&target, target.with_extension("rs.alt"))?;
    }
    write_atomic(&target, text)
}

impl Document {
    /// Für die Lageregelung.
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self::with_template(path, TEMPLATE)
    }

    pub fn with_template(path: impl Into<PathBuf>, template: &'static str) -> Self {
        let path = path.into();
        let on_disk = read_text(&path).unwrap_or_else(|| sanitize(template));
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
        terminal
    }

    /// Holt Ungespeichertes vom letzten Mal. Wurde die Datei inzwischen
    /// geändert, muss der Spieler entscheiden.
    fn restore_backup(&mut self) {
        let Ok(bytes) = fs::read(backup_path(&self.path)) else { return };
        let Ok(json) = serde_json::from_slice::<Value>(&bytes) else { return };
        let (Some(base), Some(text)) = (json["basis"].as_str(), json["text"].as_str()) else {
            return;
        };
        let (base, text) = (sanitize(base), sanitize(text));
        self.backed_up = Some(text.clone());
        if text == self.on_disk {
            self.back_up();
            return;
        }
        // Rückgängig führt zum Stand der Datei zurück.
        self.editor.replace_all(&text.iter().collect::<String>());
        if base != self.on_disk {
            self.external = Some(std::mem::replace(&mut self.on_disk, base));
        }
    }

    /// Schreibt Ungespeichertes in die Sicherungsdatei oder entfernt sie, wenn
    /// es nichts mehr zu sichern gibt.
    pub fn back_up(&mut self) {
        self.last_backup = Some(Instant::now());
        let backup = backup_path(&self.path);
        if !self.is_unsaved() {
            if self.backed_up.is_some() {
                // Ist sie schon weg, ist nichts zu tun.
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
        let json = serde_json::json!({ "basis": base, "text": text }).to_string();
        // Scheitert es, bleibt der Text im Terminal; der nächste Takt versucht
        // es wieder.
        if write_atomic(&backup, &json).is_ok() {
            self.backed_up = Some(self.editor.chars().to_vec());
        }
    }

    pub fn is_unsaved(&self) -> bool {
        self.editor.chars() != self.on_disk
    }

    /// Der Spieler muss entscheiden, welcher Stand gilt.
    pub fn has_conflict(&self) -> bool {
        self.external.is_some()
    }

    /// Einmal je Bild.
    pub fn poll(&mut self) {
        if self.last_read.is_none_or(|t| t.elapsed() >= TICK) {
            self.sync();
        }
        if self.last_backup.is_none_or(|t| t.elapsed() >= BACKUP_EVERY) {
            self.back_up();
        }
    }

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

    /// Konflikt: Der Text im Terminal gilt; gespeichert wird er erst noch.
    pub fn keep_mine(&mut self) {
        if let Some(external) = self.external.take() {
            self.on_disk = external;
        }
    }

    /// Konflikt: Der Stand von außen gilt; Rückgängig holt den eigenen wieder.
    pub fn take_external(&mut self) {
        if let Some(external) = self.external.take() {
            self.editor.replace_all(&external.iter().collect::<String>());
            self.on_disk = external;
        }
    }

    /// Liefert den gespeicherten Text oder eine Meldung für den Spieler.
    pub fn save(&mut self) -> Result<String, String> {
        self.sync();
        if self.has_conflict() {
            return Err("Nicht gespeichert: Die Datei wurde außerhalb geändert. Entscheide erst, \
                        welcher Stand gilt."
                .into());
        }
        let text = self.editor.text();
        save_text(&self.path, &text).map_err(|e| {
            format!(
                "Speichern ging nicht ({e}). Dein Text bleibt im Terminal. Ist die Datei \
                 schreibgeschützt oder von einem anderen Programm gesperrt?"
            )
        })?;
        self.on_disk = self.editor.chars().to_vec();
        self.back_up();
        Ok(text)
    }

    /// Die Vorlage als ein rückgängig machbarer Schritt.
    pub fn reset_to_template(&mut self) {
        self.editor.replace_all(self.template);
    }
}

/// Holt die Funktion der offenen Aufgabe ins Bild: beim Öffnen des Terminals,
/// beim Wechsel des Reiters und wenn eine Aufgabe neu dran ist.
#[derive(Default)]
pub struct Jump {
    shown: Option<(System, Option<usize>)>,
}

impl Jump {
    /// Nach dem Öffnen oder einem Wechsel gilt nichts als gezeigt.
    pub fn reset(&mut self) {
        self.shown = None;
    }

    /// Einmal je Bild. Eine neue Aufgabe nimmt niemandem den Cursor weg, der
    /// gerade schreibt oder etwas ausgewählt hat.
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
