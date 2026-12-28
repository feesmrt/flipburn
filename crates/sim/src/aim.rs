//! Richtungen der Ausrichthilfe. Regelung und Anzeige rechnen beide hiermit.

use crate::{Body, State, Vec3};

/// Darunter (m/s) hat die Relativgeschwindigkeit keine brauchbare Richtung.
const MIN_SPEED: f64 = 1.0;
/// Kleinster Sinus zwischen Ort und Geschwindigkeit, ab dem es eine Bahnebene
/// gibt.
const MIN_PLANE: f64 = 1e-3;

/// Wohin die Nase zeigen soll.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Aim {
    Prograde,
    Retrograde,
    Target,
    AntiTarget,
    /// Senkrecht zur Bahnebene, in Richtung `Ort × Geschwindigkeit`.
    Normal,
    AntiNormal,
    /// Senkrecht nach oben, vom Körpermittelpunkt weg.
    RadialOut,
    RadialIn,
}

impl Aim {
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

    /// Richtet sich nach dem Zielkörper statt nach dem Bezugskörper.
    pub fn is_target(self) -> bool {
        matches!(self, Self::Target | Self::AntiTarget)
    }

    /// Einheitsvektor in der Welt für ein Schiff im Zustand `ship`. `body` ist
    /// der Bezugskörper, bei [`Aim::is_target`] das Ziel. `None`, wenn es die
    /// Richtung nicht gibt: keine Relativgeschwindigkeit oder, für normal,
    /// ein fast senkrechter Fall.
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

/// Eingeschaltete Ausrichthilfe.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Assist {
    pub aim: Aim,
    /// Beim Einschalten gemerkt: Bezugskörper, für das Ziel der Zielkörper.
    pub body: Body,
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
