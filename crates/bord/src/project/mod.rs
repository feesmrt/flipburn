//! The projects of the terminal: programs with a state in several files, each in a folder of its
//! own, watched like the files of the chapters, built together in the background and then put to
//! a trial. The files on disk are the truth. There are three: the docking program
//! ([`crate::docking`]), the trade captain ([`crate::captain`]) and the autopilot
//! ([`crate::autopilot`]); a [`Kind`] says what is particular to each.

use crate::{
    Abort, Document, Line, Missing, Problem, Tone,
    board::{wrap_code, wrap_words},
    compile::{Failure, Rejected, compile_files, normalize},
    file::write_atomic,
    project::{machine::Machine, problem::Placed},
};
use lang::{Lang, Text, t};
use mission::{
    autopilot::{self, AutopilotProgram},
    captain::{self, CaptainProgram},
    docking::{
        program::{DockingProgram, Offer},
        trial::{self, Failure as Crashed},
    },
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

pub mod machine;
mod problem;

/// At most this many files.
pub const MAX_FILES: usize = 8;
/// Longest file name without `.rs`.
const MAX_NAME: usize = 24;
/// Names that mean something else in the build.
const RESERVED: [&str; 5] = ["frame", "lib", "mod", "main", "program"];
/// How often the folder is read.
const TICK: Duration = Duration::from_millis(250);

/// One of the three milestones of a trial.
pub struct Goal {
    /// Short heading.
    pub title: Text,
    /// What to do.
    pub instruction: Text,
    /// Revealed one at a time, the last one shows almost the solution.
    pub tips: [Text; 3],
    /// A neat trick, once it is reached.
    pub trick: Text,
}

/// What tells one project from another.
pub struct Kind {
    /// Folder of the project in the program folder.
    pub folder: &'static str,
    /// The file the ship looks for.
    pub main: &'static str,
    /// The content of a new [`Kind::main`].
    pub template: Text,
    /// The files the game compiles in front of the program.
    pub(crate) frame: &'static str,
    /// Name of the Cargo package for the player's editor.
    pub(crate) package: &'static str,
    /// The player's struct.
    pub(crate) struct_name: &'static str,
    /// The order that does nothing.
    pub(crate) idle: &'static str,
    /// Heading above the code's explanations.
    pub(crate) heading: Text,
    /// What is said once the trial is passed.
    pub(crate) passed: Text,
    /// What is said about a call that does not end.
    pub(crate) too_long: Text,
    /// The milestones, in order.
    pub goals: &'static [Goal; 3],
    /// Numbers the module takes and gives.
    pub(crate) inputs: usize,
    pub(crate) outputs: usize,
    /// Puts a built program to its trial.
    pub(crate) try_out: fn(Arc<Machine>, ShipId) -> Report,
}

/// One of the three projects.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Which {
    /// The docking program.
    #[default]
    Docking,
    /// The trade captain.
    Captain,
    /// The autopilot.
    Autopilot,
}

impl Which {
    /// All, in the order of the terminal.
    pub const ALL: [Self; 3] = [Self::Docking, Self::Captain, Self::Autopilot];

    /// The place in [`Which::ALL`].
    pub fn index(self) -> usize {
        self as usize
    }

    /// The one after this one, round.
    pub fn next(self) -> Self {
        Self::ALL[(self.index() + 1) % Self::ALL.len()]
    }

    /// What is particular to it.
    pub fn kind(self) -> &'static Kind {
        match self {
            Self::Docking => &crate::docking::KIND,
            Self::Captain => &crate::captain::KIND,
            Self::Autopilot => &crate::autopilot::KIND,
        }
    }
}

/// How a program did in its trial.
#[derive(Clone, Debug, PartialEq)]
pub enum Report {
    /// The approaches of the docking program.
    Docking(trial::Report),
    /// The round trip of the captain.
    Captain(captain::trial::Report),
    /// The flights of the autopilot.
    Autopilot(autopilot::trial::Report),
}

impl Report {
    /// Whether the program may run the real ship.
    pub fn passed(&self) -> bool {
        match self {
            Self::Docking(r) => r.passed(),
            Self::Captain(r) => r.passed(),
            Self::Autopilot(r) => r.passed(),
        }
    }

    /// The three milestones.
    pub fn milestones(&self) -> [bool; 3] {
        match self {
            Self::Docking(r) => r.milestones(),
            Self::Captain(r) => r.milestones(),
            Self::Autopilot(r) => r.milestones(),
        }
    }

    /// What to say about a trial that failed; `None` if it passed.
    fn failure_text(&self) -> Option<String> {
        match self {
            Self::Docking(r) => r.first_failure().map(|(number, failure)| {
                let count = trial::STARTS.len();
                let why = reason(failure);
                t!(
                    format!("Probe nicht bestanden. Anflug {number} von {count}: {why}"),
                    format!("Trial failed. Approach {number} of {count}: {why}")
                )
            }),
            Self::Captain(r) => r.failure.map(|failure| {
                let (why, days) = (captain_reason(failure), r.days.floor());
                t!(
                    format!("Probe nicht bestanden (nach {days} Flugtagen): {why}"),
                    format!("Trial failed (after {days} days of flight): {why}")
                )
            }),
            Self::Autopilot(r) => r.failure.zip(r.failed_flight()).map(|(failure, (from, to))| {
                let (number, why) = (r.legs.len() + 1, autopilot_reason(failure));
                let (from, to) = (from.name(), to.name());
                t!(
                    format!("Probe nicht bestanden. Flug {number} von 3, {from} nach {to}: {why}"),
                    format!("Trial failed. Flight {number} of 3, {from} to {to}: {why}")
                )
            }),
        }
    }

    /// What a passed trial did, if there is something to say.
    fn result_text(&self) -> Option<String> {
        match self {
            Self::Docking(_) => None,
            Self::Autopilot(r) if r.passed() => {
                let flights: Vec<String> = r
                    .legs
                    .iter()
                    .map(|leg| {
                        let days = mission::hud::grouped(leg.days, 1);
                        let fuel = mission::hud::grouped(leg.fuel, 1);
                        let to = leg.to.name();
                        t!(format!("{to} {days} T, {fuel} t"), format!("{to} {days} d, {fuel} t"))
                    })
                    .collect();
                let flights = flights.join(" · ");
                Some(t!(format!("Flüge: {flights}."), format!("Flights: {flights}.")))
            }
            Self::Autopilot(_) => None,
            Self::Captain(r) => {
                let (days, deals) = (r.days.ceil(), r.deals);
                let profit = mission::hud::grouped(r.profit.unsigned_abs() as f64, 0);
                let sign = if r.profit < 0 { "-" } else { "+" };
                let (de, en) = if r.cargo_counted {
                    (" mit der Ladung an Bord", ", cargo aboard included")
                } else {
                    ("", "")
                };
                Some(t!(
                    format!("Die Runde: {days} Tage, {deals} Geschäfte, {sign}{profit} Cr{de}."),
                    format!("The round: {days} days, {deals} deals, {sign}{profit} Cr{en}.")
                ))
            }
        }
    }
}

/// Why the captain's trial failed, in the current language.
pub fn captain_reason(failure: captain::trial::Failure) -> String {
    use captain::trial::Failure as F;
    match failure {
        F::Program => t!("das Programm ist abgestürzt", "the program crashed").into(),
        F::Stuck(None) => t!(
            "es kommt nicht weiter (keine Rundreise: andocken, handeln, zu einer anderen Station \
             und zurück)",
            "it gets nowhere (no round trip: dock, trade, on to another station and back)"
        )
        .into(),
        F::Stuck(Some(why)) => {
            let why = why.text();
            t!(
                format!("es kommt nicht weiter, zuletzt abgelehnt: {why}"),
                format!("it gets nowhere, last refused: {why}")
            )
        }
        F::Propellant => t!("der Treibstoff geht aus", "it runs out of propellant").into(),
        F::TooMuchWork => t!("es rechnet zu viel", "it computes too much").into(),
    }
}

/// Why a flight of the autopilot's trial failed, in the current language.
pub fn autopilot_reason(failure: autopilot::trial::Failure) -> String {
    use autopilot::trial::Failure as F;
    let away = |m: f64| mission::hud::distance(m);
    match failure {
        F::Program => t!("das Programm ist abgestürzt", "the program crashed").into(),
        F::TooFast(v) => {
            let v = mission::hud::speed(v);
            t!(format!("zu schnell am Ziel ({v})"), format!("too fast at the destination ({v})"))
        }
        F::Missed(m) => {
            let m = away(m);
            t!(
                format!("Ziel verfehlt (nie näher als {m})"),
                format!("missed the destination (never closer than {m})")
            )
        }
        F::Propellant => t!("der Treibstoff geht aus", "it runs out of propellant").into(),
        F::Crash(_) => t!(
            "das Schiff prallt auf einen Himmelskörper",
            "the ship crashes into a planet or moon"
        )
        .into(),
        F::NoEnd(m) => {
            let m = away(m);
            t!(
                format!("es kommt nie an (zuletzt {m} vom Ziel)"),
                format!("it never arrives (last {m} from the destination)")
            )
        }
        F::TooMuchWork => t!("es rechnet zu viel", "it computes too much").into(),
    }
}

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
fn new_file_text(main: &str, name: &str) -> String {
    let module = name.trim_end_matches(".rs");
    t!(
        format!(
            "// Ein eigenes Modul. Schreib in {main}: mod {module};\n\
             // und benutze Dinge mit {module}::name. Sie brauchen pub.\n\nuse crate::*;\n"
        ),
        format!(
            "// A module of your own. Write in {main}: mod {module};\n\
             // and use things with {module}::name. They need pub.\n\nuse crate::*;\n"
        )
    )
}

/// The files of the project in `folder`: `main` first, then the others by name.
fn listed(folder: &Path, main: &str) -> Vec<String> {
    let mut others: Vec<String> = fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| !t.is_dir()))
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|n| n != main && file_name(n).is_ok_and(|ok| ok == *n))
        .collect();
    others.sort();
    others.truncate(MAX_FILES - 1);
    [main.to_string()].into_iter().chain(others).collect()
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

/// One project.
pub struct Project {
    kind: &'static Kind,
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
    pub fn open_kind(kind: &'static Kind, programs: &Path, ship: ShipId) -> io::Result<Self> {
        let folder = programs.join(kind.folder);
        let folder = std::path::absolute(&folder).unwrap_or(folder);
        fs::create_dir_all(&folder)?;
        let main = folder.join(kind.main);
        if !main.exists() {
            write_atomic(&main, kind.template.get())?;
        }
        write_stub(kind, &folder)?;
        let mut project = Self {
            kind,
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

    /// What kind of project it is.
    pub fn kind(&self) -> &'static Kind {
        self.kind
    }

    /// The folder of the project.
    pub fn folder(&self) -> &Path {
        &self.folder
    }

    /// The open files, the main one first.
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
        let made = fs::File::create_new(&path).and_then(|mut f| {
            io::Write::write_all(&mut f, new_file_text(self.kind.main, &name).as_bytes())
        });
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
        let main = self.kind.main;
        let names = listed(&self.folder, main);
        let shown = self.files.get(self.current).map(|f| f.name.clone());
        self.files.retain(|f| names.contains(&f.name) || f.document.is_unsaved());
        for name in &names {
            if !self.files.iter().any(|f| f.name == *name) {
                let template = if name == main { self.kind.template } else { Text::new("", "") };
                let document = Document::with_template(self.folder.join(name), template);
                self.files.push(File { name: name.clone(), document });
            }
        }
        self.files.sort_by(|a, b| (a.name != main, &a.name).cmp(&(b.name != main, &b.name)));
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
        let whole = files.iter().any(|f| f.0 == main)
            && files.iter().all(|f| !f.1.trim().is_empty() || f.0 != main);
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
        let kind = self.kind;
        thread::spawn(move || {
            // Without a receiver the game has already closed.
            let _ = sender.send(build(kind, &copy));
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
                let (abort, file) = problem::from_rustc(self.kind, stderr, &sources.files);
                explained(abort, file)
            }
            Built::Broken(placed) => State::Problem(Box::new(placed.0.clone()), placed.1.clone()),
            Built::Failed(failure) => explained(failure.explain(), None),
        }
    }

    /// For the voyage: the last version that compiled, if it passed its trial. A version that
    /// does not compile leaves the one before in charge. [`Offer::Unavailable`] for another kind.
    pub fn offer(&self) -> Offer {
        match &self.good {
            Some((program, Report::Docking(report))) if report.passed() => {
                Offer::Ready(program.clone() as Arc<dyn DockingProgram>)
            }
            _ if self.translating() => Offer::Pending,
            _ => Offer::Unavailable,
        }
    }

    /// The same for the captain.
    pub fn captain_offer(&self) -> captain::Offer {
        match &self.good {
            Some((program, Report::Captain(report))) if report.passed() => {
                captain::Offer::Ready(program.clone() as Arc<dyn CaptainProgram>)
            }
            _ if self.translating() => captain::Offer::Pending,
            _ => captain::Offer::Unavailable,
        }
    }

    /// The same for the autopilot.
    pub fn autopilot_offer(&self) -> autopilot::Offer {
        match &self.good {
            Some((program, Report::Autopilot(report))) if report.passed() => {
                autopilot::Offer::Ready(program.clone() as Arc<dyn AutopilotProgram>)
            }
            _ if self.translating() => autopilot::Offer::Pending,
            _ => autopilot::Offer::Unavailable,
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
        (self.tips[goal] < self.kind.goals[goal].tips.len()).then_some(self.tips[goal] + 1)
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
        // Room above, or the dots of a capital umlaut are cut off.
        add(&mut out, self.kind.heading.get(), Tone::Good, 0.25);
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
            State::Tried(report) => {
                match report.failure_text() {
                    None => add(&mut out, self.kind.passed.get(), Tone::Good, 0.3),
                    Some(text) => add(&mut out, &text, Tone::Caution, 0.3),
                }
                if let Some(text) = report.result_text() {
                    add(&mut out, &text, Tone::Text, 0.0);
                }
            }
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
        let goals = self.kind.goals;
        for (i, goal) in goals.iter().enumerate() {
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
            add(&mut out, &goals[goal].instruction.to_string(), Tone::Text, 0.4);
            for (n, tip) in goals[goal].tips.iter().take(self.tips[goal]).enumerate() {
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
            for goal in goals {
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
        Crashed::TooMuchWork => t!("es rechnet zu viel", "it computes too much").into(),
    }
}

fn build(kind: &'static Kind, sources: &Sources) -> Built {
    let files: Vec<(&str, &str)> =
        sources.files.iter().map(|f| (f.0.as_str(), f.1.as_str())).collect();
    let wasm = match compile_files(kind.frame, &files) {
        Ok(wasm) => wasm,
        Err(Rejected::Diagnostics(stderr)) => return Built::Rejected(stderr),
        Err(Rejected::Failure(failure)) => return Built::Failed(failure),
    };
    match Machine::load(kind, &wasm, sources.files.clone()) {
        Ok(machine) => {
            let machine = Arc::new(machine);
            let report = (kind.try_out)(machine.clone(), sources.ship);
            Built::Program(machine, report)
        }
        Err(placed) => Built::Broken(placed),
    }
}

/// Why files gave no program, and the file of the line.
pub type Refused = (Abort, Option<String>);

/// Builds and tries files without a folder, as the background thread does; for tests and tools.
///
/// # Errors
///
/// The problem of compiling or loading, and the file of its line.
pub fn build_kind(
    kind: &'static Kind,
    files: &[(&str, &str)],
    ship: ShipId,
) -> Result<(Arc<Machine>, Report), Refused> {
    let files = files.iter().map(|f| (f.0.to_string(), normalize(f.1))).collect();
    let sources = Sources { files, ship };
    match build(kind, &sources) {
        Built::Program(program, report) => Ok((program, report)),
        Built::Rejected(stderr) => Err(problem::from_rustc(kind, &stderr, &sources.files)),
        Built::Broken(placed) => {
            let (problem, file) = *placed;
            Err((Abort::Problem(Box::new(problem)), file))
        }
        Built::Failed(failure) => Err((failure.explain(), None)),
    }
}

/// A small Cargo project beside the files, so that the player's own editor (rust-analyzer) knows
/// the types. The game does not use it.
fn write_stub(kind: &Kind, folder: &Path) -> io::Result<()> {
    let stub = folder.join(".stub");
    fs::create_dir_all(&stub)?;
    let cargo = folder.join("Cargo.toml");
    if !cargo.exists() {
        let package = kind.package;
        write_atomic(
            &cargo,
            &format!(
                "# Only for your editor; the game builds without Cargo.\n[package]\nname = \
                 \"{package}\"\nversion = \"0.1.0\"\nedition = \"2024\"\npublish = false\n\n\
                 [lib]\npath = \".stub/lib.rs\"\ncrate-type = [\"cdylib\"]\n\n[workspace]\n"
            ),
        )?;
    }
    let source = format!(
        "#![allow(dead_code, unused)]\n{}",
        kind.frame.replace(
            &format!("#[path = \"{}\"]", kind.main),
            &format!("#[path = \"../{}\"]", kind.main)
        )
    );
    let lib = stub.join("lib.rs");
    if fs::read_to_string(&lib).is_ok_and(|old| old == source) {
        return Ok(());
    }
    write_atomic(&lib, &source)
}

/// The folders of all projects.
const FOLDERS: [&str; 3] =
    [crate::docking::FOLDER, crate::captain::FOLDER, crate::autopilot::FOLDER];

/// Whether the program folder holds a project.
pub(crate) fn any(programs: &Path) -> bool {
    FOLDERS.iter().any(|f| programs.join(f).is_dir())
}

/// Moves the projects of the program folder into `target`, if there are any.
pub(crate) fn set_aside(programs: &Path, target: &Path) -> io::Result<()> {
    for name in FOLDERS {
        let folder = programs.join(name);
        if folder.is_dir() {
            fs::create_dir_all(target)?;
            fs::rename(folder, target.join(name))?;
        }
    }
    Ok(())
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
        for kind in [&crate::docking::KIND, &crate::captain::KIND, &crate::autopilot::KIND] {
            let template = kind.template.get();
            let Ok(wasm) = compile_files(kind.frame, &[(kind.main, template)]) else {
                panic!("no build of {}", kind.main)
            };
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
            assert_eq!(mutable, 1, "{}", kind.main);
        }
    }
}
