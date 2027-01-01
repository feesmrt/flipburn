//! The board computer of the learning mode: board systems that the player writes
//! in Rust, built with `rustc` to WebAssembly and run in `wasmi`, without Bevy.
//! The `game` crate only forwards input and draws what this crate describes.
//!
//! The way from a task to a running program:
//!
//! 1. A [`System`] is one chapter. Its [`Chapter`] names the player file, the
//!    template the file starts from, the functions the ship calls, three
//!    [`Task`]s and a frame (`src/frame/`).
//! 2. [`BoardComputer`] watches the player file, or [`Document`] saves it from
//!    the built-in terminal.
//! 3. [`compile_for`] puts frame and player file into a temporary folder and
//!    runs `rustc`; compiler errors become a [`Problem`] for beginners.
//! 4. [`Program::load`] instantiates the module in the sandbox. The limits
//!    (fuel, memory, stack, output length) are described on [`Program`].
//! 5. [`Session`] checks the program against the fixed test values of the tasks,
//!    watches the flight for the tasks that need one, and builds the board text
//!    ([`Sheet`]).
//!
//! Around that: the [`Editor`] of the terminal, the question and answer
//! [`Conversation`] with a fixed [`Topic`] lexicon (no language model), save
//! games ([`saves`]) and the conversion of files with the former German names
//! ([`migrate`]). Flight physics is not part of the crate: programs plug into
//! `sim` and `mission` through their traits.
//!
//! All player-facing text exists in German and English (`lang`).
#![warn(missing_docs)]

use lang::Text;

pub mod autopilot;
mod board;
pub mod captain;
mod colors;
mod compile;
mod computer;
mod conversation;
pub mod docking;
mod editor;
mod file;
mod lexicon;
mod migration;
pub mod models;
mod names;
mod problem;
mod program;
mod progress;
pub mod project;
mod reminder;
mod rules;
pub mod saves;
mod solar;
mod source_text;
mod systems;
mod tasks;
mod tricks;

pub use board::{
    CHAR_WIDTH, LINE_HEIGHT, Line, Readout, Session, Sheet, Tone, open_command, status_word,
};
pub use colors::{Shade, colors};
pub use compile::{Abort, Missing, compile, compile_for};
pub use computer::{BoardComputer, RunState};
pub use conversation::{
    Answer, ChatLine, Context, Conversation, HISTORY, INPUT, PROJECT_TOPICS, Paragraph, Role,
    answer,
};
pub use editor::{Editor, Extent, MAX_CHARS, Motion, Row, sanitize};
pub use file::{Document, Jump};
pub use lexicon::{LexiconEntry, Phrases, Topic};
pub use migration::migrate;
pub use mission::scan::Object;
pub use problem::Problem;
pub use program::{MAX_OBJECTS, Program};
pub use progress::{PROGRESS_FILE, Progress, load_progress, save_progress, start_over};
pub use reminder::{Reminder, SHOWN_FOR};
pub use systems::{Chapter, System};
pub use tasks::{ATTITUDE, Check, Task};
pub use tricks::{Trick, trick};

/// Content of a new `attitude.rs`.
pub const TEMPLATE: Text = systems::template!("attitude.rs");
/// Name of the file the player edits for attitude control, the first system
/// that existed; the other systems name theirs in [`Chapter::file`].
pub const FILE: &str = "attitude.rs";
/// Height of the board outside its text (border, title line, buttons), in
/// design points.
pub const MARGIN: f64 = 66.0;
