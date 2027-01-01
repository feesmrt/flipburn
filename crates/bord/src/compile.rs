//! Building the player file to wasm with `rustc`, in a temporary folder of its
//! own and without Cargo.
//!
//! The folder gets the frame of the system as `frame.rs` (the crate root) and
//! the player file under its own name, which the frame includes as a module.
//! `rustc` writes a `cdylib` for `wasm32-unknown-unknown` with JSON
//! diagnostics. No crates besides the standard library are available to the
//! player. The sandbox limits apply to running the program ([`crate::Program`]),
//! not to compiling it; compiling is only bounded by a time limit of 30 s.

use crate::{Problem, System, problem, program::Fault};
use lang::t;
use std::{
    fs, io,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::atomic::{AtomicU64, Ordering},
    thread,
    time::{Duration, Instant},
};

pub(crate) const TARGET: &str = "wasm32-unknown-unknown";
/// `rustc` may not take longer than this.
const TIMEOUT: Duration = Duration::from_secs(30);

/// What is missing for compiling.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Missing {
    /// The Rust compiler itself.
    Rustc,
    /// The standard library for wasm.
    Target,
}

/// Why compiling gave no module.
#[derive(Clone, Debug, PartialEq)]
pub enum Abort {
    /// A tool is missing; carries the shell command that installs it.
    MissingTool(Missing, String),
    /// The source could not be compiled, explained for the player.
    Problem(Box<Problem>),
}

/// A failure in raw form. It is only explained in [`Failure::explain`], so the
/// explanation can be generated again after a change of language.
#[derive(Clone, Debug)]
pub(crate) enum Failure {
    MissingTool(Missing, String),
    /// The JSON output of `rustc`.
    Diagnostics {
        stderr: String,
        source: String,
        system: System,
    },
    /// Compiled, but the module cannot be loaded.
    Load(Box<Fault>),
    /// Not the player's fault: the reason.
    Internal(String),
    /// `rustc` exceeded the time limit and was killed.
    TooSlow,
}

impl Failure {
    /// Explains in the language of the calling thread.
    pub(crate) fn explain(&self) -> Abort {
        match self {
            Self::MissingTool(what, command) => Abort::MissingTool(*what, command.clone()),
            Self::Diagnostics { stderr, source, system } => {
                problem::from_rustc(stderr, source, *system)
            }
            Self::Load(fault) => Abort::Problem(Box::new(fault.explain())),
            Self::Internal(reason) => internal_error(reason),
            Self::TooSlow => {
                internal_error(t!("rustc braucht länger als 30 s", "rustc takes longer than 30 s"))
            }
        }
    }
}

/// `rustc` from `RUSTC`, from the search path or from the folder of rustup.
pub(crate) fn find_rustc() -> PathBuf {
    if let Some(path) = std::env::var_os("RUSTC") {
        return path.into();
    }
    let name = format!("rustc{}", std::env::consts::EXE_SUFFIX);
    let in_path = std::env::var_os("PATH")
        .is_some_and(|p| std::env::split_paths(&p).any(|d| d.join(&name).is_file()));
    if !in_path {
        let cargo = std::env::var_os("CARGO_HOME").map(PathBuf::from).or_else(|| {
            let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE"))?;
            Some(PathBuf::from(home).join(".cargo"))
        });
        if let Some(rustc) = cargo.map(|c| c.join("bin").join(&name)).filter(|r| r.is_file()) {
            return rustc;
        }
    }
    name.into()
}

/// Compiles the source of an `attitude.rs` to wasm.
///
/// Blocks until `rustc` has finished.
pub fn compile(source: &str) -> Result<Vec<u8>, Abort> {
    compile_for(System::Attitude, source)
}

/// Compiles the source of a system's file to wasm; see [`compile`].
pub fn compile_for(system: System, source: &str) -> Result<Vec<u8>, Abort> {
    compile_with(&find_rustc(), TARGET, system, source).map_err(|f| f.explain())
}

pub(crate) fn compile_with(
    rustc: &Path,
    target: &str,
    system: System,
    source: &str,
) -> Result<Vec<u8>, Failure> {
    let folder = Folder::new().map_err(internal)?;
    build(rustc, target, system, &normalize(source), &folder.0)
}

/// Without BOM and with Unix line endings.
pub(crate) fn normalize(source: &str) -> String {
    source.trim_start_matches('\u{feff}').replace("\r\n", "\n")
}

fn build(
    rustc: &Path,
    target: &str,
    system: System,
    source: &str,
    folder: &Path,
) -> Result<Vec<u8>, Failure> {
    let files = [(system.chapter().file, source)];
    run_rustc(rustc, target, system.chapter().frame, &files, folder).map_err(|f| match f {
        Rejected::Diagnostics(stderr) => {
            Failure::Diagnostics { stderr, source: source.into(), system }
        }
        Rejected::Failure(failure) => *failure,
    })
}

/// Why `rustc` gave no module.
pub(crate) enum Rejected {
    /// The JSON output with the errors.
    Diagnostics(String),
    /// Anything else.
    Failure(Box<Failure>),
}

impl From<Failure> for Rejected {
    fn from(failure: Failure) -> Self {
        Self::Failure(Box::new(failure))
    }
}

/// Compiles `frame` as the crate root with the player's `files` beside it.
pub(crate) fn compile_files(frame: &str, files: &[(&str, &str)]) -> Result<Vec<u8>, Rejected> {
    let folder = Folder::new().map_err(internal)?;
    run_rustc(&find_rustc(), TARGET, frame, files, &folder.0)
}

fn run_rustc(
    rustc: &Path,
    target: &str,
    frame: &str,
    files: &[(&str, &str)],
    folder: &Path,
) -> Result<Vec<u8>, Rejected> {
    let diagnostics = folder.join("meldungen.json");
    let write_files = || -> io::Result<fs::File> {
        fs::write(folder.join("frame.rs"), frame)?;
        for (name, source) in files {
            fs::write(folder.join(name), source)?;
        }
        fs::File::create(&diagnostics)
    };
    let stderr = write_files().map_err(internal)?;
    let mut command = Command::new(rustc);
    command
        .current_dir(folder)
        .args(["--edition", "2024", "--crate-type", "cdylib", "--crate-name", "board_program"])
        .args(["--target", target, "--error-format=json", "-A", "warnings"])
        .args(["-C", "opt-level=3", "-C", "panic=abort", "-C", "strip=symbols"])
        // Small stack (64 KiB): the memory is restored after every call.
        .args(["-C", "link-arg=-zstack-size=65536"])
        .args(["frame.rs", "-o", "program.wasm"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(stderr);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    let mut child = command.spawn().map_err(|e| {
        if e.kind() == io::ErrorKind::NotFound {
            Failure::MissingTool(Missing::Rustc, install_command().into())
        } else {
            internal(e)
        }
    })?;
    let started = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait().map_err(internal)? {
            break status;
        }
        if started.elapsed() > TIMEOUT {
            let _ = child.kill();
            let _ = child.wait();
            return Err(Failure::TooSlow.into());
        }
        thread::sleep(Duration::from_millis(10));
    };
    if status.success() {
        return Ok(fs::read(folder.join("program.wasm")).map_err(internal)?);
    }
    let text = fs::read(&diagnostics).map_err(internal)?;
    Err(Rejected::Diagnostics(String::from_utf8_lossy(&text).into_owned()))
}

fn install_command() -> &'static str {
    if cfg!(windows) {
        "winget install Rustlang.Rustup"
    } else {
        "curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh"
    }
}

fn internal(error: io::Error) -> Failure {
    Failure::Internal(error.to_string())
}

fn internal_error(reason: &str) -> Abort {
    Abort::Problem(Box::new(Problem {
        title: t!("Übersetzen nicht möglich", "Cannot build your program").into(),
        line: None,
        source: None,
        explanation: t!(
            "Das liegt nicht an deinem Programm. Das Spiel konnte den Compiler nicht ausführen.",
            "This is not your program's fault. The game could not run the compiler."
        )
        .into(),
        original: reason.to_string(),
        topic: None,
    }))
}

/// Temporary folder that deletes itself.
struct Folder(PathBuf);

impl Folder {
    fn new() -> io::Result<Self> {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let timestamp = std::time::UNIX_EPOCH.elapsed().map_or(0, |d| d.as_nanos());
        let number = COUNTER.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir()
            .join(format!("flipburn-bord-{}-{number}-{timestamp}", std::process::id()));
        fs::create_dir(&path)?;
        Ok(Self(path))
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_tools_name_the_command() {
        let system = System::Attitude;
        let none =
            compile_with(Path::new("gibt-es-nicht-rustc"), TARGET, system, crate::TEMPLATE.get());
        assert!(matches!(none, Err(Failure::MissingTool(Missing::Rustc, _))), "{none:?}");
        // A target that is known but not installed here.
        let target = "wasm32-wasip1-threads";
        let none = compile_with(&find_rustc(), target, system, crate::TEMPLATE.get());
        let Err(Abort::MissingTool(Missing::Target, command)) = none.map_err(|f| f.explain())
        else {
            panic!("not a MissingTool")
        };
        assert_eq!(command, "rustup target add wasm32-unknown-unknown");
    }
}
