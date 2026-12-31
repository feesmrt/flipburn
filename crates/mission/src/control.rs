//! Changes of state made by the controls: the focus of the map and the thrust.

use crate::station::Site;
use sim::Body;
use sim::ShipId;

/// What the map stays centred on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Focus {
    /// The player's ship.
    Ship,
    /// A station.
    Station(Site),
    /// A celestial body.
    Body(Body),
}

const CYCLE: [Focus; 13] = [
    Focus::Body(Body::Sun),
    Focus::Ship,
    Focus::Station(Site::Harbor1),
    Focus::Body(Body::Earth),
    Focus::Station(Site::Depot2),
    Focus::Body(Body::Mars),
    Focus::Body(Body::Mercury),
    Focus::Body(Body::Venus),
    Focus::Body(Body::Moon),
    Focus::Body(Body::Jupiter),
    Focus::Body(Body::Saturn),
    Focus::Body(Body::Uranus),
    Focus::Body(Body::Neptune),
];

/// The next or previous focus. From the free view (`None`) this is the start or the end of the
/// series.
pub fn cycle_focus(focus: Option<Focus>, back: bool) -> Focus {
    let len = CYCLE.len();
    let next = match focus.and_then(|f| CYCLE.iter().position(|c| *c == f)) {
        Some(i) if back => i + len - 1,
        Some(i) => i + 1,
        None if back => len - 1,
        None => 0,
    };
    CYCLE[next % len]
}

/// Raises or lowers the thrust by `steps` steps of 0.05 g, kept within the range of the ship
/// ([`sim::fleet::Spec::thrust_g`]). `g` and the result are in units of g.
pub fn step_g(g: f64, steps: i32, ship: ShipId) -> f64 {
    let (least, most) = ship.spec().thrust_g;
    let (least, most) = (((least * 20.0).ceil() as i32).max(1), (most * 20.0).floor() as i32);
    // Counted in whole steps so that rounding errors cannot accumulate.
    f64::from(((g * 20.0).round() as i32 + steps).clamp(least, most)) / 20.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cycles() {
        assert_eq!(cycle_focus(None, false), Focus::Body(Body::Sun));
        assert_eq!(cycle_focus(Some(Focus::Body(Body::Sun)), false), Focus::Ship);
        let (harbor, depot) = (Focus::Station(Site::Harbor1), Focus::Station(Site::Depot2));
        assert_eq!(cycle_focus(Some(Focus::Ship), false), harbor);
        assert_eq!(cycle_focus(Some(harbor), false), Focus::Body(Body::Earth));
        assert_eq!(cycle_focus(Some(Focus::Body(Body::Earth)), false), depot);
        assert_eq!(cycle_focus(Some(depot), false), Focus::Body(Body::Mars));
        assert_eq!(cycle_focus(Some(Focus::Body(Body::Sun)), true), Focus::Body(Body::Neptune));
        assert_eq!(cycle_focus(Some(Focus::Body(Body::Neptune)), false), Focus::Body(Body::Sun));
    }

    #[test]
    fn thrust_steps() {
        let mut g = 0.3;
        for _ in 0..40 {
            g = step_g(g, 1, ShipId::Kestrel);
        }
        assert_eq!(g, 1.0);
        for _ in 0..40 {
            g = step_g(g, -1, ShipId::Kestrel);
        }
        assert_eq!(g, 0.05);
        assert_eq!(step_g(g, 5, ShipId::Kestrel), 0.3);
    }
}
