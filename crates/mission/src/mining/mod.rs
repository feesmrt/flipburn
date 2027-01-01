//! Mining with the tractor beam: the four fields of slow rocks, what is left of them, the beam and
//! the program that runs it. The physics of rocks, pieces and rounds is [`sim::mining`]; how all
//! this is part of a journey (finding the field, guns, beam, hold, saves) is in `voyage`.
//!
//! A field is a virtual station ([`anchor`]): a point on a circular orbit [`ORBIT`] from its
//! asteroid, where the autopilot holds the ship after a flight there. Its rocks are a function of
//! the journey's seed, the field and the period of [`PERIOD`] ([`layout`]); what has been broken
//! is remembered until the next period begins.

pub mod beam;
pub mod look;
mod mark;
pub mod panel;
mod save;
mod voyage;

pub use beam::{BeamProgram, Builtin, HoldView, Memory, PieceView};
pub use mark::{
    FieldMark, FieldTarget, LOST_AID_HINT, LOST_HINT, REST_FIELD_HINT, REST_PIECE_HINT,
    REST_ROCK_HINT,
};
pub(crate) use save::{loose, read, write};
pub use sim::mining::{Boulder, Cloud, Kind, Piece};
pub(crate) use voyage::Mining;
pub use voyage::{
    BEAM_HINT, BEAM_OFF_HINT, BEAM_ON_HINT, FIELD_HINT, FULL_HINT, FieldRock, FieldView, HULL_HINT,
    Loaded, NO_FIELD_HINT, PiecePin, TrialFlaw, TrialReport,
};

use crate::{Destination, Flight, flight::orbit_target, station::BESIDE, trade::market::Good};
use lang::t;
use sim::{
    Body, State, Station, Vec3,
    debris::Rng,
    mining::{Sway, hit_points},
    time::DAY,
};

/// Radius of the orbit of a field around its asteroid, from its centre, m.
pub const ORBIT: f64 = 2_000e3;
/// The autopilot's place in a field is this far behind the field's virtual station, m.
const BESIDE_MIDDLE: f64 = BESIDE;
/// A field fills up again when the next period of this length begins, s.
pub const PERIOD: f64 = 60.0 * DAY;
/// Rocks of a field when it is full.
pub const ROCKS: usize = 40;
/// Largest distance of a rock's home from the middle of the field, m.
pub const REACH: f64 = 3000.0;
/// Nearest home of a rock from the middle, without its radius and sway, m.
const CLEAR: f64 = 150.0;
/// The field appears when the ship is this near its middle, m.
pub const PRESENT: f64 = 8_000.0;
/// ... and is left when it is this far away; pieces are lost then.
pub const LEAVE: f64 = 10_000.0;
/// A piece further than this from the ship is lost, m.
pub const LOST: f64 = 5_000.0;
/// Time warp while in a field.
pub const WARP: u32 = 10;

/// One of the four fields.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldSite {
    /// Near Ceres: mostly ice.
    Ceres,
    /// Near Vesta: iron, and platinum now and then.
    Vesta,
    /// Near Pallas: iron.
    Pallas,
    /// Near Hygiea: mostly ice.
    Hygiea,
}

impl FieldSite {
    /// All of them.
    pub const ALL: [Self; 4] = [Self::Ceres, Self::Vesta, Self::Pallas, Self::Hygiea];

    /// Its place in [`FieldSite::ALL`].
    pub fn index(self) -> usize {
        self as usize
    }

    /// The asteroid it travels with.
    pub fn body(self) -> Body {
        match self {
            Self::Ceres => Body::Ceres,
            Self::Vesta => Body::Vesta,
            Self::Pallas => Body::Pallas,
            Self::Hygiea => Body::Hygiea,
        }
    }

    /// The field at this body.
    pub fn at(body: Body) -> Option<Self> {
        Self::ALL.into_iter().find(|s| s.body() == body)
    }

    /// "Feld bei Vesta", in the current language.
    pub fn name(self) -> String {
        let body = crate::hud::body_name(self.body());
        t!(format!("Feld bei {body}"), format!("Field at {body}"))
    }

    /// Shares of ice, iron and platinum among its rocks.
    pub fn shares(self) -> [f64; 3] {
        match self {
            Self::Ceres | Self::Hygiea => [0.66, 0.32, 0.02],
            Self::Vesta => [0.0, 0.93, 0.07],
            Self::Pallas => [0.0, 0.97, 0.03],
        }
    }
}

/// The good a kind of rock makes.
pub fn good(kind: Kind) -> Good {
    match kind {
        Kind::Ice => Good::Ice,
        Kind::Iron => Good::Ore,
        Kind::Platinum => Good::Platinum,
    }
}

/// The name of a kind of rock, in the current language.
pub fn kind_name(kind: Kind) -> &'static str {
    match kind {
        Kind::Ice => t!("Eis", "ice"),
        Kind::Iron => t!("Eisen", "iron"),
        Kind::Platinum => t!("Platin", "platinum"),
    }
}

/// The virtual station of a field for a journey that began with `origin`, as
/// [`crate::voyage::station_of`] makes the stations: at the destination of the flight it is
/// [`BESIDE`] ahead of the place where it arrives, so that the autopilot holds the ship in the
/// middle of the field; otherwise it stands in a fixed direction at the start.
pub(crate) fn anchor(origin: &Flight, site: FieldSite) -> Station {
    let plan = &origin.plan;
    let body = site.body();
    if origin.config.destination != Destination::Field(site) {
        return Station::circular(
            body,
            plan.start.t,
            ORBIT,
            Vec3::new(1.0, 0.0, 0.0),
            Vec3::new(0.0, 1.0, 0.0),
        );
    }
    let arrival = plan.phases()[2].0;
    let aim = orbit_target(origin.config);
    let there = Station::circular(body, arrival, ORBIT, aim.offset, aim.velocity);
    let ahead = there.alongside(arrival, BESIDE);
    Station::circular(body, arrival, ORBIT, ahead.offset, ahead.velocity)
}

/// The middle of the field at the time `t`: where the autopilot holds the ship.
pub(crate) fn centre(anchor: &Station, t: f64) -> State {
    anchor.alongside(t, -BESIDE).state(t)
}

/// The period that the time `t` (s since J2000) lies in.
pub fn period(t: f64) -> u64 {
    (t / PERIOD).floor().max(0.0) as u64
}

/// The [`ROCKS`] rocks of a full field, from the journey's seed, the field and the period. Their
/// places are those at `t`; their ids are 1 to [`ROCKS`].
pub fn layout(seed: u64, site: FieldSite, period: u64, t: f64) -> Vec<Boulder> {
    (0..ROCKS as u32).map(|i| rock(seed, site, period, i, t)).collect()
}

fn rock(seed: u64, site: FieldSite, period: u64, i: u32, t: f64) -> Boulder {
    let mix = [seed, site.index() as u64, period, u64::from(i)];
    let mut rng = Rng(crate::defence::swarm::seed(&mix));
    // Mostly small ones, a few large; some near the middle, more further out.
    let radius = 5.0 + 25.0 * rng.unit().powi(3);
    let reach = rng.range(30.0, 100.0);
    let distance = (CLEAR + (REACH - CLEAR) * rng.unit().powf(1.6)).max(radius + reach + CLEAR);
    let mut out = rng.direction();
    // A field is flatter than it is wide.
    out.z *= 0.5;
    let home = out.normalize() * distance;
    let swing = rng.direction();
    let sway = Sway {
        home,
        reach: swing * reach,
        rate: rng.range(0.2, 0.8) / reach,
        phase: rng.range(0.0, std::f64::consts::TAU),
    };
    let shares = site.shares();
    let pick = rng.unit();
    let kind = if pick < shares[0] {
        Kind::Ice
    } else if pick < shares[0] + shares[1] {
        Kind::Iron
    } else {
        Kind::Platinum
    };
    let spin = rng.direction() * rng.range(0.02, 0.15);
    let (pos, vel) = sway.at(t);
    Boulder { id: i + 1, radius, kind, pos, vel, hits: hit_points(radius), spin, sway: Some(sway) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_field_is_the_same_for_seed_and_period_and_keeps_clear_of_the_middle() {
        let t = 1.2e9;
        for site in FieldSite::ALL {
            let a = layout(7, site, 3, t);
            assert_eq!(a, layout(7, site, 3, t));
            assert_ne!(a, layout(8, site, 3, t));
            assert_ne!(a, layout(7, site, 4, t));
            assert_eq!(a.len(), ROCKS);
            for r in &a {
                let sway = r.sway.unwrap();
                let nearest = sway.home.length() - sway.reach.length() - r.radius;
                assert!(nearest >= 100.0, "{nearest}");
                assert!(sway.home.length() <= REACH + r.radius + 200.0);
                assert!((5.0..=30.0).contains(&r.radius));
            }
            // Something to shoot at close by, all season.
            let near = a.iter().filter(|r| r.pos.length() < 450.0).count();
            assert!(near >= 3, "{site:?}: {near}");
        }
    }

    #[test]
    fn periods() {
        assert_eq!(period(0.0), 0);
        assert_eq!(period(PERIOD - 1.0), 0);
        assert_eq!(period(PERIOD), 1);
    }
}
