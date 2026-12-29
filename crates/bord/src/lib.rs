//! Bordsysteme, die der Spieler selbst in Rust schreibt: übersetzen mit
//! `rustc` nach WebAssembly, ausführen mit `wasmi`, ohne Bevy.

use lang::Text;

mod board;
mod colors;
mod compile;
mod computer;
mod conversation;
mod editor;
mod file;
mod lexicon;
mod migration;
mod names;
mod problem;
mod program;
mod progress;
mod rules;
pub mod saves;
mod source_text;
mod systems;
mod tasks;
mod tricks;

pub use board::{LINE_HEIGHT, Line, Readout, Session, Sheet, Tone, open_command, status_word};
pub use colors::{Shade, colors};
pub use compile::{Abort, Missing, compile, compile_for};
pub use computer::{BoardComputer, RunState};
pub use conversation::{
    Answer, ChatLine, Context, Conversation, HISTORY, INPUT, Paragraph, Role, answer,
};
pub use editor::{Editor, Extent, MAX_CHARS, Motion, Row, sanitize};
pub use file::{Document, Jump};
pub use lexicon::{LexiconEntry, Phrases, Topic};
pub use migration::migrate;
pub use mission::scan::Object;
pub use problem::Problem;
pub use program::{MAX_OBJECTS, Program};
pub use progress::{PROGRESS_FILE, Progress, load_progress, save_progress, start_over};
pub use systems::{Chapter, System};
pub use tasks::{ATTITUDE, Check, Task};
pub use tricks::{Trick, trick};

/// Inhalt einer neuen `attitude.rs`.
pub const TEMPLATE: Text = systems::template!("attitude.rs");
/// Name der Datei, die der Spieler bearbeitet.
pub const FILE: &str = "attitude.rs";
/// Höhe der Tafel außerhalb des Texts (Rand, Titelzeile, Knöpfe) in
/// Entwurfspunkten.
pub const MARGIN: f64 = 66.0;
