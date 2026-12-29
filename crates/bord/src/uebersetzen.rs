//! Die Spielerdatei mit `rustc` nach wasm übersetzen, in einem eigenen
//! Temp-Ordner und ohne Cargo.

use crate::{Fehler, System, fehler};
use std::{
    fs, io,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::atomic::{AtomicU64, Ordering},
    thread,
    time::{Duration, Instant},
};

pub(crate) const ZIEL: &str = "wasm32-unknown-unknown";
/// Länger darf `rustc` nicht brauchen.
const FRIST: Duration = Duration::from_secs(30);

/// Was zum Übersetzen fehlt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fehlend {
    Rustc,
    /// Die Standardbibliothek für wasm.
    Ziel,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Abbruch {
    /// Mit dem Befehl, der hilft.
    Fehlt(Fehlend, String),
    Fehler(Box<Fehler>),
}

/// `rustc` aus `RUSTC`, dem Suchpfad oder dem Ordner von rustup.
pub(crate) fn finde_rustc() -> PathBuf {
    if let Some(path) = std::env::var_os("RUSTC") {
        return path.into();
    }
    let name = format!("rustc{}", std::env::consts::EXE_SUFFIX);
    let im_pfad = std::env::var_os("PATH")
        .is_some_and(|p| std::env::split_paths(&p).any(|d| d.join(&name).is_file()));
    if !im_pfad {
        let cargo = std::env::var_os("CARGO_HOME").map(PathBuf::from).or_else(|| {
            let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE"))?;
            Some(PathBuf::from(home).join(".cargo"))
        });
        if let Some(rustc) = cargo.map(|c| c.join("bin").join(&name)).filter(|r| r.is_file()) {
            return rustc;
        }
    }
    name.into()
}

/// Übersetzt den Quelltext einer `lageregelung.rs` zu wasm.
pub fn uebersetze(quelle: &str) -> Result<Vec<u8>, Abbruch> {
    uebersetze_fuer(System::Lageregelung, quelle)
}

/// Übersetzt den Quelltext der Datei eines Systems zu wasm.
pub fn uebersetze_fuer(system: System, quelle: &str) -> Result<Vec<u8>, Abbruch> {
    uebersetze_mit(&finde_rustc(), ZIEL, system, quelle)
}

pub(crate) fn uebersetze_mit(
    rustc: &Path,
    ziel: &str,
    system: System,
    quelle: &str,
) -> Result<Vec<u8>, Abbruch> {
    let ordner = Ordner::neu().map_err(|e| intern(&e))?;
    baue(rustc, ziel, system, &normalisiere(quelle), &ordner.0)
}

/// Ohne BOM und mit Unix-Zeilenenden.
pub(crate) fn normalisiere(quelle: &str) -> String {
    quelle.trim_start_matches('\u{feff}').replace("\r\n", "\n")
}

fn baue(
    rustc: &Path,
    ziel: &str,
    system: System,
    quelle: &str,
    ordner: &Path,
) -> Result<Vec<u8>, Abbruch> {
    let meldungen = ordner.join("meldungen.json");
    let schreiben = || -> io::Result<fs::File> {
        fs::write(ordner.join("rahmen.rs"), system.kapitel().rahmen)?;
        fs::write(ordner.join(system.kapitel().datei), quelle)?;
        fs::File::create(&meldungen)
    };
    let ausgabe = schreiben().map_err(|e| intern(&e))?;
    let mut befehl = Command::new(rustc);
    befehl
        .current_dir(ordner)
        .args(["--edition", "2024", "--crate-type", "cdylib", "--crate-name", "bordprogramm"])
        .args(["--target", ziel, "--error-format=json", "-A", "warnings"])
        .args(["-C", "opt-level=3", "-C", "panic=abort", "-C", "strip=symbols"])
        // Kleiner Stapel: Der Speicher wird nach jedem Aufruf zurückgesetzt.
        .args(["-C", "link-arg=-zstack-size=65536"])
        .args(["rahmen.rs", "-o", "programm.wasm"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(ausgabe);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        befehl.creation_flags(CREATE_NO_WINDOW);
    }
    let mut kind = befehl.spawn().map_err(|e| {
        if e.kind() == io::ErrorKind::NotFound {
            Abbruch::Fehlt(Fehlend::Rustc, installationsbefehl().into())
        } else {
            intern(&e)
        }
    })?;
    let beginn = Instant::now();
    let status = loop {
        if let Some(status) = kind.try_wait().map_err(|e| intern(&e))? {
            break status;
        }
        if beginn.elapsed() > FRIST {
            let _ = kind.kill();
            let _ = kind.wait();
            return Err(intern(&"rustc braucht länger als 30 s"));
        }
        thread::sleep(Duration::from_millis(10));
    };
    if status.success() {
        return fs::read(ordner.join("programm.wasm")).map_err(|e| intern(&e));
    }
    let text = fs::read(&meldungen).map_err(|e| intern(&e))?;
    Err(fehler::aus_rustc(&String::from_utf8_lossy(&text), quelle, system))
}

fn installationsbefehl() -> &'static str {
    if cfg!(windows) {
        "winget install Rustlang.Rustup"
    } else {
        "curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh"
    }
}

fn intern(grund: &dyn std::fmt::Display) -> Abbruch {
    Abbruch::Fehler(Box::new(Fehler {
        title: "Übersetzen nicht möglich".into(),
        line: None,
        source: None,
        explanation: "Das liegt nicht an deinem Programm. Das Spiel konnte den Compiler nicht \
                      ausführen."
            .into(),
        original: grund.to_string(),
        thema: None,
    }))
}

/// Temp-Ordner, der sich selbst wieder löscht.
struct Ordner(PathBuf);

impl Ordner {
    fn neu() -> io::Result<Self> {
        static ZAEHLER: AtomicU64 = AtomicU64::new(0);
        let zeit = std::time::UNIX_EPOCH.elapsed().map_or(0, |d| d.as_nanos());
        let nummer = ZAEHLER.fetch_add(1, Ordering::Relaxed);
        let pfad = std::env::temp_dir()
            .join(format!("flipburn-bord-{}-{nummer}-{zeit}", std::process::id()));
        fs::create_dir(&pfad)?;
        Ok(Self(pfad))
    }
}

impl Drop for Ordner {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_tools_name_the_command() {
        let lage = System::Lageregelung;
        let none = uebersetze_mit(Path::new("gibt-es-nicht-rustc"), ZIEL, lage, crate::VORLAGE);
        assert!(matches!(none, Err(Abbruch::Fehlt(Fehlend::Rustc, _))), "{none:?}");
        // Ein bekanntes, hier nicht installiertes Ziel.
        let target = "wasm32-wasip1-threads";
        let none = uebersetze_mit(&finde_rustc(), target, lage, crate::VORLAGE);
        let Err(Abbruch::Fehlt(Fehlend::Ziel, command)) = none else { panic!("{none:?}") };
        assert_eq!(command, "rustup target add wasm32-unknown-unknown");
    }
}
