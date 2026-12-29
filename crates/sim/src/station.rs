//! Hafen 1: eine Raumstation auf fester Kreisbahn um die Erde.
//!
//! Alles ist eine Funktion der Zeit seit dem Flugstart, nichts wird mitintegriert
//! oder gespeichert: Bildrate, Zeitraffer, Neuplanung und Spielstand ändern
//! nichts an ihrem Ort. Preis: Ein antriebsloses Schiff driftet langsam gegen
//! sie, weil es auch Sonne und Mond spürt (Messung in `tests/station.rs`).

use crate::{Body, Quat, State, Vec3};
use std::f64::consts::TAU;

/// Umlaufdauer des Wohnrings in s (2 U/min).
pub const RING_PERIOD: f64 = 30.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Station {
    /// Zeit des Flugstarts.
    epoch: f64,
    radius: f64,
    /// Richtung zum Ort beim Start und Flugrichtung dort, geozentrisch.
    radial: Vec3,
    along: Vec3,
}

impl Station {
    /// Zum Flugstart `start` des Schiffs um `offset` (m, Ekliptik) versetzt auf
    /// einer Kreisbahn um die Erde, die dort in Flugrichtung des Schiffs läuft.
    pub fn new(start: State, offset: Vec3) -> Self {
        let earth = Body::Earth.state(start.t);
        let (pos, vel) = (start.pos - earth.pos, start.vel - earth.vel);
        let place = pos + offset;
        let (radius, radial) = (place.length(), place.normalize());
        let along = (vel - radial * vel.dot(radial)).normalize();
        Self { epoch: start.t, radius, radial, along }
    }

    /// Winkelgeschwindigkeit auf der Bahn in rad/s.
    pub fn mean_motion(&self) -> f64 {
        (Body::Earth.mu() / self.radius.powi(3)).sqrt()
    }

    pub fn radius(&self) -> f64 {
        self.radius
    }

    /// Ort und Geschwindigkeit relativ zur Erde.
    pub fn relative(&self, t: f64) -> (Vec3, Vec3) {
        let n = self.mean_motion();
        let (s, c) = (n * (t - self.epoch)).rem_euclid(TAU).sin_cos();
        let pos = (self.radial * c + self.along * s) * self.radius;
        let vel = (self.along * c - self.radial * s) * (self.radius * n);
        (pos, vel)
    }

    /// Heliozentrisch zur Zeit `t`.
    pub fn state(&self, t: f64) -> State {
        let earth = Body::Earth.state(t);
        let (pos, vel) = self.relative(t);
        State { t, pos: earth.pos + pos, vel: earth.vel + vel }
    }

    /// Lage (Körper -> Ekliptik): Die Ringachse (+X) zeigt nach Norden der
    /// Ekliptik, die Solarflügel (+Z) zur Sonne.
    pub fn attitude(&self, t: f64) -> Quat {
        Quat::look_along(Vec3::Z, -self.state(t).pos)
    }

    /// Drehwinkel des Wohnrings um seine Achse im Bogenmaß, 0 bis 2π.
    pub fn ring_angle(&self, t: f64) -> f64 {
        TAU * ((t - self.epoch).rem_euclid(RING_PERIOD) / RING_PERIOD)
    }
}
