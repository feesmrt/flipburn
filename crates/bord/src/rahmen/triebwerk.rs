/// Was das Triebwerk meldet.
pub struct Triebwerk {
    /// Seit der Zündung gewonnenes Tempo in m/s.
    pub tempo: f64,
    /// So viel soll es werden, in m/s.
    pub ziel: f64,
    /// Temperatur des Triebwerks in °C.
    pub temperatur: f64,
}

#[path = "triebwerk.rs"]
#[forbid(unsafe_code)]
mod programm;

#[unsafe(export_name = "schub")]
pub extern "C" fn e_schub(tempo: f64, ziel: f64, temperatur: f64) -> f64 {
    let f: fn(&Triebwerk) -> f64 = programm::schub;
    f(&Triebwerk { tempo, ziel, temperatur })
}
