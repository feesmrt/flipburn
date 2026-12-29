//! Die Datei hinter dem Terminal: abgleichen mit dem, was außerhalb passiert,
//! und speichern, ohne dass dabei ein Stand verloren geht.

use crate::{Editor, VORLAGE, editor::saeubern};
use std::{
    fs, io,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

/// So oft wird nachgesehen, ob sich die Datei geändert hat.
const TAKT: Duration = Duration::from_millis(250);

pub struct Terminal {
    pub editor: Editor,
    datei: PathBuf,
    /// Der zuletzt bekannte Stand auf der Platte.
    platte: Vec<char>,
    /// Außen geändert, während hier Ungespeichertes liegt.
    aussen: Option<Vec<char>>,
    gelesen: Option<Instant>,
}

fn lies(datei: &Path) -> Option<Vec<char>> {
    let text = saeubern(&String::from_utf8_lossy(&fs::read(datei).ok()?));
    // Beim Überschreiben ist die Datei kurz leer.
    text.iter().any(|c| !c.is_whitespace()).then_some(text)
}

/// Über eine Temp-Datei daneben und Umbenennen: Die Datei ist nie halb.
fn schreibe(datei: &Path, text: &str) -> io::Result<()> {
    let ziel = fs::canonicalize(datei).unwrap_or_else(|_| datei.into());
    // Was kein UTF-8 ist, ließe sich hier nicht getreu zurückschreiben.
    if fs::read(&ziel).is_ok_and(|b| std::str::from_utf8(&b).is_err()) {
        fs::copy(&ziel, ziel.with_extension("rs.alt"))?;
    }
    let neben = ziel.with_extension(format!("rs.{}.tmp", std::process::id()));
    let ergebnis = fs::write(&neben, text).and_then(|()| fs::rename(&neben, &ziel));
    if ergebnis.is_err() {
        // Ist sie nie entstanden, gibt es nichts aufzuräumen.
        let _ = fs::remove_file(&neben);
    }
    ergebnis
}

impl Terminal {
    pub fn neu(datei: impl Into<PathBuf>) -> Self {
        let datei = datei.into();
        let platte = lies(&datei).unwrap_or_else(|| saeubern(VORLAGE));
        let mut editor = Editor::neu(&platte.iter().collect::<String>());
        editor.in_die_funktion();
        Self { editor, datei, platte, aussen: None, gelesen: None }
    }

    pub fn ungespeichert(&self) -> bool {
        self.editor.zeichen() != self.platte
    }

    /// Der Spieler muss entscheiden, welcher Stand gilt.
    pub fn konflikt(&self) -> bool {
        self.aussen.is_some()
    }

    /// Einmal je Bild.
    pub fn poll(&mut self) {
        if self.gelesen.is_none_or(|t| t.elapsed() >= TAKT) {
            self.abgleichen();
        }
    }

    pub fn abgleichen(&mut self) {
        self.gelesen = Some(Instant::now());
        let Some(neu) = lies(&self.datei) else { return };
        if neu == self.editor.zeichen() {
            (self.platte, self.aussen) = (neu, None);
        } else if neu == self.platte {
            self.aussen = None;
        } else if self.aussen.is_none() && !self.ungespeichert() {
            self.editor.ersetze_alles(&neu.iter().collect::<String>());
            self.platte = neu;
        } else {
            self.aussen = Some(neu);
        }
    }

    /// Konflikt: Der Text im Terminal gilt; gespeichert wird er erst noch.
    pub fn behalten(&mut self) {
        if let Some(aussen) = self.aussen.take() {
            self.platte = aussen;
        }
    }

    /// Konflikt: Der Stand von außen gilt; Rückgängig holt den eigenen wieder.
    pub fn laden(&mut self) {
        if let Some(aussen) = self.aussen.take() {
            self.editor.ersetze_alles(&aussen.iter().collect::<String>());
            self.platte = aussen;
        }
    }

    /// Liefert den gespeicherten Text oder eine Meldung für den Spieler.
    pub fn speichern(&mut self) -> Result<String, String> {
        self.abgleichen();
        if self.konflikt() {
            return Err("Nicht gespeichert: Die Datei wurde außerhalb geändert. Entscheide erst, \
                        welcher Stand gilt."
                .into());
        }
        let text = self.editor.text();
        schreibe(&self.datei, &text).map_err(|e| {
            format!(
                "Speichern ging nicht ({e}). Dein Text bleibt im Terminal. Ist die Datei \
                 schreibgeschützt oder von einem anderen Programm gesperrt?"
            )
        })?;
        self.platte = self.editor.zeichen().to_vec();
        Ok(text)
    }

    /// Die Vorlage als ein rückgängig machbarer Schritt.
    pub fn vorlage(&mut self) {
        self.editor.ersetze_alles(VORLAGE);
    }
}
