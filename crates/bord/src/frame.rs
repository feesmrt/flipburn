//! Common start of the frame around the player's program. It is not a module of
//! this crate: `systems.rs` appends the part for one system (`frame/`) and
//! `compile.rs` builds the result to wasm, with the player file pulled in as
//! `mod program`.
//!
//! The boundary to the game: every exported task function takes three `f64`
//! and returns one (`bool` is 0.0 or 1.0), `start` sets things up, and the
//! only import is `bord.send_report` for text. The player module itself is
//! compiled with `forbid(unsafe_code)`.

mod bord {
    #[link(wasm_import_module = "bord")]
    unsafe extern "C" {
        pub fn send_report(kind: u32, pointer_at: *const u8, length: usize);
    }
}

pub fn send_text(kind: u32, text: &str) {
    unsafe { bord::send_report(kind, text.as_ptr(), text.len()) }
}

macro_rules! report {
    ($($t:tt)*) => { $crate::send_text(0, &::std::format!($($t)*)) };
}

#[unsafe(no_mangle)]
pub extern "C" fn start() {
    std::panic::set_hook(Box::new(|info| send_text(1, &info.to_string())));
        // Reserve working memory up front: if it only grows during a call, the game
        // has to rebuild the program afterwards.
    drop(std::hint::black_box(Vec::<u8>::with_capacity(32 * 1024)));
}

#[allow(dead_code)]
fn number_of(truth: bool) -> f64 {
    if truth { 1.0 } else { 0.0 }
}
