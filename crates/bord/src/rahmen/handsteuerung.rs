
#[path = "handsteuerung.rs"]
#[forbid(unsafe_code)]
mod programm;

#[unsafe(export_name = "drehen")]
pub extern "C" fn e_drehen(links: f64, rechts: f64, _: f64) -> f64 {
    let f: fn(bool, bool) -> f64 = programm::drehen;
    f(links != 0.0, rechts != 0.0)
}

#[unsafe(export_name = "halten")]
pub extern "C" fn e_halten(drehrate: f64, _: f64, _: f64) -> f64 {
    let f: fn(f64) -> f64 = programm::halten;
    f(drehrate)
}

#[unsafe(export_name = "schubhebel")]
pub extern "C" fn e_schubhebel(hebel: f64, _: f64, _: f64) -> f64 {
    let f: fn(f64) -> f64 = programm::schubhebel;
    f(hebel)
}
