//! Docking at a port of the [`Station`]: where port and hatch are, and the
//! state of the ship relative to the port.
//!
//! Ports are given in the body frame of the station, the hatch in the body
//! frame of the ship, both in metres. The control law of the docking mode,
//! contact, pull-in and undocking are in [`crate::vessel`]; [`judge`] says what
//! a contact leads to. Everything here is a function of the simulation time.

use crate::{Quat, State, Station, Vec3, attitude, clock::TICKS_PER_SECOND, fleet::ShipId};

/// Acceleration of the fine thrusters while docking, in m/s².
pub const DOCK_ACCEL: f64 = 0.05;
/// Largest rotation rate right at the port, in rad/s (1°/s).
pub const DOCK_RATE: f64 = std::f64::consts::PI / 180.0;
/// The same by hand with full force for the Kestrel, in rad/s (3°/s). The hatch is 27 m from
/// the centre of mass and swings with 1.4 m/s then, below [`CRASH_SPEED`].
pub const DOCK_RATE_FULL: f64 = 3.0 * DOCK_RATE;
/// Up to this distance of the hatch from the port, in m, [`DOCK_RATE`] holds.
pub const DOCK_RATE_WITHIN: f64 = 5.0;

/// Largest rotation rate in rad/s while docking with the hatch `distance` m
/// from the port: [`DOCK_RATE`] close by, further out in proportion to the
/// distance. The ship's own limit comes on top; it takes over at 50 m.
pub fn turn_rate(distance: f64) -> f64 {
    DOCK_RATE * (distance / DOCK_RATE_WITHIN).max(1.0)
}

/// The hatch meets the plane of the port only this close to its middle, in m;
/// further out the ship passes (flange 3.9 m, end of the hatch 2.4 m).
pub const CONTACT_RADIUS: f64 = 6.3;
/// Fastest closing speed with which the clamps catch, in m/s.
pub const DOCK_CLOSING: f64 = 0.3;
/// Largest offset across the port axis with which the clamps catch, in m.
pub const DOCK_ASIDE: f64 = 0.5;
/// Fastest speed across the port axis with which the clamps catch, in m/s.
pub const DOCK_DRIFT: f64 = 0.1;
/// Largest angle to the docked attitude with which the clamps catch, in radians
/// (5°).
pub const DOCK_ANGLE: f64 = 5.0 * std::f64::consts::PI / 180.0;
/// A contact with a hatch faster than this relative to the port destroys the
/// ship, in m/s.
pub const CRASH_SPEED: f64 = 2.0;
/// Time in ticks in which the clamps pull the ship into its place (4 s).
pub const PULL_IN: u64 = 4 * TICKS_PER_SECOND as u64;
/// Speed with which the clamps push the ship off, in m/s.
pub const UNDOCK_SPEED: f64 = 0.2;
/// After undocking the ship moves away until the hatch is this far out, in m.
pub const UNDOCK_DISTANCE: f64 = 10.0;
/// A departure comes to rest with the hatch this far in front of the port, in m.
pub const DEPART_DISTANCE: f64 = 1000.0;
/// Fastest speed of a departure away from the port, in m/s.
pub const DEPART_SPEED: f64 = 10.0;
/// Δv of the thrusters that a departure takes, rounded up, in m/s.
pub const DEPART_DELTA_V: f64 = 25.0;
/// Propellant flowing into the tank while refuelling, in kg/s.
pub const REFUEL_RATE: f64 = 5e3;

/// Why the clamps did not catch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    /// Closing faster than [`DOCK_CLOSING`].
    Fast,
    /// More than [`DOCK_ASIDE`] off the port axis.
    Aside,
    /// Moving across the axis faster than [`DOCK_DRIFT`].
    Drift,
    /// More than [`DOCK_ANGLE`] off the docked attitude.
    Tilted,
}

/// What a contact of hatch and port leads to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Touch {
    /// The clamps close.
    Docked,
    /// The ship bounces off; the first fault that applies.
    Bump(Fault),
    /// The ship is destroyed.
    Crash,
}

/// Judges a contact with the state `r` of hatch and port.
pub fn judge(r: &Relative) -> Touch {
    if r.closing.hypot(r.drift) > CRASH_SPEED {
        Touch::Crash
    } else if r.closing > DOCK_CLOSING {
        Touch::Bump(Fault::Fast)
    } else if r.aside.length() > DOCK_ASIDE {
        Touch::Bump(Fault::Aside)
    } else if r.drift > DOCK_DRIFT {
        Touch::Bump(Fault::Drift)
    } else if r.turn.length() > DOCK_ANGLE {
        Touch::Bump(Fault::Tilted)
    } else {
        Touch::Docked
    }
}

/// The clamps hold the ship: how it was caught. Its place and attitude follow
/// from this and the time alone, see [`Docked::pose`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Docked {
    /// Tick of the capture.
    pub since: u64,
    /// Hatch minus port in the station frame at the capture, m.
    pub offset: Vec3,
    /// Rotation vector from the docked to the actual attitude at the capture,
    /// rad.
    pub turn: Vec3,
}

impl Docked {
    /// State and attitude of the held ship at the tick `ticks`, `t` seconds
    /// since J2000. Within [`PULL_IN`] after the capture it moves smoothly into
    /// the docked place and attitude, then it rests there.
    pub fn pose(&self, docking: &Docking, ticks: u64, t: f64) -> (State, Quat) {
        let part = (ticks.saturating_sub(self.since) as f64 / PULL_IN as f64).min(1.0);
        // Share of the error that is left: smoothstep from 1 to 0.
        let k = 1.0 - part * part * (3.0 - 2.0 * part);
        let turn = self.turn * k;
        let attitude =
            (docking.attitude(t) * Quat::from_axis_angle(turn, turn.length())).normalize();
        let station = docking.station.state(t);
        let hatch = docking.station.attitude(t).rotate(docking.port.position + self.offset * k);
        let pos = station.pos + (hatch - attitude.rotate(docking.hatch_of_ship().position));
        (State { t, pos, vel: station.vel }, attitude)
    }
}

/// A docking port in the body frame of the station.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Port {
    /// Position of the docking ring in m.
    pub position: Vec3,
    /// Approach axis, away from the station.
    pub axis: Vec3,
    /// Direction of the ship's nose when docked, across the axis.
    pub nose: Vec3,
}

/// The hatch of the ship in its body frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hatch {
    /// Middle of the hatch in m.
    pub position: Vec3,
    /// Direction out of the hatch.
    pub axis: Vec3,
}

/// Direction out of the hatch of every ship: all hatches are on the -Y side.
pub const HATCH_AXIS: Vec3 = Vec3::new(0.0, -1.0, 0.0);

/// The airlock of the Kestrel (`tools/ship/hull.py`, `airlock`).
pub const HATCH: Hatch = Hatch { position: Vec3::new(27.0, -9.4, 0.2), axis: HATCH_AXIS };

/// Distance from the hatch of the ship `id` to the centre of the station in m.
pub fn distance(id: ShipId, station: &Station, ship: State, attitude: Quat) -> f64 {
    let hatch = id.spec().hatch.position;
    (ship.pos + attitude.rotate(hatch) - station.state(ship.t).pos).length()
}

/// The state of hatch relative to port. "Ship frame" means body axes of the
/// ship.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Relative {
    /// The ship whose hatch it is.
    pub ship: ShipId,
    /// From hatch to port, ship frame, m.
    pub offset: Vec3,
    /// Distance of the hatch in front of the port along the port axis, m;
    /// negative: behind it.
    pub along: f64,
    /// The part of `offset` across the port axis, ship frame: thrust this way to
    /// correct, m.
    pub aside: Vec3,
    /// Speed of the hatch towards the port along the port axis, m/s.
    pub closing: f64,
    /// The port axis, away from the station, ship frame.
    pub axis: Vec3,
    /// Speed of the hatch across the port axis, m/s.
    pub drift: f64,
    /// Velocity of the ship's centre relative to the station, ship frame, m/s:
    /// without the swing of the hatch from turning.
    pub velocity: Vec3,
    /// Rotation vector to the docked attitude, ship frame, rad, length at most
    /// π.
    pub turn: Vec3,
}

/// The docking mode of a ship: which port it flies to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Docking {
    /// The station.
    pub station: Station,
    /// The chosen port.
    pub port: Port,
    /// The ship turns itself into the docked attitude.
    pub align: bool,
    /// The ship that docks. [`crate::Vessel::set_docking`] sets it.
    pub ship: ShipId,
}

impl Docking {
    /// The hatch of the docking ship.
    pub fn hatch_of_ship(&self) -> Hatch {
        self.ship.spec().hatch
    }

    /// Attitude of the docked ship at time `t`: nose along the port's `nose`,
    /// -Y against its `axis`.
    pub fn attitude(&self, t: f64) -> Quat {
        let station = self.station.attitude(t);
        let up = self.port.nose.cross(self.port.axis);
        Quat::look_along(station.rotate(self.port.nose), station.rotate(up))
    }

    /// Heliocentric velocity of the station at time `t`, m/s.
    pub fn velocity(&self, t: f64) -> Vec3 {
        self.station.state(t).vel
    }

    /// Hatch minus port in the station frame, m, of a ship at `ship` with
    /// `attitude`.
    pub fn hatch(&self, ship: State, attitude: Quat) -> Vec3 {
        let t = ship.t;
        let (center, _) = self.station.relative(t);
        let body = self.station.body().state(t).pos;
        let hatch = (ship.pos - body) - center + attitude.rotate(self.hatch_of_ship().position);
        self.station.attitude(t).inverse().rotate(hatch) - self.port.position
    }

    /// The state relative to the port of a ship at `ship` with `attitude` and
    /// body `rates` (rad/s). The turning of the station itself is left out: it
    /// moves a port by less than 0.1 mm/s.
    pub fn relative(&self, ship: State, attitude: Quat, rates: Vec3) -> Relative {
        let t = ship.t;
        // Relative to the body: heliocentric metres are coarse.
        let home = self.station.body().state(t);
        let (center, velocity) = self.station.relative(t);
        let station = self.station.attitude(t);
        let port = center + station.rotate(self.port.position);
        let hatch = (ship.pos - home.pos) + attitude.rotate(self.hatch_of_ship().position);
        let to = port - hatch;
        let axis = station.rotate(self.port.axis);
        let centre = (ship.vel - home.vel) - velocity;
        let speed = centre + attitude.rotate(rates.cross(self.hatch_of_ship().position));
        let closing = -speed.dot(axis);
        let body = attitude.inverse();
        let offset = body.rotate(to);
        Relative {
            ship: self.ship,
            offset,
            along: -to.dot(axis),
            aside: body.rotate(to - axis * to.dot(axis)),
            closing,
            axis: body.rotate(axis),
            drift: (speed + axis * closing).length(),
            velocity: body.rotate(centre),
            turn: attitude::rotation_to(attitude, self.attitude(t)),
        }
    }
}
