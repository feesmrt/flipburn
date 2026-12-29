//! Die Datei hinter dem Terminal: abgleichen mit dem, was außerhalb passiert,
//! und speichern, ohne dass dabei ein Stand verloren geht.

use crate::{Editor, VORLAGE, editor::saeubern};
use serde_json::Value;
use std::{
    fs, io,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

/// So oft wird nachgesehen, ob sich die Datei geändert hat.
const TAKT: Duration = Duration::from_millis(250);
/// Höchstens so oft wird Ungespeichertes gesichert.
const SICHERN: Duration = Duration::from_millis(500);

pub struct Terminal {
    pub editor: Editor,
    datei: PathBuf,
    vorlage: &'static str,
    /// Stand des Texts in der Sicherungsdatei, falls es eine gibt.
    gesichert: Option<Vec<char>>,
    zuletzt_gesichert: Option<Instant>,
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

/// Ungespeichertes landet daneben, mit dem Stand der Datei, auf dem es beruht.
fn sicherung(datei: &Path) -> PathBuf {
    let mut name = datei.as_os_str().to_owned();
    name.push(".sicherung");
    name.into()
}

/// Über eine Temp-Datei daneben und Umbenennen.
pub(crate) fn schreibe_ganz(ziel: &Path, text: &str) -> io::Result<()> {
    let mut neben = ziel.as_os_str().to_owned();
    neben.push(format!(".{}.tmp", std::process::id()));
    let neben = PathBuf::from(neben);
    let ergebnis = fs::write(&neben, text).and_then(|()| fs::rename(&neben, ziel));
    if ergebnis.is_err() {
        // Ist sie nie entstanden, gibt es nichts aufzuräumen.
        let _ = fs::remove_file(&neben);
    }
    ergebnis
}

/// Über eine Temp-Datei daneben und Umbenennen: Die Datei ist nie halb.
fn schreibe(datei: &Path, text: &str) -> io::Result<()> {
    let ziel = fs::canonicalize(datei).unwrap_or_else(|_| datei.into());
    // Was kein UTF-8 ist, ließe sich hier nicht getreu zurückschreiben.
    if fs::read(&ziel).is_ok_and(|b| std::str::from_utf8(&b).is_err()) {
        fs::copy(&ziel, ziel.with_extension("rs.alt"))?;
    }
    schreibe_ganz(&ziel, text)
}

impl Terminal {
    /// Für die Lageregelung.
    pub fn neu(datei: impl Into<PathBuf>) -> Self {
        Self::mit_vorlage(datei, VORLAGE)
    }

    pub fn mit_vorlage(datei: impl Into<PathBuf>, vorlage: &'static str) -> Self {
        let datei = datei.into();
        let platte = lies(&datei).unwrap_or_else(|| saeubern(vorlage));
        let mut editor = Editor::neu(&platte.iter().collect::<String>());
        editor.in_die_funktion();
        let mut terminal = Self {
            editor,
            datei,
            vorlage,
            gesichert: None,
            zuletzt_gesichert: None,
            platte,
            aussen: None,
            gelesen: None,
        };
        terminal.wiederherstellen();
        terminal
    }

    /// Holt Ungespeichertes vom letzten Mal. Wurde die Datei inzwischen
    /// geändert, muss der Spieler entscheiden.
    fn wiederherstellen(&mut self) {
        let Ok(bytes) = fs::read(sicherung(&self.datei)) else { return };
        let Ok(json) = serde_json::from_slice::<Value>(&bytes) else { return };
        let (Some(basis), Some(text)) = (json["basis"].as_str(), json["text"].as_str()) else {
            return;
        };
        let (basis, text) = (saeubern(basis), saeubern(text));
        self.gesichert = Some(text.clone());
        if text == self.platte {
            self.sichern();
            return;
        }
        // Rückgängig führt zum Stand der Datei zurück.
        self.editor.ersetze_alles(&text.iter().collect::<String>());
        if basis != self.platte {
            self.aussen = Some(std::mem::replace(&mut self.platte, basis));
        }
    }

    /// Schreibt Ungespeichertes in die Sicherungsdatei oder entfernt sie, wenn
    /// es nichts mehr zu sichern gibt.
    pub fn sichern(&mut self) {
        self.zuletzt_gesichert = Some(Instant::now());
        let pfad = sicherung(&self.datei);
        if !self.ungespeichert() {
            if self.gesichert.is_some() {
                // Ist sie schon weg, ist nichts zu tun.
                let _ = fs::remove_file(pfad);
                self.gesichert = None;
            }
            return;
        }
        if self.gesichert.as_deref() == Some(self.editor.zeichen()) {
            return;
        }
        let text = self.editor.text();
        let basis: String = self.platte.iter().collect();
        let inhalt = serde_json::json!({ "basis": basis, "text": text }).to_string();
        // Scheitert es, bleibt der Text im Terminal; der nächste Takt versucht
        // es wieder.
        if schreibe_ganz(&pfad, &inhalt).is_ok() {
            self.gesichert = Some(self.editor.zeichen().to_vec());
        }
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
        if self.zuletzt_gesichert.is_none_or(|t| t.elapsed() >= SICHERN) {
            self.sichern();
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
        self.sichern();
        Ok(text)
    }

    /// Die Vorlage als ein rückgängig machbarer Schritt.
    pub fn vorlage(&mut self) {
        self.editor.ersetze_alles(self.vorlage);
    }
}
