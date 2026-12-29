pub fn drehen(links: bool, rechts: bool) -> f64 {
    f64::from(links) - f64::from(rechts)
}

pub fn halten(drehrate: f64) -> f64 {
    -drehrate
}

pub fn schubhebel(hebel: f64) -> f64 {
    hebel.clamp(0.0, 1.0)
}
