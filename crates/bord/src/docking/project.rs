//! The docking project as the terminal has it: several files in a folder of their own, watched
//! like the files of the chapters, built together in the background and then put to the trial
//! ([`mission::docking::trial`]). The files on disk are the truth.

use crate::{
    Abort, Document, Line, Missing, Problem, Tone,
    board::{wrap_code, wrap_words},
    compile::{Failure, Rejected, compile_files, normalize},
    docking::{
        machine::Machine,
        problem::{self, Placed},
        texts::GOALS,
    },
    file::write_atomic,
};
use lang::{Lang, Text, t};
use mission::docking::{
    program::{DockingProgram, Offer},
    trial::{self, Failure as Crashed, Report},
};
use sim::ShipId;
use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::{
        Arc,
        mpsc::{self, Receiver, TryRecvError},
    },
    thread,
    time::{Duration, Instant},
};

/// Folder of the project in the program folder.
pub const FOLDER: &str = "docking";
/// The file the ship looks for.
pub const MAIN: &str = "docking.rs";
/// At most this many files.
pub const MAX_FILES: usize = 8;
/// Longest file name without `.rs`.
const MAX_NAME: usize = 24;
/// Names that mean something else in the build.
const RESERVED: [&str; 5] = ["frame", "lib", "mod", "main", "program"];
/// How often the folder is read.
const TICK: Duration = Duration::from_millis(250);

/// The content of a new `docking.rs`.
pub const TEMPLATE: Text = Text::new(include_str!("template.rs"), include_str!("template_en.rs"));

/// The files the game compiles in front of the program.
const FRAME: &str =
    concat!(include_str!("../frame.rs"), include_str!("api.rs"), include_str!("glue.rs"),);

/// A valid name for a new file, with `.rs`: small letters, digits and `_`, beginning with a
/// letter; no folders.
///
/// # Errors
///
/// A message for the player.
pub fn file_name(wanted: &str) -> Result<String, String> {
    let wanted = wanted.trim();
    let stem = wanted.strip_suffix(".rs").unwrap_or(wanted);
    let fits = stem.len() <= MAX_NAME
        && stem.starts_with(|c: char| c.is_ascii_lowercase())
        && stem.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_');
    if !fits {
        return Err(t!(
            "Nur kleine Buchstaben, Ziffern und _, am Anfang ein Buchstabe, höchstens 24 Zeichen.",
            "Only small letters, digits and _, starting with a letter, at most 24 characters."
        )
        .into());
    }
    if RESERVED.contains(&stem) {
        return Err(t!(format!("„{stem}“ ist vergeben."), format!("\"{stem}\" is taken.")));
    }
    Ok(format!("{stem}.rs"))
}

/// The content of a new helper file.
fn new_file_text(name: &str) -> String {
    let module = name.trim_end_matches(".rs");
    t!(
        format!(
            "// Ein eigenes Modul. Schreib in {MAIN}: mod {module};\n\
             // und benutze Dinge mit {module}::name. Sie brauchen pub.\n\nuse crate::*;\n"
        ),
        format!(
            "// A module of your own. Write in {MAIN}: mod {module};\n\
             // and use things with {module}::name. They need pub.\n\nuse crate::*;\n"
        )
    )
}

/// The files of the project in `folder`: [`MAIN`] first, then the others by name.
fn listed(folder: &Path) -> Vec<String> {
    let mut others: Vec<String> = fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| !t.is_dir()))
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|n| n != MAIN && file_name(n).is_ok_and(|ok| ok == *n))
        .collect();
    others.sort();
    others.truncate(MAX_FILES - 1);
    [MAIN.to_string()].into_iter().chain(others).collect()
}

/// A file of the project as open in the terminal.
pub struct File {
    /// Its name.
    pub name: String,
    /// The text in the terminal and the file behind it.
    pub document: Document,
}

/// What building the files gave.
enum Built {
    Program(Arc<Machine>, Report),
    Rejected(String),
    Broken(Box<Placed>),
    Failed(Box<Failure>),
}

#[derive(Clone, PartialEq)]
struct Sources {
    files: Vec<(String, String)>,
    ship: ShipId,
}

/// Where the latest version of the files stands.
#[derive(Clone, Debug, PartialEq)]
pub enum State {
    /// Being built and tried.
    Building,
    /// `rustc` or its wasm target is missing; the command that installs it.
    MissingTool(Missing, String),
    /// It does not compile, or fails at the start or in the trial; with the file of the line.
    Problem(Box<Problem>, Option<String>),
    /// Built and tried.
    Tried(Report),
}

/// The docking project.
pub struct Project {
    folder: PathBuf,
    files: Vec<File>,
    current: usize,
    ship: ShipId,
    read_at: Option<Instant>,
    /// The latest version on disk.
    sources: Option<Sources>,
    job: Option<(Sources, Receiver<Built>)>,
    built: Option<(Sources, Built)>,
    /// The last program that compiled, and how it did in the trial.
    good: Option<(Arc<Machine>, Report)>,
    /// Hints revealed, per milestone.
    tips: [usize; 3],
}

impl Project {
    /// Opens the project below the program folder, creating the folder, the template and the
    /// stub for the player's own editor where they are missing.
    ///
    /// # Errors
    ///
    /// If the folder or a file cannot be written.
    pub fn open(programs: &Path, ship: ShipId) -> io::Result<Self> {
        let folder = programs.join(FOLDER);
        let folder = std::path::absolute(&folder).unwrap_or(folder);
        fs::create_dir_all(&folder)?;
        let main = folder.join(MAIN);
        if !main.exists() {
            write_atomic(&main, TEMPLATE.get())?;
        }
        write_stub(&folder)?;
        let mut project = Self {
            folder,
            files: Vec::new(),
            current: 0,
            ship,
            read_at: None,
            sources: None,
            job: None,
            built: None,
            good: None,
            tips: [0; 3],
        };
        project.look();
        Ok(project)
    }

    /// The folder of the project.
    pub fn folder(&self) -> &Path {
        &self.folder
    }

    /// The open files, [`MAIN`] first.
    pub fn files(&self) -> &[File] {
        &self.files
    }

    /// Mutable access to all files, to save their backups.
    pub fn files_mut(&mut self) -> &mut [File] {
        &mut self.files
    }

    /// Index of the file shown.
    pub fn current(&self) -> usize {
        self.current
    }

    /// The file shown.
    pub fn file(&self) -> &File {
        &self.files[self.current]
    }

    /// Its full path.
    pub fn path(&self) -> PathBuf {
        self.folder.join(&self.file().name)
    }

    /// The text of the file shown.
    pub fn document(&self) -> &Document {
        &self.files[self.current].document
    }

    /// The same, to edit it.
    pub fn document_mut(&mut self) -> &mut Document {
        &mut self.files[self.current].document
    }

    /// Shows the file with this index.
    pub fn select(&mut self, index: usize) {
        if index < self.files.len() {
            self.current = index;
        }
    }

    /// Creates a file and shows it.
    ///
    /// # Errors
    ///
    /// A message for the player: a bad or taken name, too many files, or no writing.
    pub fn create(&mut self, wanted: &str) -> Result<(), String> {
        let name = file_name(wanted)?;
        if self.files.len() >= MAX_FILES {
            return Err(t!("Mehr Dateien gehen nicht.", "No more files are possible.").into());
        }
        let path = self.folder.join(&name);
        let made = fs::File::create_new(&path)
            .and_then(|mut f| io::Write::write_all(&mut f, new_file_text(&name).as_bytes()));
        match made {
            Ok(()) => {}
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
                return Err(t!(
                    format!("{name} gibt es schon."),
                    format!("{name} already exists.")
                ));
            }
            Err(e) => {
                return Err(t!(
                    format!("Die Datei ließ sich nicht anlegen ({e})."),
                    format!("Could not create the file ({e}).")
                ));
            }
        }
        self.look();
        self.current = self.files.iter().position(|f| f.name == name).unwrap_or(0);
        Ok(())
    }

    /// Reads the folder: new files appear, deleted ones go unless something is unsaved, and what
    /// is on disk is what gets built.
    fn look(&mut self) {
        self.read_at = Some(Instant::now());
        let names = listed(&self.folder);
        let shown = self.files.get(self.current).map(|f| f.name.clone());
        self.files.retain(|f| names.contains(&f.name) || f.document.is_unsaved());
        for name in &names {
            if !self.files.iter().any(|f| f.name == *name) {
                let template = if name == MAIN { TEMPLATE } else { Text::new("", "") };
                let document = Document::with_template(self.folder.join(name), template);
                self.files.push(File { name: name.clone(), document });
            }
        }
        self.files.sort_by(|a, b| (a.name != MAIN, &a.name).cmp(&(b.name != MAIN, &b.name)));
        let found = shown.and_then(|n| self.files.iter().position(|f| f.name == n));
        self.current = found.unwrap_or(0);

        let files: Vec<(String, String)> = names
            .into_iter()
            .filter_map(|n| {
                let bytes = fs::read(self.folder.join(&n)).ok()?;
                Some((n, normalize(&String::from_utf8_lossy(&bytes))))
            })
            .collect();
        // While a file is being written it may be missing or empty for a moment.
        let whole = files.iter().any(|f| f.0 == MAIN)
            && files.iter().all(|f| !f.1.trim().is_empty() || f.0 != MAIN);
        if whole {
            self.sources = Some(Sources { files, ship: self.ship });
        }
    }

    /// Just saved in the terminal: build at once.
    pub fn saved(&mut self) {
        self.look();
        self.build();
    }

    /// Once per frame; does not block. `ship` is the ship the trial is flown with.
    pub fn poll(&mut self, ship: ShipId) {
        if ship != self.ship {
            self.ship = ship;
            self.look();
        }
        if self.read_at.is_none_or(|t| t.elapsed() >= TICK) {
            self.look();
        }
        for file in &mut self.files {
            file.document.poll();
        }
        self.collect();
        self.build();
    }

    fn collect(&mut self) {
        let Some((_, receiver)) = &self.job else { return };
        let built = match receiver.try_recv() {
            Ok(built) => built,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => {
                self.job = None;
                return;
            }
        };
        let Some((sources, _)) = self.job.take() else { return };
        // Saved again in the meantime: only the latest version counts.
        if self.sources.as_ref() != Some(&sources) {
            return;
        }
        if let Built::Program(program, report) = &built {
            self.good = Some((program.clone(), report.clone()));
        }
        self.built = Some((sources, built));
    }

    fn build(&mut self) {
        let Some(sources) = &self.sources else { return };
        if self.job.is_some() || self.built.as_ref().is_some_and(|b| b.0 == *sources) {
            return;
        }
        let (sender, receiver) = mpsc::channel();
        let sources = sources.clone();
        let copy = sources.clone();
        thread::spawn(move || {
            // Without a receiver the game has already closed.
            let _ = sender.send(build(&copy));
        });
        self.job = Some((sources, receiver));
    }

    /// Still building the latest version.
    pub fn translating(&self) -> bool {
        match (&self.sources, &self.built) {
            (Some(s), Some(b)) => *s != b.0,
            _ => true,
        }
    }

    /// Where the latest version stands.
    pub fn state(&self) -> State {
        let Some((sources, built)) = &self.built else { return State::Building };
        if self.sources.as_ref() != Some(sources) {
            return State::Building;
        }
        match built {
            Built::Program(program, report) => match program.problem() {
                Some((problem, file)) => State::Problem(Box::new(problem), file),
                None => State::Tried(report.clone()),
            },
            Built::Rejected(stderr) => {
                let (abort, file) = problem::from_rustc(stderr, &sources.files);
                explained(abort, file)
            }
            Built::Broken(placed) => State::Problem(Box::new(placed.0.clone()), placed.1.clone()),
            Built::Failed(failure) => explained(failure.explain(), None),
        }
    }

    /// For the voyage: the last version that compiled, if it passed its trial. A version that
    /// does not compile leaves the one before in charge.
    pub fn offer(&self) -> Offer {
        match &self.good {
            Some((program, report)) if report.passed() => Offer::Ready(program.clone()),
            _ if self.translating() => Offer::Pending,
            _ => Offer::Unavailable,
        }
    }

    /// The last output of `report!` of the running program.
    pub fn message(&self) -> Option<String> {
        self.good.as_ref().and_then(|g| g.0.message())
    }

    /// The running program has failed: why.
    pub fn crash(&self) -> Option<Problem> {
        self.good.as_ref().and_then(|g| g.0.problem()).map(|p| p.0)
    }

    /// The milestones the latest tried version reached.
    pub fn reached(&self) -> [bool; 3] {
        self.good.as_ref().map_or([false; 3], |g| g.1.milestones())
    }

    /// The first milestone not reached.
    fn open_goal(&self) -> Option<usize> {
        self.reached().iter().position(|&r| !r)
    }

    /// The number of the hint the next one would be, from 1.
    pub fn next_tip(&self) -> Option<usize> {
        let goal = self.open_goal()?;
        (self.tips[goal] < GOALS[goal].tips.len()).then_some(self.tips[goal] + 1)
    }

    /// The open milestone and how many of its hints are shown.
    pub fn tip_state(&self) -> Option<(usize, usize)> {
        self.open_goal().map(|goal| (goal, self.tips[goal]))
    }

    /// Reveals the next hint of the open milestone.
    pub fn reveal_tip(&mut self) {
        if let (Some(goal), Some(n)) = (self.open_goal(), self.next_tip()) {
            self.tips[goal] = n;
        }
    }

    /// For the line of the error in the file shown: the compiled text and the line, from 0.
    pub fn error_line(&self) -> Option<(&str, usize)> {
        let State::Problem(problem, file) = self.state() else { return None };
        let name = &self.file().name;
        if file.as_ref() != Some(name) {
            return None;
        }
        let line = (problem.line? as usize).checked_sub(1)?;
        let source = self.sources.as_ref()?.files.iter().find(|f| f.0 == *name)?;
        Some((source.1.as_str(), line))
    }

    /// One word about the latest version, and its tone.
    pub fn status_word(&self) -> (&'static str, Tone) {
        match self.state() {
            State::Building => (t!("ÜBERSETZT …", "BUILDING …"), Tone::Quiet),
            State::MissingTool(..) => (t!("WERKZEUG FEHLT", "TOOL MISSING"), Tone::Problem),
            State::Problem(..) => (t!("FEHLER", "ERROR"), Tone::Problem),
            State::Tried(report) if report.passed() => (t!("BEREIT", "READY"), Tone::Good),
            State::Tried(_) => (t!("PROBE NICHT BESTANDEN", "TRIAL FAILED"), Tone::Caution),
        }
    }

    /// Everything below the code, wrapped to `columns` characters.
    pub fn lines(&self, columns: usize) -> Vec<Line> {
        let mut out = Vec::new();
        let columns = columns.max(10);
        let add = |out: &mut Vec<Line>, text: &str, tone: Tone, space: f64| {
            for (i, text) in wrap_words(text, columns).into_iter().enumerate() {
                let space_above = if i == 0 { space } else { 0.0 };
                out.push(Line { text, tone, size: 1.0, space_above });
            }
        };
        add(
            &mut out,
            t!("ANDOCKPROGRAMM · freiwillig", "DOCKING PROGRAM · optional"),
            Tone::Good,
            0.0,
        );
        match self.state() {
            State::Building => add(
                &mut out,
                t!("Wird übersetzt und geprobt …", "Building and trying …"),
                Tone::Quiet,
                0.3,
            ),
            State::MissingTool(_, command) => {
                add(
                    &mut out,
                    t!(
                        "Zum Übersetzen fehlt ein Werkzeug. Gib im Terminal ein:",
                        "A tool for building is missing. Type in a terminal:"
                    ),
                    Tone::Problem,
                    0.3,
                );
                add(&mut out, &command, Tone::Code, 0.0);
            }
            State::Problem(problem, file) => {
                let place = match (&file, problem.line) {
                    (Some(file), Some(line)) => {
                        t!(format!("{file}, Zeile {line}: "), format!("{file}, line {line}: "))
                    }
                    _ => String::new(),
                };
                add(&mut out, &format!("{place}{}", problem.title), Tone::Problem, 0.3);
                add(&mut out, &problem.explanation, Tone::Text, 0.0);
                add(&mut out, problem.original.lines().next().unwrap_or(""), Tone::Quiet, 0.0);
            }
            State::Tried(report) => match report.first_failure() {
                None => {
                    add(
                        &mut out,
                        t!(
                            "Probe bestanden. Im Andockmodus gibt die Taste 8 deinem Programm das \
                             Steuer.",
                            "Trial passed. In docking mode the key 8 gives your program the \
                             controls."
                        ),
                        Tone::Good,
                        0.3,
                    );
                }
                Some((number, failure)) => {
                    let count = trial::STARTS.len();
                    let why = reason(failure);
                    add(
                        &mut out,
                        &t!(
                            format!("Probe nicht bestanden. Anflug {number} von {count}: {why}"),
                            format!("Trial failed. Approach {number} of {count}: {why}")
                        ),
                        Tone::Caution,
                        0.3,
                    );
                }
            },
        }
        if let Some(problem) = self.crash().filter(|_| !matches!(self.state(), State::Problem(..)))
        {
            add(&mut out, &problem.title, Tone::Problem, 0.3);
            add(&mut out, &problem.explanation, Tone::Text, 0.0);
        }
        if let Some(message) = self.message() {
            add(&mut out, &format!("report!: {message}"), Tone::Text, 0.3);
        }
        let reached = self.reached();
        for (i, goal) in GOALS.iter().enumerate() {
            let mark = if reached[i] { "[x]" } else { "[ ]" };
            let tone = if reached[i] { Tone::Good } else { Tone::Text };
            add(
                &mut out,
                &format!("{mark} {}. {}", i + 1, goal.title),
                tone,
                if i == 0 { 0.6 } else { 0.0 },
            );
        }
        if let Some(goal) = self.open_goal() {
            add(&mut out, &GOALS[goal].instruction.to_string(), Tone::Text, 0.4);
            for (n, tip) in GOALS[goal].tips.iter().take(self.tips[goal]).enumerate() {
                let label = t!(format!("Tipp {}: ", n + 1), format!("Hint {}: ", n + 1));
                if n < 2 {
                    add(&mut out, &format!("{label}{}", tip.get()), Tone::Text, 0.4);
                } else {
                    add(&mut out, label.trim_end(), Tone::Text, 0.4);
                    out.extend(wrap_code(tip.get(), columns).into_iter().map(|text| Line {
                        text,
                        tone: Tone::Code,
                        size: 1.0,
                        space_above: 0.0,
                    }));
                }
            }
        } else {
            for goal in &GOALS {
                let label = t!("Kniff: ", "Neat trick: ");
                add(&mut out, &format!("{label}{}", goal.trick.get()), Tone::Quiet, 0.4);
            }
        }
        out
    }
}

fn explained(abort: Abort, file: Option<String>) -> State {
    match abort {
        Abort::MissingTool(what, command) => State::MissingTool(what, command),
        Abort::Problem(problem) => State::Problem(problem, file),
    }
}

/// Why an approach failed, in the current language.
pub fn reason(failure: Crashed) -> String {
    let number = |x: f64, digits: usize| {
        let text = format!("{x:.digits$}");
        if lang::current() == Lang::German { text.replace('.', ",") } else { text }
    };
    match failure {
        Crashed::Fast(v) => {
            let v = number(v, 2);
            t!(format!("zu schnell ({v} m/s)"), format!("too fast ({v} m/s)"))
        }
        Crashed::Aside(d) => {
            let d = number(d, 1);
            t!(format!("neben der Achse ({d} m)"), format!("off the axis ({d} m)"))
        }
        Crashed::Drift(v) => {
            let v = number(v, 2);
            t!(format!("seitlich zu schnell ({v} m/s)"), format!("sliding sideways ({v} m/s)"))
        }
        Crashed::Tilted(a) => {
            let a = number(a, 0);
            t!(format!("schief ({a}°)"), format!("tilted ({a}°)"))
        }
        Crashed::Station => t!("in die Station geflogen", "flew into the station").into(),
        Crashed::TimedOut(d) => {
            let d = number(d, 0);
            t!(
                format!("Zeit abgelaufen, noch {d} m vor dem Port"),
                format!("out of time, still {d} m in front of the port")
            )
        }
        Crashed::Program => t!("das Programm ist abgestürzt", "the program crashed").into(),
    }
}

fn build(sources: &Sources) -> Built {
    let files: Vec<(&str, &str)> =
        sources.files.iter().map(|f| (f.0.as_str(), f.1.as_str())).collect();
    let wasm = match compile_files(FRAME, &files) {
        Ok(wasm) => wasm,
        Err(Rejected::Diagnostics(stderr)) => return Built::Rejected(stderr),
        Err(Rejected::Failure(failure)) => return Built::Failed(failure),
    };
    match Machine::load(&wasm, sources.files.clone()) {
        Ok(machine) => {
            let report = trial::run(&machine, sources.ship);
            Built::Program(Arc::new(machine), report)
        }
        Err(placed) => Built::Broken(placed),
    }
}

/// A built program and how it did in the trial.
pub type Tried = (Arc<dyn DockingProgram>, Report);
/// Why files gave no program, and the file of the line.
pub type Refused = (Abort, Option<String>);

/// Builds and tries files without a folder, as the background thread does; for tests and tools.
///
/// # Errors
///
/// The problem of compiling or loading, and the file of its line.
pub fn build_program(files: &[(&str, &str)], ship: ShipId) -> Result<Tried, Refused> {
    let files = files.iter().map(|f| (f.0.to_string(), normalize(f.1))).collect();
    let sources = Sources { files, ship };
    match build(&sources) {
        Built::Program(program, report) => Ok((program, report)),
        Built::Rejected(stderr) => Err(problem::from_rustc(&stderr, &sources.files)),
        Built::Broken(placed) => {
            let (problem, file) = *placed;
            Err((Abort::Problem(Box::new(problem)), file))
        }
        Built::Failed(failure) => Err((failure.explain(), None)),
    }
}

/// A small Cargo project beside the files, so that the player's own editor (rust-analyzer) knows
/// the types. The game does not use it.
fn write_stub(folder: &Path) -> io::Result<()> {
    let stub = folder.join(".stub");
    fs::create_dir_all(&stub)?;
    let cargo = folder.join("Cargo.toml");
    if !cargo.exists() {
        write_atomic(
            &cargo,
            "# Only for your editor; the game builds without Cargo.\n[package]\nname = \
             \"docking-program\"\nversion = \"0.1.0\"\nedition = \"2024\"\npublish = \
             false\n\n[lib]\npath = \".stub/lib.rs\"\ncrate-type = [\"cdylib\"]\n\n[workspace]\n",
        )?;
    }
    let source = format!(
        "#![allow(dead_code, unused)]\n{}",
        FRAME.replace("#[path = \"docking.rs\"]", "#[path = \"../docking.rs\"]")
    );
    let lib = stub.join("lib.rs");
    if fs::read_to_string(&lib).is_ok_and(|old| old == source) {
        return Ok(());
    }
    write_atomic(&lib, &source)
}

/// Moves the project of the program folder into `target`, if there is one.
pub(crate) fn set_aside(programs: &Path, target: &Path) -> io::Result<()> {
    let folder = programs.join(FOLDER);
    if !folder.is_dir() {
        return Ok(());
    }
    fs::create_dir_all(target)?;
    fs::rename(folder, target.join(FOLDER))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn number(bytes: &[u8], at: &mut usize) -> u64 {
        let (mut out, mut shift) = (0, 0);
        loop {
            let byte = bytes[*at];
            *at += 1;
            out |= u64::from(byte & 0x7f) << shift;
            shift += 7;
            if byte < 0x80 {
                return out;
            }
        }
    }

    /// The state of a program is its memory: that only holds while the module has no mutable
    /// global apart from the stack pointer.
    #[test]
    fn the_only_mutable_global_is_the_stack_pointer() {
        let template = TEMPLATE.get();
        let Ok(wasm) = compile_files(FRAME, &[(MAIN, template)]) else { panic!("no build") };
        let mut at = 8;
        let mut mutable = 0;
        while at < wasm.len() {
            let id = wasm[at];
            at += 1;
            let length = number(&wasm, &mut at) as usize;
            if id == 6 {
                let mut i = at;
                for _ in 0..number(&wasm, &mut i) {
                    // Type, mutability, then `i32.const value end`.
                    mutable += usize::from(wasm[i + 1]);
                    assert_eq!(wasm[i + 2], 0x41);
                    i += 3;
                    number(&wasm, &mut i);
                    assert_eq!(wasm[i], 0x0b);
                    i += 1;
                }
            }
            at += length;
        }
        assert_eq!(mutable, 1);
    }
}
