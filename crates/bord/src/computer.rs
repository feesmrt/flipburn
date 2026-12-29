//! The board computer: watches the player's file and compiles it in the
//! background. As long as a new version does not run, the old one stays active.
//!
//! [`BoardComputer::poll`] is meant to be called once per frame and never
//! blocks: the file is read every 250 ms and `rustc` runs in its own thread.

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

/// How often the file is read.
const TICK: Duration = Duration::from_millis(250);
/// How often it checks whether the missing tool is there by now.
const RETRY_AFTER: Duration = Duration::from_secs(3);

/// State of the board computer for the file's latest version.
#[derive(Clone, Debug, PartialEq)]
pub enum RunState {
    /// A tool is missing; carries the shell command that installs it.
    MissingTool(Missing, String),
    /// Not finished yet: the latest version is still being read or compiled.
    Compiled,
    /// The new version does not compile; the old one keeps running.
    Problem(Problem),
    /// The latest version is compiled, loaded and has not crashed.
    Running,
    /// The loaded program died while running.
    Crashed(Problem),
}

/// A failure in raw form and explained; `None`: it worked.
type Outcome = Option<(Failure, Abort)>;

struct CompileJob {
    source: String,
    receiver: Receiver<Result<Program, Failure>>,
}

/// Watches one player file and keeps the last program that compiled.
pub struct BoardComputer {
    system: System,
    file: PathBuf,
    rustc: PathBuf,
    /// The version of the file read last.
    current_source: Option<String>,
    last_read: Option<Instant>,
    job: Option<CompileJob>,
    /// The version compiled last, what went wrong, and when it finished.
    last_result: Option<(String, Outcome, Instant)>,
    /// The language of the explanation in `last_result`.
    explained_in: Lang,
    program: Option<Arc<Program>>,
    generation: u64,
    reported: Option<RunState>,
}

impl BoardComputer {
    /// Creates an `attitude.rs` from the template in the folder (such as
    /// `programme`) if it is missing. An existing file is left as it is.
    ///
    /// # Errors
    ///
    /// If the folder or the file cannot be created.
    pub fn new(folder: impl AsRef<Path>) -> io::Result<Self> {
        Self::with_compiler(folder, find_rustc())
    }

    /// The same for the file of another system.
    pub fn for_system(system: System, folder: impl AsRef<Path>) -> io::Result<Self> {
        Self::create(system, folder.as_ref(), find_rustc())
    }

    /// Like [`BoardComputer::new`] with a given `rustc` instead of the one
    /// found on this machine.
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

    /// The file the player edits.
    pub fn file(&self) -> &Path {
        &self.file
    }

    /// Just saved in the game: compile right away, not only at the next tick.
    pub fn source_saved(&mut self, text: &str) {
        self.current_source = Some(normalize(text));
        self.last_read = Some(Instant::now());
        self.start_compile();
    }

    /// The source text for which [`Self::status`] currently reports a result;
    /// `None` while a newer version is pending.
    pub fn source(&self) -> Option<&str> {
        self.last_result
            .as_ref()
            .map(|f| f.0.as_str())
            .filter(|&q| self.current_source.as_deref() == Some(q))
    }

    /// Once per frame; does not block. `true` if the state or the program has
    /// changed.
    pub fn poll(&mut self) -> bool {
        let before = self.generation;
        if self.explained_in != lang::current() {
            self.language_changed();
        }
        self.collect_result();
        if self.last_read.is_none_or(|t| t.elapsed() >= TICK) {
            self.last_read = Some(Instant::now());
            // When saving by renaming the file is missing briefly, when
            // overwriting it is briefly empty.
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

    /// After switching the language: explains an error again. A running program
    /// stays and nothing is recompiled. [`Self::poll`] also does this on its
    /// own.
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
        // Saved again in the meantime: only the latest version counts.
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
            // Without a receiver the game has already closed.
            let _ = sender.send(result);
        });
        self.job = Some(CompileJob { source, receiver });
    }

    /// What applies to the latest version of the file.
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

    /// The file has not been read yet or `rustc` is working. If a tool is
    /// missing, the repeated attempts do not count.
    pub fn translating(&self) -> bool {
        (self.last_read.is_none() || self.job.is_some())
            && !matches!(self.status(), RunState::MissingTool(..))
    }

    /// The last program that compiled successfully.
    pub fn program(&self) -> Option<Arc<Program>> {
        self.program.clone()
    }

    /// Counts every newly loaded program; a changed value means it belongs into
    /// the ship.
    pub fn generation(&self) -> u64 {
        self.generation
    }

    /// The latest output of `report!`.
    pub fn message(&self) -> Option<String> {
        self.program.as_ref().and_then(|p| p.message())
    }

    /// Lets a crashed program start over.
    pub fn restart(&mut self) {
        if let Some(program) = &self.program {
            program.restart();
        }
    }
}
