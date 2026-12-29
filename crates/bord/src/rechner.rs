//! Der Bordcomputer: beobachtet die Datei des Spielers und übersetzt sie im
//! Hintergrund. Solange ein neuer Stand nicht läuft, gilt der alte weiter.

use crate::{
    Abbruch, Fehlend, Fehler, Programm, System,
    uebersetzen::{ZIEL, finde_rustc, normalisiere, uebersetze_mit},
};
use std::{
    fs, io,
    io::Write,
    path::{Path, PathBuf},
    sync::{
        Arc,
        mpsc::{self, Receiver, TryRecvError},
    },
    thread,
    time::{Duration, Instant},
};

/// So oft wird die Datei gelesen.
const TAKT: Duration = Duration::from_millis(250);
/// So oft wird nachgesehen, ob das Fehlende inzwischen da ist.
const NEUER_VERSUCH: Duration = Duration::from_secs(3);

#[derive(Clone, Debug, PartialEq)]
pub enum Zustand {
    /// Mit dem Befehl, der hilft.
    Fehlt(Fehlend, String),
    Uebersetzt,
    /// Der neue Stand lässt sich nicht übersetzen; der alte läuft weiter.
    Fehler(Fehler),
    Laeuft,
    Abgestuerzt(Fehler),
}

struct Auftrag {
    quelle: String,
    ergebnis: Receiver<Result<Programm, Abbruch>>,
}

pub struct Bordcomputer {
    system: System,
    datei: PathBuf,
    rustc: PathBuf,
    /// Letzter gelesener Stand der Datei.
    inhalt: Option<String>,
    gelesen: Option<Instant>,
    auftrag: Option<Auftrag>,
    /// Zuletzt fertig übersetzter Stand und was dabei schiefging.
    fertig: Option<(String, Option<Abbruch>, Instant)>,
    programm: Option<Arc<Programm>>,
    generation: u64,
    gemeldet: Option<Zustand>,
}

impl Bordcomputer {
    /// Legt im Ordner (z. B. `programme`) eine `lageregelung.rs` an, falls sie
    /// fehlt. Eine vorhandene Datei bleibt, wie sie ist.
    pub fn neu(ordner: impl AsRef<Path>) -> io::Result<Self> {
        Self::mit_compiler(ordner, finde_rustc())
    }

    /// Ebenso für die Datei eines anderen Systems.
    pub fn fuer(system: System, ordner: impl AsRef<Path>) -> io::Result<Self> {
        Self::anlegen(system, ordner.as_ref(), finde_rustc())
    }

    pub fn mit_compiler(ordner: impl AsRef<Path>, rustc: impl Into<PathBuf>) -> io::Result<Self> {
        Self::anlegen(System::Lageregelung, ordner.as_ref(), rustc.into())
    }

    fn anlegen(system: System, ordner: &Path, rustc: PathBuf) -> io::Result<Self> {
        fs::create_dir_all(ordner)?;
        let datei = ordner.join(system.kapitel().datei);
        match fs::File::create_new(&datei) {
            Ok(mut file) => file.write_all(system.kapitel().vorlage.as_bytes())?,
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e),
        }
        Ok(Self {
            system,
            datei,
            rustc,
            inhalt: None,
            gelesen: None,
            auftrag: None,
            fertig: None,
            programm: None,
            generation: 0,
            gemeldet: None,
        })
    }

    /// Die Datei, die der Spieler bearbeitet.
    pub fn datei(&self) -> &Path {
        &self.datei
    }

    /// Gerade im Spiel gespeichert: sofort übersetzen, nicht erst im nächsten
    /// Takt.
    pub fn gespeichert(&mut self, text: &str) {
        self.inhalt = Some(normalisiere(text));
        self.gelesen = Some(Instant::now());
        self.beauftragen();
    }

    /// Der Quelltext, zu dem [`Self::zustand`] gerade einen Fehler meldet.
    pub fn quelle(&self) -> Option<&str> {
        self.fertig.as_ref().map(|f| f.0.as_str()).filter(|&q| self.inhalt.as_deref() == Some(q))
    }

    /// Einmal je Bild; blockiert nicht. `true`, wenn sich Zustand oder
    /// Programm geändert haben.
    pub fn poll(&mut self) -> bool {
        let before = self.generation;
        self.abholen();
        if self.gelesen.is_none_or(|t| t.elapsed() >= TAKT) {
            self.gelesen = Some(Instant::now());
            // Beim Speichern über Umbenennen fehlt die Datei kurz, beim
            // Überschreiben ist sie kurz leer.
            if let Ok(bytes) = fs::read(&self.datei) {
                let text = normalisiere(&String::from_utf8_lossy(&bytes));
                if !text.trim().is_empty() {
                    self.inhalt = Some(text);
                }
            }
        }
        self.beauftragen();
        let zustand = self.zustand();
        let changed = self.gemeldet.as_ref() != Some(&zustand) || before != self.generation;
        self.gemeldet = Some(zustand);
        changed
    }

    fn abholen(&mut self) {
        let Some(auftrag) = &self.auftrag else { return };
        let result = match auftrag.ergebnis.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => {
                self.auftrag = None;
                return;
            }
        };
        let quelle = self.auftrag.take().map(|a| a.quelle).unwrap_or_default();
        // Inzwischen neu gespeichert: Nur der neueste Stand zählt.
        if self.inhalt.as_ref() != Some(&quelle) {
            return;
        }
        let abbruch = match result {
            Ok(programm) => {
                self.programm = Some(Arc::new(programm));
                self.generation += 1;
                None
            }
            Err(abbruch) => Some(abbruch),
        };
        self.fertig = Some((quelle, abbruch, Instant::now()));
    }

    fn beauftragen(&mut self) {
        let Some(inhalt) = &self.inhalt else { return };
        if self.auftrag.is_some() {
            return;
        }
        let faellig = self.fertig.as_ref().is_none_or(|(quelle, abbruch, seit)| {
            quelle != inhalt
                || matches!(abbruch, Some(Abbruch::Fehlt(..))) && seit.elapsed() >= NEUER_VERSUCH
        });
        if !faellig {
            return;
        }
        let (sender, ergebnis) = mpsc::channel();
        let (rustc, quelle) = (self.rustc.clone(), inhalt.clone());
        let (copy, system) = (quelle.clone(), self.system);
        thread::spawn(move || {
            let result = uebersetze_mit(&rustc, ZIEL, system, &copy).and_then(|wasm| {
                Programm::laden_als(system, &wasm, &copy).map_err(|e| Abbruch::Fehler(Box::new(e)))
            });
            // Ohne Empfänger ist das Spiel schon zu.
            let _ = sender.send(result);
        });
        self.auftrag = Some(Auftrag { quelle, ergebnis });
    }

    pub fn zustand(&self) -> Zustand {
        match &self.fertig {
            Some((_, Some(Abbruch::Fehlt(was, befehl)), _)) => Zustand::Fehlt(*was, befehl.clone()),
            Some((quelle, abbruch, _)) if self.inhalt.as_ref() == Some(quelle) => match abbruch {
                Some(Abbruch::Fehler(fehler)) => Zustand::Fehler((**fehler).clone()),
                _ => match self.programm.as_ref().and_then(|p| p.fehler()) {
                    Some(fehler) => Zustand::Abgestuerzt(fehler),
                    None => Zustand::Laeuft,
                },
            },
            _ => Zustand::Uebersetzt,
        }
    }

    /// Das zuletzt erfolgreich übersetzte Programm.
    pub fn programm(&self) -> Option<Arc<Programm>> {
        self.programm.clone()
    }

    /// Zählt jedes neu geladene Programm; dann gehört es ins Schiff.
    pub fn generation(&self) -> u64 {
        self.generation
    }

    /// Die letzte Ausgabe von `melde!`.
    pub fn meldung(&self) -> Option<String> {
        self.programm.as_ref().and_then(|p| p.meldung())
    }

    /// Ein abgestürztes Programm von vorn beginnen lassen.
    pub fn neu_starten(&mut self) {
        if let Some(programm) = &self.programm {
            programm.neu_starten();
        }
    }
}
