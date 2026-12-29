//! Die Tafel „BORDCOMPUTER“ als reiner Text: was darauf steht, umbrochen und
//! in der Schrift so klein, dass alles hineinpasst. Gezeichnet wird in `game`.
//!
//! Die Schrift hat feste Breite ([`CHAR_WIDTH`] je Punkt), darum steht hier schon
//! fest, wo eine Zeile endet.

use crate::{
    Check, Object, Problem, Program, Progress, RunState, System,
    program::{call_text, value},
    source_text::SourceText,
    systems::Kind,
    tasks::{BrakeCheck, CODE_LEAD, Case, Expect},
};
use lang::{Lang, Text, t};
use mission::burn::{self, Burn, End};
use std::{collections::VecDeque, path::Path, sync::Arc};

/// Zeichenbreite je Punkt Schriftgröße (Fira Mono).
pub const CHAR_WIDTH: f64 = 0.6;
/// Zeilenhöhe je Punkt Schriftgröße.
pub const LINE_HEIGHT: f64 = 1.25;
/// Kleiner wird die Schrift nie.
const MIN_FONT: f64 = 9.5;
/// So lange steht „GESCHAFFT“ auf der Tafel, in s.
const BANNER: f64 = 5.0;
const NOTICE: f64 = 6.0;
/// Was beim Start mit den Dateien geschah, will in Ruhe gelesen werden.
const START_NOTICE: f64 = 45.0;
/// Abstand zwischen Abschnitten je Punkt Schriftgröße.
const GAP: f64 = 0.45;
/// So oft wird gekürzt, bevor abgeschnitten wird.
const SHORTEN_LEVELS: u8 = 4;
/// Tempo, ab dem das Triebwerk als gezündet gilt, in m/s.
const IGNITION_GAIN: f64 = 5.0;
/// So weit darf es über das Ziel hinausgehen, in m/s.
const OVERSHOOT_LIMIT: f64 = 2.0;

/// Wofür eine Zeile steht; danach richtet sich die Farbe.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Text,
    Quiet,
    Title,
    Good,
    Caution,
    Problem,
    Code,
    Banner,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub text: String,
    pub tone: Tone,
    /// Anteil der Schriftgröße der Tafel.
    pub size: f64,
    /// Abstand nach oben je Punkt Schriftgröße.
    pub space_above: f64,
}

impl Line {
    /// Höhe bei dieser Schriftgröße der Tafel.
    pub fn height(&self, font_px: f64) -> f64 {
        (LINE_HEIGHT * self.size + self.space_above) * font_px
    }

    /// Breite bei dieser Schriftgröße der Tafel.
    pub fn width(&self, font_px: f64) -> f64 {
        CHAR_WIDTH * self.size * font_px * self.text.chars().count() as f64
    }
}

/// Was gerade gilt.
#[derive(Clone, Copy, Debug, Default)]
pub struct Readout<'a> {
    /// Das gezeigte Kapitel.
    pub system: System,
    /// `None`: Es gibt keinen Bordcomputer, siehe `folder_problem`.
    pub status: Option<&'a RunState>,
    pub folder_problem: Option<&'a str>,
    /// Ein übersetztes Programm ist geladen.
    pub has_program: bool,
    /// Winkel und Drehrate, solange die Ausrichthilfe an ist.
    pub values: Option<(f64, f64)>,
    pub message: Option<&'a str>,
    pub file: &'a str,
    /// Im Terminal steht der Code daneben: Der Fehler kommt dann zuerst, ohne
    /// Codezeile.
    pub terminal: bool,
}

/// Text in der Größe `font_px`, der in die verlangte Fläche passt.
#[derive(Clone, Debug, PartialEq)]
pub struct Sheet {
    pub font_px: f64,
    pub lines: Vec<Line>,
    /// Wie stark gekürzt wurde; 0: alles steht da.
    pub shortened: u8,
}

impl Sheet {
    pub fn height(&self) -> f64 {
        self.lines.iter().map(|z| z.height(self.font_px)).sum()
    }
}

/// Wort und Farbe rechts neben dem Titel.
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

/// Programm und Argumente, die `file` im Texteditor öffnen; `system` wie
/// [`std::env::consts::OS`]. Ohne Shell, der Pfad ist ein Argument.
pub fn open_command<'a>(system: &str, file: &'a Path) -> (&'static str, Vec<&'a std::ffi::OsStr>) {
    let file = file.as_os_str();
    match system {
        "macos" => ("open", vec!["-t".as_ref(), file]),
        "windows" => ("notepad", vec![file]),
        _ => ("xdg-open", vec![file]),
    }
}

/// Fortschritt, aufgedeckte Tipps und Meldungen der Sitzung.
#[derive(Clone, Debug, Default)]
pub struct Session {
    /// Die Flugprüfung der Lageregelung, mit ihrem Fortschritt.
    attitude_check: Check,
    /// Fortschritt der übrigen Systeme.
    progress: Progress,
    tips: [[usize; 3]; System::COUNT],
    /// Die zuletzt geprüften Programme.
    programs: [Option<Arc<Program>>; System::COUNT],
    /// Was die festen Testwerte ergaben.
    findings: [Option<Finding>; System::COUNT],
    /// Die Rechnung stimmt, es fehlt nur noch der Flug.
    awaiting_flight: [bool; System::COUNT],
    brake_check: BrakeCheck,
    /// Der laufende Lauf des Triebwerksprogramms.
    burn: Option<Burn>,
    temperature: f64,
    /// Der letzte beendete Lauf.
    report: Option<Burn>,
    /// Meldungen des Bordcomputers, die noch nicht weggeklickt sind.
    messages: VecDeque<Text>,
    /// Zuletzt geschaffte Aufgabe und Restzeit der Anzeige.
    banner: Option<((System, usize), f64)>,
    /// Je Sprache in der Reihenfolge von [`Lang::ALL`].
    notice: Option<([String; 2], f64)>,
    /// Gerade geschafft, der Kniff dazu steht noch aus.
    newly_solved: Vec<(System, usize)>,
    /// Was der Scanner zuletzt gesehen hat.
    objects: Vec<Object>,
    /// Was die Funktionen des Spielers dazu sagen, soweit geschafft: Name,
    /// Art und Wert.
    answers: Vec<(&'static str, Kind, f64)>,
}

/// Ein Abstand in Mio. km, gerundet, aber nie ganz ohne Stellen.
fn format_distance(x: f64) -> String {
    let factor = match x.abs() {
        ..10.0 => 1e4,
        ..100.0 => 1e2,
        _ => 1e1,
    };
    format!("{:?}", (x * factor).round() / factor)
}

/// Name und Abstand, etwa `Erde 0.04`.
fn object_label(o: &Object) -> String {
    format!("{} {}", o.name, format_distance(o.distance))
}

/// Das gemeldete Objekt: seine Nummer, -1 oder etwas Fremdes.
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

/// Die Abweichung bei einer festen Liste, lesbar.
fn list_mismatch(system: System, case: &Case, objects: &[Object], is: f64) -> Option<String> {
    let f = &system.chapter().functions[case.function];
    let (fits, expected, is) = match case.expected {
        Expect::Object(number) => {
            let expected = number.map_or(-1.0, |n| n as f64);
            (is == expected, object_name(objects, expected), object_name(objects, is))
        }
        Expect::Equals(x) => ((is - x).abs() <= 0.01, value(f.returns, x), value(f.returns, is)),
        Expect::Negative | Expect::Positive => return None,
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

/// Steht in dieser Funktion ein `return` in einer `for` Schleife?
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

/// Eine Abweichung von den festen Testwerten. Der Satz dazu entsteht erst beim
/// Anzeigen, in der dann gewählten Sprache.
#[derive(Clone, Copy)]
struct Finding {
    system: System,
    case: &'static Case,
    is: f64,
    returns_inside_loop: bool,
    /// Die Aufgabe war schon geschafft.
    warning: bool,
}

impl std::fmt::Debug for Finding {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.text())
    }
}

impl Finding {
    fn text(&self) -> String {
        let Self { system, case, is, .. } = *self;
        let mut text = if system == System::Scanner {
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
                Expect::Object(_) => String::new(),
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

/// Die Testliste mit den Namen der gewählten Sprache.
fn objects_of(case: &Case) -> Vec<Object> {
    case.list.iter().map(|&(name, distance)| Object { name: name.get().into(), distance }).collect()
}

/// Die erste Abweichung von den festen Testwerten einer Aufgabe; `Err(None)`,
/// wenn das Programm gestorben ist.
fn check_cases(system: System, number: usize, program: &Program) -> Result<(), Option<Finding>> {
    let chapter = system.chapter();
    for case in chapter.tasks[number].cases {
        let finding = |is, returns_inside_loop| {
            Some(Finding { system, case, is, returns_inside_loop, warning: false })
        };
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
            Expect::Object(_) => continue,
        };
        if !fits {
            return Err(finding(is, false));
        }
    }
    Ok(())
}

/// Zahl mit einer Stelle, deutsch mit Komma.
fn format_decimal(x: f64) -> String {
    let text = format!("{x:.1}");
    t!(text.replace('.', ","), text)
}

/// Wie ein Lauf ausging, mit Zahlen.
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
    /// Die nächste Zündung bekommt das weite Ziel: ab „Nicht überhitzen“.
    pub fn long_goal(&self) -> bool {
        !matches!(self.open_task(System::Engine), Some(0 | 1))
    }

    /// Einmal je Bild: der laufende Lauf, falls es einen gibt.
    pub fn set_burn(&mut self, run: Option<Burn>, temperature: f64) {
        (self.burn, self.temperature) = (run, temperature);
        if let Some(run) = run {
            self.report = None;
            self.on_burn(&run);
        }
    }

    /// Ein Lauf ist zu Ende.
    pub fn burn_ended(&mut self, run: &Burn) {
        let system = System::Engine;
        self.burn = None;
        self.report = Some(*run);
        // Vorher gefragt: Ein Lauf schafft nicht Aufgabe 1 und 3 zugleich.
        let was = self.open_task(system);
        self.on_burn(run);
        if run.end != Some(End::Done) || run.over() > OVERSHOOT_LIMIT {
            return;
        }
        // Nur, wer das weite Ziel hatte.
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
            // Die Fehlersuche danach ist vielleicht schon erledigt.
            self.evaluate(system);
        }
    }

    /// Mit gespeichertem Fortschritt; der Bordcomputer meldet sich zum offenen
    /// Kapitel.
    pub fn with_progress(progress: Progress) -> Self {
        let attitude_check = Check::resume(progress[System::Attitude.number()]);
        let mut session = Self { attitude_check, progress, ..Self::default() };
        let system = session.current();
        if !session.is_done(system) {
            session.messages.push_back(system.chapter().intro);
        }
        session
    }

    pub fn progress(&self) -> Progress {
        let mut progress = self.progress;
        progress[System::Attitude.number()] = self.attitude_check.progress();
        progress
    }

    pub fn is_solved(&self, system: System, number: usize) -> bool {
        self.progress()[system.number()].get(number).copied().unwrap_or(false)
    }

    /// Eine Aufgabe der Lageregelung.
    pub fn attitude_solved(&self, number: usize) -> bool {
        self.attitude_check.is_solved(number)
    }

    /// Die erste offene Aufgabe des Systems.
    pub fn open_task(&self, system: System) -> Option<usize> {
        self.progress()[system.number()].iter().position(|&g| !g)
    }

    pub fn is_done(&self, system: System) -> bool {
        self.open_task(system).is_none()
    }

    /// Alle Kapitel davor sind geschafft.
    pub fn is_unlocked(&self, system: System) -> bool {
        System::ALL.into_iter().take(system.number()).all(|s| self.is_done(s))
    }

    /// Das erste nicht geschaffte Kapitel, am Ende das letzte.
    pub fn current(&self) -> System {
        let final_one = System::ALL[System::COUNT - 1];
        System::ALL.into_iter().find(|&s| !self.is_done(s)).unwrap_or(final_one)
    }

    /// Ein neu geladenes Programm: sofort nachrechnen.
    pub fn load_program(&mut self, program: Arc<Program>) {
        let system = program.system();
        self.programs[system.number()] = Some(program);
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

    /// Der Scanner hat neu gemessen: die Liste für die Tafel und was das
    /// Programm des Spielers daraus macht.
    pub fn set_objects(&mut self, objects: Vec<Object>) {
        self.objects = objects;
        self.update_answers();
    }

    fn update_answers(&mut self) {
        let system = System::Scanner;
        self.answers.clear();
        let Some(program) = &self.programs[system.number()] else { return };
        // Nur Geschafftes: Eine halbfertige Funktion darf nicht stören.
        for (n, f) in system.chapter().functions.iter().enumerate() {
            if !self.is_solved(system, n) || self.objects.is_empty() {
                continue;
            }
            if let Some(x) = program.call_list(n, &self.objects) {
                self.answers.push((f.name, f.returns, x));
            }
        }
    }

    /// Die Aufgaben der Reihe nach, bis eine nicht gelingt. Geschaffte bleiben
    /// geschafft, auch wenn der Code nicht mehr stimmt; das steht dann da.
    fn evaluate(&mut self, system: System) {
        let s = system.number();
        (self.findings[s], self.awaiting_flight[s]) = (None, false);
        let Some(program) = self.programs[s].clone() else { return };
        for (n, task) in system.chapter().tasks.iter().enumerate() {
            // Ohne Testwerte zählt nur der Flug: Ist er geschafft, geht es
            // weiter, sonst wartet alles dahinter.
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

    /// Banner und, am Ende eines Kapitels, die Meldungen.
    fn celebrate(&mut self, system: System, number: usize) {
        self.banner = Some(((system, number), BANNER));
        self.newly_solved.push((system, number));
        if self.is_done(system) {
            // Der Anfang ist dann überholt, auch wenn ihn niemand weggeklickt hat.
            self.messages.retain(|&m| m != system.chapter().intro);
            self.messages.push_back(system.chapter().outro);
            if let Some(&next) = System::ALL.get(system.number() + 1)
                && !self.is_done(next)
            {
                self.messages.push_back(next.chapter().intro);
            }
        }
    }

    /// Wie [`Check::feed`].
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
        // Die Fehlersuche danach ist vielleicht schon erledigt.
        if newly {
            self.evaluate(System::Attitude);
        }
    }

    /// Ein Messwert zur Handsteuerung: Flugzeit in s, Drehrate in °/s, ob H an
    /// ist und ob eine Drehtaste gehalten wird.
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

    pub fn new_attempt(&mut self) {
        self.attitude_check.new_attempt();
        self.brake_check = BrakeCheck::default();
        (self.burn, self.report) = (None, None);
    }

    /// Deckt den nächsten Tipp der offenen Aufgabe auf.
    pub fn reveal_tip(&mut self, system: System) {
        if let Some(open_task) = self.open_task(system) {
            let tips = &mut self.tips[system.number()][open_task];
            *tips = (*tips + 1).min(system.chapter().tasks[open_task].tips.len());
        }
    }

    /// Nummer des nächsten Tipps, ab 1, falls es noch einen gibt.
    pub fn next_tip(&self, system: System) -> Option<usize> {
        let (open_task, shown_task) = self.tip_state(system)?;
        (shown_task < system.chapter().tasks[open_task].tips.len()).then(|| shown_task + 1)
    }

    /// Seit dem letzten Aufruf Geschafftes, der Reihe nach.
    pub fn take_solved(&mut self) -> Vec<(System, usize)> {
        std::mem::take(&mut self.newly_solved)
    }

    /// Offene Aufgabe und wie viele ihrer Tipps aufgedeckt sind.
    pub fn tip_state(&self, system: System) -> Option<(usize, usize)> {
        self.open_task(system).map(|n| (n, self.tips[system.number()][n]))
    }

    /// Die älteste Meldung des Bordcomputers, die noch dasteht.
    pub fn message(&self) -> Option<&'static str> {
        self.messages.front().map(|m| m.get())
    }

    /// Weggeklickt.
    pub fn dismiss_message(&mut self) {
        self.messages.pop_front();
    }

    pub fn notice(&mut self, text: String) {
        self.notice = Some(([text.clone(), text], NOTICE));
    }

    /// Wie [`Session::notice`], folgt aber dem Umschalten der Sprache.
    pub fn notice_localized(&mut self, text: impl Fn() -> String) {
        self.notice = Some((Lang::ALL.map(|l| lang::with(l, &text)), NOTICE));
    }

    pub fn start_notice(&mut self, text: String) {
        self.notice = Some(([text.clone(), text], START_NOTICE));
    }

    /// Ein Bild später.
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

    /// Alles unter der Titelzeile für eine Fläche von `width` × `max_height` bei
    /// der Wunschgröße `font_px`. `scale` ist die des übrigen HUD.
    pub fn sheet(
        &self,
        a: &Readout,
        width: f64,
        max_height: f64,
        font_px: f64,
        scale: f64,
    ) -> Sheet {
        // Lieber etwas kürzen als zu klein schreiben.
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
        // Winzige Fenster: unten abschneiden.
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
        // Im Terminal ganz oben: Unten läge ein Hinweis außerhalb des Bildes.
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
        match open_task {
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

    /// Messwerte bzw. Ergebnis der Testwerte, `report!` und ob überhaupt
    /// jemand antwortet.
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
        if let Some(findings) = &self.findings[s] {
            out.paragraph(&findings.text(), Tone::Caution, 1.0);
        } else if self.awaiting_flight[s] {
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
            // Wird es eng, gehen die Tipps vor.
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

    /// Die Sensoren der Lageregelung, wie das Programm sie sieht.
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
                // Bei der Fehlersuche auch, was hineingeht.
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
    /// Die Werte während des Brennens, danach wie es ausging.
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

/// Der letzte Tipp ist (fast) Code und steht auch so da.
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

struct Page {
    lines: Vec<Line>,
    /// Zeichen je Zeile in voller Größe.
    columns: usize,
}

impl Page {
    fn width(&self, size: f64) -> usize {
        (self.columns as f64 / size) as usize
    }

    fn push_line(&mut self, text: String, tone: Tone, size: f64) {
        self.lines.push(Line { text, tone, size, space_above: 0.0 });
    }

    /// Die nächste Zeile beginnt mit Abstand.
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

    /// Höchstens `lines` Zeilen, der Rest wird zu „...“.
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

    /// Stücke nebeneinander, solange sie in eine Zeile passen.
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

    /// Code behält seine Einrückung; etwas zu lange Zeilen werden kleiner.
    fn code(&mut self, line: &str) {
        let line = line.replace('\t', "    ");
        let chars = line.chars().count().max(1);
        let size = (self.columns as f64 / chars as f64).clamp(0.85, 1.0);
        for piece in wrap_code(&line, self.width(size)) {
            self.push_line(piece, Tone::Code, size);
        }
    }

    /// Ein Pfad bricht an beliebiger Stelle; vom zu langen bleibt das Ende.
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

/// Eine Codezeile in Stücke von höchstens `width` Zeichen, mit Einrückung.
pub(crate) fn wrap_code(line: &str, width: usize) -> Vec<String> {
    let width = width.max(1);
    let chars: Vec<char> = line.chars().collect();
    let mut rest = &chars[..];
    let mut out = Vec::new();
    loop {
        // Möglichst an einem Leerzeichen trennen.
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

/// Umbruch an Leerzeichen; längere Wörter werden geteilt.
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
