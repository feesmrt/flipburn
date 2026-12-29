
#[path = "notstrom.rs"]
#[forbid(unsafe_code)]
mod programm;

#[unsafe(export_name = "hauptschalter")]
pub extern "C" fn e_hauptschalter(_: f64, _: f64, _: f64) -> f64 {
    let f: fn() -> bool = programm::hauptschalter;
    zahl(f())
}

#[unsafe(export_name = "restzeit")]
pub extern "C" fn e_restzeit(ladung: f64, verbrauch: f64, _: f64) -> f64 {
    let f: fn(f64, f64) -> f64 = programm::restzeit;
    f(ladung, verbrauch)
}

#[unsafe(export_name = "warnung")]
pub extern "C" fn e_warnung(stunden: f64, _: f64, _: f64) -> f64 {
    let f: fn(f64) -> bool = programm::warnung;
    zahl(f(stunden))
}
