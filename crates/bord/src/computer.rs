//! Der Bordcomputer: beobachtet die Datei des Spielers und übersetzt sie im
//! Hintergrund. Solange ein neuer Stand nicht läuft, gilt der alte weiter.

use crate::{
    Abort, Missing, Problem, Program, System,
    compile::{Failure, TARGET, compile_with, find_rustc, normalize},
};
use lang::Lang;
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
const TICK: Duration = Duration::from_millis(250);
/// So oft wird nachgesehen, ob das Fehlende inzwischen da ist.
const RETRY_AFTER: Duration = Duration::from_secs(3);

#[derive(Clone, Debug, PartialEq)]
pub enum RunState {
    /// Mit dem Befehl, der hilft.
    MissingTool(Missing, String),
    Compiled,
    /// Der neue Stand lässt sich nicht übersetzen; der alte läuft weiter.
    Problem(Problem),
    Running,
    Crashed(Problem),
}

/// Ein Fehlschlag in Rohform und erklärt; `None`: Es hat geklappt.
type Outcome = Option<(Failure, Abort)>;

struct CompileJob {
    source: String,
    receiver: Receiver<Result<Program, Failure>>,
}

pub struct BoardComputer {
    system: System,
    file: PathBuf,
    rustc: PathBuf,
    /// Letzter gelesener Stand der Datei.
    current_source: Option<String>,
    last_read: Option<Instant>,
    job: Option<CompileJob>,
    /// Zuletzt fertig übersetzter Stand und was dabei schiefging.
    last_result: Option<(String, Outcome, Instant)>,
    /// Die Sprache der Erklärung in `last_result`.
    explained_in: Lang,
    program: Option<Arc<Program>>,
    generation: u64,
    reported: Option<RunState>,
}

impl BoardComputer {
    /// Legt im Ordner (z. B. `programme`) eine `attitude.rs` an, falls sie
    /// fehlt. Eine vorhandene Datei bleibt, wie sie ist.
    pub fn new(folder: impl AsRef<Path>) -> io::Result<Self> {
        Self::with_compiler(folder, find_rustc())
    }

    /// Ebenso für die Datei eines anderen Systems.
    pub fn for_system(system: System, folder: impl AsRef<Path>) -> io::Result<Self> {
        Self::create(system, folder.as_ref(), find_rustc())
    }

    pub fn with_compiler(folder: impl AsRef<Path>, rustc: impl Into<PathBuf>) -> io::Result<Self> {
        Self::create(System::Attitude, folder.as_ref(), rustc.into())
    }

    fn create(system: System, folder: &Path, rustc: PathBuf) -> io::Result<Self> {
        fs::create_dir_all(folder)?;
        let file = folder.join(system.chapter().file);
        match fs::File::create_new(&file) {
            Ok(mut file) => file.write_all(system.chapter().template.get().as_bytes())?,
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e),
        }
        Ok(Self {
            system,
            file,
            rustc,
            current_source: None,
            last_read: None,
            job: None,
            last_result: None,
            explained_in: lang::current(),
            program: None,
            generation: 0,
            reported: None,
        })
    }

    /// Die Datei, die der Spieler bearbeitet.
    pub fn file(&self) -> &Path {
        &self.file
    }

    /// Gerade im Spiel gespeichert: sofort übersetzen, nicht erst im nächsten
    /// Takt.
    pub fn source_saved(&mut self, text: &str) {
        self.current_source = Some(normalize(text));
        self.last_read = Some(Instant::now());
        self.start_compile();
    }

    /// Der Quelltext, zu dem [`Self::status`] gerade einen Fehler meldet.
    pub fn source(&self) -> Option<&str> {
        self.last_result
            .as_ref()
            .map(|f| f.0.as_str())
            .filter(|&q| self.current_source.as_deref() == Some(q))
    }

    /// Einmal je Bild; blockiert nicht. `true`, wenn sich Zustand oder
    /// Programm geändert haben.
    pub fn poll(&mut self) -> bool {
        let before = self.generation;
        if self.explained_in != lang::current() {
            self.language_changed();
        }
        self.collect_result();
        if self.last_read.is_none_or(|t| t.elapsed() >= TICK) {
            self.last_read = Some(Instant::now());
            // Beim Speichern über Umbenennen fehlt die Datei kurz, beim
            // Überschreiben ist sie kurz leer.
            if let Ok(bytes) = fs::read(&self.file) {
                let text = normalize(&String::from_utf8_lossy(&bytes));
                if !text.trim().is_empty() {
                    self.current_source = Some(text);
                }
            }
        }
        self.start_compile();
        let status = self.status();
        let changed = self.reported.as_ref() != Some(&status) || before != self.generation;
        self.reported = Some(status);
        changed
    }

    /// Nach dem Umschalten der Sprache: erklärt einen Fehler neu. Ein laufendes
    /// Programm bleibt, nichts wird neu übersetzt. [`Self::poll`] holt das auch
    /// von selbst nach.
    pub fn language_changed(&mut self) {
        self.explained_in = lang::current();
        if let Some((_, Some((failure, abort)), _)) = &mut self.last_result {
            *abort = failure.explain();
        }
    }

    fn collect_result(&mut self) {
        let Some(job) = &self.job else { return };
        let result = match job.receiver.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => {
                self.job = None;
                return;
            }
        };
        let source = self.job.take().map(|a| a.source).unwrap_or_default();
        // Inzwischen neu gespeichert: Nur der neueste Stand zählt.
        if self.current_source.as_ref() != Some(&source) {
            return;
        }
        let abort = match result {
            Ok(program) => {
                self.program = Some(Arc::new(program));
                self.generation += 1;
                None
            }
            Err(failure) => {
                let abort = failure.explain();
                Some((failure, abort))
            }
        };
        self.last_result = Some((source, abort, Instant::now()));
    }

    fn start_compile(&mut self) {
        let Some(current_source) = &self.current_source else { return };
        if self.job.is_some() {
            return;
        }
        let due = self.last_result.as_ref().is_none_or(|(source, abort, since)| {
            source != current_source
                || matches!(abort, Some((_, Abort::MissingTool(..))))
                    && since.elapsed() >= RETRY_AFTER
        });
        if !due {
            return;
        }
        let (sender, receiver) = mpsc::channel();
        let (rustc, source) = (self.rustc.clone(), current_source.clone());
        let (copy, system) = (source.clone(), self.system);
        thread::spawn(move || {
            let result = compile_with(&rustc, TARGET, system, &copy).and_then(|wasm| {
                Program::load_raw(system, &wasm, &copy).map_err(|f| Failure::Load(Box::new(f)))
            });
            // Ohne Empfänger ist das Spiel schon zu.
            let _ = sender.send(result);
        });
        self.job = Some(CompileJob { source, receiver });
    }

    pub fn status(&self) -> RunState {
        match &self.last_result {
            Some((_, Some((_, Abort::MissingTool(what, shell_command))), _)) => {
                RunState::MissingTool(*what, shell_command.clone())
            }
            Some((source, abort, _)) if self.current_source.as_ref() == Some(source) => match abort
            {
                Some((_, Abort::Problem(problem))) => RunState::Problem((**problem).clone()),
                _ => match self.program.as_ref().and_then(|p| p.problem()) {
                    Some(problem) => RunState::Crashed(problem),
                    None => RunState::Running,
                },
            },
            _ => RunState::Compiled,
        }
    }

    /// Die Datei ist noch nicht gelesen oder `rustc` arbeitet. Fehlt das
    /// Werkzeug, zählen die wiederholten Versuche nicht.
    pub fn translating(&self) -> bool {
        (self.last_read.is_none() || self.job.is_some())
            && !matches!(self.status(), RunState::MissingTool(..))
    }

    /// Das zuletzt erfolgreich übersetzte Programm.
    pub fn program(&self) -> Option<Arc<Program>> {
        self.program.clone()
    }

    /// Zählt jedes neu geladene Programm; dann gehört es ins Schiff.
    pub fn generation(&self) -> u64 {
        self.generation
    }

    /// Die letzte Ausgabe von `report!`.
    pub fn message(&self) -> Option<String> {
        self.program.as_ref().and_then(|p| p.message())
    }

    /// Ein abgestürztes Programm von vorn beginnen lassen.
    pub fn restart(&mut self) {
        if let Some(program) = &self.program {
            program.restart();
        }
    }
}
