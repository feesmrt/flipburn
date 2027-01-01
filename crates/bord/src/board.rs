//! The "BORDCOMPUTER" board as plain text: what is on it, wrapped and with a
//! font small enough for everything to fit. `game` does the drawing.
//!
//! The font has a fixed width ([`CHAR_WIDTH`] per point), so it is already known
//! here where a line ends. Lengths are design points of the HUD.
//!
//! [`Session`] also is the referee of the learning mode: it runs the fixed test
//! values when a program is loaded, watches the flight for the tasks that need
//! one, keeps progress and hints, and queues the messages.

use crate::{
    Check, Object, Problem, Program, Progress, RunState, System,
    program::{call_text, record, value},
    solar,
    source_text::SourceText,
    systems::Kind,
    tasks::{BrakeCheck, CODE_LEAD, Case, Expect, TestRock},
};
use lang::{Lang, Text, t};
use mission::{
    array_control::{Flaw as SunFlaw, Phase, Report as ExerciseReport},
    burn::{self, Burn, End},
    defence::{DrillReport, Flaw, PASS_HULL, RockView},
    mining::{HoldView, Memory, PieceView, TrialFlaw, TrialReport},
};
use sim::Vec3;
use std::{collections::VecDeque, path::Path, sync::Arc};

/// Character width per point of font size (Fira Mono).
pub const CHAR_WIDTH: f64 = 0.6;
/// Line height per point of font size.
pub const LINE_HEIGHT: f64 = 1.25;
/// The font never gets smaller.
const MIN_FONT: f64 = 9.5;
/// How long "solved" stays on the board, in s.
const BANNER: f64 = 5.0;
/// How long a notice stays, in s.
const NOTICE: f64 = 6.0;
/// What happened to the files at startup wants to be read in peace, in s.
const START_NOTICE: f64 = 45.0;
/// Space between sections per point of font size.
const GAP: f64 = 0.45;
/// How many levels of shortening there are before text is cut off.
const SHORTEN_LEVELS: u8 = 4;
/// Speed gain from which the engine counts as ignited, in m/s.
const IGNITION_GAIN: f64 = 5.0;
/// How far it may go beyond the goal, in m/s.
const OVERSHOOT_LIMIT: f64 = 2.0;

/// What a line is for; the color follows from it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    /// Ordinary text.
    Text,
    /// Secondary text.
    Quiet,
    /// Heading of a section.
    Title,
    /// Success.
    Good,
    /// Warning or notice.
    Caution,
    /// An error.
    Problem,
    /// Code or readings.
    Code,
    /// The "solved" banner.
    Banner,
}

/// One wrapped line of the board.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    /// Its text; empty for a mere gap.
    pub text: String,
    /// Purpose, which decides the color.
    pub tone: Tone,
    /// Fraction of the board's font size.
    pub size: f64,
    /// Space above per point of font size.
    pub space_above: f64,
}

impl Line {
    /// Height at this font size of the board.
    pub fn height(&self, font_px: f64) -> f64 {
        (LINE_HEIGHT * self.size + self.space_above) * font_px
    }

    /// Width at this font size of the board.
    pub fn width(&self, font_px: f64) -> f64 {
        CHAR_WIDTH * self.size * font_px * self.text.chars().count() as f64
    }
}

/// What currently holds; the input of [`Session::sheet`].
#[derive(Clone, Copy, Debug, Default)]
pub struct Readout<'a> {
    /// The chapter shown.
    pub system: System,
    /// `None`: there is no board computer, see `folder_problem`.
    pub status: Option<&'a RunState>,
    /// Why the folder for the program cannot be used.
    pub folder_problem: Option<&'a str>,
    /// A compiled program is loaded.
    pub has_program: bool,
    /// Angle in degrees and turn rate in degrees per second, while the aiming
    /// aid is on.
    pub values: Option<(f64, f64)>,
    /// Latest output of `report!`.
    pub message: Option<&'a str>,
    /// Path of the player file, shown at the bottom; empty: none.
    pub file: &'a str,
    /// In the terminal the code is next to the board: the error then comes
    /// first, without the code line.
    pub terminal: bool,
}

/// Text at the size `font_px` that fits into the requested area.
#[derive(Clone, Debug, PartialEq)]
pub struct Sheet {
    /// Font size chosen.
    pub font_px: f64,
    /// The lines, top to bottom.
    pub lines: Vec<Line>,
    /// How much was shortened; 0: everything is there. More than the number of
    /// levels: cut off at the bottom.
    pub shortened: u8,
}

impl Sheet {
    /// Total height at the chosen font size.
    pub fn height(&self) -> f64 {
        self.lines.iter().map(|z| z.height(self.font_px)).sum()
    }
}

/// Word and color to the right of the title.
pub fn status_word(status: Option<&RunState>) -> (&'static str, Tone) {
    match status {
        Some(RunState::Running) => (t!("LÄUFT", "RUNNING"), Tone::Good),
        Some(RunState::Compiled) => (t!("ÜBERSETZE", "COMPILING"), Tone::Caution),
        Some(RunState::Problem(_)) => (t!("FEHLER", "ERROR"), Tone::Problem),
        Some(RunState::Crashed(_)) => (t!("ABGESTÜRZT", "CRASHED"), Tone::Problem),
        Some(RunState::MissingTool(..)) | None => {
            (t!("ES FEHLT ETWAS", "SETUP NEEDED"), Tone::Caution)
        }
    }
}

/// Program and arguments that open `file` in the text editor; `system` as
/// [`std::env::consts::OS`]. No shell is involved, the path is one argument.
pub fn open_command<'a>(system: &str, file: &'a Path) -> (&'static str, Vec<&'a std::ffi::OsStr>) {
    let file = file.as_os_str();
    match system {
        "macos" => ("open", vec!["-t".as_ref(), file]),
        "windows" => ("notepad", vec![file]),
        _ => ("xdg-open", vec![file]),
    }
}

/// Progress, revealed hints and messages of the session.
#[derive(Clone, Debug, Default)]
pub struct Session {
    /// The flight check of attitude control, with its progress.
    attitude_check: Check,
    /// Progress of the other systems.
    progress: Progress,
    /// Number of hints revealed per task.
    tips: [[usize; 3]; System::COUNT],
    /// The programs checked last.
    programs: [Option<Arc<Program>>; System::COUNT],
    /// What the fixed test values showed.
    findings: [Option<Finding>; System::COUNT],
    /// The calculation is right, only the flight is missing.
    awaiting_flight: [bool; System::COUNT],
    brake_check: BrakeCheck,
    /// The current run of the engine program.
    burn: Option<Burn>,
    /// Engine temperature in °C.
    temperature: f64,
    /// The run that ended last.
    report: Option<Burn>,
    /// Messages of the board computer that have not been dismissed yet.
    messages: VecDeque<Text>,
    /// Task solved last and remaining display time in s.
    banner: Option<((System, usize), f64)>,
    /// One per language in the order of [`Lang::ALL`], and the remaining time.
    notice: Option<([String; 2], f64)>,
    /// Just solved, the neat trick for it is still due.
    newly_solved: Vec<(System, usize)>,
    /// What the scanner saw last.
    objects: Vec<Object>,
    /// What the player's functions say about it, as far as solved: name, kind
    /// and value.
    answers: Vec<(&'static str, Kind, f64)>,
    /// The practice against rocks that is running: rocks left and hull.
    drill: Option<(usize, u32)>,
    /// How the last practice went.
    drill_report: Option<DrillReport>,
    /// The exercise of the arrays that is running: its phase and seconds left.
    exercise: Option<(Phase, u32)>,
    /// How the last exercise went.
    exercise_report: Option<ExerciseReport>,
    /// A trial of the tractor beam is running.
    trial: bool,
    /// How the last trial went.
    trial_report: Option<TrialReport>,
}

/// Speed of a round, as the player's program has it, m/s.
const SHOT_SPEED: f64 = 1500.0;

impl TestRock {
    fn view(&self, number: usize) -> RockView {
        RockView {
            id: number as u32 + 1,
            position: self.position.into_vec(),
            velocity: self.velocity.into_vec(),
            radius: 2.0,
            time_to_hit: None,
            miss: self.miss,
            time: self.time,
        }
    }
}

trait IntoVec {
    fn into_vec(self) -> Vec3;
}

impl IntoVec for [f64; 3] {
    fn into_vec(self) -> Vec3 {
        Vec3::new(self[0], self[1], self[2])
    }
}

fn views(rocks: &[TestRock]) -> Vec<RockView> {
    rocks.iter().enumerate().map(|(i, r)| r.view(i)).collect()
}

/// The flight times of a round that count as right: the simple one (distance by speed) and the
/// one to the place where they meet, with a little room.
fn flight_times(rock: &TestRock) -> (f64, f64) {
    let (p, v) = (rock.position.into_vec(), rock.velocity.into_vec());
    let simple = p.length() / SHOT_SPEED;
    // |p + v t| = speed t, by going round a few times.
    let exact = (0..20).fold(simple, |t, _| (p + v * t).length() / SHOT_SPEED);
    (0.9 * simple.min(exact), 1.1 * simple.max(exact))
}

/// Whether `point` is a fair place to aim at: on the path of the rock, about as far ahead as the
/// round takes.
fn aim_fits(rock: &TestRock, point: Vec3) -> bool {
    let (p, v) = (rock.position.into_vec(), rock.velocity.into_vec());
    let (low, high) = flight_times(rock);
    let speed = v.dot(v);
    let t = if speed > 0.0 { ((point - p).dot(v) / speed).clamp(low, high) } else { 0.0 };
    (point - (p + v * t)).length() <= 2.0 + 0.002 * p.length()
}

/// "(1500, 150, 0)".
fn triple(v: Vec3) -> String {
    let n = |x: f64| format!("{:.0}", x + 0.0).replace("-0", "0");
    let short = |x: f64| if x.abs() < 0.5 { "0".into() } else { n(x) };
    format!("({}, {}, {})", short(v.x), short(v.y), short(v.z))
}

/// "Some(10.0)" or "None".
fn option_text(x: Option<f64>) -> String {
    x.map_or_else(|| "None".into(), |x| format!("Some({x:?})"))
}

/// What is wrong with an answer of the defence for a test case; `None` if it fits.
fn rock_mismatch(case: &Case, is: f64, point: Vec3) -> Option<String> {
    let rocks = case.rocks;
    match case.expected {
        Expect::Equals(expected) => {
            if is == expected {
                return None;
            }
            let miss = rocks.first().and_then(|r| r.miss);
            let (expected, got) = (expected != 0.0, is != 0.0);
            let shown = option_text(miss);
            let mut text = t!(
                format!(
                    "Bei einem Brocken mit miss = {shown} sollte on_course {expected} liefern, \
                     dein Programm liefert {got}."
                ),
                format!(
                    "For a rock with miss = {shown}, on_course should return {expected}, but your \
                     program returns {got}."
                )
            );
            if miss.is_none() && got {
                text.push(' ');
                text += t!(
                    "None heißt: Er kommt nie näher, er fliegt weg.",
                    "None means: it never gets closer, it is flying away."
                );
            }
            Some(text)
        }
        Expect::Object(expected) => {
            let wanted = expected.map_or(-1.0, |n| n as f64);
            if is == wanted {
                return None;
            }
            let list: Vec<String> = rocks
                .iter()
                .enumerate()
                .map(|(i, r)| {
                    let miss = option_text(r.miss);
                    format!("{i}: miss {miss}, time {:?}", r.time)
                })
                .collect();
            let shown = value(Kind::Index, wanted);
            let got = value(Kind::Index, is);
            let at = match list.is_empty() {
                true => t!("Bei einer leeren Liste", "With an empty list").into(),
                false => t!(
                    format!("Bei den Brocken [{}]", list.join(" | ")),
                    format!("With the rocks [{}]", list.join(" | "))
                ),
            };
            let mut text = t!(
                format!("{at} sollte most_urgent {shown} liefern, dein Programm liefert {got}."),
                format!("{at}, most_urgent should return {shown}, but your program returns {got}.")
            );
            let chosen = (is >= 0.0).then(|| rocks.get(is as usize)).flatten();
            let why = match chosen {
                Some(r) if r.miss.is_none_or(|m| m >= 50.0) => Some(t!(
                    format!("Der Brocken auf Platz {is:.0} ist nicht auf Kurs."),
                    format!("The rock at place {is:.0} is not on course.")
                )),
                Some(_) => Some(
                    t!(
                        "Ein anderer auf Kurs ist früher da: Gesucht ist das kleinste time.",
                        "Another one on course gets here sooner: wanted is the smallest time."
                    )
                    .into(),
                ),
                None if is >= 0.0 => Some(
                    t!(
                        "So viele Plätze hat die Liste nicht: Gezählt wird ab 0.",
                        "The list does not have that many places: counting starts at 0."
                    )
                    .into(),
                ),
                None if wanted >= 0.0 => Some(
                    t!(
                        "Es ist einer auf Kurs, dein Programm findet ihn nicht.",
                        "One is on course, but your program does not find it."
                    )
                    .into(),
                ),
                None => None,
            };
            if let Some(why) = why {
                text.push(' ');
                text += &why;
            }
            Some(text)
        }
        Expect::Aim => {
            let rock = rocks.first()?;
            if aim_fits(rock, point) {
                return None;
            }
            let (p, v) = (rock.position.into_vec(), rock.velocity.into_vec());
            let t = p.length() / SHOT_SPEED;
            let (at, speed) = (triple(p), triple(v));
            let (wanted, got) = (triple(p + v * t), triple(point));
            let mut text = t!(
                format!(
                    "Ein Brocken bei {at} fliegt mit {speed}. aim sollte etwa {wanted} liefern, \
                     dein Programm liefert {got}."
                ),
                format!(
                    "A rock at {at} flies with {speed}. aim should return about {wanted}, but your \
                     program returns {got}."
                )
            );
            let along = if v.dot(v) > 0.0 { (point - p).dot(v) / v.dot(v) } else { 0.0 };
            let why = if (point - p).length() < 1.0 {
                Some(t!(
                    "Du zielst dorthin, wo er jetzt ist. Bis das Geschoss ankommt, ist er weiter.",
                    "You aim at where it is now. By the time the round arrives, it has moved on."
                ))
            } else if along < -0.5 * t {
                Some(t!(
                    "Du zielst hinter ihn: Die Bewegung kommt mit plus dazu.",
                    "You aim behind it: the movement is added with a plus."
                ))
            } else if along > 3.0 * t {
                Some(t!(
                    "Viel zu weit voraus: Die Flugzeit ist Entfernung geteilt durch SHOT_SPEED.",
                    "Far too far ahead: the time of flight is distance divided by SHOT_SPEED."
                ))
            } else {
                None
            };
            if let Some(why) = why {
                text.push(' ');
                text += why;
            }
            Some(text)
        }
        Expect::Negative | Expect::Positive | Expect::Watts(_) | Expect::Motors => None,
    }
}

/// Why a trial of the beam was not passed.
fn trial_flaw_text(flaw: TrialFlaw) -> &'static str {
    match flaw {
        TrialFlaw::NeverPulled => t!(
            "Der Strahl hat nie gezogen. Prüfe, was choose nennt und was pull liefert.",
            "The beam never pulled. Check what choose names and what pull returns."
        ),
        TrialFlaw::TooFast => t!(
            "Ein Stück kam zu schnell an und ist abgeprallt. pull muss früher bremsen.",
            "A piece arrived too fast and bounced off. pull has to brake earlier."
        ),
        TrialFlaw::Missed => t!(
            "Die Zeit ist um, und Stücke sind noch draußen. Zieh stärker, solange sie weit weg sind.",
            "Time is up and pieces are still out there. Pull harder while they are far away."
        ),
    }
}

/// Why a practice was not passed.
fn flaw_text(flaw: Flaw) -> &'static str {
    match flaw {
        Flaw::NoTarget => t!(
            "Oft hatten die Geschütze kein Ziel, obwohl Brocken kamen. Sieh dir on_course und \
             most_urgent an.",
            "The guns often had no target although rocks were coming. Look at on_course and \
             most_urgent."
        ),
        Flaw::Passing => t!(
            "Falscher Brocken: Du hast auf welche geschossen, die vorbeifliegen. Sieh dir \
             on_course und most_urgent an.",
            "Wrong rock: you fired at ones that fly past. Look at on_course and most_urgent."
        ),
        Flaw::Order => t!(
            "Falsche Reihenfolge: Du hast nicht den Brocken genommen, der zuerst da ist. Sieh dir \
             most_urgent an.",
            "Wrong order: you did not take the rock that gets here first. Look at most_urgent."
        ),
        Flaw::NoLead => t!(
            "Vorbei ohne Vorhalt: Die Schüsse gingen dorthin, wo der Brocken gerade war. Sieh dir \
             aim an.",
            "Missed for lack of lead: the rounds went to where the rock was. Look at aim."
        ),
        Flaw::BadLead => t!(
            "Der Vorhalt stimmt nicht: Die Schüsse gingen am Brocken vorbei. Sieh dir t in aim an.",
            "The lead is wrong: the rounds passed the rock. Look at t in aim."
        ),
        Flaw::NoFire => t!(
            "Die Geschütze haben nie geschossen: fire hat nie true geliefert, oder es gab kein \
             Ziel.",
            "The guns never fired: fire never returned true, or there was no target."
        ),
        Flaw::Hits => t!(
            "Knapp: Es sind zu viele Brocken durchgekommen. Sieh dir an, wen most_urgent zuerst \
             nimmt und wohin aim zielt.",
            "Close: too many rocks got through. Look at which one most_urgent takes first and \
             where aim points."
        ),
    }
}

/// Why an exercise of the arrays was not passed.
fn sun_flaw_text(flaw: SunFlaw) -> &'static str {
    match flaw {
        SunFlaw::NotOpen => t!(
            "Die Felder waren nicht draußen, obwohl nichts im Weg war. Sieh dir may_open an.",
            "The arrays were not out although nothing was in the way. Look at may_open."
        ),
        SunFlaw::OpenInBurn => t!(
            "Beim Zünden waren die Felder noch draußen. Sieh dir Thrust in may_open an.",
            "During the burn the arrays were still out. Look at Thrust in may_open."
        ),
        SunFlaw::NotTurned => t!(
            "Die Motoren standen still. steer muss für jedes Feld array.motor setzen.",
            "The motors stood still. steer has to set array.motor for every array."
        ),
        SunFlaw::Away => t!(
            "Die Felder haben sich von der Sonne weggedreht. Stimmt das Vorzeichen? Es ist \
             sun - turn.",
            "The arrays turned away from the Sun. Is the sign right? It is sun - turn."
        ),
        SunFlaw::Lagging => t!(
            "Die Felder kamen nicht nach. Gib dem Motor mindestens den ganzen Weg, begrenzt \
             auf MOTOR_MAX, und setze ihn für jedes Feld.",
            "The arrays did not keep up. Give the motor at least the whole way, limited to \
             MOTOR_MAX, and set it for every array."
        ),
    }
}

/// A distance in millions of km, rounded, but always with a decimal point.
fn format_distance(x: f64) -> String {
    let factor = match x.abs() {
        ..10.0 => 1e4,
        ..100.0 => 1e2,
        _ => 1e1,
    };
    format!("{:?}", (x * factor).round() / factor)
}

/// Name and distance, such as `Erde 0.04`.
fn object_label(o: &Object) -> String {
    format!("{} {}", o.name, format_distance(o.distance))
}

/// The reported object: its index, -1 or something foreign.
fn object_name(objects: &[Object], number: f64) -> String {
    let object = (number >= 0.0).then(|| objects.get(number as usize)).flatten();
    match object {
        Some(o) => o.name.clone(),
        None if number == -1.0 => "None".into(),
        None => {
            t!("etwas, das nicht in der Liste steht", "something that is not in the list").into()
        }
    }
}

/// The deviation for a fixed list, readable; `None` if the answer fits.
fn list_mismatch(system: System, case: &Case, objects: &[Object], is: f64) -> Option<String> {
    let f = &system.chapter().functions[case.function];
    let (fits, expected, is) = match case.expected {
        Expect::Object(number) => {
            let expected = number.map_or(-1.0, |n| n as f64);
            (is == expected, object_name(objects, expected), object_name(objects, is))
        }
        Expect::Equals(x) => ((is - x).abs() <= 0.01, value(f.returns, x), value(f.returns, is)),
        _ => return None,
    };
    if fits {
        return None;
    }
    let list: Vec<String> = objects.iter().map(object_label).collect();
    let at = match list.is_empty() {
        true => t!("Bei einer leeren Liste", "With an empty list").into(),
        false => t!(format!("Bei {}", list.join(", ")), format!("With {}", list.join(", "))),
    };
    Some(t!(
        format!("{at} sollte {} {expected} liefern, dein Programm liefert {is}.", f.name),
        format!("{at}, {} should return {expected}, but your program returns {is}.", f.name)
    ))
}

/// Is there a `return` inside a `for` loop in this function?
fn returns_inside_loop(source: &str, name: &str) -> bool {
    let src = SourceText::new(source);
    let s = &src.tokens;
    let Some(start) = (1..s.len()).find(|&i| s[i - 1].is("fn") && s[i].is(name)) else {
        return false;
    };
    let Some(open) = (start..s.len()).find(|&i| s[i].is("{")) else { return false };
    let close = src.closing_brace(open).min(s.len());
    (open..close).filter(|&i| s[i].is("for")).any(|i| {
        let block = (i..close).find(|&k| s[k].is("{"));
        block.is_some_and(|b| (b..src.closing_brace(b).min(close)).any(|k| s[k].is("return")))
    })
}

/// A deviation from the fixed test values. The sentence for it is only built
/// when shown, in the language selected then.
#[derive(Clone, Copy)]
struct Finding {
    system: System,
    case: &'static Case,
    is: f64,
    /// The point aimed at, for the defence.
    point: Vec3,
    /// The motor speeds, for the arrays.
    motors: [f64; 3],
    returns_inside_loop: bool,
    /// The task had already been solved.
    warning: bool,
}

impl std::fmt::Debug for Finding {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.text())
    }
}

impl Finding {
    fn text(&self) -> String {
        let Self { system, case, is, point, .. } = *self;
        let mut text = if system == System::Tractor {
            beam_mismatch(case, is).unwrap_or_default()
        } else if system == System::Solar {
            solar::mismatch(case, is, &self.motors[..case.arrays.len()]).unwrap_or_default()
        } else if system == System::Defence {
            rock_mismatch(case, is, point).unwrap_or_default()
        } else if system == System::Scanner {
            let mut text = list_mismatch(system, case, &objects_of(case), is).unwrap_or_default();
            if self.returns_inside_loop {
                text.push(' ');
                text += t!(
                    "Achtung: return beendet die Funktion sofort, also schon beim ersten Treffer. \
                     Geh erst alle durch und antworte nach der Schleife.",
                    "Careful: return ends the function right away, so already at the first find. \
                     Go through all of them first and answer after the loop."
                );
            }
            text
        } else {
            let kind = system.chapter().functions[case.function].returns;
            let expected = match case.expected {
                Expect::Equals(x) => value(kind, x),
                Expect::Negative => t!("eine Zahl unter 0.0", "a number below 0.0").into(),
                Expect::Positive => t!("eine Zahl über 0.0", "a number above 0.0").into(),
                _ => String::new(),
            };
            let call = call_text(system, case.function, case.args);
            let is = value(kind, is);
            t!(
                format!("{call} sollte {expected} liefern, dein Programm liefert {is}."),
                format!("{call} should return {expected}, but your program returns {is}.")
            )
        };
        if self.warning {
            text = t!(format!("Achtung: {text}"), format!("Careful: {text}"));
        }
        text
    }
}

/// The test list with the names of the selected language.
fn objects_of(case: &Case) -> Vec<Object> {
    case.list.iter().map(|&(name, distance)| Object { name: name.get().into(), distance }).collect()
}

/// The first deviation from the fixed test values of a task; `Err(None)` if the
/// program has died.
/// A piece of a fixed test as the beam sees it.
fn test_piece(p: [f64; 4]) -> PieceView {
    let [distance, speed, mass, price] = p;
    PieceView { id: 1, distance, speed, mass, price, kind: sim::mining::Kind::Iron }
}

/// The answer to a fixed case of chapter 8; `None` if the program has died.
fn beam_answer(case: &Case, program: &Program) -> Option<f64> {
    let records: Vec<_> = case.pieces.iter().map(|&p| record(&test_piece(p))).collect();
    let [a, b, _] = case.args;
    match case.function {
        0 => program.call_choose(&records),
        1 => program.call_pull(records[0], Memory { distance: a, note: b }, 0),
        _ => {
            let hold = HoldView { free: a, load: b };
            program.call_worth_it(records[0], hold).map(|w| f64::from(u8::from(w)))
        }
    }
}

/// What is wrong with an answer of chapter 8, `None` if it fits.
fn beam_mismatch(case: &Case, is: f64) -> Option<String> {
    let [a, b, _] = case.args;
    let piece = |p: &[f64; 4]| {
        let [distance, speed, mass, price] = *p;
        t!(
            format!("{distance:.0} m, {speed:.1} m/s, {mass:.1} t zu {price:.0}"),
            format!("{distance:.0} m, {speed:.1} m/s, {mass:.1} t at {price:.0}")
        )
    };
    match case.expected {
        Expect::Object(wanted) => {
            let wanted = wanted.map_or(-1.0, |n| n as f64);
            if is == wanted {
                return None;
            }
            let list: Vec<String> = case.pieces.iter().map(piece).collect();
            let list = if list.is_empty() {
                t!("einer leeren Liste", "an empty list").to_string()
            } else {
                list.join("; ")
            };
            let (wanted, is) = (value(Kind::Index, wanted), value(Kind::Index, is));
            Some(t!(
                format!("Bei {list} sollte choose {wanted} liefern, dein Programm liefert {is}."),
                format!("With {list}, choose should return {wanted}, but yours returns {is}.")
            ))
        }
        Expect::Positive if is <= 0.0 => Some(t!(
            format!(
                "Ein Stück in {a:.0} m, das steht, muss der Strahl heranziehen. pull liefert {is:.2}."
            ),
            format!("A piece at rest {a:.0} m out has to be pulled in. pull returns {is:.2}.")
        )),
        Expect::Negative if is >= 0.0 => {
            let speed = case.pieces[0][1];
            Some(t!(
                format!(
                    "10 m vor der Luke mit {speed:.0} m/s muss gebremst werden (unter 0). pull liefert {is:.2}."
                ),
                format!(
                    "10 m from the hatch at {speed:.0} m/s it has to brake (below 0). pull returns {is:.2}."
                )
            ))
        }
        Expect::Equals(wanted) if (is - wanted).abs() > 0.5 => {
            let p = piece(&case.pieces[0]);
            let (wanted, is) = (wanted != 0.0, is != 0.0);
            Some(t!(
                format!(
                    "Frei {a:.1} t, an Bord {b:.1} t, Stück {p}: worth_it sollte {wanted} liefern, dein Programm liefert {is}."
                ),
                format!(
                    "{a:.1} t free, {b:.1} t aboard, piece {p}: worth_it should return {wanted}, but yours returns {is}."
                )
            ))
        }
        _ => None,
    }
}

fn check_cases(system: System, number: usize, program: &Program) -> Result<(), Option<Finding>> {
    let chapter = system.chapter();
    for case in chapter.tasks[number].cases {
        let finding = |is, returns_inside_loop| {
            let (point, motors) = (Vec3::ZERO, [0.0; 3]);
            Some(Finding { system, case, is, point, motors, returns_inside_loop, warning: false })
        };
        if system == System::Tractor {
            let is = beam_answer(case, program).ok_or(None)?;
            if beam_mismatch(case, is).is_none() {
                continue;
            }
            return Err(finding(is, false));
        }
        if system == System::Solar {
            let (is, motors) = solar::answer(case, program).ok_or(None)?;
            if solar::mismatch(case, is, &motors[..case.arrays.len()]).is_none() {
                continue;
            }
            return Err(finding(is, false).map(|f| Finding { motors, ..f }));
        }
        if system == System::Defence {
            let rocks = views(case.rocks);
            let (is, point) = match case.expected {
                Expect::Aim => (0.0, program.call_aim(&rocks[0]).ok_or(None)?),
                _ => (program.call_rocks(case.function, &rocks, 0.0).ok_or(None)?, Vec3::ZERO),
            };
            if rock_mismatch(case, is, point).is_none() {
                continue;
            }
            return Err(finding(is, false).map(|f| Finding { point, ..f }));
        }
        if system == System::Scanner {
            let objects = objects_of(case);
            let Some(is) = program.call_list(case.function, &objects) else {
                return Err(None);
            };
            if list_mismatch(system, case, &objects, is).is_none() {
                continue;
            }
            let name = chapter.functions[case.function].name;
            return Err(finding(is, returns_inside_loop(&program.source(), name)));
        }
        let Some(is) = program.call_fn(case.function, case.args) else {
            return Err(None);
        };
        let fits = match case.expected {
            Expect::Equals(x) => (is - x).abs() <= 0.01,
            Expect::Negative => is < 0.0,
            Expect::Positive => is > 0.0,
            _ => continue,
        };
        if !fits {
            return Err(finding(is, false));
        }
    }
    Ok(())
}

/// Number with one decimal, in German with a comma.
fn format_decimal(x: f64) -> String {
    let text = format!("{x:.1}");
    t!(text.replace('.', ","), text)
}

/// How a run ended, with numbers.
fn burn_report(run: &Burn) -> (Tone, String) {
    let time_at = format_decimal(run.seconds());
    let gained = format_decimal(run.gained);
    let progress =
        t!(format!("{gained} von {:.0} m/s", run.goal), format!("{gained} of {:.0} m/s", run.goal));
    let over = format_decimal(run.over());
    let too_far = run.over() > OVERSHOOT_LIMIT;
    match run.end {
        Some(End::Overheat) => {
            let along = if too_far {
                t!(
                    format!("Da warst du schon {over} m/s über dem Ziel."),
                    format!("By then you were already {over} m/s over the goal.")
                )
            } else {
                t!(format!("Erreicht waren {progress}."), format!("You had reached {progress}."))
            };
            let text = t!(
                format!("Schutzabschaltung bei 1000 °C nach {time_at} s. {along}"),
                format!("Safety shutdown at 1,000 °C after {time_at} s. {along}")
            );
            (Tone::Problem, text)
        }
        _ if too_far => {
            let text = t!(
                format!("Bei {over} m/s über dem Ziel abgeschaltet, erlaubt sind 2,0."),
                format!("Cut off at {over} m/s over the goal, 2.0 is allowed.")
            );
            (Tone::Caution, text)
        }
        Some(End::Done) => {
            let hottest = run.peak;
            (
                Tone::Good,
                t!(
                    format!("Ziel erreicht: {progress} in {time_at} s, höchstens {hottest:.0} °C."),
                    format!("Goal reached: {progress} in {time_at} s, {hottest:.0} °C at most.")
                ),
            )
        }
        _ => (
            Tone::Caution,
            t!(
                format!("Abgebrochen bei {progress} nach {time_at} s."),
                format!("Aborted at {progress} after {time_at} s.")
            ),
        ),
    }
}

impl Session {
    /// Whether the next ignition gets the far goal: from "Do not overheat" on.
    pub fn long_goal(&self) -> bool {
        !matches!(self.open_task(System::Engine), Some(0 | 1))
    }

    /// Once per frame: the current run, if there is one, and the engine
    /// temperature in °C.
    pub fn set_burn(&mut self, run: Option<Burn>, temperature: f64) {
        (self.burn, self.temperature) = (run, temperature);
        if let Some(run) = run {
            self.report = None;
            self.on_burn(&run);
        }
    }

    /// A run has ended.
    pub fn burn_ended(&mut self, run: &Burn) {
        let system = System::Engine;
        self.burn = None;
        self.report = Some(*run);
        // Asked beforehand: one run cannot solve task 1 and 3 at once.
        let was = self.open_task(system);
        self.on_burn(run);
        if run.end != Some(End::Done) || run.over() > OVERSHOOT_LIMIT {
            return;
        }
        // Only for a run that had the far goal.
        if was == Some(2) && run.long {
            self.solve(system, 2);
        }
    }

    fn on_burn(&mut self, run: &Burn) {
        let system = System::Engine;
        if self.is_unlocked(system)
            && self.open_task(system) == Some(0)
            && run.gained >= IGNITION_GAIN
        {
            self.solve(system, 0);
            // The debugging task after it may already be done.
            self.evaluate(system);
        }
    }

    /// With saved progress; the board computer speaks up about the open chapter.
    pub fn with_progress(progress: Progress) -> Self {
        let attitude_check = Check::resume(progress[System::Attitude.number()]);
        let mut session = Self { attitude_check, progress, ..Self::default() };
        let system = session.current();
        if !session.is_done(system) && system.number() < System::PROLOGUE {
            session.messages.push_back(system.chapter().intro);
        }
        session
    }

    /// Shows the introduction of a system, unless it is solved or already waiting. The projects
    /// after the prologue are introduced this way, when their tab is first opened.
    pub fn introduce(&mut self, system: System) {
        let intro = system.chapter().intro;
        if !self.is_done(system) && !self.messages.contains(&intro) {
            self.messages.push_back(intro);
        }
    }

    /// Solved tasks of all systems, for saving.
    pub fn progress(&self) -> Progress {
        let mut progress = self.progress;
        progress[System::Attitude.number()] = self.attitude_check.progress();
        progress
    }

    /// Whether this task (from 0) is solved.
    pub fn is_solved(&self, system: System, number: usize) -> bool {
        self.progress()[system.number()].get(number).copied().unwrap_or(false)
    }

    /// A task of attitude control.
    pub fn attitude_solved(&self, number: usize) -> bool {
        self.attitude_check.is_solved(number)
    }

    /// The first open task of the system.
    pub fn open_task(&self, system: System) -> Option<usize> {
        self.progress()[system.number()].iter().position(|&g| !g)
    }

    /// All tasks of the system are solved.
    pub fn is_done(&self, system: System) -> bool {
        self.open_task(system).is_none()
    }

    /// All chapters before it are done. The projects after the prologue
    /// ([`System::PROLOGUE`]) only wait for the prologue, in any order.
    pub fn is_unlocked(&self, system: System) -> bool {
        let before = system.number().min(System::PROLOGUE);
        System::ALL.into_iter().take(before).all(|s| self.is_done(s))
    }

    /// Whether the prologue is over: all of its chapters are done.
    pub fn prologue_done(&self) -> bool {
        System::ALL.into_iter().take(System::PROLOGUE).all(|s| self.is_done(s))
    }

    /// The one line of the board in the free game: how far each project is. It shows only for a
    /// while, see [`crate::Reminder`].
    /// Wrapped to `columns` characters.
    pub fn projects(&self, columns: usize) -> Vec<String> {
        let mut parts: Vec<String> = System::ALL
            .into_iter()
            .skip(System::PROLOGUE)
            .map(|s| {
                let name = s.chapter().name.get();
                let solved = self.progress()[s.number()].iter().filter(|&&t| t).count();
                match solved {
                    3 => t!(format!("{name} fertig"), format!("{name} done")),
                    n => format!("{name} {n}/3"),
                }
            })
            .collect();
        parts[0] = format!("{} {}", t!("Projekte:", "Projects:"), parts[0]);
        parts.push(t!("Punkt: Terminal", "Period: terminal").into());
        let mut out = Page { lines: Vec::new(), columns: columns.max(10) };
        out.joined(&parts, " · ", Tone::Text, 1.0);
        out.lines.into_iter().map(|l| l.text).collect()
    }

    /// Something that the board has to show: a solved task or a notice.
    pub fn notice_up(&self) -> bool {
        self.banner.is_some() || self.notice.is_some()
    }

    /// The first chapter not done, at the end the last one.
    pub fn current(&self) -> System {
        let final_one = System::ALL[System::COUNT - 1];
        System::ALL.into_iter().find(|&s| !self.is_done(s)).unwrap_or(final_one)
    }

    /// A newly loaded program: check it right away.
    pub fn load_program(&mut self, program: Arc<Program>) {
        let system = program.system();
        self.programs[system.number()] = Some(program);
        if system == System::Defence {
            self.drill_report = None;
        }
        if system == System::Solar {
            self.exercise_report = None;
        }
        if system == System::Tractor {
            self.trial_report = None;
        }
        if system == System::Engine {
            self.report = None;
        }
        if system == System::ManualControl {
            self.brake_check = BrakeCheck::default();
        }
        self.evaluate(system);
        if system == System::Scanner {
            self.update_answers();
        }
    }

    /// The scanner has measured again: the list for the board and what the
    /// player's program makes of it.
    pub fn set_objects(&mut self, objects: Vec<Object>) {
        self.objects = objects;
        self.update_answers();
    }

    fn update_answers(&mut self) {
        let system = System::Scanner;
        self.answers.clear();
        let Some(program) = &self.programs[system.number()] else { return };
        // Only what is solved: a half-finished function must not disturb.
        for (n, f) in system.chapter().functions.iter().enumerate() {
            if !self.is_solved(system, n) || self.objects.is_empty() {
                continue;
            }
            if let Some(x) = program.call_list(n, &self.objects) {
                self.answers.push((f.name, f.returns, x));
            }
        }
    }

    /// The tasks in order until one does not succeed. Solved ones stay solved
    /// even if the code is no longer right; the board then says so.
    fn evaluate(&mut self, system: System) {
        let s = system.number();
        (self.findings[s], self.awaiting_flight[s]) = (None, false);
        let Some(program) = self.programs[s].clone() else { return };
        for (n, task) in system.chapter().tasks.iter().enumerate() {
            // Without test values only the flight counts: if that is done, go
            // on, otherwise everything behind it waits.
            if task.cases.is_empty() {
                if self.is_solved(system, n) {
                    continue;
                }
                break;
            }
            let outcome = check_cases(system, n, &program);
            if self.is_solved(system, n) {
                if let Err(Some(finding)) = outcome {
                    self.findings[s].get_or_insert(Finding { warning: true, ..finding });
                }
                continue;
            }
            match outcome {
                Err(finding) => {
                    self.findings[s] = finding;
                    break;
                }
                Ok(()) if task.needs_flight => {
                    self.awaiting_flight[s] = true;
                    break;
                }
                Ok(()) => self.solve(system, n),
            }
        }
    }

    fn solve(&mut self, system: System, number: usize) {
        if system == System::Attitude {
            self.attitude_check.solve(number);
        } else {
            self.progress[system.number()][number] = true;
        }
        self.celebrate(system, number);
    }

    /// Banner and, at the end of a chapter, the messages.
    fn celebrate(&mut self, system: System, number: usize) {
        self.banner = Some(((system, number), BANNER));
        self.newly_solved.push((system, number));
        if self.is_done(system) {
            // The introduction is obsolete then, even if nobody dismissed it.
            self.messages.retain(|&m| m != system.chapter().intro);
            self.messages.push_back(system.chapter().outro);
            if let Some(&next) = System::ALL.get(system.number() + 1)
                && !self.is_done(next)
                && next.number() < System::PROLOGUE
            {
                self.messages.push_back(next.chapter().intro);
            }
        }
    }

    /// Like [`Check::feed`], with celebration of newly solved tasks.
    pub fn record_attitude(&mut self, time_at: f64, angle: f64, turn_rate: f64, help_at: bool) {
        let before_code = self.attitude_check.progress();
        self.attitude_check.feed(time_at, angle, turn_rate, help_at);
        let mut newly = false;
        for (i, was) in before_code.into_iter().enumerate() {
            if !was && self.attitude_check.is_solved(i) {
                newly = true;
                self.celebrate(System::Attitude, i);
            }
        }
        // The debugging task after it may already be done.
        if newly {
            self.evaluate(System::Attitude);
        }
    }

    /// Whether the player's program can be tried against rocks now.
    pub fn can_drill(&self) -> bool {
        let system = System::Defence;
        self.is_unlocked(system) && self.programs[system.number()].is_some()
    }

    /// Once per frame: the practice that is running, as rocks left and hull in percent.
    pub fn set_drill(&mut self, drill: Option<(usize, u32)>) {
        self.drill = drill;
    }

    /// A practice has ended. Passed, it is the check in flight of the last task.
    pub fn record_drill(&mut self, report: DrillReport) {
        let system = System::Defence;
        self.drill = None;
        self.drill_report = Some(report);
        if report.passed
            && self.awaiting_flight[system.number()]
            && let Some(n) = self.open_task(system)
        {
            self.awaiting_flight[system.number()] = false;
            self.solve(system, n);
        }
    }

    /// Whether the player's program can be tried in the exercise of the arrays now.
    pub fn can_exercise(&self) -> bool {
        let system = System::Solar;
        self.is_unlocked(system) && self.programs[system.number()].is_some()
    }

    /// Once per frame: the exercise that is running, as its phase and the seconds left.
    pub fn set_exercise(&mut self, exercise: Option<(Phase, u32)>) {
        self.exercise = exercise;
    }

    /// An exercise has ended. Passed, it is the check in flight of the last task.
    pub fn record_exercise(&mut self, report: ExerciseReport) {
        let system = System::Solar;
        self.exercise = None;
        self.exercise_report = Some(report);
        if report.passed
            && self.awaiting_flight[system.number()]
            && let Some(n) = self.open_task(system)
        {
            self.awaiting_flight[system.number()] = false;
            self.solve(system, n);
        }
    }

    /// Whether the player's program can be tried on practice pieces now.
    pub fn can_trial(&self) -> bool {
        let system = System::Tractor;
        self.is_unlocked(system) && self.programs[system.number()].is_some()
    }

    /// Once per frame: whether a trial of the beam is running.
    pub fn set_trial(&mut self, running: bool) {
        self.trial = running;
    }

    /// A trial of the beam has ended. Passed, it is the check in flight of the second task.
    pub fn record_trial(&mut self, report: TrialReport) {
        let system = System::Tractor;
        self.trial = false;
        self.trial_report = Some(report);
        if report.passed
            && self.awaiting_flight[system.number()]
            && let Some(n) = self.open_task(system)
        {
            self.awaiting_flight[system.number()] = false;
            self.solve(system, n);
            self.evaluate(system);
        }
    }

    /// A reading for manual control: flight time in s, turn rate in °/s, whether
    /// H is on and whether a turn key is held.
    pub fn record_rotation(&mut self, time_at: f64, rotation: f64, hold: bool, key_down: bool) {
        let system = System::ManualControl;
        let Some(n) = self.open_task(system) else { return };
        if !self.awaiting_flight[system.number()] || !system.chapter().tasks[n].needs_flight {
            return;
        }
        if self.brake_check.feed(time_at, rotation, hold, key_down) {
            self.solve(system, n);
            self.evaluate(system);
        }
    }

    /// New program or restart: attempts under way expire, solved tasks stay.
    pub fn new_attempt(&mut self) {
        (self.drill, self.drill_report) = (None, None);
        (self.exercise, self.exercise_report) = (None, None);
        (self.trial, self.trial_report) = (false, None);
        self.attitude_check.new_attempt();
        self.brake_check = BrakeCheck::default();
        (self.burn, self.report) = (None, None);
    }

    /// Reveals the next hint of the open task.
    pub fn reveal_tip(&mut self, system: System) {
        if let Some(open_task) = self.open_task(system) {
            let tips = &mut self.tips[system.number()][open_task];
            *tips = (*tips + 1).min(system.chapter().tasks[open_task].tips.len());
        }
    }

    /// Number of the next hint, from 1, if there is one left.
    pub fn next_tip(&self, system: System) -> Option<usize> {
        let (open_task, shown_task) = self.tip_state(system)?;
        (shown_task < system.chapter().tasks[open_task].tips.len()).then(|| shown_task + 1)
    }

    /// Solved since the last call, in order.
    pub fn take_solved(&mut self) -> Vec<(System, usize)> {
        std::mem::take(&mut self.newly_solved)
    }

    /// Open task and how many of its hints are revealed.
    pub fn tip_state(&self, system: System) -> Option<(usize, usize)> {
        self.open_task(system).map(|n| (n, self.tips[system.number()][n]))
    }

    /// The oldest message of the board computer still standing.
    pub fn message(&self) -> Option<&'static str> {
        self.messages.front().map(|m| m.get())
    }

    /// Dismisses that message.
    pub fn dismiss_message(&mut self) {
        self.messages.pop_front();
    }

    /// Shows a notice for a few seconds.
    pub fn notice(&mut self, text: String) {
        self.notice = Some(([text.clone(), text], NOTICE));
    }

    /// Like [`Session::notice`], but follows a change of language.
    pub fn notice_localized(&mut self, text: impl Fn() -> String) {
        self.notice = Some((Lang::ALL.map(|l| lang::with(l, &text)), NOTICE));
    }

    /// A notice about the files at startup, shown much longer.
    pub fn start_notice(&mut self, text: String) {
        self.notice = Some(([text.clone(), text], START_NOTICE));
    }

    /// Like [`Session::notice_localized`], but shown as long as a start notice: for a message
    /// from outside the ship.
    pub fn report_localized(&mut self, text: impl Fn() -> String) {
        self.notice = Some((Lang::ALL.map(|l| lang::with(l, &text)), START_NOTICE));
    }

    /// One frame later; `dt` in s.
    pub fn tick(&mut self, dt: f64) {
        for rest in self.banner.iter_mut().map(|b| &mut b.1) {
            *rest -= dt;
        }
        self.banner = self.banner.filter(|b| b.1 > 0.0);
        if let Some((_, rest)) = &mut self.notice {
            *rest -= dt;
        }
        self.notice = self.notice.take().filter(|h| h.1 > 0.0);
    }

    /// Everything below the title line for an area of `width` × `max_height` at
    /// the desired font size `font_px`. `scale` is that of the rest of the HUD.
    ///
    /// For each level of shortening it tries the font from the desired size
    /// downwards; only as a last resort it cuts off at the bottom.
    pub fn sheet(
        &self,
        a: &Readout,
        width: f64,
        max_height: f64,
        font_px: f64,
        scale: f64,
    ) -> Sheet {
        // Rather shorten a little than write too small.
        let readable_text = (11.0 * scale).max(MIN_FONT);
        for level in 0..=SHORTEN_LEVELS {
            let smallest = if level < 2 { readable_text } else { MIN_FONT };
            let mut size = font_px.max(smallest);
            loop {
                let sheet = Sheet {
                    font_px: size,
                    lines: self.lines(a, width / (CHAR_WIDTH * size), level),
                    shortened: level,
                };
                if sheet.height() <= max_height {
                    return sheet;
                }
                if size <= smallest {
                    break;
                }
                size = (size - 0.25).max(smallest);
            }
        }
        // Tiny windows: cut off at the bottom.
        let mut lines = self.lines(a, width / (CHAR_WIDTH * MIN_FONT), SHORTEN_LEVELS);
        let mut sheet =
            Sheet { font_px: MIN_FONT, lines: Vec::new(), shortened: SHORTEN_LEVELS + 1 };
        let mut used = 0.0;
        lines.retain(|z| {
            used += z.height(MIN_FONT);
            used <= max_height
        });
        sheet.lines = lines;
        sheet
    }

    fn show_notice(&self, out: &mut Page) {
        if let Some((notice, _)) = &self.notice {
            out.gap();
            let current = Lang::ALL.iter().position(|&l| l == lang::current()).unwrap_or(0);
            out.clamped(&notice[current], Tone::Caution, 1.0, 6);
        }
    }

    fn lines(&self, a: &Readout, columns: f64, level: u8) -> Vec<Line> {
        let mut out = Page { lines: Vec::new(), columns: (columns as usize).max(10) };
        let system = a.system;
        let chapter = system.chapter();
        let tasks = chapter.tasks;
        if let Some(((s, number), _)) = self.banner {
            let title = s.chapter().tasks[number].title;
            let text = t!(format!("GESCHAFFT: {title}!"), format!("SOLVED: {title}!"));
            out.paragraph(&text, Tone::Banner, 1.25);
            if !a.terminal && level < 2 {
                let text = t!(
                    "Dazu gibt es einen Kniff: Punkt (.) zeigt ihn.",
                    "There is a neat trick for this: the period key (.) shows it."
                );
                out.paragraph(text, Tone::Quiet, 1.0);
            }
        }
        // In the terminal right at the top: at the bottom a notice would be
        // outside the picture.
        if a.terminal {
            self.show_notice(&mut out);
        }
        let problem = match a.status {
            Some(RunState::Problem(f) | RunState::Crashed(f)) => Some(f),
            _ => None,
        };
        if let Some(f) = problem.filter(|_| a.terminal) {
            explain(&mut out, a, f, level);
            out.gap();
        }
        if level < 3 {
            out.gap();
            let (number, name) = (system.number() + 1, chapter.name);
            let title =
                t!(format!("Kapitel {number}: {name}"), format!("Chapter {number}: {name}"));
            out.paragraph(&title, Tone::Title, 1.0);
        }
        if level < 2 {
            let checks: Vec<String> = tasks
                .iter()
                .enumerate()
                .map(|(i, a)| {
                    let checks = if self.is_solved(system, i) { "x" } else { " " };
                    format!("[{checks}] {}", a.title)
                })
                .collect();
            out.joined(&checks, "  ", Tone::Quiet, 1.0);
        }
        let missing = matches!(a.status, Some(RunState::MissingTool(..)) | None);
        let open_task = self.open_task(system);
        // While rocks are coming the board stays small: they are what to watch.
        let drilling = self.drill.is_some() && system == System::Defence
            || self.exercise.is_some() && system == System::Solar
            || self.trial && system == System::Tractor;
        let drilling = drilling && !a.terminal;
        // Once the trial is what it is about, it comes without the text before it, which on a
        // small board would push it out of sight.
        let tried = match system {
            System::Defence => self.drill.is_some() || self.drill_report.is_some(),
            System::Solar => self.exercise.is_some() || self.exercise_report.is_some(),
            System::Tractor => self.trial || self.trial_report.is_some(),
            _ => false,
        };
        let flies = matches!(system, System::Defence | System::Solar | System::Tractor);
        let trial = flies && !a.terminal && (tried || self.awaiting_flight[system.number()]);
        match open_task {
            _ if trial => {}
            Some(n) => {
                out.gap();
                let (number, name) = (n + 1, tasks[n].title);
                let title = t!(
                    format!("Aufgabe {number} von 3: {name}"),
                    format!("Task {number} of 3: {name}")
                );
                out.paragraph(&title, Tone::Title, 1.0);
                let crowded =
                    level >= 3 && (problem.is_some() || self.tips[system.number()][n] > 0);
                if !crowded && !missing {
                    out.paragraph(tasks[n].instruction.get(), Tone::Text, 1.0);
                }
            }
            None => {
                out.gap();
                out.paragraph(chapter.done_text.get(), Tone::Good, 1.0);
            }
        }

        if !missing {
            out.gap();
            self.readings(a, level, &mut out);
        }
        if drilling && problem.is_none() {
            return out.lines;
        }

        match (a.status, problem) {
            (_, Some(f)) if !a.terminal => explain(&mut out, a, f, level),
            (_, Some(_)) => {}
            (Some(RunState::MissingTool(_, shell_command)), _) => {
                out.gap();
                let text = t!(
                    "Zum Übersetzen deines Programms fehlt etwas. Gib diesen Befehl in ein \
                     Terminal ein:",
                    "Something is missing to build your program. Type this command into a \
                     terminal:"
                );
                out.paragraph(text, Tone::Text, 1.0);
                out.code(shell_command);
                let text = t!(
                    "Danach geht es hier von selbst weiter.",
                    "After that, things continue here by themselves."
                );
                out.paragraph(text, Tone::Quiet, 1.0);
            }
            (None, _) => {
                out.gap();
                let reason = a.folder_problem.unwrap_or(t!("unbekannter Fehler", "unknown error"));
                let text = t!(
                    "Der Ordner für dein Programm lässt sich nicht anlegen oder beschreiben. \
                     Starte das Spiel aus einem Ordner, in dem du schreiben darfst.",
                    "The folder for your program cannot be created or written to. Start the game \
                     from a folder where you are allowed to write."
                );
                out.paragraph(text, Tone::Caution, 1.0);
                out.clamped(reason, Tone::Quiet, 0.85, 3);
            }
            _ => {
                if let Some(n) = open_task {
                    let shown_task = self.tips[system.number()][n];
                    let first_index = if level >= 1 { shown_task.saturating_sub(1) } else { 0 };
                    for (i, text) in
                        tasks[n].tips.iter().enumerate().take(shown_task).skip(first_index)
                    {
                        tip(&mut out, i, text.get());
                    }
                }
            }
        }

        if !a.terminal {
            self.show_notice(&mut out);
        }
        if !a.file.is_empty() {
            out.gap();
            out.path(a.file, if level >= 4 { 1 } else { 3 });
        }
        out.lines
    }

    /// Readings or result of the test values, `report!` and whether anyone
    /// answers at all.
    fn readings(&self, a: &Readout, level: u8, out: &mut Page) {
        let s = a.system.number();
        match a.system {
            System::Attitude | System::Engine => {
                if let Some(findings) = &self.findings[s] {
                    out.paragraph(&findings.text(), Tone::Caution, 1.0);
                }
                if a.system == System::Engine {
                    self.engine(a, out);
                } else {
                    self.sensor_readout(a, out);
                }
                return;
            }
            _ => {}
        }
        if a.system == System::Defence {
            self.practice(a, out);
        }
        if a.system == System::Solar {
            self.sun_practice(out);
        }
        if a.system == System::Tractor {
            self.haul_practice(out);
        }
        if let Some(findings) = &self.findings[s] {
            out.paragraph(&findings.text(), Tone::Caution, 1.0);
        } else if self.awaiting_flight[s] && a.system == System::ManualControl {
            let text = t!(
                "Die Rechnung stimmt. Jetzt im Flug: Esc, A, dann H.",
                "The math is right. Now in flight: Esc, A, then H."
            );
            out.paragraph(text, Tone::Good, 1.0);
        }
        if a.system == System::Scanner && !self.objects.is_empty() {
            if !self.answers.is_empty() {
                let answers: Vec<String> = self
                    .answers
                    .iter()
                    .map(|&(name, kind, x)| {
                        let reply = match kind {
                            Kind::Optional => object_name(&self.objects, x),
                            kind => value(kind, x),
                        };
                        format!("{name}: {reply}")
                    })
                    .collect();
                out.joined(&answers, "   ", Tone::Code, 1.0);
            }
            // When space gets tight, the hints take precedence.
            if level < 3 {
                let text = t!("Der Scanner sieht (Mio. km):", "The scanner sees (million km):");
                out.paragraph(text, Tone::Quiet, 1.0);
                let objects: Vec<String> = self.objects.iter().map(object_label).collect();
                out.joined(&objects, "   ", Tone::Code, 1.0);
            }
        }
        if let Some(message) = a.message {
            out.clamped(&format!("report!: {message}"), Tone::Text, 1.0, 2);
        }
    }

    /// The practice against rocks: running, over, or still to come.
    fn practice(&self, a: &Readout, out: &mut Page) {
        let s = System::Defence.number();
        let done = self.is_done(System::Defence);
        if let Some((rocks, hull)) = self.drill {
            let text = t!(
                format!("PROBE LÄUFT: {rocks} Brocken, Rumpf {hull} %"),
                format!("TRIAL RUNNING: {rocks} rocks, hull {hull}%")
            );
            out.paragraph(&text, Tone::Caution, 1.0);
            let text = t!(
                format!("Bestanden mit mindestens {PASS_HULL} % Rumpf. Die Munition ist knapp."),
                format!("Passed with {PASS_HULL}% hull or more. Rounds are scarce.")
            );
            out.paragraph(&text, Tone::Quiet, 1.0);
            // The next try has started by itself: why the last one failed stays.
            if let Some(flaw) = self.drill_report.and_then(|r| r.flaw) {
                out.paragraph(t!("Letztes Mal:", "Last time:"), Tone::Quiet, 1.0);
                out.paragraph(flaw_text(flaw), Tone::Caution, 1.0);
            }
        } else if let Some(report) = self.drill_report {
            let DrillReport { hull, hits, passed, flaw } = report;
            let text = if passed {
                t!(
                    format!("Probe bestanden: Rumpf {hull} %, {hits} Treffer."),
                    format!("Trial passed: hull {hull}%, {hits} hits.")
                )
            } else {
                t!(
                    format!("Probe nicht bestanden: Rumpf {hull} %, {hits} Treffer."),
                    format!("Trial not passed: hull {hull}%, {hits} hits.")
                )
            };
            out.paragraph(&text, if passed { Tone::Good } else { Tone::Problem }, 1.0);
            if let Some(flaw) = flaw {
                out.paragraph(flaw_text(flaw), Tone::Caution, 1.0);
                let text = if done {
                    t!(
                        "Passiert ist nichts. Noch einmal: Shift+B.",
                        "No harm done. Once more: Shift+B."
                    )
                } else {
                    t!(
                        "Passiert ist nichts, gleich geht es von vorn los. Erst den Code ändern: \
                         Terminal öffnen.",
                        "No harm done, it starts again in a moment. To change the code first, open \
                         the terminal."
                    )
                };
                out.paragraph(text, Tone::Quiet, 1.0);
            }
        } else if self.awaiting_flight[s] {
            let text = t!(
                "Die Rechnung stimmt. Jetzt die Probe: Terminal schließen (Esc), dann Shift+B.",
                "The math is right. Now the trial: close the terminal (Esc), then Shift+B."
            );
            out.paragraph(text, Tone::Good, 1.0);
        } else if a.has_program && self.findings[s].is_none() {
            let text = t!(
                "Shift+B: Übungsbrocken. Die Geschütze tun genau, was dein Code sagt.",
                "Shift+B: practice rocks. The guns do exactly what your code says."
            );
            out.paragraph(text, Tone::Quiet, 1.0);
        }
    }

    /// The exercise of the arrays: running, over, or still to come.
    fn sun_practice(&self, out: &mut Page) {
        let s = System::Solar.number();
        let done = self.is_done(System::Solar);
        if let Some((phase, left)) = self.exercise {
            let what = match phase {
                Phase::Start => t!("Felder raus und zur Sonne", "arrays out and to the Sun"),
                Phase::Roll => t!("das Schiff rollt", "the ship rolls"),
                Phase::Shadow => t!("Übungsschatten", "practice shadow"),
                Phase::Burn => t!(
                    "Triebwerk tut so, als ob es mit 0.3 g zündet",
                    "the drive pretends to burn with 0.3 g"
                ),
            };
            let text = t!(
                format!("ÜBUNG LÄUFT, noch {left} s: {what}."),
                format!("EXERCISE RUNNING, {left} s left: {what}.")
            );
            out.paragraph(&text, Tone::Caution, 1.0);
        } else if let Some(report) = self.exercise_report {
            let ExerciseReport { percent, passed, flaw } = report;
            let text = if passed {
                t!(
                    format!("Übung bestanden: {percent} % vom möglichen Strom."),
                    format!("Exercise passed: {percent}% of the possible power.")
                )
            } else {
                t!("Übung nicht bestanden.", "Exercise not passed.").to_string()
            };
            out.paragraph(&text, if passed { Tone::Good } else { Tone::Problem }, 1.0);
            if let Some(flaw) = flaw {
                out.paragraph(sun_flaw_text(flaw), Tone::Caution, 1.0);
                let text = if done {
                    t!(
                        "Passiert ist nichts. Noch einmal: Taste T.",
                        "No harm done. Once more: \
                     T."
                    )
                } else {
                    t!(
                        "Passiert ist nichts. Ändere den Code (.) und starte mit der Taste T neu.",
                        "No harm done. Change the code (.) and start again with the T key."
                    )
                };
                out.paragraph(text, Tone::Quiet, 1.0);
            }
        } else if self.awaiting_flight[s] {
            let text = t!(
                "Die Rechnung stimmt. Jetzt die Übung: Terminal schließen (Esc), dann Taste T.",
                "The math is right. Now the exercise: close the terminal (Esc), then the T key."
            );
            out.paragraph(text, Tone::Good, 1.0);
        }
    }

    /// The trial of the beam: running, over, or still to come.
    fn haul_practice(&self, out: &mut Page) {
        let system = System::Tractor;
        if self.trial {
            let text = t!(
                "PROBE LÄUFT: sechs Übungsstücke, der Strahl holt sie.",
                "TRIAL RUNNING: six practice pieces, the beam fetches them."
            );
            out.paragraph(text, Tone::Caution, 1.0);
        } else if let Some(report) = self.trial_report {
            let TrialReport { loaded, wanted, bounced, passed, flaw } = report;
            let text = if passed {
                t!(
                    format!("Probe bestanden: {loaded} von {wanted} Stücken an Bord."),
                    format!("Trial passed: {loaded} of {wanted} pieces aboard.")
                )
            } else {
                t!(
                    format!(
                        "Probe nicht bestanden: {loaded} von {wanted} Stücken, {bounced} \
                         abgeprallt."
                    ),
                    format!(
                        "Trial not passed: {loaded} of {wanted} pieces, {bounced} bounced off."
                    )
                )
            };
            out.paragraph(&text, if passed { Tone::Good } else { Tone::Problem }, 1.0);
            if let Some(flaw) = flaw {
                out.paragraph(trial_flaw_text(flaw), Tone::Caution, 1.0);
                let text = t!(
                    "Passiert ist nichts. Ändere den Code (.) und starte mit Shift+B neu.",
                    "No harm done. Change the code (.) and start again with Shift+B."
                );
                out.paragraph(text, Tone::Quiet, 1.0);
            }
        } else if self.awaiting_flight[system.number()] {
            let text = t!(
                "Die Richtung stimmt. Jetzt die Probe: Terminal schließen (Esc), dann Shift+B.",
                "The direction is right. Now the trial: close the terminal (Esc), then Shift+B."
            );
            out.paragraph(text, Tone::Good, 1.0);
        }
    }

    /// The sensors of attitude control as the program sees them.
    fn sensor_readout(&self, a: &Readout, out: &mut Page) {
        let silent = !a.has_program || matches!(a.status, Some(RunState::Crashed(_)));
        match a.values {
            Some((angle, turn_rate)) => {
                let system = System::Attitude;
                let compass = angle.rem_euclid(360.0);
                let compass = if angle < 0.0 { compass.max(180f64.next_up()) } else { compass };
                let program = self.programs[system.number()].as_ref();
                let shown_value = program.and_then(|p| p.compass(compass)).unwrap_or(angle);
                let mut values = vec![
                    format!("s.angle = {shown_value:+.1}"),
                    format!("s.turn_rate = {turn_rate:+.2}"),
                ];
                // While debugging also what goes in.
                if self.open_task(system) == Some(1) {
                    values.push(t!(
                        format!("Kompass: {compass:.1}"),
                        format!("Compass: {compass:.1}")
                    ));
                }
                out.joined(&values, "   ", Tone::Code, 1.0);
                if silent {
                    let text = t!(
                        "Kein Programm antwortet: Die Düsen bleiben aus.",
                        "No program answers: the thrusters stay off."
                    );
                    out.paragraph(text, Tone::Problem, 1.0);
                }
            }
            None => {
                let text = if a.terminal {
                    t!(
                        "Sobald du eine Richtung anklickst, stehen hier s.angle und s.turn_rate.",
                        "As soon as you click a direction, s.angle and s.turn_rate show up here."
                    )
                } else if silent {
                    t!(
                        "Noch antwortet kein Programm auf die Tasten 5 bis 9.",
                        "No program answers keys 5 to 9 yet."
                    )
                } else {
                    t!(
                        "Drücke 5 bis 9: Dann fragt das Schiff dein Programm.",
                        "Press 5 to 9: then the ship asks your program."
                    )
                };
                out.paragraph(text, Tone::Quiet, 1.0);
            }
        }
        if let Some(message) = a.message {
            out.clamped(&format!("report!: {message}"), Tone::Text, 1.0, 2);
        }
    }
}

impl Session {
    /// The values while burning, afterwards how it ended.
    fn engine(&self, a: &Readout, out: &mut Page) {
        let silent = !a.has_program || matches!(a.status, Some(RunState::Crashed(_)));
        if let Some(run) = self.burn {
            let system = System::Engine;
            let t = self.temperature;
            let sensor_mean = [t - 6.0, t + 2.0, t + 4.0];
            let program = self.programs[system.number()].as_ref();
            let shown_value = program.and_then(|p| p.sensor_mean(sensor_mean)).unwrap_or(t);
            let mut values = vec![
                format!("e.speed = {:.1}", run.gained),
                format!("e.goal = {:.0}", run.goal),
                format!("e.temperature = {shown_value:.0}"),
            ];
            if self.open_task(system) == Some(1) {
                let [a, b, c] = sensor_mean;
                values.push(t!(
                    format!("Fühler: {a:.0}, {b:.0}, {c:.0}"),
                    format!("Sensors: {a:.0}, {b:.0}, {c:.0}")
                ));
            }
            out.joined(&values, "   ", Tone::Code, 1.0);
            if silent {
                let text = t!(
                    "Kein Programm antwortet: Das Triebwerk bleibt aus.",
                    "No program answers: the engine stays off."
                );
                out.paragraph(text, Tone::Problem, 1.0);
            } else if run.over() > OVERSHOOT_LIMIT {
                let over = format_decimal(run.over());
                let text = t!(
                    format!("Schon {over} m/s über dem Ziel. Komma bricht ab."),
                    format!("Already {over} m/s over the goal. The comma key aborts.")
                );
                out.paragraph(&text, Tone::Caution, 1.0);
            } else if run.thrust == 0.0 && run.gained < run.goal && run.peak < burn::WARM {
                let text = t!(
                    "Dein Programm gibt gerade keinen Schub. Komma bricht ab.",
                    "Your program gives no thrust right now. The comma key aborts."
                );
                out.paragraph(text, Tone::Caution, 1.0);
            }
        } else if let Some(run) = &self.report {
            let (tone, text) = burn_report(run);
            out.paragraph(&text, tone, 1.0);
        } else if silent {
            let text = t!(
                "Noch antwortet kein Programm auf Komma.",
                "No program answers the comma key yet."
            );
            out.paragraph(text, Tone::Quiet, 1.0);
        }
        if let Some(message) = a.message {
            out.clamped(&format!("report!: {message}"), Tone::Text, 1.0, 2);
        }
    }
}

fn explain(out: &mut Page, a: &Readout, f: &Problem, level: u8) {
    out.gap();
    let title = match f.line {
        Some(line) => t!(format!("Zeile {line}: {}", f.title), format!("Line {line}: {}", f.title)),
        None => f.title.clone(),
    };
    out.paragraph(&title, Tone::Problem, 1.0);
    if let Some(source) = f.source.as_ref().filter(|_| !a.terminal) {
        out.code(source);
    }
    out.paragraph(&f.explanation, Tone::Text, 1.0);
    if a.has_program && matches!(a.status, Some(RunState::Problem(_))) {
        let steers = a.system == System::Attitude;
        let does = if steers { t!("steuert", "steering") } else { t!("läuft", "running") };
        let text = t!(
            format!("Dein letztes laufendes Programm {does} weiter."),
            format!("Your last working program keeps {does}.")
        );
        out.paragraph(&text, Tone::Caution, 1.0);
    }
    if level < 3 {
        out.clamped(&f.original, Tone::Quiet, 0.85, 2);
    }
}

/// The last hint is (almost) code and is shown that way.
fn tip(out: &mut Page, number: usize, text: &str) {
    out.gap();
    let tip_label = t!(format!("Tipp {}: ", number + 1), format!("Hint {}: ", number + 1));
    if number < 2 {
        out.paragraph(&format!("{tip_label}{text}"), Tone::Text, 1.0);
        return;
    }
    let lead = CODE_LEAD.get();
    let (sheet, code) = text.split_once(lead).map_or(("", text), |(s, c)| (s, c));
    let sheet =
        if sheet.is_empty() { String::new() } else { format!("{sheet}{}", lead.trim_end()) };
    out.paragraph(&format!("{tip_label}{sheet}"), Tone::Text, 1.0);
    for line in code.lines() {
        out.code(line);
    }
}

/// The board lines being built.
struct Page {
    lines: Vec<Line>,
    /// Characters per line at full size.
    columns: usize,
}

impl Page {
    fn width(&self, size: f64) -> usize {
        (self.columns as f64 / size) as usize
    }

    fn push_line(&mut self, text: String, tone: Tone, size: f64) {
        self.lines.push(Line { text, tone, size, space_above: 0.0 });
    }

    /// The next line starts with a gap.
    fn gap(&mut self) {
        if !self.lines.is_empty() {
            self.lines.push(Line {
                text: String::new(),
                tone: Tone::Text,
                size: 0.0,
                space_above: GAP,
            });
        }
    }

    fn paragraph(&mut self, text: &str, tone: Tone, size: f64) {
        for line in wrap_words(text, self.width(size)) {
            self.push_line(line, tone, size);
        }
    }

    /// At most `max_lines` lines, the rest becomes "...".
    fn clamped(&mut self, text: &str, tone: Tone, size: f64, max_lines: usize) {
        let width = self.width(size);
        let mut lines = wrap_words(&text.replace(char::is_control, " "), width);
        if lines.len() > max_lines {
            lines.truncate(max_lines);
            let last = &mut lines[max_lines - 1];
            *last = last.chars().take(width.saturating_sub(3)).collect::<String>() + "...";
        }
        for line in lines {
            self.push_line(line, tone, size);
        }
    }

    /// Pieces side by side as long as they fit in one line.
    fn joined(&mut self, parts: &[String], between: &str, tone: Tone, size: f64) {
        let width = self.width(size);
        let mut line = String::new();
        for part in parts {
            if line.is_empty() {
                line.clone_from(part);
            } else if line.chars().count() + between.len() + part.chars().count() <= width {
                line = line + between + part;
            } else {
                self.push_line(std::mem::replace(&mut line, part.clone()), tone, size);
            }
        }
        self.push_line(line, tone, size);
    }

    /// Code keeps its indentation; lines a bit too long get smaller.
    fn code(&mut self, line: &str) {
        let line = line.replace('\t', "    ");
        let chars = line.chars().count().max(1);
        let size = (self.columns as f64 / chars as f64).clamp(0.85, 1.0);
        for piece in wrap_code(&line, self.width(size)) {
            self.push_line(piece, Tone::Code, size);
        }
    }

    /// A path breaks anywhere; of one that is too long the end remains.
    fn path(&mut self, path: &str, max_lines: usize) {
        let size = 0.85;
        let width = self.width(size).max(4);
        let mut chars: Vec<char> = path.chars().collect();
        if chars.len() > max_lines * width {
            let tail = chars.split_off(chars.len() - (max_lines * width - 3));
            chars = "...".chars().chain(tail).collect();
        }
        for line in chars.chunks(width) {
            self.push_line(line.iter().collect(), Tone::Quiet, size);
        }
    }
}

/// A code line in pieces of at most `width` characters, keeping indentation.
pub(crate) fn wrap_code(line: &str, width: usize) -> Vec<String> {
    let width = width.max(1);
    let chars: Vec<char> = line.chars().collect();
    let mut rest = &chars[..];
    let mut out = Vec::new();
    loop {
        // Preferably split at a space.
        let cut = if rest.len() <= width {
            rest.len()
        } else {
            rest[..=width]
                .iter()
                .rposition(|&c| c == ' ')
                .filter(|&p| p > width / 2)
                .unwrap_or(width)
        };
        out.push(rest[..cut].iter().collect());
        rest = &rest[cut..];
        if rest.is_empty() {
            return out;
        }
    }
}

/// Wrapping at spaces; longer words are split.
pub(crate) fn wrap_words(text: &str, width: usize) -> Vec<String> {
    let width = width.max(1);
    let mut out = Vec::new();
    for paragraph in text.lines() {
        let mut line = String::new();
        for word in paragraph.split_whitespace() {
            let mut word: Vec<char> = word.chars().collect();
            let used = line.chars().count();
            if used > 0 && used + 1 + word.len() <= width {
                line.push(' ');
                line.extend(word);
                continue;
            }
            if used > 0 {
                out.push(std::mem::take(&mut line));
            }
            while word.len() > width {
                out.push(word.drain(..width).collect());
            }
            line.extend(word);
        }
        if !line.is_empty() {
            out.push(line);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wraps_words_and_splits_long_ones() {
        assert_eq!(wrap_words("eins zwei drei", 9), ["eins zwei", "drei"]);
        assert_eq!(wrap_words("abcdefgh ij", 3), ["abc", "def", "gh", "ij"]);
        assert_eq!(wrap_words("a\nb", 9), ["a", "b"]);
    }
}
