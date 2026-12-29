//! Gemeinsamer Anfang des Rahmens um das Programm des Spielers. Gehört nicht zu
//! dieser Crate: `compile.rs` hängt den Teil des Systems (`frame/`) an und
//! übersetzt beides mit der Spielerdatei nach wasm. Jede exportierte Funktion
//! nimmt drei `f64` und liefert eines; `bool` ist 0.0 oder 1.0.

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
    // Arbeitsspeicher vorab holen: Wächst er erst in einem Aufruf, muss das
    // Spiel das Programm danach neu aufbauen.
    drop(std::hint::black_box(Vec::<u8>::with_capacity(32 * 1024)));
}

#[allow(dead_code)]
fn number_of(truth: bool) -> f64 {
    if truth { 1.0 } else { 0.0 }
}
