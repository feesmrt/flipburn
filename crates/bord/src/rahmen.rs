//! Gemeinsamer Anfang des Rahmens um das Programm des Spielers. Gehört nicht zu
//! dieser Crate: `uebersetzen.rs` hängt den Teil des Systems (`rahmen/`) an und
//! übersetzt beides mit der Spielerdatei nach wasm. Jede exportierte Funktion
//! nimmt drei `f64` und liefert eines; `bool` ist 0.0 oder 1.0.

mod bord {
    #[link(wasm_import_module = "bord")]
    unsafe extern "C" {
        pub fn melden(art: u32, zeiger: *const u8, laenge: usize);
    }
}

pub fn sende(art: u32, text: &str) {
    unsafe { bord::melden(art, text.as_ptr(), text.len()) }
}

macro_rules! melde {
    ($($t:tt)*) => { $crate::sende(0, &::std::format!($($t)*)) };
}

#[unsafe(no_mangle)]
pub extern "C" fn start() {
    std::panic::set_hook(Box::new(|info| sende(1, &info.to_string())));
    // Arbeitsspeicher vorab holen: Wächst er erst in einem Aufruf, muss das
    // Spiel das Programm danach neu aufbauen.
    drop(std::hint::black_box(Vec::<u8>::with_capacity(32 * 1024)));
}

#[allow(dead_code)]
fn zahl(wahr: bool) -> f64 {
    if wahr { 1.0 } else { 0.0 }
}
