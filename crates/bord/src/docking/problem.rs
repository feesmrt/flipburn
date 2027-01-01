//! Errors of the docking program, explained: the compiler's (several files) and those at run
//! time.

use crate::{Abort, Problem, System, Topic, problem};
use lang::t;
use wasmi::TrapCode;

/// A problem and the file its line is in, where it has one.
pub(crate) type Placed = (Problem, Option<String>);

/// `file:line` from `panicked at docking.rs:5:9:`.
fn panic_place(panic_text: &str, files: &[(String, String)]) -> Option<(String, u32)> {
    let head = panic_text.split_once("panicked at ")?.1.lines().next()?;
    let mut parts = head.split(':');
    let file = parts.next()?;
    let line = parts.next()?.parse().ok()?;
    let name = files.iter().find(|f| file.ends_with(&f.0))?.0.clone();
    Some((name, line))
}

fn source<'a>(files: &'a [(String, String)], name: &str) -> &'a str {
    files.iter().find(|f| f.0 == name).map_or("", |f| f.1.as_str())
}

fn plain(title: &str, explanation: impl Into<String>, original: impl Into<String>) -> Problem {
    Problem::new(title, None, "", explanation, original)
}

/// A program that has stopped: a panic with its line, or a limit of the board computer.
pub(crate) fn stopped(
    code: Option<TrapCode>,
    files: &[(String, String)],
    error: &str,
    panic_text: &str,
) -> Placed {
    if !panic_text.is_empty() {
        let message = panic_text.split_once('\n').map_or(panic_text, |(_, m)| m);
        let explanation = t!(
            format!("Dein Programm hat sich selbst angehalten: {message}"),
            format!("Your program stopped itself: {message}")
        );
        let title = t!("Programm abgebrochen (panic)", "Program stopped (panic)");
        return match panic_place(panic_text, files) {
            Some((file, line)) => {
                let text = source(files, &file);
                let out = Problem::new(title, Some(line), text, explanation, panic_text);
                (out, Some(file))
            }
            None => (plain(title, explanation, panic_text), None),
        };
    }
    let problem = match code {
        Some(TrapCode::OutOfFuel) => plain(
            t!("Programm läuft zu lange", "Program runs too long"),
            super::machine::too_long(),
            error,
        ),
        Some(TrapCode::StackOverflow | TrapCode::MemoryOutOfBounds) => plain(
            t!("Zu tief verschachtelt", "Nested too deeply"),
            t!(
                "Meist ruft sich eine Funktion immer wieder selbst auf, oder eine Liste auf dem \
                 Stapel ist viel zu groß.",
                "Usually a function keeps calling itself, or a list on the stack is far too big."
            ),
            error,
        ),
        Some(TrapCode::GrowthOperationLimited) => plain(
            t!("Zu viel Speicher", "Too much memory"),
            t!(
                "Dein Programm will mehr Speicher, als der Bordcomputer hat (2 MiB).",
                "Your program wants more memory than the board computer has (2 MiB)."
            ),
            error,
        ),
        _ => plain(
            t!("Programm abgestürzt", "Program crashed"),
            t!(
                "Dein Programm ist unerwartet stehen geblieben.",
                "Your program stopped unexpectedly."
            ),
            error,
        ),
    };
    (problem, None)
}

/// A turn, push or thrust that is not a number.
pub(crate) fn not_finite() -> Placed {
    let problem = plain(
        t!("Keine gültige Zahl", "Not a valid number"),
        t!(
            "In deiner Order steht eine Zahl, die keine ist. Das passiert zum Beispiel, wenn man \
             durch 0.0 teilt.",
            "There is a number in your order that is none. This happens, for example, when you \
             divide by 0.0."
        ),
        "NaN",
    );
    (problem, None)
}

/// The compiler's first error in one of the player's files.
pub(crate) fn from_rustc(stderr: &str, files: &[(String, String)]) -> (Abort, Option<String>) {
    let Some((name, code, label, message)) = problem::first_error(stderr) else {
        // A frame error: a signature that does not fit.
        let abort = match problem::from_rustc(stderr, "", System::Tractor) {
            Abort::Problem(mut p) => {
                if stderr.contains("frame.rs") && !stderr.contains("E0463") {
                    p.title = t!(
                        "DockingPilot sieht anders aus als erwartet",
                        "DockingPilot looks different than expected"
                    )
                    .into();
                    p.explanation = t!(
                        "Das Schiff sucht pub struct DockingPilot mit pub fn new() -> Self und \
                         pub fn step(&mut self, ship: &Ship) -> Order.",
                        "The ship looks for pub struct DockingPilot with pub fn new() -> Self and \
                         pub fn step(&mut self, ship: &Ship) -> Order."
                    )
                    .into();
                    p.topic = Some(Topic::Method);
                }
                Abort::Problem(p)
            }
            other => other,
        };
        return (abort, None);
    };
    let text = source(files, &name);
    let Abort::Problem(mut out) = problem::from_rustc_of(stderr, text, &name, System::Tractor)
    else {
        return (problem::from_rustc(stderr, text, System::Tractor), None);
    };
    // What a state machine usually runs into.
    let own = match code.as_str() {
        "E0004" => Some((
            t!("Ein Fall fehlt", "A case is missing"),
            t!(
                "match muss jeden Zustand nennen: für jeden Fall deines enum eine Zeile, oder \
                 am Ende _ => Order::Nothing.",
                "match has to name every state: one line for each case of your enum, or \
                 _ => Order::Nothing at the end."
            ),
            Topic::Match,
        )),
        "E0308" if message.contains("mismatched") && label.contains("found `()`") => Some((
            t!("Jeder Weg braucht eine Order", "Every path needs an Order"),
            t!(
                "step muss immer eine Order liefern. Jeder Zweig von match und if endet mit einer \
                 Order, ohne Semikolon; Order::Nothing geht immer.",
                "step must always give an Order. Every branch of match and if ends with one, \
                 without a semicolon; Order::Nothing always works."
            ),
            Topic::ReturnValue,
        )),
        "E0369" => Some((
            t!("Vergleichen geht nicht", "Comparing does not work"),
            t!(
                "Ein eigenes enum kann man erst mit == vergleichen, wenn #[derive(PartialEq)] \
                 darüber steht. Meist ist match schöner.",
                "An enum of your own can only be compared with == once #[derive(PartialEq)] is \
                 above it. Usually match is nicer."
            ),
            Topic::Enum,
        )),
        "E0507" => Some((
            t!("Nicht wegnehmen", "Cannot move out"),
            t!(
                "self.task gehört dem Programm. Schreibe match self.task { ... } direkt oder \
                 setze #[derive(Clone, Copy)] über dein enum.",
                "self.task belongs to the program. Write match self.task { ... } directly or put \
                 #[derive(Clone, Copy)] above your enum."
            ),
            Topic::Enum,
        )),
        "E0594" | "E0596" => Some((
            t!("Nur geliehen", "Only borrowed"),
            t!(
                "Ändern darfst du nur, was &mut ist: self im step ja, ship nicht. Merk dir Werte \
                 in self.",
                "You can only change what is &mut: self in step yes, ship no. Keep values in self."
            ),
            Topic::MutBorrow,
        )),
        _ => None,
    };
    if let Some((title, explanation, topic)) = own {
        out.title = title.into();
        out.explanation = explanation.into();
        out.topic = Some(topic);
    }
    (Abort::Problem(out), Some(name))
}
