//! Rahmen um das Programm des Spielers. Gehört nicht zu dieser Crate:
//! `uebersetzen.rs` übersetzt ihn zusammen mit der Spielerdatei nach wasm.

/// Was die Sensoren melden.
pub struct Sensoren {
    /// Winkel zum Ziel in Grad, das Vorzeichen nennt die Drehrichtung.
    pub winkel: f64,
    /// Drehrate in Grad je Sekunde.
    pub drehrate: f64,
}

/// Drehbeschleunigung bei Rückgabe 1.0, in Grad je Sekunde².
pub const VOLLE_KRAFT: f64 = 2.0;
/// Schneller dreht sich das Schiff nicht, in Grad je Sekunde.
pub const HOECHSTRATE: f64 = 10.0;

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

#[path = "lageregelung.rs"]
#[forbid(unsafe_code)]
mod programm;

#[unsafe(no_mangle)]
pub extern "C" fn start() {
    std::panic::set_hook(Box::new(|info| sende(1, &info.to_string())));
    // Arbeitsspeicher vorab holen: Wächst er erst in einem Aufruf, muss das
    // Spiel das Programm danach neu aufbauen.
    drop(std::hint::black_box(Vec::<u8>::with_capacity(32 * 1024)));
}

#[unsafe(no_mangle)]
pub extern "C" fn schritt(winkel: f64, drehrate: f64) -> f64 {
    let ausrichten: fn(&Sensoren) -> f64 = programm::ausrichten;
    ausrichten(&Sensoren { winkel, drehrate })
}
