//! The ship's scanner: the celestial bodies with their distances. The results are ordinary Rust
//! types, so that an autopilot or an interface can use them as well.

use crate::hud::body_name;
use sim::{Body, Vec3};

/// One contact of the scanner.
#[derive(Clone, Debug, PartialEq)]
pub struct Object {
    /// Name of the body in the current language.
    pub name: String,
    /// Distance from the surface in millions of kilometres, never negative.
    pub distance: f64,
}

/// All bodies in the order of [`Body::ALL`], seen from `pos` (heliocentric ecliptic, m) at time `t`
/// (s since J2000).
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
