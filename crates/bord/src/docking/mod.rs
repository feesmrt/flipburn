//! The player's own docking program: compiled like the chapters, but with a state that it keeps
//! from call to call. The rules of its flight are in [`mission::docking::program`].
//!
//! Later programs (the trade captain, an own autopilot) grow the interface in `api.rs`: new cases
//! of `Order`, new values of `Ship`.

mod machine;
mod problem;
pub mod project;
pub mod texts;

pub use machine::{MEMORY, Machine};
pub use project::{FOLDER, MAIN, MAX_FILES, Project, State, TEMPLATE, file_name, reason};
