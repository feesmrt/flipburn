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
    /// Another ship, by its number in the timetable ([`crate::traffic`]).
    Traffic(usize),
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

/// The thrust steps of a ship in units of g, rising: 0.05 g apart up to 1 g, 0.25 g up to 3 g and
/// 0.5 g above, within its range ([`sim::fleet::Spec::thrust_g`]).
pub fn thrust_steps(ship: ShipId) -> impl DoubleEndedIterator<Item = f64> {
    let (least, most) = ship.spec().thrust_g;
    // Counted in twentieths of a g so that rounding errors cannot accumulate.
    let (least, most) = (((least * 20.0).ceil() as u32).max(1), (most * 20.0).floor() as u32);
    (least..=most)
        .filter(|k| match k {
            0..=20 => true,
            21..=60 => k % 5 == 0,
            _ => k % 10 == 0,
        })
        .map(|k| f64::from(k) / 20.0)
}

/// Raises or lowers the thrust by `steps` of the [`thrust_steps`]. `g` and the result are in units
/// of g; a value between two steps counts as the lower one.
pub fn step_g(g: f64, steps: i32, ship: ShipId) -> f64 {
    let all: Vec<f64> = thrust_steps(ship).collect();
    let at = all.iter().rposition(|&s| s <= g + 1e-9).unwrap_or(0) as i32;
    all[(at + steps).clamp(0, all.len() as i32 - 1) as usize]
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
        for _ in 0..14 {
            g = step_g(g, 1, ShipId::Kestrel);
        }
        assert_eq!(g, 1.0);
        for expected in [1.25, 1.5] {
            g = step_g(g, 1, ShipId::Kestrel);
            assert_eq!(g, expected);
        }
        for _ in 0..40 {
            g = step_g(g, 1, ShipId::Kestrel);
        }
        assert_eq!(g, 5.0);
        assert_eq!(step_g(1.3, 0, ShipId::Kestrel), 1.25);
        assert_eq!(step_g(20.0, 0, ShipId::Swift), 9.0);
        assert_eq!(step_g(5.0, 0, ShipId::Heron), 0.6);
        for _ in 0..40 {
            g = step_g(g, -1, ShipId::Kestrel);
        }
        assert_eq!(g, 0.05);
        assert_eq!(step_g(g, 5, ShipId::Kestrel), 0.3);
    }
}
