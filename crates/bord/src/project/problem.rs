//! Errors of the programs of the projects, explained: the compiler's (several files) and those
//! at run time.

use crate::{Abort, Problem, System, Topic, problem, project::Kind};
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
    kind: &'static Kind,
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
            kind.too_long.to_string(),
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
pub(crate) fn not_finite(kind: &'static Kind) -> Placed {
    let _ = kind;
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

/// All calls of a trial together took too much computing.
pub(crate) fn too_much_work(kind: &'static Kind) -> Placed {
    let idle = kind.idle;
    let problem = plain(
        t!("Zu viel zu rechnen", "Too much computing"),
        t!(
            format!(
                "Jeder einzelne Aufruf wird fertig, aber alle zusammen rechnen in der Probe \
                 zu viel. Rechne nur, was sich ändert, und sonst {idle}."
            ),
            format!(
                "Every single call finishes, but all of them together compute too much in the \
                 trial. Compute only what changes, otherwise {idle}."
            )
        ),
        "fuel",
    );
    (problem, None)
}

/// The compiler's first error in one of the player's files.
pub(crate) fn from_rustc(
    kind: &'static Kind,
    stderr: &str,
    files: &[(String, String)],
) -> (Abort, Option<String>) {
    let Some((name, code, label, message)) = problem::first_error(stderr) else {
        // A frame error: a signature that does not fit.
        let abort = match problem::from_rustc(stderr, "", System::Tractor) {
            Abort::Problem(mut p) => {
                if stderr.contains("frame.rs") && !stderr.contains("E0463") {
                    let name = kind.struct_name;
                    p.title = t!(
                        format!("{name} sieht anders aus als erwartet"),
                        format!("{name} looks different than expected")
                    );
                    p.explanation = t!(
                        format!(
                            "Das Schiff sucht pub struct {name} mit pub fn new() -> Self und \
                             pub fn step(&mut self, ship: &Ship) -> Order."
                        ),
                        format!(
                            "The ship looks for pub struct {name} with pub fn new() -> Self and \
                             pub fn step(&mut self, ship: &Ship) -> Order."
                        )
                    );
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
                format!(
                    "match muss jeden Zustand nennen: für jeden Fall deines enum eine Zeile, \
                     oder am Ende _ => {}.",
                    kind.idle
                ),
                format!(
                    "match has to name every state: one line for each case of your enum, or \
                     _ => {} at the end.",
                    kind.idle
                )
            ),
            Topic::Match,
        )),
        "E0308" if message.contains("mismatched") && label.contains("found `()`") => Some((
            t!("Jeder Weg braucht eine Order", "Every path needs an Order"),
            t!(
                format!(
                    "step muss immer eine Order liefern. Jeder Zweig von match und if endet mit \
                     einer Order, ohne Semikolon; {} geht immer.",
                    kind.idle
                ),
                format!(
                    "step must always give an Order. Every branch of match and if ends with \
                     one, without a semicolon; {} always works.",
                    kind.idle
                )
            ),
            Topic::ReturnValue,
        )),
        "E0369" => Some((
            t!("Vergleichen geht nicht", "Comparing does not work"),
            String::from(t!(
                "Ein eigenes enum kann man erst mit == vergleichen, wenn #[derive(PartialEq)] \
                 darüber steht. Meist ist match schöner.",
                "An enum of your own can only be compared with == once #[derive(PartialEq)] is \
                 above it. Usually match is nicer."
            )),
            Topic::Enum,
        )),
        "E0507" => Some((
            t!("Nicht wegnehmen", "Cannot move out"),
            String::from(t!(
                "self.task gehört dem Programm. Schreibe match self.task { ... } direkt oder \
                 setze #[derive(Clone, Copy)] über dein enum.",
                "self.task belongs to the program. Write match self.task { ... } directly or put \
                 #[derive(Clone, Copy)] above your enum."
            )),
            Topic::Enum,
        )),
        "E0594" | "E0596" => Some((
            t!("Nur geliehen", "Only borrowed"),
            String::from(t!(
                "Ändern darfst du nur, was &mut ist: self im step ja, ship nicht. Merk dir Werte \
                 in self.",
                "You can only change what is &mut: self in step yes, ship no. Keep values in self."
            )),
            Topic::MutBorrow,
        )),
        _ => None,
    };
    if let Some((title, explanation, topic)) = own {
        out.title = title.into();
        out.explanation = explanation;
        out.topic = Some(topic);
    }
    (Abort::Problem(out), Some(name))
}
