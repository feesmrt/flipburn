//! The learning mode "Systemausfall" (system failure): the player writes the ship systems. Here
//! only `bord` and the voyage are connected and the board panel, battery, engine gauge and messages
//! are drawn; content and line wrapping are in `bord`, the layout in `mission::layout`.
//!
//! - This is how the game starts. The argument `free` (or `frei`) or `FLIPBURN_OUTAGE=0` starts
//!   the free flight without programs instead; `outage` (the old `systemausfall` still works) or
//!   `FLIPBURN_OUTAGE=1` ask for the story. Picture and measuring runs (`FLIPBURN_SCREENSHOT`,
//!   `FLIPBURN_MEASURE`) stay free unless asked. With the argument `new` (or `neu`), programs and progress move to
//!   `programme/alt-<time>` and it starts from scratch.
//! - After chapter 4 the same ship goes on freely ([`mission::Stage::Open`]): [`State::connect`]
//!   opens it up, the board shrinks to one line, and the solved programs do their jobs for real.
//! - The argument `test` starts the test game with everything done ([`sandbox`]).
//! - `FLIPBURN_PROGRAMS=<folder>`: folder of the program files instead of `programme`.
//! - `FLIPBURN_CHAPTER=<n>`: with chapter n unlocked, without touching the saved progress.
//! - Code is written in the board terminal (`terminal`), the period key opens it.
//!
//! Only for pictures (`FLIPBURN_SCREENSHOT`), after compiling:
//!
//! - `FLIPBURN_SEQUENCE=A:2,H:6,5:6,-9:40`: key and that many seconds of flight time, one after the
//!   other. `5` to `9` (with a minus: Shift), `A D W S V C` held, `H M B X` pressed once, `Z`
//!   ignites or aborts (comma key), `drill` starts a practice against rocks (`Shift`+`B`),
//!   `exercise` the exercise of the arrays (`T`), `trial` a trial of the tractor beam
//!   (`Shift`+`B` on its tab), `ok` dismisses a message.
//! - `FLIPBURN_HINTS=<n>`: then reveal this many hints.
//!
//! [`OutagePlugin`] registers its setups and the terminal's at `Startup`. In `Update`, chained
//! after the flight keys and before the clock: `keys` (only while the menu is closed),
//! `terminal::pointer`, [`connect`]; after the clock: [`check`], then ship lights, terminal drawing
//! and the `draw`, `overlay` and `engine` systems before `ui::markers`; `flush` runs in `Last`. The
//! module owns [`Outage`]. `check` keeps running with the menu open but lets no time pass.

use crate::{
    Game, ScreenState, input,
    instruments::{self, AMBER, Covered, DIM, GROUND, ICE, Occupied, Power, RED, TEAL},
    menu::{self, Menu, Options},
    sandbox, ship_model,
    ship_view::ShipCamera,
    terminal::{self, Terminal},
    ui::{self, UiRoot},
};
use bevy::{prelude::*, text::FontSize};
use bord::{
    BoardComputer, LINE_HEIGHT, Progress, Readout, RunState, Session, Sheet, System, Tone, docking,
    project::Which,
    saves::{self, Learning},
};
use lang::t;
use mission::{
    Controls, Stage, Systems, Voyage,
    array_control::ArrayProgram,
    burn::{self, End},
    defence::Gunner,
    docking::program::Offer,
    hud,
    layout::Layout,
    light,
    mining::BeamProgram,
    screen::{Rect, ViewKind},
    trade::Program as Bought,
};
use sim::{Aim, Helm, Pilot, Vec3 as DVec3};
use std::{
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        Arc, Mutex, PoisonError,
        mpsc::{self, Receiver, Sender},
    },
    thread,
    time::UNIX_EPOCH,
};

/// Default folder of the program files.
const FOLDER: &str = "programme";
/// Lines of the board panel; more do not fit into any window.
const LINES: usize = 64;
/// Battery before the reactor starts, in kWh. It never runs empty.
const LOW: f64 = 4.5;
/// Battery when fully charged, in kWh.
const FULL: f64 = 36.0;
/// Consumption on battery in kW.
const CONSUMPTION: f64 = 3.0;
/// How fast it charges once the reactor runs, in kWh per second.
const CHARGING: f64 = 0.5;
/// This long after switching on, the flickering is certainly over.
const LONG_AGO: f64 = 10.0;
/// How often the scanner asks again, in seconds of real time.
const SCAN: f64 = 1.0;
/// This long after a failed practice the next one starts, in seconds: time to read why.
const RETRY: f64 = 10.0;
/// In the free game the whole board stays this long after a practice, an exercise or a hint, in s.
const LINGER: f64 = 20.0;

/// Whether the game runs as the story: unless the free flight was asked for.
pub fn requested() -> bool {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let environment = std::env::var("FLIPBURN_OUTAGE").ok();
    let picture = crate::menu::picture();
    story_asked(&arguments, environment.as_deref(), picture)
}

/// The arguments come first, then `FLIPBURN_OUTAGE`; without either it is the story, except for
/// picture and measuring runs, which must not touch the player's programs unasked.
fn story_asked(arguments: &[String], environment: Option<&str>, picture: bool) -> bool {
    if arguments.iter().any(|a| is_free_argument(a)) {
        return false;
    }
    if arguments.iter().any(|a| is_outage_argument(a) || a == "test") {
        return true;
    }
    match environment {
        Some("0") => false,
        Some("1") => true,
        _ => !picture,
    }
}

/// `free`, or in German.
fn is_free_argument(argument: &str) -> bool {
    matches!(argument, "free" | "frei")
}

/// `outage`, or its earlier name.
fn is_outage_argument(argument: &str) -> bool {
    matches!(argument, "outage" | "systemausfall")
}

/// `new`, or its earlier name.
fn is_new_argument(argument: &str) -> bool {
    matches!(argument, "new" | "neu")
}

/// What keys the solved tasks unlock. An open task already releases its key for trying out.
pub fn systems(session: &Session) -> Systems {
    let hand = System::ManualControl;
    let reached = session.is_unlocked(hand);
    let solved = |task| reached && session.is_solved(hand, task);
    Systems {
        yaw: reached,
        thrusters: solved(0),
        hold: solved(0),
        throttle: solved(1),
        boost: solved(2),
        aim: session.is_unlocked(System::Attitude),
        engine: session.is_unlocked(System::Engine),
        drill: session.is_unlocked(System::Defence),
        guns: session.is_done(System::Defence),
        arrays: session.is_unlocked(System::Solar),
        repaired: session.is_done(System::Engine),
    }
}

/// The learning mode. The `Mutex` as with [`Game`]: the channel receivers are not `Sync`.
#[derive(Resource)]
pub struct Outage(Mutex<State>);

/// One ship system: its compiler and the text in the terminal.
pub struct Station {
    /// Board computer, or why there is none.
    pub computer: Result<BoardComputer, String>,
    /// Full path of the file.
    pub file: PathBuf,
    /// The text in the terminal and the file behind it.
    pub document: bord::Document,
    /// Version of the board computer's program that is loaded into the session.
    generation: u64,
    /// The file conflict was already reported.
    warned: bool,
    /// The crash of the program was already reported.
    crashed: bool,
}

/// Everything the learning mode keeps.
pub struct State {
    /// In the order of [`System::ALL`].
    stations: Vec<Station>,
    /// The tab in the terminal.
    pub active: System,
    /// The projects of the free game, by [`Which::index`], once their folder is there or they
    /// are shown.
    pub projects: [Option<docking::Project>; 3],
    /// The terminal shows a project instead of the chapter of `active`.
    pub viewing_project: bool,
    /// The project it shows.
    pub viewing: Which,
    /// The player's own autopilot flies instead of the built-in one, for the button.
    pub own_autopilot: bool,
    /// What the captain does aboard, for the button in the terminal.
    pub captain_run: CaptainRun,
    /// The chapter the tab was last switched to.
    chapter: System,
    /// Tasks, progress and messages.
    pub session: Session,
    /// Folder of the program files.
    folder: PathBuf,
    /// Last saved progress; `None`: save nothing.
    saved: Option<Progress>,
    /// Journey number of the voyage last seen, to notice a new one.
    journey: u64,
    /// Errors from opening the external editor.
    open_errors: (Sender<String>, Receiver<String>),
    /// Practices against rocks started, which picks the next swarm.
    drills: u64,
    /// Trials of the tractor beam started, which picks their pieces.
    trials: u64,
    /// Seconds until a failed practice starts again by itself.
    retry: Option<f64>,
    /// Seconds for which the free game still shows the whole board.
    linger: f64,
    /// Seconds since power was switched on.
    power: Option<f64>,
    /// Battery content in kWh.
    charge: f64,
    /// Time since the last scanner measurement in s.
    since_scan: f64,
    /// Only for the picture: a key with 0 seconds, so that its hint stays until the picture is
    /// taken.
    repeat: Option<String>,
    /// The picture may be taken.
    pub settled: bool,
}

impl Outage {
    /// Mutable access without locking.
    pub fn state(&mut self) -> &mut State {
        self.0.get_mut().unwrap_or_else(PoisonError::into_inner)
    }

    /// Programs compiled and the picture script has run.
    pub fn settled(&self) -> bool {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).settled
    }

    /// Reads folder, the `new` argument and `FLIPBURN_CHAPTER`.
    fn new() -> Self {
        let folder = sandbox::folder("FLIPBURN_PROGRAMS", FOLDER);
        if std::env::args().skip(1).any(|a| is_new_argument(&a)) {
            let now = UNIX_EPOCH.elapsed().map_or(0, |d| d.as_secs());
            match bord::start_over(&folder, now) {
                Ok(Some(old)) => println!("Old programs are in {}", old.display()),
                Ok(None) => {}
                Err(e) => {
                    eprintln!("Could not start over: {e}");
                    std::process::exit(1);
                }
            }
        }
        sandbox::set_up(&folder);
        let chapter = std::env::var("FLIPBURN_CHAPTER").ok().and_then(|k| k.parse().ok());
        Self::with_chapter(folder, chapter)
    }

    /// For tests: a learning mode in `folder`.
    #[cfg(test)]
    pub fn in_folder(folder: PathBuf) -> Self {
        Self::with_chapter(folder, None)
    }

    /// `chapter` (from 1) replaces the saved progress without overwriting it.
    pub fn with_chapter(folder: PathBuf, chapter: Option<usize>) -> Self {
        Self(Mutex::new(State::new(folder, chapter)))
    }
}

impl State {
    /// Loads progress, migrates old file names and sets up the stations.
    fn new(folder: PathBuf, chapter: Option<usize>) -> Self {
        // Before the first read: old files move to the new names. They would otherwise stay behind
        // as soon as a template appears next to them; that also applies to a chosen chapter.
        let mut saved = bord::load_progress(&folder);
        let notes = bord::migrate(&folder, &mut saved);
        let progress = match chapter {
            Some(n) => {
                let mut progress = Progress::default();
                progress.iter_mut().take(n.saturating_sub(1)).for_each(|s| *s = [true; 3]);
                progress
            }
            None => saved,
        };
        let mut session = Session::with_progress(progress);
        // All in one notice, a second one would replace the first.
        if !notes.is_empty() {
            session.start_notice(notes.join(" "));
        }
        let stations = System::ALL.into_iter().map(|s| Station::new(s, &folder)).collect();
        let powered = session.is_solved(System::EmergencyPower, 0);
        let charged = session.is_done(System::EmergencyPower);
        Self {
            stations,
            active: session.current(),
            projects: [None, None, None],
            viewing_project: false,
            viewing: Which::default(),
            own_autopilot: false,
            captain_run: CaptainRun::None,
            chapter: session.current(),
            session,
            folder,
            saved: chapter.is_none().then_some(progress),
            journey: 0,
            open_errors: mpsc::channel(),
            drills: 0,
            trials: 0,
            retry: None,
            linger: 0.0,
            power: powered.then_some(LONG_AGO),
            charge: if charged { FULL } else { LOW },
            since_scan: SCAN,
            repeat: None,
            settled: false,
        }
    }

    /// What belongs to a save.
    pub fn collect(&self) -> std::io::Result<Learning> {
        let documents = System::ALL.into_iter().map(|s| (s, &self.station(s).document));
        Ok(Learning {
            progress: self.session.progress(),
            charge: self.charge,
            active: self.active,
            programs: saves::collect_programs(&self.folder, documents)?,
        })
    }

    /// `false` with a chosen chapter: then nothing is saved on its own.
    pub fn persistent(&self) -> bool {
        self.saved.is_some()
    }

    /// Everything anew from the folder, as at program start. The old compilers and texts are
    /// dropped and can no longer feed anything in.
    fn reload(&mut self) {
        let settled = self.settled;
        *self = Self::new(self.folder.clone(), None);
        self.settled = settled;
    }

    /// Replaces programs and progress with those of a save. If that fails, what is on disk applies.
    pub fn restore(&mut self, learning: &Learning) -> std::io::Result<()> {
        let (charge, active) = (self.charge, self.active);
        // Remove them first: they must not write their backups back.
        self.stations.clear();
        let result = saves::restore_programs(&self.folder, learning);
        self.reload();
        let (charge, active) = match result {
            Ok(()) => (learning.charge, learning.active),
            Err(_) => (charge, active),
        };
        self.charge = charge.clamp(LOW, FULL);
        if self.session.is_unlocked(active) {
            self.active = active;
        }
        result
    }

    /// Deletes programs and progress and starts with the templates. The projects move aside
    /// instead.
    pub fn erase(&mut self) -> std::io::Result<()> {
        self.stations.clear();
        (self.projects, self.viewing_project) = ([None, None, None], false);
        let result = saves::erase(&self.folder);
        sandbox::set_up(&self.folder);
        self.reload();
        result
    }

    /// After switching the language: unchanged templates switch along, unlocked ones are recompiled
    /// at once, the scanner names the new names immediately. Returns what failed.
    pub fn follow_language(&mut self) -> Vec<String> {
        let mut failed = Vec::new();
        for system in System::ALL {
            let unlocked = self.session.is_unlocked(system);
            let station = &mut self.stations[system.number()];
            match station.document.follow_language() {
                Ok(true) => {
                    if let Ok(computer) = &mut station.computer
                        && unlocked
                    {
                        computer.source_saved(&station.document.editor.text());
                    }
                }
                Ok(false) => {}
                Err(why) => failed.push(format!("{}: {why}", system.chapter().file)),
            }
            if let Ok(computer) = &mut station.computer {
                computer.language_changed();
            }
        }
        for file in self.projects.iter_mut().flatten().flat_map(docking::Project::files_mut) {
            if let Err(why) = file.document.follow_language() {
                failed.push(format!("{}: {why}", file.name));
            }
        }
        self.since_scan = SCAN;
        failed
    }

    /// An unlocked program is not yet compiled or not yet in the ship.
    pub fn translating(&self) -> bool {
        if self.projects.iter().flatten().any(docking::Project::translating) {
            return true;
        }
        System::ALL.into_iter().filter(|&s| self.session.is_unlocked(s)).any(|s| {
            let station = self.station(s);
            station
                .computer
                .as_ref()
                .is_ok_and(|c| c.translating() || station.generation != c.generation())
        })
    }
}

/// What the captain does aboard.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CaptainRun {
    /// There is none aboard.
    #[default]
    None,
    /// It is at work.
    Active,
    /// It is stopped.
    Paused,
}

impl Station {
    /// Creates the board computer and opens the document with its template.
    fn new(system: System, folder: &Path) -> Self {
        let chapter = system.chapter();
        let computer = BoardComputer::for_system(system, folder).map_err(|e| {
            eprintln!("Folder {} is not writable: {e}", folder.display());
            e.to_string()
        });
        let file =
            computer.as_ref().map_or_else(|_| folder.join(chapter.file), |c| c.file().into());
        let file = std::path::absolute(&file).unwrap_or(file);
        let document = bord::Document::with_template(&file, chapter.template);
        Self { computer, file, document, generation: 0, warned: false, crashed: false }
    }

    /// State of the compiled program.
    pub fn status(&self) -> Option<RunState> {
        self.computer.as_ref().ok().map(BoardComputer::status)
    }

    /// The running program, if any.
    fn program(&self) -> Option<Arc<bord::Program>> {
        self.computer.as_ref().ok()?.program()
    }
}

impl State {
    /// The station of a system.
    pub fn station(&self, system: System) -> &Station {
        &self.stations[system.number()]
    }

    /// The station of the tab.
    pub fn tab(&self) -> &Station {
        self.station(self.active)
    }

    /// Mutable station of the tab.
    pub fn tab_mut(&mut self) -> &mut Station {
        &mut self.stations[self.active.number()]
    }

    /// The text the terminal shows: a file of the project or that of the chapter.
    pub fn document(&self) -> &bord::Document {
        match self.shown_project() {
            Some(project) => project.document(),
            None => &self.tab().document,
        }
    }

    /// The same, to edit it.
    pub fn document_mut(&mut self) -> &mut bord::Document {
        match &mut self.projects[self.viewing.index()] {
            Some(project) if self.viewing_project => project.document_mut(),
            _ => &mut self.stations[self.active.number()].document,
        }
    }

    /// The project, while the terminal shows it.
    pub fn shown_project(&self) -> Option<&docking::Project> {
        let project = &self.projects[self.viewing.index()];
        project.as_ref().filter(|_| self.viewing_project)
    }

    /// The same, to change it.
    pub fn shown_project_mut(&mut self) -> Option<&mut docking::Project> {
        let project = &mut self.projects[self.viewing.index()];
        project.as_mut().filter(|_| self.viewing_project)
    }

    /// Opens a project, creating its folder and the template the first time. Shows it; a
    /// failure becomes a notice.
    pub fn show_project(&mut self, voyage: &Voyage, which: Which) {
        self.open_project(voyage, which);
        self.viewing_project = self.projects[which.index()].is_some();
        if self.viewing_project {
            self.viewing = which;
        }
    }

    fn open_project(&mut self, voyage: &Voyage, which: Which) {
        let slot = &mut self.projects[which.index()];
        if slot.is_some() {
            return;
        }
        match docking::Project::open_kind(which.kind(), &self.folder, voyage.ship_id()) {
            Ok(project) => *slot = Some(project),
            Err(e) => self.session.notice_localized(|| {
                t!(
                    format!("Projektordner nicht angelegt: {e}"),
                    format!("Could not create the project folder: {e}")
                )
            }),
        }
    }

    /// The programs of the free game: watched, built, tried and offered to the ship.
    fn tend_project(&mut self, voyage: &mut Voyage) {
        if voyage.stage() != Stage::Open {
            return;
        }
        for which in Which::ALL {
            if self.projects[which.index()].is_none()
                && self.folder.join(which.kind().folder).is_dir()
            {
                self.open_project(voyage, which);
            }
        }
        for project in self.projects.iter_mut().flatten() {
            project.poll(voyage.ship_id());
        }
        let [docking, captain, autopilot] = &self.projects;
        voyage.set_docking_program(
            docking.as_ref().map_or(Offer::Unavailable, docking::Project::offer),
        );
        let none = mission::captain::Offer::Unavailable;
        voyage.set_captain_program(captain.as_ref().map_or(none, docking::Project::captain_offer));
        let none = mission::autopilot::Offer::Unavailable;
        voyage.set_autopilot_program(
            autopilot.as_ref().map_or(none, docking::Project::autopilot_offer),
        );
        self.own_autopilot = voyage.own_autopilot_on();
        self.captain_run = if voyage.captain_active() {
            CaptainRun::Active
        } else if voyage.captain_paused() {
            CaptainRun::Paused
        } else {
            CaptainRun::None
        };
    }

    /// Dismisses the message shown: the story's, else the board computer's.
    fn dismiss_message(&mut self, voyage: &mut Voyage) {
        if voyage.story_message().is_some() {
            voyage.dismiss_story();
        } else {
            self.session.dismiss_message();
        }
    }

    /// Compiles what is unlocked, checks new programs and gives them to the ship; a new journey
    /// starts from scratch.
    fn connect(&mut self, voyage: &mut Voyage) {
        // A new program takes over a running practice from the start.
        let mut renewed = false;
        // Likewise for a running exercise of the arrays.
        let mut new_arrays = false;
        // And a running trial of the tractor beam.
        let mut new_beam = false;
        // In order: a solved chapter unlocks the next one within the same frame.
        for system in System::ALL {
            if !self.session.is_unlocked(system) {
                continue;
            }
            let station = &mut self.stations[system.number()];
            let Ok(computer) = &mut station.computer else { continue };
            computer.poll();
            if station.generation != computer.generation() {
                station.generation = computer.generation();
                if let Some(program) = computer.program() {
                    self.session.load_program(program);
                    renewed |= system == System::Defence;
                    new_arrays |= system == System::Solar;
                    new_beam |= system == System::Tractor;
                }
            }
        }
        if self.journey != voyage.journey() {
            self.journey = voyage.journey();
            for station in &mut self.stations {
                if let Ok(computer) = &mut station.computer {
                    computer.restart();
                }
            }
            self.session.new_attempt();
            self.retry = None;
        }
        voyage.set_systems(Some(systems(&self.session)));
        if voyage.stage() == Stage::Outage && self.session.prologue_done() {
            voyage.open_up();
        }
        self.tend_project(voyage);
        let done = |system| self.session.is_done(system);
        voyage.set_own_solved([done(System::Scanner), done(System::Solar), done(System::Defence)]);
        let beam_done = done(System::Tractor);
        voyage.set_tractor_solved(beam_done);
        // The beam only takes a program that does all three things.
        let beam = self.station(System::Tractor).program().filter(|_| beam_done);
        voyage.set_beam_program(beam.map(|p| p as Arc<dyn BeamProgram>));
        if voyage.trying_beam() {
            let broken =
                self.station(System::Tractor).program().is_none_or(|p| p.problem().is_some());
            if broken {
                voyage.stop_beam_trial();
            } else if new_beam {
                voyage.stop_beam_trial();
                self.start_trial(voyage);
            }
        }
        self.session.set_trial(voyage.trying_beam());
        if voyage.stage() == Stage::Open {
            self.command_guns(voyage);
            self.report_crashes();
        }
        let program = |system| {
            self.session.is_unlocked(system).then(|| self.station(system).program()).flatten()
        };
        voyage.set_helm(program(System::ManualControl).map(|p| p as Arc<dyn Helm>));
        voyage.set_pilot(program(System::Attitude).map(|p| p as Arc<dyn Pilot>));
        let engine = program(System::Engine).map(|p| p as Arc<dyn burn::Program>);
        voyage.set_engine_program(engine, self.session.long_goal());
        voyage.set_array_program(program(System::Solar).map(|p| p as Arc<dyn ArrayProgram>));
        if voyage.exercise().is_some() {
            let crashed =
                self.station(System::Solar).program().is_none_or(|p| p.problem().is_some());
            if crashed {
                // The board shows what went wrong.
                voyage.stop_exercise();
            } else if new_arrays {
                voyage.stop_exercise();
                self.start_exercise(voyage);
            }
        }
        self.session.set_exercise(voyage.exercise().map(|e| {
            let now = voyage.vessel().ticks();
            let left = (mission::array_control::EXERCISE_TIME - e.time(now)).ceil().max(0.0);
            (e.phase(now), left as u32)
        }));
        if voyage.defence().drilling() {
            let crashed =
                self.station(System::Defence).program().is_none_or(|p| p.problem().is_some());
            if crashed {
                // The board shows what went wrong.
                voyage.stop_drill();
            } else if renewed {
                self.start_drill(voyage);
            }
        }
        let defence = voyage.defence();
        let running = defence.drilling().then(|| (defence.rocks().len(), defence.hull()));
        self.session.set_drill(running);
    }

    /// In the free game the solved fire control is the automatic defence. If it has crashed, the
    /// guns are the player's.
    fn command_guns(&mut self, voyage: &mut Voyage) {
        let system = System::Defence;
        // A bought defence is the built-in fire control.
        let own = self.session.is_done(system) && !voyage.bought(Bought::Defence);
        let program = own.then(|| self.station(system).program()).flatten();
        let crashed = program.as_ref().is_some_and(|p| p.problem().is_some());
        voyage.set_gunner(program.map(|p| p as Arc<dyn Gunner>));
        if crashed && voyage.gunner_failed() {
            self.session.notice_localized(|| {
                t!(
                    "Dein Abwehrprogramm ist abgestürzt: Die Geschütze gehören jetzt dir (F, Tab).",
                    "Your defence program has crashed: the guns are yours now (F, Tab)."
                )
                .into()
            });
        }
    }

    /// In the free game the board is small, so a crashed program says so itself.
    fn report_crashes(&mut self) {
        for system in System::ALL {
            let station = &mut self.stations[system.number()];
            let crashed = matches!(station.status(), Some(RunState::Crashed(_)));
            let new = crashed && !station.crashed;
            station.crashed = crashed;
            // The guns report it themselves.
            if new && system != System::Defence {
                let name = system.chapter().name;
                self.session.notice_localized(|| {
                    let name = name.get();
                    t!(
                        format!("Programm abgestürzt: {name}. Terminal öffnen (.)."),
                        format!("Program crashed: {name}. Open the terminal (.).")
                    )
                });
            }
        }
    }

    /// The system whose board the flight view shows: in the free game that of what is running,
    /// else the project of the tab.
    fn board_system(&self, voyage: &Voyage) -> System {
        if voyage.stage() != Stage::Open {
            return self.session.current();
        }
        if voyage.trying_beam() {
            System::Tractor
        } else if voyage.defence().drilling() || self.retry.is_some() {
            System::Defence
        } else if voyage.exercise().is_some() {
            System::Solar
        } else if self.active.number() >= System::PROLOGUE {
            self.active
        } else {
            self.session.current()
        }
    }

    /// Whether the flight view shows the whole board: always in the learning mode, in the free
    /// game while there is something to see.
    fn whole_board(&self, voyage: &Voyage) -> bool {
        voyage.stage() != Stage::Open
            || voyage.defence().drilling()
            || voyage.exercise().is_some()
            || voyage.trying_beam()
            || self.retry.is_some()
            || self.linger > 0.0
            || self.session.notice_up()
    }

    /// Starts a practice against rocks with the player's program, if there is one.
    fn start_drill(&mut self, voyage: &mut Voyage) {
        if !self.session.can_drill() {
            return;
        }
        if let Ok(computer) = &mut self.stations[System::Defence.number()].computer {
            // Forgets an earlier crash.
            computer.restart();
        }
        let Some(program) = self.station(System::Defence).program() else { return };
        self.retry = None;
        voyage.stop_exercise();
        if voyage.start_drill(self.drills + 1, Some(program as Arc<dyn Gunner>)) {
            self.drills += 1;
        } else {
            self.session.notice_localized(|| {
                t!(
                    "Die Probe geht nur im freien Flug, ohne echten Schwarm.",
                    "The trial needs free flight and no real swarm."
                )
                .into()
            });
        }
    }

    /// Starts the exercise of the arrays with the player's program, if there is one.
    fn start_exercise(&mut self, voyage: &mut Voyage) {
        if !self.session.can_exercise() {
            return;
        }
        if let Ok(computer) = &mut self.stations[System::Solar.number()].computer {
            // Forgets an earlier crash.
            computer.restart();
        }
        self.retry = None;
        voyage.stop_drill();
        if !voyage.start_exercise() {
            self.session.notice_localized(|| {
                t!(
                    "Die Übung geht nur im freien Flug: nicht angedockt, ohne Schub und ohne \
                     Autopilot.",
                    "The exercise needs free flight: not docked, without thrust and without an \
                     autopilot."
                )
                .into()
            });
        }
    }

    /// `Shift`+`T` and the button: start the exercise, or end the one that is running.
    fn toggle_exercise(&mut self, voyage: &mut Voyage) {
        if voyage.exercise().is_some() {
            voyage.stop_exercise();
        } else {
            self.start_exercise(voyage);
        }
    }

    /// Starts a trial of the tractor beam with the player's program, if there is one.
    fn start_trial(&mut self, voyage: &mut Voyage) {
        if !self.session.can_trial() {
            return;
        }
        if let Ok(computer) = &mut self.stations[System::Tractor.number()].computer {
            // Forgets an earlier crash.
            computer.restart();
        }
        let Some(program) = self.station(System::Tractor).program() else { return };
        self.retry = None;
        voyage.stop_drill();
        if voyage.start_beam_trial(self.trials + 1, program as Arc<dyn BeamProgram>) {
            self.trials += 1;
        } else {
            self.session.notice_localized(|| {
                t!(
                    "Die Probe geht nicht angedockt und nicht zwischen Brocken.",
                    "The trial needs open space: not docked and no rocks around."
                )
                .into()
            });
        }
    }

    /// `Shift`+`B` and the button: start a trial of the beam, or end the one that is running.
    fn toggle_trial(&mut self, voyage: &mut Voyage) {
        if voyage.trying_beam() {
            voyage.stop_beam_trial();
        } else {
            self.start_trial(voyage);
        }
    }

    /// `Shift`+`B` and the button: start a practice, or end the one that is running.
    fn toggle_drill(&mut self, voyage: &mut Voyage) {
        if voyage.defence().drilling() {
            self.retry = None;
            voyage.stop_drill();
        } else {
            self.start_drill(voyage);
        }
    }

    /// Counts down to the next try after a failed practice. Opening the terminal ends the wait:
    /// then the code comes first.
    fn try_again(&mut self, dt: f64, terminal_open: bool, voyage: &mut Voyage) {
        if terminal_open {
            self.retry = None;
        }
        if let Some(left) = self.retry {
            if left > dt {
                self.retry = Some(left - dt);
            } else {
                self.start_drill(voyage);
                self.retry = None;
            }
        }
    }

    /// Feeds flight readings and burns of the voyage into the session.
    fn check(&mut self, voyage: &mut Voyage) {
        for r in voyage.take_readings() {
            self.session.record_attitude(r.time, r.angle, r.rate, r.aid);
            self.session.record_rotation(r.time, r.spin, r.hold, r.stick);
        }
        for run in voyage.take_burns() {
            self.session.burn_ended(&run);
        }
        let engine = voyage.engine();
        self.session.set_burn(engine.burning(), engine.temperature());
        if let Some(report) = voyage.take_exercise_report() {
            self.session.record_exercise(report);
            self.linger = LINGER;
        }
        if let Some(report) = voyage.take_trial_report() {
            self.linger = LINGER;
            self.session.record_trial(report);
        }
        if let Some(report) = voyage.take_drill_report() {
            self.linger = LINGER;
            self.session.record_drill(report);
            let again = !report.passed && !self.session.is_done(System::Defence);
            self.retry = again.then_some(RETRY);
        }
    }

    /// After `dt` seconds: at most once per second the scanner looks again, from the ship to the
    /// bodies.
    fn scan(&mut self, dt: f64, voyage: &Voyage) {
        self.since_scan += dt;
        if self.since_scan < SCAN || !self.session.is_unlocked(System::Scanner) {
            return;
        }
        self.since_scan = 0.0;
        let ship = voyage.vessel().state();
        self.session.set_objects(mission::scan::objects(ship.pos, ship.t));
    }

    /// What was achieved survives the game.
    fn save(&mut self) {
        let progress = self.session.progress();
        if self.saved.is_none_or(|s| s == progress) {
            return;
        }
        self.saved = Some(progress);
        if let Err(e) = bord::save_progress(&self.folder, &progress) {
            self.session.notice_localized(|| {
                t!(
                    format!("Fortschritt nicht gespeichert: {e}"),
                    format!("Progress not saved: {e}")
                )
            });
        }
    }

    /// Power and battery after `dt` seconds.
    fn electricity(&mut self, dt: f64) -> Power {
        let on = self.session.is_solved(System::EmergencyPower, 0);
        self.power = on.then(|| self.power.map_or(0.0, |t| (t + dt).min(LONG_AGO)));
        // For the picture the flickering is already over.
        if std::env::var_os("FLIPBURN_SCREENSHOT").is_some() && on {
            self.power = Some(LONG_AGO);
        }
        if self.session.is_done(System::EmergencyPower) {
            self.charge = (self.charge + CHARGING * dt).min(FULL);
        }
        Power {
            on: self.power.is_some_and(|t| t >= light::HUD_AFTER),
            lights: self.power.map_or(0.0, light::power_up) as f32,
        }
    }

    /// The lines of the battery display; remaining time and warning are computed by the player's
    /// program. With the chapter about the arrays it shows the battery of the ship.
    pub fn battery(&self, voyage: &Voyage) -> [(String, Tone); 4] {
        if voyage.arrays_running() {
            return self.ship_battery(voyage);
        }
        let charge = self.charge;
        let supply = if self.session.is_done(System::EmergencyPower) {
            (t!("Reaktor läuft", "Reactor running").into(), Tone::Good)
        } else {
            let kw = hud::decimal(CONSUMPTION, 1);
            (t!(format!("Verbrauch {kw} kW"), format!("Usage {kw} kW")), Tone::Quiet)
        };
        self.battery_lines(charge, supply, Some(CONSUMPTION))
    }

    /// The battery of the ship: the arrays and the drive fill it, `power` of chapter 7 works out
    /// what the Sun gives.
    fn ship_battery(&self, voyage: &Voyage) -> [(String, Tone); 4] {
        let light = voyage.sunlight();
        let power = voyage.power();
        let charge = power.charge() * mission::power::CAPACITY / 3.6e6;
        // What the battery loses, kW.
        let drain = (mission::power::LOAD - light.solar) / 1e3;
        let supply = if light.supplied {
            (t!("Reaktor lädt", "Reactor charging").into(), Tone::Good)
        } else if power.share() == 0.0 {
            (t!("Solar: eingeklappt", "Solar: folded").into(), Tone::Caution)
        } else if power.share() < 1.0 {
            (t!("Solar: klappt …", "Solar: moving …").into(), Tone::Caution)
        } else {
            let solved = self.session.is_solved(System::Solar, 1);
            let own = self
                .station(System::Solar)
                .program()
                .filter(|_| solved)
                .and_then(|p| p.solar_power(&light.arrays, light.distance, light.shadow));
            // The bought program knows the number.
            let watts = if voyage.bought(Bought::Arrays) { Some(light.solar) } else { own };
            let kw = watts.map_or("?".into(), |w| format!("{:.0}", w / 1e3));
            let tone = if drain < 0.0 { Tone::Good } else { Tone::Caution };
            (format!("Solar {kw} kW"), tone)
        };
        let drains = !light.supplied && drain > 0.0;
        self.battery_lines(charge, supply, drains.then_some(drain))
    }

    /// Charge, supply and, while the battery drains at `consumption` kW, how long it lasts.
    fn battery_lines(
        &self,
        charge: f64,
        supply: (String, Tone),
        consumption: Option<f64>,
    ) -> [(String, Tone); 4] {
        let number = |x: f64| hud::decimal(x, 1);
        // Rounded to tenths so that the question does not change every frame.
        let charge = (charge * 10.0).floor() / 10.0;
        let program = self.station(System::EmergencyPower).program();
        let counted = self.session.is_solved(System::EmergencyPower, 1);
        let program = program.filter(|_| counted);
        let consumption = consumption.map(|c| (c * 10.0).round() / 10.0).filter(|&c| c > 0.0);
        // 0 hours with a charged battery cannot be right (fresh template with a solved task).
        let hours = consumption
            .zip(program.as_ref())
            .and_then(|(c, p)| p.time_left(charge, c))
            .filter(|&h| h != 0.0);
        let warning = hours.zip(program.as_ref()).and_then(|(h, p)| p.warning(h)) == Some(true);
        let charge = number(charge);
        let lasts = match consumption {
            Some(_) => {
                let hours = hours.map_or("?".into(), number);
                t!(format!("Reicht: {hours} h"), format!("Lasts: {hours} h"))
            }
            None => t!("Lädt", "Charging").into(),
        };
        [
            (t!(format!("BATTERIE {charge} kWh"), format!("BATTERY {charge} kWh")), Tone::Text),
            supply,
            (lasts, Tone::Text),
            if warning {
                (t!("WARNUNG: knapp!", "WARNING: low!").into(), Tone::Problem)
            } else {
                (String::new(), Tone::Text)
            },
        ]
    }

    /// With errors no hints are shown, so none is revealed.
    fn tips_shown(&self, system: System) -> bool {
        let status = self.station(system).status();
        matches!(status, Some(RunState::Running | RunState::Compiled))
    }

    /// Starts the external editor without waiting; errors come through `open_errors`.
    pub fn open_shown(&self) {
        let file = self.shown_project().map_or_else(|| self.tab().file.clone(), |p| p.path());
        let errors = self.open_errors.0.clone();
        thread::spawn(move || {
            let (program, args) = bord::open_command(std::env::consts::OS, &file);
            let result = Command::new(program)
                .args(args)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
            let error = match result {
                Ok(status) if status.success() => return,
                Ok(status) => format!("{program}: {status}"),
                Err(e) => format!("{program}: {e}"),
            };
            // Without a receiver the game is already closed.
            let _ = errors.send(error);
        });
    }

    /// The picture helper's script, once compiled.
    fn script(&mut self, voyage: &mut Voyage) {
        let busy = System::ALL.into_iter().any(|s| {
            self.session.is_unlocked(s) && self.station(s).status() == Some(RunState::Compiled)
        });
        if self.settled || busy {
            return;
        }
        self.settled = true;
        if std::env::var_os("FLIPBURN_SCREENSHOT").is_none() {
            return;
        }
        let steps = std::env::var("FLIPBURN_SEQUENCE").unwrap_or_default();
        for (key, seconds) in steps.split(',').filter_map(|s| s.split_once(':')) {
            let Ok(seconds) = seconds.parse::<f64>() else { continue };
            self.press(voyage, key, seconds);
            self.repeat = (seconds == 0.0 && key != "ok").then(|| key.to_string());
        }
        // With a terminal, [`connect`] reveals them after opening it.
        if std::env::var_os("FLIPBURN_TERMINAL").is_none() {
            for _ in 0..tips_wanted() {
                self.session.reveal_tip(self.session.current());
            }
        }
    }

    /// One key of the script: apply it, fly for `seconds` in fixed steps, release.
    fn press(&mut self, voyage: &mut Voyage, key: &str, seconds: f64) {
        const AIMS: [(Aim, Aim); 5] = [
            (Aim::Prograde, Aim::Prograde),
            (Aim::Retrograde, Aim::Retrograde),
            (Aim::Target, Aim::AntiTarget),
            (Aim::Normal, Aim::AntiNormal),
            (Aim::RadialOut, Aim::RadialIn),
        ];
        let mut held = Controls::default();
        match key {
            "A" => held.left = true,
            "D" => held.right = true,
            "W" => held.rotate = DVec3::new(0.0, 1.0, 0.0),
            "S" => held.rotate = DVec3::new(0.0, -1.0, 0.0),
            "V" => held.throttle = 1.0,
            "C" => held.throttle = -1.0,
            "H" => voyage.toggle_hold(),
            "M" => voyage.toggle_manual(),
            "B" => voyage.set_throttle(1.0),
            "X" => voyage.set_throttle(0.0),
            "Z" => voyage.ignite(),
            "drill" => self.toggle_drill(voyage),
            "trial" => self.toggle_trial(voyage),
            "exercise" => self.toggle_exercise(voyage),
            "ok" => self.dismiss_message(voyage),
            _ => {
                let Ok(number) = key.parse::<i32>() else { return };
                let index = (number.unsigned_abs() as usize).wrapping_sub(5);
                let Some(&(aim, opposite)) = AIMS.get(index) else { return };
                let aim = if number < 0 { opposite } else { aim };
                if voyage.assist().is_none_or(|a| a.aim != aim) {
                    voyage.aim(aim);
                }
            }
        }
        let frame = 0.125;
        let end = voyage.clock().elapsed() + seconds;
        voyage.control(held, 0.0);
        while voyage.clock().elapsed() < end && voyage.crash().is_none() {
            voyage.control(held, frame);
            voyage.advance(frame);
            self.check(voyage);
        }
        if held != Controls::default() && seconds > 0.0 {
            voyage.control(Controls::default(), 0.0);
        }
        self.connect(voyage);
    }
}

/// Board panel.
#[derive(Component)]
struct Panel;
/// Its title.
#[derive(Component)]
struct Title;
/// Its status word.
#[derive(Component)]
struct Status;
/// Panel line.
#[derive(Component)]
struct Line(usize);
/// Buttons of the panel.
#[derive(Component, Clone, Copy, PartialEq)]
enum Knob {
    Tip,
    Open,
    Drill,
}
/// Text of a button.
#[derive(Component)]
struct KnobText(Knob);
/// Battery display.
#[derive(Component)]
struct Battery;
/// Line of it.
#[derive(Component)]
struct BatteryLine(usize);
/// Engine display: four lines and a bar for the temperature.
#[derive(Component)]
struct Gauge;
/// Line of the engine display.
#[derive(Component)]
struct GaugeLine(usize);
/// Temperature bar.
#[derive(Component)]
struct GaugeBar;
/// Ignite / abort button.
#[derive(Component)]
struct Ignition;
/// Its text.
#[derive(Component)]
struct IgnitionText;
/// Message of the board computer, dismissed as a whole.
#[derive(Component)]
struct Story;
/// Heading (`true`) or text of the message.
#[derive(Component, Clone, Copy)]
struct StoryLine(bool);

/// Adds the learning mode to the app.
pub struct OutagePlugin;

impl Plugin for OutagePlugin {
    fn build(&self, app: &mut App) {
        terminal::add_input(app);
        app.init_resource::<Options>()
            .insert_resource(Outage::new())
            .add_systems(
                Startup,
                (setup, setup_overlay, setup_engine, terminal::setup, terminal::chat::setup),
            )
            .add_systems(Last, flush.after(bevy::window::ExitSystems));
        app.add_systems(
            Update,
            (
                (keys.run_if(menu::closed), terminal::pointer, connect)
                    .chain()
                    .after(input::keys)
                    .before(input::advance),
                check.after(input::advance).before(instruments::update),
                ship_model::lights.run_if(resource_exists::<ship_model::ShipModel>).after(check),
                (terminal::draw, terminal::chat::draw)
                    .chain()
                    .after(check)
                    .before(instruments::update),
                (draw, overlay, engine)
                    .after(check)
                    .after(instruments::update)
                    .after(ui::cameras)
                    // The switches keep clear of what these list in `Occupied`.
                    .before(crate::switches::update)
                    .before(ui::markers),
            ),
        );
    }
}

/// Single-line text of the panel.
fn line(text: &str) -> impl Bundle {
    (Text::new(text), TextFont::default(), TextColor(ICE), TextLayout::no_wrap(), Node::default())
}

/// Spawns the board panel with its lines and buttons.
fn setup(mut commands: Commands) {
    let node = Node {
        position_type: PositionType::Absolute,
        flex_direction: FlexDirection::Column,
        border: UiRect::all(Val::Px(1.0)),
        overflow: Overflow::clip(),
        display: Display::None,
        ..default()
    };
    let panel = commands
        .spawn((node, BackgroundColor(GROUND), BorderColor::all(ICE.with_alpha(0.14))))
        .insert((Panel, Interaction::default(), UiRoot))
        .id();
    let row = || Node { justify_content: JustifyContent::SpaceBetween, ..default() };
    let head = commands.spawn((row(), ChildOf(panel))).id();
    commands.spawn((line(""), Title, ChildOf(head)));
    commands.spawn((line(""), Status, ChildOf(head)));
    for i in 0..LINES {
        commands.spawn((line(""), BackgroundColor(Color::NONE), Line(i), ChildOf(panel)));
    }
    let row = Node { flex_wrap: FlexWrap::Wrap, ..default() };
    let knobs = commands.spawn((row, ChildOf(panel))).id();
    for knob in [Knob::Tip, Knob::Open, Knob::Drill] {
        let node = Node {
            border: UiRect::all(Val::Px(1.0)),
            justify_content: JustifyContent::Center,
            ..default()
        };
        let button = commands
            .spawn((Button, node, BackgroundColor(Color::NONE), BorderColor::all(Color::NONE)))
            .insert((knob, ChildOf(knobs)))
            .id();
        commands.spawn((line(""), KnobText(knob), ChildOf(button)));
    }
}

/// Above the HUD and the terminal: a project introduces itself while its tab is open.
const STORY_Z: i32 = 11;

/// Spawns battery display and message box.
fn setup_overlay(mut commands: Commands) {
    let node = || Node {
        position_type: PositionType::Absolute,
        flex_direction: FlexDirection::Column,
        display: Display::None,
        overflow: Overflow::clip(),
        ..default()
    };
    let battery = commands
        .spawn((node(), BackgroundColor(GROUND), Battery, UiRoot))
        .insert(ui::BELOW_HUD)
        .id();
    for i in 0..4 {
        commands.spawn((line(""), BatteryLine(i), ChildOf(battery)));
    }
    let story = commands
        .spawn((Button, node(), BackgroundColor(GROUND), BorderColor::all(TEAL.with_alpha(0.6))))
        .insert((Story, GlobalZIndex(STORY_Z), UiRoot))
        .id();
    commands.spawn((line(""), StoryLine(true), ChildOf(story)));
    let text = (Text::new(""), TextFont::default(), TextColor(ICE), Node::default());
    commands.spawn((text, StoryLine(false), ChildOf(story)));
}

/// Spawns engine display and ignition button.
fn setup_engine(mut commands: Commands) {
    let node = Node {
        position_type: PositionType::Absolute,
        flex_direction: FlexDirection::Column,
        display: Display::None,
        overflow: Overflow::clip(),
        ..default()
    };
    let gauge = commands.spawn((node, BackgroundColor(GROUND), Gauge, UiRoot)).id();
    for i in 0..4 {
        commands.spawn((line(""), GaugeLine(i), ChildOf(gauge)));
        // The bar belongs below the temperature.
        if i == 2 {
            let track = Node { width: Val::Percent(100.0), ..default() };
            let track =
                commands.spawn((track, BackgroundColor(ICE.with_alpha(0.12)), ChildOf(gauge))).id();
            commands.spawn((Node::default(), BackgroundColor(TEAL), GaugeBar, ChildOf(track)));
        }
    }
    let node = Node {
        position_type: PositionType::Absolute,
        border: UiRect::all(Val::Px(1.0)),
        justify_content: JustifyContent::Center,
        align_items: AlignItems::Center,
        display: Display::None,
        ..default()
    };
    let button = commands
        .spawn((Button, node, BackgroundColor(GROUND), BorderColor::all(Color::NONE)))
        .insert((Ignition, UiRoot))
        .id();
    commands.spawn((line(""), IgnitionText, ChildOf(button)));
}

/// Button and display of the engine.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn engine(
    screen: Res<ScreenState>,
    mut game: ResMut<Game>,
    (power, mut occupied, covered): (Res<Power>, ResMut<Occupied>, Res<Covered>),
    options: Res<Options>,
    camera: Single<&Camera, With<ShipCamera>>,
    mut boxes: Query<
        (&mut Node, &mut BackgroundColor, Option<&mut BorderColor>, Option<&Interaction>),
        Or<(With<Gauge>, With<Ignition>)>,
    >,
    mut texts: Query<
        (&mut Text, &mut TextFont, &mut TextColor, Option<&GaugeLine>),
        Or<(With<GaugeLine>, With<IgnitionText>)>,
    >,
    mut bar: Single<
        (&mut Node, &mut BackgroundColor),
        (With<GaugeBar>, Without<Gauge>, Without<Ignition>),
    >,
) {
    let Some(window) = camera.logical_viewport_size() else { return };
    let voyage = game.voyage();
    let l = options.layout([f64::from(window.x), f64::from(window.y)]);
    let s = l.scale;
    let px = |v: f64| Val::Px(v as f32);
    let calm = power.on && voyage.crash().is_none() && !voyage.defence().drilling();
    let ship = calm && screen.0.view == ViewKind::Ship;
    let open = voyage.stage() == Stage::Open;
    let engine = voyage.engine();
    let run = engine.shown();
    let burning = engine.burning().is_some();
    let free = voyage.systems().is_some_and(|x| x.engine) && (burning || !engine.locked());
    let temperature = engine.temperature();
    let heat = if temperature >= burn::LIMIT - 0.5 || engine.locked() {
        RED
    } else if temperature >= burn::WARM {
        AMBER
    } else {
        ICE
    };
    // Below everything the performance display takes at the top right.
    let below = occupied.0.iter().filter(|r| r.min[1] <= 10.0 && r.min[0] > window_right(&l));
    let below = below.map(|r| r.min[1] + r.size[1]).fold(0.0, f64::max);

    for (mut node, mut bg, border, interaction) in &mut boxes {
        let button = interaction.is_some();
        // The map shows the gauge, but has no lens for the button to stand beside.
        // No program runs at a dock.
        let docking = voyage.docked() || voyage.docking().is_some();
        let shown = if button { ship && !docking } else { calm && run.is_some() };
        // Next to the chat panel the display moves left beside the battery.
        let r = if button { l.ignition() } else { l.gauge(below, covered.1) };
        let mut new = node.clone();
        new.display = if shown { Display::Flex } else { Display::None };
        (new.left, new.top) = (px(r.min[0]), px(r.min[1]));
        (new.width, new.height) = (px(r.size[0]), px(r.size[1]));
        new.padding = if button { UiRect::ZERO } else { UiRect::axes(px(9.0 * s), px(6.0 * s)) };
        new.border_radius = BorderRadius::all(px(5.0 * s));
        node.set_if_neq(new);
        if let Some(mut border) = border {
            let edge = match (burning, free) {
                (true, _) => AMBER,
                (false, true) => TEAL.with_alpha(0.6),
                (false, false) => ICE.with_alpha(0.03),
            };
            border.set_if_neq(BorderColor::all(edge));
            let hover = free && interaction.is_some_and(|&i| i != Interaction::None);
            let fill = if hover {
                ICE.with_alpha(0.14)
            } else {
                GROUND.with_alpha(if free { 0.86 } else { 0.45 })
            };
            bg.set_if_neq(BackgroundColor(fill));
        }
        if shown {
            occupied.0.push(Rect { min: r.min, size: r.size });
        }
    }
    for (mut text, mut font, mut tint, row) in &mut texts {
        let Some(&GaugeLine(i)) = row else {
            let wanted = match (burning, open) {
                (true, false) => t!("ABBRUCH  ,", "ABORT  ,"),
                (false, false) => t!("ZÜNDEN  ,", "IGNITE  ,"),
                (true, true) => t!("ABBRUCH ⇧,", "ABORT ⇧,"),
                (false, true) => t!("ZÜNDEN ⇧,", "IGNITE ⇧,"),
            };
            let tone = if free { ICE } else { DIM.with_alpha(0.3) };
            set(&mut text, &mut font, &mut tint, wanted, l.font(10.5), tone);
            continue;
        };
        let Some(run) = run else { continue };
        let (wanted, size, tone) = match i {
            0 => {
                let (state, tone) = match run.end {
                    None => (t!("brennt", "burning"), AMBER),
                    Some(End::Done) => (t!("fertig", "done"), TEAL),
                    Some(End::Abort) => (t!("abgebrochen", "aborted"), DIM),
                    Some(End::Overheat) => (t!("ABGESCHALTET", "SHUT DOWN"), RED),
                };
                (t!(format!("TRIEBWERK · {state}"), format!("ENGINE · {state}")), 11.0, tone)
            }
            1 => {
                let (gained, goal) = (hud::decimal(run.gained, 1), hud::grouped(run.goal, 0));
                let line = t!(
                    format!("Tempo {gained} / {goal} m/s"),
                    format!("Speed {gained} / {goal} m/s")
                );
                (line, 13.0, ICE)
            }
            2 => {
                let line = t!(
                    format!("Temperatur {temperature:.0} °C"),
                    format!("Temperature {temperature:.0} °C")
                );
                (line, 13.0, heat)
            }
            _ => {
                let thrust = run.thrust * 100.0;
                let line = t!(format!("Schub {thrust:.0} %"), format!("Thrust {thrust:.0}%"));
                (line, 13.0, ICE)
            }
        };
        set(&mut text, &mut font, &mut tint, &wanted, l.font(size), tone);
    }
    let (node, bg) = &mut *bar;
    let mut new = node.clone();
    new.width = Val::Percent((100.0 * temperature / burn::LIMIT).clamp(0.0, 100.0) as f32);
    new.height = px(4.0 * s);
    node.set_if_neq(new);
    bg.set_if_neq(BackgroundColor(if heat == ICE { TEAL } else { heat }));
}

/// Keys and clicks of the learning mode: dismiss message, ignite, 3 or button for a hint, open the
/// terminal.
fn keys(
    keys: Res<ButtonInput<KeyCode>>,
    knobs: Query<(&Interaction, &Knob), Changed<Interaction>>,
    story: Query<&Interaction, (With<Story>, Changed<Interaction>)>,
    ignition: Query<&Interaction, (With<Ignition>, Changed<Interaction>)>,
    mut game: ResMut<Game>,
    mut outage: ResMut<Outage>,
    mut terminal: ResMut<Terminal>,
) {
    let state = outage.state();
    // Also with the terminal open: a click never blocks.
    if story.iter().any(|&i| i == Interaction::Pressed) {
        state.dismiss_message(game.voyage());
    }
    if ignition.iter().any(|&i| i == Interaction::Pressed) {
        game.voyage().ignite();
    }
    if terminal.open {
        return;
    }
    let clicked = |knob| knobs.iter().any(|(i, &k)| *i == Interaction::Pressed && k == knob);
    let system = state.board_system(game.voyage());
    if (keys.just_pressed(KeyCode::Digit3) || clicked(Knob::Tip)) && state.tips_shown(system) {
        state.session.reveal_tip(system);
        state.linger = LINGER;
    }
    if clicked(Knob::Open) {
        terminal.show();
    }
    let shift = keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
    let arrays = system == System::Solar;
    if shift && keys.just_pressed(KeyCode::KeyB) || !arrays && clicked(Knob::Drill) {
        if system == System::Tractor {
            state.toggle_trial(game.voyage());
        } else {
            state.toggle_drill(game.voyage());
        }
    }
    // With Shift, T is the tractor beam's.
    if !shift && keys.just_pressed(KeyCode::KeyT) || arrays && clicked(Knob::Drill) {
        state.toggle_exercise(game.voyage());
    }
}

/// Every frame before the clock: hands the programs to the voyage, runs the picture script, saves
/// progress, reports file conflicts and switches the tab to a new chapter.
pub fn connect(
    mut game: ResMut<Game>,
    mut outage: ResMut<Outage>,
    mut terminal: ResMut<Terminal>,
    mut screen: ResMut<ScreenState>,
    mut screenshot_taken: Local<bool>,
) {
    let state = outage.state();
    let voyage = game.voyage();
    state.connect(voyage);
    state.script(voyage);
    // A project introduces itself when its tab is first open.
    let project = state.active.number().checked_sub(System::PROLOGUE);
    if terminal.open
        && !state.viewing_project
        && state.session.is_unlocked(state.active)
        && project.is_some_and(|n| voyage.open_project_tab(n))
    {
        state.session.introduce(state.active);
    }
    if let Some(key) = state.repeat.clone() {
        state.press(voyage, &key, 0.0);
    }
    state.save();
    let mut conflict = None;
    for station in &mut state.stations {
        station.document.poll();
        let now = station.document.has_conflict();
        if now && !station.warned && !terminal.open {
            conflict = station.file.file_name().map(|n| n.to_string_lossy().into_owned());
        }
        station.warned = now;
    }
    // A chapter takes the terminal again when a new one comes.
    if state.chapter != state.session.current() && !terminal.open {
        state.viewing_project = false;
    }
    if let Some(file) = conflict {
        state.session.notice_localized(|| {
            t!(
                format!("{file} wurde außen geändert: Öffne das Terminal (.)"),
                format!("{file} was changed outside: open the terminal (.)")
            )
        });
    }
    // A new chapter brings its tab forward, but never in the middle of writing.
    let chapter = state.session.current();
    if state.chapter != chapter && !terminal.open {
        (state.chapter, state.active) = (chapter, chapter);
    }
    // Without board power there is no map either.
    if !state.session.is_solved(System::EmergencyPower, 0) && screen.0.view == ViewKind::Map {
        screen.0.view = ViewKind::Ship;
    }
    // For the picture helper, once compiled.
    if state.settled && !*screenshot_taken {
        *screenshot_taken = true;
        if let (Some(_), Ok(wanted)) =
            (std::env::var_os("FLIPBURN_SCREENSHOT"), std::env::var("FLIPBURN_TERMINAL"))
        {
            state.active = state.session.current();
            terminal::scene(&mut terminal, state, &wanted);
            for _ in 0..tips_wanted() {
                state.session.reveal_tip(state.active);
            }
            if std::env::var_os("FLIPBURN_PROGRAMS").is_some()
                && let Ok(question) = std::env::var("FLIPBURN_QUESTION")
            {
                terminal::chat::scene(&mut terminal, state, &question);
            }
        }
    }
}

/// `FLIPBURN_HINTS`, default 0.
fn tips_wanted() -> usize {
    std::env::var("FLIPBURN_HINTS").ok().and_then(|t| t.parse().ok()).unwrap_or(0)
}

/// Every frame after the clock: advances session time (not with the menu open), takes flight data,
/// scans, saves and updates the board power.
pub(crate) fn check(
    time: Res<Time<Real>>,
    menu: Option<Res<Menu>>,
    mut game: ResMut<Game>,
    mut outage: ResMut<Outage>,
    mut power: ResMut<Power>,
    terminal: Res<Terminal>,
) {
    let state = outage.state();
    // With the menu open the time on board stands still too.
    let dt = if menu::closed(menu) { time.delta_secs_f64() } else { 0.0 };
    state.session.tick(dt);
    state.linger = (state.linger - dt).max(0.0);
    if let Ok(error) = state.open_errors.1.try_recv() {
        state.session.notice_localized(|| {
            t!(
                format!("Editor ließ sich nicht öffnen ({error})"),
                format!("Could not open the editor ({error})")
            )
        });
    }
    state.check(game.voyage());
    state.try_again(dt, terminal.open, game.voyage());
    state.scan(dt, game.voyage());
    state.save();
    let now = state.electricity(dt);
    (power.on, power.lights) = (now.on, now.lights);
}

/// On quitting also back up the last half second. In `Last`: the window reports the end only after
/// `Update`.
pub(crate) fn flush(mut outage: ResMut<Outage>, mut exit: MessageReader<AppExit>) {
    if exit.read().count() > 0 {
        let state = outage.state();
        for station in &mut state.stations {
            station.document.back_up();
        }
        for file in state.projects.iter_mut().flatten().flat_map(docking::Project::files_mut) {
            file.document.back_up();
        }
    }
}

/// Battery display and message of the board computer.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn overlay(
    mut game: ResMut<Game>,
    mut outage: ResMut<Outage>,
    (power, mut occupied): (Res<Power>, ResMut<Occupied>),
    options: Res<Options>,
    camera: Single<&Camera, With<ShipCamera>>,
    mut boxes: Query<(&mut Node, Has<Story>), Or<(With<Battery>, With<Story>)>>,
    mut texts: Query<
        (&mut Text, &mut TextFont, &mut TextColor, Option<&BatteryLine>, Option<&StoryLine>),
        Or<(With<BatteryLine>, With<StoryLine>)>,
    >,
) {
    let Some(window) = camera.logical_viewport_size() else { return };
    let state = outage.state();
    let l = options.layout([f64::from(window.x), f64::from(window.y)]);
    let s = l.scale;
    let calm = game.voyage().crash().is_none();
    // The story comes first, then the board computer's chapters.
    let sender = game.voyage().story_message().map(|m| m.sender().to_uppercase());
    let story = game.voyage().story_message().map(mission::story::Message::text);
    let message = story.or_else(|| state.session.message()).filter(|_| calm);
    // In a practice the defence panel stands where the battery does.
    let quiet = !game.voyage().defence().drilling();
    // The free game has its own battery displays; here only the exercise needs the numbers of
    // the player's program.
    let voyage = game.voyage();
    let quiet = quiet && (voyage.stage() != Stage::Open || voyage.exercise().is_some());
    let battery = (calm && quiet && power.on).then(|| state.battery(game.voyage()));
    // Below everything the performance display takes at the top right.
    let below = occupied.0.iter().filter(|r| r.min[1] <= 10.0 && r.min[0] > window_right(&l));
    let below = below.map(|r| r.min[1] + r.size[1]).fold(0.0, f64::max);
    let px = |v: f64| Val::Px(v as f32);

    for (mut node, story) in &mut boxes {
        let (shown, r) = if story {
            (message.is_some(), l.story())
        } else {
            (battery.is_some(), l.battery(below))
        };
        let mut new = node.clone();
        new.display = if shown { Display::Flex } else { Display::None };
        (new.left, new.top, new.width) = (px(r.min[0]), px(r.min[1]), px(r.size[0]));
        new.padding = UiRect::axes(px(9.0 * s), px(6.0 * s));
        new.border = UiRect::all(px(if story { 1.0 } else { 0.0 }));
        new.border_radius = BorderRadius::all(px(5.0 * s));
        node.set_if_neq(new);
        if shown {
            // Marks and names give way.
            occupied.0.push(Rect { min: r.min, size: r.size });
        }
    }
    let mut head_line;
    for (mut text, mut font, mut tint, battery_line, story_line) in &mut texts {
        let (wanted, size, color) = if let Some(&BatteryLine(i)) = battery_line {
            let Some(lines) = &battery else { continue };
            let (wanted, tone) = &lines[i];
            (wanted.as_str(), l.font(if i == 0 { 13.0 } else { 12.0 }), color(*tone))
        } else if let Some(&StoryLine(head)) = story_line {
            let Some(message) = message else { continue };
            if head {
                let board = t!("BORDCOMPUTER", "BOARD COMPUTER");
                let from = sender.as_deref().unwrap_or(board);
                head_line = t!(format!("{from} · Klick: weiter"), format!("{from} · Click: next"));
                (head_line.as_str(), l.font(10.0), TEAL)
            } else {
                (message, l.font(13.0), ICE)
            }
        } else {
            continue;
        };
        set(&mut text, &mut font, &mut tint, wanted, size, color);
    }
}

/// From here on only the right corner lies at the top.
fn window_right(l: &Layout) -> f64 {
    0.5 * l.window[0]
}

/// Text colour of a tone.
pub fn color(tone: Tone) -> Color {
    match tone {
        Tone::Text => ICE,
        Tone::Quiet => DIM,
        Tone::Title => ICE,
        Tone::Good => TEAL,
        Tone::Caution => AMBER,
        Tone::Problem => RED,
        Tone::Code => Color::srgb(0.72, 0.95, 0.88),
        Tone::Banner => Color::srgb(0.02, 0.10, 0.09),
    }
}

/// Background colour of a tone.
fn background(tone: Tone) -> Color {
    match tone {
        Tone::Code => Color::srgba(0.0, 0.0, 0.0, 0.55),
        Tone::Banner => TEAL,
        _ => Color::NONE,
    }
}

/// Set only on change: every new text costs a layout.
fn set(
    text: &mut Mut<Text>,
    font: &mut Mut<TextFont>,
    tint: &mut Mut<TextColor>,
    wanted: &str,
    size: f64,
    color: Color,
) {
    if text.0 != wanted {
        text.0 = wanted.into();
    }
    let size = FontSize::Px(size as f32);
    if font.font_size != size {
        font.font_size = size;
    }
    tint.set_if_neq(TextColor(color));
}

/// The board panel of the learning mode in the ship view.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn draw(
    screen: Res<ScreenState>,
    mut game: ResMut<Game>,
    mut outage: ResMut<Outage>,
    (terminal, options): (Res<Terminal>, Res<Options>),
    (time, mut reminder): (Res<Time<Real>>, Local<bord::Reminder>),
    camera: Single<&Camera, With<ShipCamera>>,
    mut panel: Single<&mut Node, With<Panel>>,
    mut texts: Query<
        (
            &mut Text,
            &mut TextFont,
            &mut TextColor,
            &mut Node,
            Option<&Line>,
            Option<&mut BackgroundColor>,
            Option<&Title>,
            Option<&Status>,
            Option<&KnobText>,
        ),
        (Without<Panel>, Without<Knob>),
    >,
    mut knobs: Query<
        (&Knob, &Interaction, &mut Node, &mut BackgroundColor, &mut BorderColor),
        (Without<Panel>, Without<Text>),
    >,
) {
    let Some(window) = camera.logical_viewport_size() else { return };
    let voyage = game.voyage();
    let free = screen.0.view == ViewKind::Ship && !terminal.open && voyage.crash().is_none();
    // The line with the projects goes again after a while, the whole board stays.
    let shown = free && {
        let state = outage.state();
        state.whole_board(voyage) || reminder.shows(state.session.progress(), time.delta_secs_f64())
    };
    let mut node = (**panel).clone();
    node.display = if shown { Display::Flex } else { Display::None };
    if !shown {
        panel.set_if_neq(node);
        return;
    }
    let l = options.layout([f64::from(window.x), f64::from(window.y)]);
    let (s, mut area) = (l.scale, l.board());
    // Under way the free game has one line more at the top left than the learning mode.
    if voyage.stage() == Stage::Open {
        let lower = 24.0 * s;
        (area.min[1], area.size[1]) = (area.min[1] + lower, area.size[1] - lower);
    }
    let px = |v: f64| Val::Px(v as f32);
    (node.left, node.top, node.width) = (px(area.min[0]), px(area.min[1]), px(area.size[0]));
    node.max_height = px(area.size[1]);
    node.padding = UiRect::axes(px(9.0 * s), px(7.0 * s));
    node.border_radius = BorderRadius::all(px(5.0 * s));
    panel.set_if_neq(node);

    let state = outage.state();
    let whole = state.whole_board(voyage);
    let system = state.board_system(voyage);
    let station = state.station(system);
    let computer = station.computer.as_ref();
    let status = station.status();
    let message = computer.ok().and_then(BoardComputer::message);
    let file = station.file.display().to_string();
    let panel = Readout {
        system,
        status: status.as_ref(),
        folder_problem: computer.err().map(String::as_str),
        has_program: computer.is_ok_and(|c| c.program().is_some()),
        values: voyage.steering(),
        message: message.as_deref(),
        file: &file,
        terminal: false,
    };
    let inner = area.size[0] - 20.0 * s;
    let Sheet { font_px, mut lines, .. } =
        state.session.sheet(&panel, inner, area.size[1] - bord::MARGIN * s, l.font(12.5), s);
    if !whole {
        let columns = (inner / (bord::CHAR_WIDTH * font_px)) as usize;
        let line = |text| bord::Line { text, tone: Tone::Text, size: 1.0, space_above: 0.0 };
        lines = state.session.projects(columns).into_iter().map(line).collect();
    }
    let (word, tone) = bord::status_word(status.as_ref());
    let next = state.session.next_tip(system);
    // With errors the button is dimmed.
    let tip = next.filter(|_| state.tips_shown(system));
    // In a tiny window the long names do not fit side by side.
    let narrow = area.size[0] < 300.0 * s;
    let exercise = system == System::Solar && state.session.can_exercise();
    let haul = system == System::Tractor && state.session.can_trial();
    let practice = system == System::Defence && state.session.can_drill() || exercise || haul;
    // Three buttons beside each other need the short names sooner.
    let narrow = narrow || practice && area.size[0] < 450.0 * s;
    let label = |knob| match knob {
        Knob::Tip if narrow && practice => next.map_or_else(
            || t!("Tipp", "Hint").into(),
            |n| t!(format!("Tipp {n}"), format!("Hint {n}")),
        ),
        Knob::Tip => next.map_or_else(
            || t!("Keine Tipps", "No hints").into(),
            |n| t!(format!("Tipp {n}  (3)"), format!("Hint {n}  (3)")),
        ),
        Knob::Open if narrow => "Code (.)".into(),
        Knob::Open => t!("Programmieren (.)", "Write code (.)").into(),
        Knob::Drill if exercise && voyage.exercise().is_some() => {
            if narrow {
                t!("Abbrechen", "Stop").into()
            } else {
                t!("Abbrechen (T)", "Stop (T)").into()
            }
        }
        Knob::Drill if haul && voyage.trying_beam() || !exercise && voyage.defence().drilling() => {
            if narrow {
                t!("Abbrechen", "Stop").into()
            } else {
                t!("Abbrechen (Shift+B)", "Stop (Shift+B)").into()
            }
        }
        Knob::Drill if exercise && narrow => t!("Übung", "Exercise").into(),
        Knob::Drill if exercise => t!("Übung (T)", "Exercise (T)").into(),
        Knob::Drill if narrow => t!("Probe", "Trial").into(),
        Knob::Drill => t!("Probe (Shift+B)", "Trial (Shift+B)").into(),
    };

    for (mut text, mut font, mut tint, mut node, row, bg, title, status, knob) in &mut texts {
        let mut new = node.clone();
        if let Some(&Line(i)) = row {
            let entry = lines.get(i);
            new.display = if entry.is_some() { Display::Flex } else { Display::None };
            if let Some(z) = entry {
                let size = z.size * font_px;
                new.height = px(LINE_HEIGHT * size);
                new.margin.top = px(z.space_above * font_px);
                new.flex_shrink = 0.0;
                set(&mut text, &mut font, &mut tint, &z.text, size.max(1.0), color(z.tone));
                if let Some(mut bg) = bg {
                    bg.set_if_neq(BackgroundColor(background(z.tone)));
                }
            }
        } else if title.is_some() {
            new.display = if whole { Display::Flex } else { Display::None };
            let title = t!("BORDCOMPUTER", "BOARD COMPUTER");
            set(&mut text, &mut font, &mut tint, title, l.font(13.0), ICE);
            new.margin.bottom = px(4.0 * s);
        } else if status.is_some() {
            new.display = if whole { Display::Flex } else { Display::None };
            set(&mut text, &mut font, &mut tint, word, l.font(13.0), color(tone));
        } else if let Some(&KnobText(knob)) = knob {
            let tone = if knob == Knob::Tip && tip.is_none() { DIM.with_alpha(0.45) } else { ICE };
            set(&mut text, &mut font, &mut tint, &label(knob), l.font(11.0), tone);
        }
        node.set_if_neq(new);
    }

    for (&knob, interaction, mut node, mut bg, mut border) in &mut knobs {
        let on = knob != Knob::Tip || tip.is_some();
        let mut new = node.clone();
        let hidden = !whole || knob == Knob::Drill && !practice;
        new.display = if hidden { Display::None } else { Display::Flex };
        new.margin = UiRect { top: px(7.0 * s), right: px(7.0 * s), ..default() };
        new.padding = UiRect::axes(px(8.0 * s), px(3.0 * s));
        new.border_radius = BorderRadius::all(px(4.0 * s));
        node.set_if_neq(new);
        let hover = on && *interaction != Interaction::None;
        bg.set_if_neq(BackgroundColor(ICE.with_alpha(if hover { 0.14 } else { 0.05 })));
        border.set_if_neq(BorderColor::all(ICE.with_alpha(if on { 0.3 } else { 0.1 })));
    }
}

#[cfg(test)]
mod tests;
