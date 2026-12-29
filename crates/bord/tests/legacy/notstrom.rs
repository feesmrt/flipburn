// Mein Stand: main_switch hieß hauptschalter(), darin melde!("an").
pub fn hauptschalter() -> bool {
    melde!("hauptschalter an");
    true
}

pub fn restzeit(ladung: f64, verbrauch: f64) -> f64 {
    ladung / verbrauch
}

pub fn warnung(stunden: f64) -> bool {
    let grenze = 2.0;
    stunden < grenze
}
