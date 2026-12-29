//! Der Scanner des Schiffs: die Himmelskörper mit ihrem Abstand. Gewöhnliche
//! Rust-Typen, damit auch ein Autopilot oder eine Schnittstelle sie nutzen
//! kann.

use crate::hud::body_name;
use sim::{Body, Vec3};

/// Ein Treffer des Scanners.
#[derive(Clone, Debug, PartialEq)]
pub struct Object {
    pub name: String,
    /// Abstand zur Oberfläche in Millionen Kilometern.
    pub distance: f64,
}

/// Alle Körper in der Reihenfolge von [`Body::ALL`], gesehen von `pos` zur
/// Zeit `t`.
pub fn objects(pos: Vec3, t: f64) -> Vec<Object> {
    Body::ALL
        .into_iter()
        .map(|b| Object {
            name: body_name(b).into(),
            distance: ((pos - b.position(t)).length() - b.radius()).max(0.0) / 1e9,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn measures_to_the_surface_in_million_kilometres() {
        let t = sim::time::from_date(2035, 9, 10);
        let above = Body::Earth.position(t) + Vec3::Z * (Body::Earth.radius() + 400e3);
        let all = objects(above, t);
        assert_eq!(all.len(), Body::ALL.len());
        let find = |name| all.iter().find(|o| o.name == name).unwrap().distance;
        assert!((find("Erde") - 0.0004).abs() < 1e-9, "{}", find("Erde"));
        assert!((0.3..0.45).contains(&find("Mond")), "{}", find("Mond"));
        assert!((145.0..153.0).contains(&find("Sonne")), "{}", find("Sonne"));
    }
}
