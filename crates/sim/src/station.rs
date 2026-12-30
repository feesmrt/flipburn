//! A space station on a fixed circular orbit around a body: Harbor 1 around the
//! Earth, Depot 2 around Mars.
//!
//! Everything is a function of the time since the start of the flight, nothing
//! is integrated or saved: frame rate, time warp, replanning and saved games do
//! not change where it is. The price: an unpowered ship slowly drifts against
//! it, because the ship also feels the Sun and the Moon (measured in
//! `tests/station.rs`). Positions near the station are computed relative to its
//! body, which itself moves at many km/s.

use crate::{Body, Quat, State, Vec3, autopilot::Target};
use std::f64::consts::TAU;

/// Time for one turn of the habitat ring in s (2 rpm).
pub const RING_PERIOD: f64 = 30.0;

/// The orbit of the station.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Station {
    /// The body it orbits.
    body: Body,
    /// Time of the start of the flight.
    epoch: f64,
    radius: f64,
    /// Direction to the place at the start and direction of flight there, unit
    /// vectors seen from the body.
    radial: Vec3,
    along: Vec3,
}

impl Station {
    /// Offset by `offset` (m, ecliptic) from the ship at its start `start`, on
    /// a circular orbit around the Earth that runs there in the direction of
    /// flight of the ship. A ship moving purely radially relative to the Earth
    /// gives no direction of flight.
    pub fn new(start: State, offset: Vec3) -> Self {
        let earth = Body::Earth.state(start.t);
        let (pos, vel) = (start.pos - earth.pos, start.vel - earth.vel);
        let place = pos + offset;
        let (radius, radial) = (place.length(), place.normalize());
        let along = (vel - radial * vel.dot(radial)).normalize();
        Self { body: Body::Earth, epoch: start.t, radius, radial, along }
    }

    /// On the circular orbit of radius `radius` (m) around `body` that is at
    /// `radial` (seen from the body) at time `epoch` and flies along `along`
    /// there. `radial` and `along` need not be unit vectors, but must not be
    /// parallel.
    pub fn circular(body: Body, epoch: f64, radius: f64, radial: Vec3, along: Vec3) -> Self {
        let radial = radial.normalize();
        let along = (along - radial * along.dot(radial)).normalize();
        Self { body, epoch, radius, radial, along }
    }

    /// The body it orbits.
    pub fn body(&self) -> Body {
        self.body
    }

    /// The place `ahead` metres along the orbit in front of the station at time
    /// `t` (negative: behind it), with the velocity of the orbit there: a goal
    /// for the autopilot.
    pub fn alongside(&self, t: f64, ahead: f64) -> Target {
        let (pos, vel) = self.relative(t);
        let (up, forward) = (pos.normalize(), vel.normalize());
        let (s, c) = (ahead / self.radius).sin_cos();
        Target::circular_orbit(self.body, self.radius, up * c + forward * s, up.cross(forward))
    }

    /// Angular velocity on the orbit in rad/s.
    pub fn mean_motion(&self) -> f64 {
        (self.body.mu() / self.radius.powi(3)).sqrt()
    }

    /// Radius of the orbit from the centre of its body in m.
    pub fn radius(&self) -> f64 {
        self.radius
    }

    /// Position (m) and velocity (m/s) relative to its body at time `t`.
    pub fn relative(&self, t: f64) -> (Vec3, Vec3) {
        let n = self.mean_motion();
        let (s, c) = (n * (t - self.epoch)).rem_euclid(TAU).sin_cos();
        let pos = (self.radial * c + self.along * s) * self.radius;
        let vel = (self.along * c - self.radial * s) * (self.radius * n);
        (pos, vel)
    }

    /// Heliocentric state at time `t`.
    pub fn state(&self, t: f64) -> State {
        let body = self.body.state(t);
        let (pos, vel) = self.relative(t);
        State { t, pos: body.pos + pos, vel: body.vel + vel }
    }

    /// Attitude (body to ecliptic): the axis of the ring (+X) points to the
    /// north of the ecliptic, the solar wings (+Z) towards the Sun.
    pub fn attitude(&self, t: f64) -> Quat {
        Quat::look_along(Vec3::Z, -self.state(t).pos)
    }

    /// Angle of the habitat ring around its axis in radians, 0 to 2π.
    pub fn ring_angle(&self, t: f64) -> f64 {
        TAU * ((t - self.epoch).rem_euclid(RING_PERIOD) / RING_PERIOD)
    }
}
