//! Directions of the pointing assist, such as prograde or towards the target.
//! The controller in [`crate::vessel`] and the on-screen display both compute
//! them here, so they agree.
//!
//! All directions are unit vectors in world coordinates (heliocentric ecliptic
//! J2000), and all but the target ones are relative to a reference body.

use crate::{Body, State, Station, Vec3};

/// Below this relative speed (m/s) the velocity has no usable direction.
const MIN_SPEED: f64 = 1.0;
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
