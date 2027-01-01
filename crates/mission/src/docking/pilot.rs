//! The built-in docking helper: the way round the station to a point in front of the chosen port
//! ([`approach`]) and the bought docking program that flies in from there ([`last_metres`]).
//!
//! The way keeps the centre of the ship outside a sphere that holds the whole station and the
//! reach of the ship ([`clear_radius`]), except on the straight corridor of a port: the places the
//! docked ship passes when it moves along the port axis. So from wherever the ship starts it goes
//! out of the corridor it is in, round the sphere, into the corridor of the chosen port and in to
//! the holding point. Both functions are functions of the state alone, so nothing of them has to
//! be saved but which of the two parts of the way the ship is on.

use super::program::{Order, View};
use crate::station::Site;
use sim::{ManualInput, Quat, Vec3, Vessel, docking::Docking};

/// Distance of the hatch from the port at which the approach ends, m.
pub const HOLD: f64 = 40.0;
/// Margin between the sphere of the station and the reach of the ship, m.
const MARGIN: f64 = 15.0;
/// The corridor is entered this far outside the sphere, m.
const GATE: f64 = 10.0;
/// Within this distance of the corridor's line the ship is in it, m.
const IN_CORRIDOR: f64 = 4.0;
/// Fastest speed of the approach, m/s.
const FASTEST: f64 = 10.0;
/// Share of the fine thrusters the approach plans its braking with.
const BRAKE: f64 = 0.4;
/// Largest step round the station from one aim to the next, rad.
const STEP_ROUND: f64 = 35.0 * std::f64::consts::PI / 180.0;
/// Time in s in which a difference of speed is taken out.
const SETTLE: f64 = 1.0;

/// Where the approach stands.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Part {
    /// Going round the station to the corridor of the port.
    #[default]
    Round,
    /// In the corridor, on the way in to the holding point.
    In,
}

/// Radius in m of the sphere round the station that the centre of the ship keeps out of.
pub fn clear_radius(docking: &Docking) -> f64 {
    Site::of(&docking.station).radius() + docking.ship.spec().hull.reach() + MARGIN
}

/// The centre of the ship in the station frame while it is docked at the port, m.
pub fn docked_centre(docking: &Docking) -> Vec3 {
    let port = docking.port;
    let up = port.nose.cross(port.axis);
    let hatch = docking.hatch_of_ship().position;
    port.position - (port.nose * hatch.x + port.axis * hatch.y + up * hatch.z)
}

/// How far out along the port axis the corridor reaches the sphere, from the docked centre, m.
pub fn corridor_length(docking: &Docking) -> f64 {
    let (from, axis) = (docked_centre(docking), docking.port.axis);
    let radius = clear_radius(docking) + GATE;
    let along = from.dot(axis);
    let beside = from.dot(from) - along * along;
    ((radius * radius - beside).max(0.0).sqrt() - along).max(HOLD)
}

/// Whether the ship at the hatch position `pos` in the port axes (as [`View::pos`]) can be left to
/// a docking program: in front of the port, not far out and within a cone around the axis.
pub fn in_front(pos: Vec3) -> bool {
    let aside = pos.x.hypot(pos.z);
    pos.y >= 3.0 && pos.length() <= 250.0 && aside <= pos.y + 10.0
}

/// The centre of the ship in the station frame, m, and its velocity there, m/s.
pub fn place(docking: &Docking, vessel: &Vessel) -> (Vec3, Vec3) {
    let (state, attitude) = (vessel.state(), vessel.attitude());
    let station = docking.station.attitude(state.t);
    let turn: Quat = station.inverse() * attitude;
    let hatch = docking.hatch(state, attitude) + docking.port.position;
    let centre = hatch - turn.rotate(docking.hatch_of_ship().position);
    let relative = docking.relative(state, attitude, Vec3::ZERO);
    (centre, turn.rotate(relative.velocity))
}

/// Distance of the origin from the straight way from `a` to `b`.
fn nearest(a: Vec3, b: Vec3) -> f64 {
    let way = b - a;
    let k = (-a.dot(way) / way.dot(way).max(f64::MIN_POSITIVE)).clamp(0.0, 1.0);
    (a + way * k).length()
}

/// Where to aim next from `centre`, how fast at most, and whether that is the end of a straight
/// run, where the ship comes to rest.
fn aim(docking: &Docking, centre: Vec3, part: Part) -> (Vec3, f64, bool) {
    let (from, axis) = (docked_centre(docking), docking.port.axis);
    if part == Part::In {
        return (from + axis * HOLD, FASTEST, true);
    }
    let radius = clear_radius(docking);
    // Inside the sphere: out along the corridor of the port one is in, else straight away from
    // the middle line of the station.
    if centre.length() < radius {
        for &port in Site::of(&docking.station).ports() {
            let other = Docking { port, ..*docking };
            let (start, axis) = (docked_centre(&other), port.axis);
            let along = (centre - start).dot(axis);
            if along > -2.0 && (centre - start - axis * along).length() < 3.0 * IN_CORRIDOR {
                return (start + axis * (corridor_length(&other) + 2.0 * GATE), 2.0, false);
            }
        }
        let away = Vec3::new(0.0, centre.y, centre.z);
        let away = if away.length() > 1.0 { away.normalize() } else { Vec3::new(0.0, 0.0, 1.0) };
        return (centre + away * radius, 1.5, false);
    }
    let gate = from + axis * corridor_length(docking);
    let speed = (2.0 * BRAKE * docking.ship.spec().dock_accel * (centre.length() - radius)).sqrt();
    if nearest(centre, gate) >= radius - 0.5 {
        return (gate, FASTEST, true);
    }
    let (here, there) = (centre.normalize(), gate.normalize());
    let angle = here.dot(there).clamp(-1.0, 1.0).acos();
    let mut across = there - here * here.dot(there);
    if across.length() < 1e-6 {
        // Straight behind: round over the top.
        across = Vec3::new(0.0, 0.0, 1.0) - here * here.z;
    }
    if across.length() < 1e-6 {
        across = Vec3::new(0.0, 1.0, 0.0) - here * here.y;
    }
    let (s, c) = angle.min(STEP_ROUND).sin_cos();
    let next = here * c + across.normalize() * s;
    (next * (1.15 * (radius + GATE)), speed.max(1.0), false)
}

/// One control step of the approach: the inputs that fly on, and the part of the way the ship is
/// on afterwards; `None` once it rests at the holding point. The ship turns itself into the
/// docked attitude meanwhile (`Docking::align`).
pub fn approach(docking: &Docking, vessel: &Vessel, part: Part) -> Option<(ManualInput, Part)> {
    let (centre, velocity) = place(docking, vessel);
    let (from, axis) = (docked_centre(docking), docking.port.axis);
    let along = (centre - from).dot(axis);
    let aside = (centre - from - axis * along).length();
    let length = corridor_length(docking);
    let entered = aside < IN_CORRIDOR && along > 0.0 && along < length + 2.0 * GATE;
    // Once in, the ship stays in while it is not far off the line.
    let stays = part == Part::In && aside < 3.0 * IN_CORRIDOR;
    let part = if entered || stays { Part::In } else { Part::Round };
    let (goal, fastest, stop) = aim(docking, centre, part);
    let to = goal - centre;
    let distance = to.length();
    if part == Part::In && distance < 1.5 && velocity.length() < 0.15 {
        let turn = docking.relative(vessel.state(), vessel.attitude(), Vec3::ZERO).turn;
        if turn.length() < 3f64.to_radians() && vessel.rates().length() < 0.5f64.to_radians() {
            return None;
        }
    }
    let accel = docking.ship.spec().dock_accel;
    let mut speed = fastest.min(0.12 * distance);
    if stop {
        speed = speed.min((2.0 * BRAKE * accel * distance).sqrt());
    }
    let wanted = to * (speed / distance.max(1e-9));
    let push = (wanted - velocity) * (1.0 / (accel * SETTLE));
    let push = if push.length() > 1.0 { push.normalize() } else { push };
    let station = docking.station.attitude(vessel.state().t);
    let translate = vessel.attitude().inverse().rotate(station.rotate(push));
    Some((ManualInput { translate, ..ManualInput::default() }, part))
}

/// The bought docking program: from the holding point straight in, slower near the port and back
/// out a little if it is off the axis or tilted there. The ship turns itself (`Docking::align`).
pub fn last_metres(view: &View) -> Order {
    let (p, v) = (view.pos, view.velocity);
    let centred = p.x.hypot(p.z) < 0.25 && view.turn.length() < 3.0;
    let forward = if centred || p.y > 12.0 {
        -(0.06 * p.y).clamp(0.12, 0.4)
    } else {
        // Wait in front of the port until the ship is in the middle.
        (0.06 * (8.0 - p.y)).clamp(-0.4, 0.4)
    };
    let wanted = [(-0.1 * p.x).clamp(-0.6, 0.6), forward, (-0.1 * p.z).clamp(-0.6, 0.6)];
    let push =
        [(wanted[0] - v.x), (wanted[1] - v.y), (wanted[2] - v.z)].map(|d| d / view.push_accel);
    Order::Steer { turn: [0.0; 3], push, thrust: 0.0 }
}
