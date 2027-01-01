//! Where a flight goes: a planet, which ends on a parking orbit, or a station, beside which the
//! ship is held. A station and its planet are two destinations.

use crate::{flight::parking_radius, hud, mining::FieldSite, station::Site};
use lang::t;
use sim::Body;

/// A destination as the player chooses it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Destination {
    /// A parking orbit of its own around the body.
    Planet(Body),
    /// Beside the station, on its orbit.
    Station(Site),
    /// In the middle of a field of rocks.
    Field(FieldSite),
}

/// Where one can fly, in the order of the choice. For the planets the autopilot always found a
/// trajectory at 0.3 g in the date scan (261 launch dates, every 3 days from 2035). The Earth and
/// Harbor 1 are only destinations of a further leg, never of a fresh journey, which starts there.
/// The asteroids and their stations come last; how often a way to them is found is measured by
/// `parking_orbit_scan` in [`crate::leg`].
pub const DESTINATIONS: [Destination; 17] = [
    Destination::Station(Site::Harbor1),
    Destination::Planet(Body::Earth),
    Destination::Station(Site::Depot2),
    Destination::Planet(Body::Mars),
    Destination::Planet(Body::Venus),
    Destination::Planet(Body::Mercury),
    Destination::Planet(Body::Jupiter),
    Destination::Station(Site::CeresPort),
    Destination::Planet(Body::Ceres),
    Destination::Station(Site::VestaPost),
    Destination::Planet(Body::Vesta),
    Destination::Planet(Body::Pallas),
    Destination::Planet(Body::Hygiea),
    Destination::Field(FieldSite::Ceres),
    Destination::Field(FieldSite::Vesta),
    Destination::Field(FieldSite::Pallas),
    Destination::Field(FieldSite::Hygiea),
];

impl Destination {
    /// The station of the body if there is one, otherwise the planet. This is what a destination
    /// meant when only the body was chosen, as in older saves.
    pub fn usual(body: Body) -> Self {
        Site::at(body).map_or(Self::Planet(body), Self::Station)
    }

    /// The planet flown to; of a station, the one it orbits.
    pub fn body(self) -> Body {
        match self {
            Self::Planet(body) => body,
            Self::Station(site) => site.body(),
            Self::Field(field) => field.body(),
        }
    }

    /// The station, if one is the destination.
    pub fn site(self) -> Option<Site> {
        match self {
            Self::Planet(_) | Self::Field(_) => None,
            Self::Station(site) => Some(site),
        }
    }

    /// Radius in m of the orbit on which the flight ends. `None` if a planet is no destination.
    pub fn orbit_radius(self) -> Option<f64> {
        match self {
            Self::Planet(body) => parking_radius(body),
            Self::Station(site) => Some(site.orbit_radius()),
            Self::Field(_) => Some(crate::mining::ORBIT),
        }
    }

    /// The name in the current language: "Mars", "Depot 2 (Mars)".
    pub fn name(self) -> String {
        match self {
            Self::Planet(body) => hud::body_name(body).into(),
            Self::Station(site) => format!("{} ({})", site.name(), hud::body_name(site.body())),
            Self::Field(field) => field.name(),
        }
    }

    /// "nach Mars", "zur Erde": the way there, for German sentences and headings; English "to
    /// Mars".
    pub fn towards(self) -> String {
        let name = self.name();
        let to = match self {
            Self::Planet(Body::Earth) => "zur",
            Self::Field(_) => "zum",
            _ => "nach",
        };
        t!(format!("{to} {name}"), format!("to {name}"))
    }

    /// The destination after this one in [`DESTINATIONS`], wrapping around. A planet that is no
    /// destination gives the first one.
    pub fn next(self) -> Self {
        let next = DESTINATIONS.iter().position(|d| *d == self).map_or(0, |i| i + 1);
        DESTINATIONS[next % DESTINATIONS.len()]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lang::Lang;

    #[test]
    fn order_and_names() {
        let mut d = Destination::Station(Site::Harbor1);
        let mut german = Vec::new();
        for _ in 0..DESTINATIONS.len() {
            german.push(d.name());
            d = d.next();
        }
        assert_eq!(d, Destination::Station(Site::Harbor1));
        assert_eq!(
            german,
            [
                "Hafen 1 (Erde)",
                "Erde",
                "Depot 2 (Mars)",
                "Mars",
                "Venus",
                "Merkur",
                "Jupiter",
                "Ceres-Hafen (Ceres)",
                "Ceres",
                "Vesta-Kontor (Vesta)",
                "Vesta",
                "Pallas",
                "Hygiea",
                "Feld bei Ceres",
                "Feld bei Vesta",
                "Feld bei Pallas",
                "Feld bei Hygiea"
            ]
        );
        assert_eq!(Destination::Planet(Body::Earth).towards(), "zur Erde");
        assert_eq!(Destination::Planet(Body::Mars).towards(), "nach Mars");
        lang::with(Lang::English, || {
            assert_eq!(Destination::Planet(Body::Earth).towards(), "to Earth");
            assert_eq!(Destination::Station(Site::Harbor1).name(), "Harbor 1 (Earth)");
        });
    }

    #[test]
    fn the_planets_orbit_is_clearly_below_the_stations() {
        for site in Site::ALL {
            let planet = Destination::Planet(site.body()).orbit_radius().unwrap();
            assert!(planet < 0.75 * site.orbit_radius(), "{site:?}: {planet}");
            assert!(planet > 1.5 * site.body().radius(), "{site:?}: {planet}");
            assert_eq!(Destination::usual(site.body()), Destination::Station(site));
        }
        assert_eq!(Destination::usual(Body::Venus), Destination::Planet(Body::Venus));
    }
}
