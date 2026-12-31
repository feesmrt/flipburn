//! Directions of the pointing assist, such as prograde or towards the target.
//! The controller in [`crate::vessel`] and the on-screen display both compute
//! them here, so they agree.
//!
//! All directions are unit vectors in world coordinates (heliocentric ecliptic
//! J2000), and all but the target ones are relative to a reference body.

use crate::fleet::ShipId;
use crate::{Body, Quat, State, Station, Vec3, docking};

/// Below this relative speed (m/s) the velocity has no usable direction.
const MIN_SPEED: f64 = 1.0;
/// Beside a station the direction holds down to this relative speed (m/s);
/// below it aid 6 no longer uses the main engine, see [`crate::vessel`].
pub const STOP_SPEED: f64 = 0.5;
/// Smallest sine of the angle between position and velocity at which there is
/// an orbital plane.
const MIN_PLANE: f64 = 1e-3;

/// Where the nose shall point.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Aim {
    /// Along the velocity relative to the body.
    Prograde,
    /// Against the velocity relative to the body.
    Retrograde,
    /// Towards the centre of the target body.
    Target,
    /// Away from the target body.
    AntiTarget,
    /// Perpendicular to the orbital plane, along `position × velocity`.
    Normal,
    /// Opposite to [`Aim::Normal`].
    AntiNormal,
    /// Straight up, away from the centre of the body.
    RadialOut,
    /// Straight down, towards the centre of the body.
    RadialIn,
}

impl Aim {
    /// All directions.
    pub const ALL: [Self; 8] = [
        Self::Prograde,
        Self::Retrograde,
        Self::Target,
        Self::AntiTarget,
        Self::Normal,
        Self::AntiNormal,
        Self::RadialOut,
        Self::RadialIn,
    ];

    /// Whether the direction refers to the target body instead of the reference
    /// body.
    pub fn is_target(self) -> bool {
        matches!(self, Self::Target | Self::AntiTarget)
    }

    /// Like [`Aim::direction`], but with a station `beside` prograde and
    /// retrograde mean the velocity relative to it instead of the orbit.
    pub fn direction_beside(
        self,
        ship: State,
        body: Body,
        beside: Option<Station>,
    ) -> Option<Vec3> {
        let along = matches!(self, Self::Prograde | Self::Retrograde);
        let Some(station) = beside.filter(|_| along) else {
            return self.direction(ship, body);
        };
        let v = ship.vel - station.state(ship.t).vel;
        if v.length() < STOP_SPEED {
            return None;
        }
        let forward = v.normalize();
        Some(if self == Self::Prograde { forward } else { -forward })
    }

    /// Unit vector in the world for a ship in the state `ship`. `body` is the
    /// reference body, for [`Aim::is_target`] the target. `None` if there is no
    /// such direction: the ship sits at the centre of the body, there is almost
    /// no relative velocity (prograde, retrograde, normal) or, for the normals,
    /// the ship moves almost straight up or down.
    pub fn direction(self, ship: State, body: Body) -> Option<Vec3> {
        if self.is_target() {
            let to = (body.position(ship.t) - ship.pos).normalize();
            let to = if self == Self::Target { to } else { -to };
            return (to != Vec3::ZERO).then_some(to);
        }
        let center = body.state(ship.t);
        let (r, v) = (ship.pos - center.pos, ship.vel - center.vel);
        if matches!(self, Self::RadialOut | Self::RadialIn) {
            let up = r.normalize();
            let up = if self == Self::RadialOut { up } else { -up };
            return (up != Vec3::ZERO).then_some(up);
        }
        let speed = v.length();
        if speed < MIN_SPEED {
            return None;
        }
        let forward = v * (1.0 / speed);
        if matches!(self, Self::Prograde | Self::Retrograde) {
            return Some(if self == Self::Prograde { forward } else { -forward });
        }
        let momentum = r.normalize().cross(forward);
        if momentum.length() < MIN_PLANE {
            return None;
        }
        let normal = momentum.normalize();
        Some(if self == Self::Normal { normal } else { -normal })
    }
}

/// A switched-on pointing assist.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Assist {
    /// The direction to hold.
    pub aim: Aim,
    /// Reference body, for the target directions the target; remembered when
    /// the assist is switched on.
    pub body: Body,
    /// For the target directions: a station at `body` that is aimed at instead
    /// of its centre.
    pub station: Option<Station>,
}

impl Assist {
    /// The direction to hold if prograde and retrograde refer to the station
    /// `beside` (that of the [`Anchor`]), see [`Aim::direction_beside`].
    pub fn direction_in(&self, ship: State, beside: Option<Station>) -> Option<Vec3> {
        if self.aim.is_target() {
            self.direction(ship)
        } else {
            self.aim.direction_beside(ship, self.body, beside)
        }
    }

    /// The direction to hold for a ship in the state `ship`, see
    /// [`Aim::direction`].
    pub fn direction(&self, ship: State) -> Option<Vec3> {
        let Some(station) = self.station.filter(|_| self.aim.is_target()) else {
            return self.aim.direction(ship, self.body);
        };
        let to = (station.state(ship.t).pos - ship.pos).normalize();
        let to = if self.aim == Aim::Target { to } else { -to };
        (to != Vec3::ZERO).then_some(to)
    }
}

/// What prograde and retrograde refer to, as chosen by the player.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Choice {
    /// The station if it is near ([`Near::auto`]), otherwise the orbit.
    #[default]
    Auto,
    /// The orbit around the body, also beside a station.
    Orbit,
    /// The station, up to [`Near::choose`].
    Station,
}

/// A station that can be the reference, with its two ranges. Both are measured
/// from the hatch of the ship to the centre of the station, in m.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Near {
    /// The station.
    pub station: Station,
    /// Up to here [`Choice::Auto`] takes it.
    pub auto: f64,
    /// Up to here it can be chosen; at least `auto`.
    pub choose: f64,
}

/// The reference of prograde and retrograde. The station that counts follows
/// from the state of the ship alone, so never from frames or time warp.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Anchor {
    /// The player's choice. Once no station can be chosen any more, the vessel
    /// sets it back to [`Choice::Auto`].
    pub choice: Choice,
    /// The stations that count.
    pub near: [Option<Near>; 4],
}

impl Anchor {
    /// The station the ship's velocity refers to; `None`: the orbit.
    pub fn station(&self, id: ShipId, ship: State, attitude: Quat) -> Option<Station> {
        let range = |n: &Near| match self.choice {
            Choice::Auto => n.auto,
            Choice::Orbit => -1.0,
            Choice::Station => n.choose,
        };
        self.near
            .iter()
            .flatten()
            .find(|n| docking::distance(id, &n.station, ship, attitude) <= range(n))
            .map(|n| n.station)
    }

    /// Whether a station is near enough to choose between it and the orbit.
    pub fn switchable(&self, id: ShipId, ship: State, attitude: Quat) -> bool {
        self.near
            .iter()
            .flatten()
            .any(|n| docking::distance(id, &n.station, ship, attitude) <= n.choose)
    }

    /// Back to [`Choice::Auto`] where there is nothing left to choose.
    pub(crate) fn settle(&mut self, id: ShipId, ship: State, attitude: Quat) {
        if self.choice != Choice::Auto && !self.switchable(id, ship, attitude) {
            self.choice = Choice::Auto;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{attitude::NOSE, time::from_date};

    #[test]
    fn directions_form_a_frame_and_vanish_when_undefined() {
        let t = from_date(2035, 9, 10);
        let earth = Body::Earth.state(t);
        let at = |r: Vec3, v: Vec3| State { t, pos: earth.pos + r, vel: earth.vel + v };
        let ship = at(Vec3::new(7e6, 0.0, 0.0), Vec3::new(1e3, 7e3, 0.0));
        let dir = |aim: Aim| aim.direction(ship, Body::Earth).unwrap();
        let (pro, normal, out) = (dir(Aim::Prograde), dir(Aim::Normal), dir(Aim::RadialOut));
        assert!((normal - Vec3::Z).length() < 1e-9);
        assert!((out - NOSE).length() < 1e-9 && pro.dot(normal).abs() < 1e-12);
        for (a, b) in [
            (Aim::Prograde, Aim::Retrograde),
            (Aim::Normal, Aim::AntiNormal),
            (Aim::RadialOut, Aim::RadialIn),
        ] {
            assert!((dir(a) + dir(b)).length() < 1e-12);
        }
        let to = Aim::Target.direction(ship, Body::Mars).unwrap();
        assert!(to.dot(Body::Mars.position(t) - ship.pos) > 0.0);

        let rest = at(Vec3::new(7e6, 0.0, 0.0), Vec3::ZERO);
        let fall = at(Vec3::new(7e6, 0.0, 0.0), Vec3::new(-500.0, 1e-3, 0.0));
        for aim in Aim::ALL.into_iter().filter(|a| !a.is_target()) {
            let radial = matches!(aim, Aim::RadialOut | Aim::RadialIn);
            assert_eq!(aim.direction(rest, Body::Earth).is_some(), radial, "{aim:?}");
            let plane = matches!(aim, Aim::Normal | Aim::AntiNormal);
            assert_eq!(aim.direction(fall, Body::Earth).is_none(), plane, "{aim:?}");
        }
    }
}
