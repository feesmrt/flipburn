//! The other ships. Their [`Timetable`] is a pure function of a seed, the stations of the journey
//! and the time: where a ship is at any instant follows without walking through its earlier
//! flights.
//!
//! Time is cut into slots of [`SLOT`] seconds. The [`SHIPS`] ships form three groups whose slot
//! boundaries are a third of a slot apart. Around a boundary a ship lies docked; between two
//! boundaries it flies from one station to the next. Harbor 1 is on every second stop, so each
//! flight leads from or to the Earth. Which berth a ship takes at a boundary follows from seed,
//! group and boundary alone, and the four ships of a group always take different berths; as no two
//! groups are ever docked at once, a port never has two of them.
//!
//! A flight is a flip and burn in a straight line between the two moving places, with a coast in
//! the middle so that it ends exactly on time: accelerate for `tau`, coast, brake for `tau`. Where
//! that line would pass too close to the Sun or a planet, the departure and arrival are moved by
//! some hours or the line is bent sideways ([`Leg`]). The first and last [`UNDOCK`] seconds are
//! spent along the port axis.
//!
//! The one thing from outside is where the player has been: [`Hold`]s of a port. A ship whose port
//! the player held when it began to come in takes another one, or waits off the station if its
//! size would not fit beside the player's ship.

use crate::{defence::swarm, fleet::design, scene::slerp, station::Site, trade::market};
use sim::{AU, Body, G0, Quat, ShipId, State, Station, Vec3, docking::Docking, time::DAY};
use std::{cell::RefCell, collections::HashMap};

pub mod give_way;
mod voyage;

pub use voyage::{GREETING_RANGE, Greeting, TAKEN_HINT, Traffic};

#[cfg(test)]
mod tests;

/// How many other ships there are.
pub const SHIPS: usize = 12;
/// Seconds between two stays of a ship.
pub const SLOT: f64 = 30.0 * DAY;
/// Groups of ships; their boundaries lie `SLOT / GROUPS` apart.
const GROUPS: usize = 3;
/// A ship arrives and leaves between this and [`STAY_MOST`] seconds before and after its boundary.
const STAY_LEAST: f64 = DAY;
const STAY_MOST: f64 = 3.5 * DAY;
/// Seconds from the port to the point where the engine starts, and back.
pub const UNDOCK: f64 = 900.0;
/// Distance of that point from the port along its axis, m.
pub const OUT: f64 = 1500.0;
/// Departure and arrival are moved by multiples of this to find a free way.
const SHIFT: f64 = 5_500.0;
const SHIFTS: u64 = 16;
/// Least and most the engine gives, m/s².
pub const THRUST_LEAST: f64 = 0.05 * G0;
/// The most.
pub const THRUST_MOST: f64 = 0.3 * G0;
/// No flight passes the Sun closer than this, m.
pub const SUN_CLEAR: f64 = 0.15 * AU;
/// Nor a planet or asteroid closer than this many of its radii.
pub const PLANET_CLEAR: f64 = 1.5;
/// Sideways bends of the line, m; tried in this order.
const BENDS: [f64; 7] = [0.0, 0.2, -0.2, 0.4, -0.4, 0.6, -0.6];
/// Seconds the ship takes to turn at the ends of a burn.
const TURN: f64 = 120.0;
/// Seconds of the flip before braking.
const FLIP: f64 = 300.0;
/// The berths of a boundary: even places are Harbor 1.
const BERTHS: [Site; 6] =
    [Site::Harbor1, Site::Depot2, Site::Harbor1, Site::CeresPort, Site::Harbor1, Site::VestaPost];
/// The types of the ships, in turn.
const TYPES: [ShipId; 4] = [ShipId::Swift, ShipId::Kestrel, ShipId::Heron, ShipId::Albatross];
/// The names of the ships, all invented.
const NAMES: [&str; SHIPS] = [
    "Amaranth",
    "Brisalda",
    "Corvina",
    "Dunlin",
    "Elvetta",
    "Ferrolan",
    "Gisela Vaar",
    "Jacinta Roe",
    "Kittiwake",
    "Marisol Vey",
    "Nakuru",
    "Ottavia",
];

/// A number out of the parts that looks random.
fn hash(parts: &[u64]) -> u64 {
    swarm::seed(parts)
}

/// A number from 0 to 1 out of the parts.
fn unit(parts: &[u64]) -> f64 {
    (hash(parts) >> 11) as f64 / (1_u64 << 53) as f64
}

/// Smooth step from 0 to 1.
fn smooth(x: f64) -> f64 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// Name of ship `k`.
pub fn name(k: usize) -> &'static str {
    NAMES[k % SHIPS]
}

/// Type of ship `k`.
pub fn kind(k: usize) -> ShipId {
    TYPES[k % TYPES.len()]
}

/// The port of the player's that the timetable gives way to, from `from` to `to` (`None`: still).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hold {
    /// The station.
    pub site: Site,
    /// Index into [`Site::ports`].
    pub port: usize,
    /// Since when, s since J2000.
    pub from: f64,
    /// Until when.
    pub to: Option<f64>,
}

impl Hold {
    fn covers(&self, site: Site, port: usize, t: f64) -> bool {
        self.site == site && self.port == port && self.from <= t && self.to.is_none_or(|to| t <= to)
    }
}

/// One stay at a station.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Visit {
    /// The station.
    pub site: Site,
    /// The port of the stay.
    pub port: usize,
    /// The ship stays off the station at [`OUT`] from the port: it does not fit beside the
    /// player's ship.
    pub waits: bool,
}

/// One flight as it is planned, without the ports.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Leg {
    /// The engine starts, s since J2000.
    pub t0: f64,
    /// The engine stops, with the ship [`OUT`] from its port.
    pub t1: f64,
    /// Length of each burn, s.
    pub tau: f64,
    /// Sideways bend at the middle of the way, m; zero: straight.
    pub bend: Vec3,
}

/// What a ship is doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// Clamped to its port, or waiting off it.
    Docked,
    /// Moving out along the port axis.
    Leaving,
    /// Under way.
    Flying,
    /// Coming in along the port axis.
    Arriving,
}

/// A ship at one instant.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sail {
    /// Which ship, 0 to [`SHIPS`] - 1.
    pub ship: usize,
    /// Heliocentric place, m.
    pub pos: Vec3,
    /// Heliocentric velocity, m/s.
    pub vel: Vec3,
    /// Body to ecliptic.
    pub attitude: Quat,
    /// Acceleration of the main engine, ecliptic, m/s²; zero while it is off.
    pub thrust: Vec3,
    /// What it is doing.
    pub phase: Phase,
    /// The stop it is at or comes from.
    pub from: Visit,
    /// The stop it goes to next (while docked or leaving) or is at.
    pub to: Visit,
    /// When it leaves the port (start of the undocking), s since J2000.
    pub departs: f64,
    /// When it is docked at `to`.
    pub arrives: f64,
    /// Distance from its port, m; infinite while flying.
    pub port_distance: f64,
    /// What it carries: a good and tonnes.
    pub cargo: (market::Good, u32),
}

impl Sail {
    /// The station it is at, while it is on or near its port.
    pub fn at(&self) -> Option<Visit> {
        match self.phase {
            Phase::Flying => None,
            // `from` is the stop it is at, also while coming in.
            _ => Some(self.from),
        }
    }

    /// Its port, if it is using one now.
    pub fn berth(&self) -> Option<(Site, usize)> {
        self.at().filter(|v| !v.waits).map(|v| (v.site, v.port))
    }

    /// Its type.
    pub fn kind(&self) -> ShipId {
        kind(self.ship)
    }

    /// Its name.
    pub fn name(&self) -> &'static str {
        name(self.ship)
    }
}

/// The planned flights computed so far; only a memory of what is a pure function anyway.
#[derive(Debug, Default)]
pub struct Legs {
    of: Option<(u64, [Station; 4])>,
    legs: HashMap<(usize, i64), Leg>,
}

/// The timetable of one journey.
#[derive(Clone, Copy)]
pub struct Timetable<'a> {
    /// Seed of the journey.
    pub seed: u64,
    /// The stations, in the order of [`Site::ALL`].
    pub stations: [Station; 4],
    /// The player's ship, which a timetable ship must not run into at a port.
    pub player: ShipId,
    /// The ports the player has held.
    pub holds: &'a [Hold],
    /// Flights computed before.
    pub memory: &'a RefCell<Legs>,
}

/// Where the ships of `a` and `b` lie along the nose axis at two ports of a depot, and whether
/// they are clear of each other.
fn fits(site: Site, a: (ShipId, usize), b: (ShipId, usize)) -> bool {
    // On Harbor 1 the two ports beside each other are far enough for every pair of ships.
    if site == Site::Harbor1 {
        return true;
    }
    let span = |(id, port): (ShipId, usize)| {
        let centre = site.ports()[port].position.x - id.spec().hatch.position.x;
        (centre + design(id).tail_x, centre + design(id).nose_x)
    };
    let (a, b) = (span(a), span(b));
    a.1 < b.0 || b.1 < a.0
}

impl Timetable<'_> {
    fn station(&self, site: Site) -> Station {
        let i = Site::ALL.iter().position(|&s| s == site).unwrap_or_default();
        self.stations[i]
    }

    fn group(k: usize) -> (usize, usize) {
        (k % GROUPS, k / GROUPS)
    }

    /// The boundary `n` of the group of ship `k`, s since J2000.
    fn boundary(&self, k: usize, n: i64) -> f64 {
        let (group, _) = Self::group(k);
        let phase = unit(&[self.seed, 1]) * SLOT;
        (n as f64 + group as f64 / GROUPS as f64) * SLOT + phase
    }

    /// The number of the last boundary of ship `k` at or before `t`.
    fn slot(&self, k: usize, t: f64) -> i64 {
        let n = ((t - self.boundary(k, 0)) / SLOT).floor() as i64;
        if self.boundary(k, n) > t { n - 1 } else { n }
    }

    /// The station and the port of ship `k` at boundary `n`, before the player is considered.
    fn berth(&self, k: usize, n: i64) -> (Site, usize) {
        let (group, j) = Self::group(k);
        let turn = n.rem_euclid(2) as usize
            + 2 * (hash(&[self.seed, 2, group as u64, n as u64]) % 3) as usize;
        let site = BERTHS[(turn + j) % BERTHS.len()];
        let h = hash(&[self.seed, 3, group as u64, n as u64]);
        let ports = site.ports().len();
        // The two ships at Harbor 1 take opposite ports.
        let port = match site {
            Site::Harbor1 => (h as usize % ports + 2 * (j / 2)) % ports,
            _ => (h as usize + k) % ports,
        };
        (site, port)
    }

    /// Seconds from the arrival to the boundary (`side` 0) or from the boundary to the departure.
    fn stay(&self, k: usize, n: i64, side: u64) -> f64 {
        STAY_LEAST + (STAY_MOST - STAY_LEAST) * unit(&[self.seed, 4, k as u64, n as u64, side])
    }

    /// Place and velocity of the ship docked at (`side`) a port of `site`, moved `out` m along the
    /// port axis, and its attitude.
    fn berthed(&self, k: usize, visit: Visit, out: f64, t: f64) -> (State, Quat) {
        let station = self.station(visit.site);
        let port = visit.site.ports()[visit.port];
        let docking = Docking { station, port, align: false, ship: kind(k) };
        let attitude = docking.attitude(t);
        let turn = station.attitude(t);
        let at = station.state(t);
        let pos = at.pos + turn.rotate(port.position + port.axis * out)
            - attitude.rotate(kind(k).spec().hatch.position);
        (State { t, pos, vel: at.vel }, attitude)
    }

    /// The flight of ship `k` from boundary `n` to the next one.
    pub fn leg(&self, k: usize, n: i64) -> Leg {
        let of = (self.seed, self.stations);
        {
            let mut memory = self.memory.borrow_mut();
            if memory.of != Some(of) || memory.legs.len() > 256 {
                memory.legs.clear();
                memory.of = Some(of);
            }
            if let Some(&leg) = memory.legs.get(&(k, n)) {
                return leg;
            }
        }
        let leg = self.plan(k, n);
        self.memory.borrow_mut().legs.insert((k, n), leg);
        leg
    }

    /// Searches departure, arrival and bend with a free way and a thrust the engine has.
    fn plan(&self, k: usize, n: i64) -> Leg {
        let from = self.berth(k, n);
        let to = self.berth(k, n + 1);
        let wanted = (0.08 + 0.12 * unit(&[self.seed, 5, k as u64, n as u64])) * G0;
        let end = |side: u64, c: u64| {
            let shift = c as f64 * SHIFT;
            let (site, port) = if side == 0 { from } else { to };
            let t = if side == 0 {
                self.boundary(k, n) + self.stay(k, n, 1) + UNDOCK + shift
            } else {
                self.boundary(k, n + 1) - self.stay(k, n + 1, 0) - UNDOCK - shift
            };
            self.berthed(k, Visit { site, port, waits: false }, OUT, t).0
        };
        let mut fallback = None;
        for bend in BENDS {
            for c in 0..SHIFTS {
                let (a, b) = (end(0, c), end(1, (c * 7 + 3) % SHIFTS));
                let bend = self.sideways(a, b, bend * AU);
                let Some(tau) = burn_length(a, b, bend, wanted) else { continue };
                let leg = Leg { t0: a.t, t1: b.t, tau, bend };
                fallback.get_or_insert(leg);
                if clear(a, b, leg, [from.0.body(), to.0.body()]) {
                    return leg;
                }
            }
        }
        // Not met by any timetable the tests look at: then the ship flies straight.
        fallback.unwrap_or_else(|| {
            let (a, b) = (end(0, 0), end(1, 3));
            Leg { t0: a.t, t1: b.t, tau: 0.5 * (b.t - a.t), bend: Vec3::ZERO }
        })
    }

    /// `size` metres across the line from `a` to `b`, away from the Sun.
    fn sideways(&self, a: State, b: State, size: f64) -> Vec3 {
        if size == 0.0 {
            return Vec3::ZERO;
        }
        let line = (b.pos - a.pos).normalize();
        let closest = a.pos - line * a.pos.dot(line);
        let mut away = closest.normalize();
        if away == Vec3::ZERO {
            away = line.cross(Vec3::Z).normalize();
        }
        away * size
    }

    /// When the visit of ship `k` at boundary `n` begins: the ship starts to come in.
    fn comes(&self, k: usize, n: i64) -> f64 {
        self.leg(k, n - 1).t1
    }

    /// The visit of ship `k` at boundary `n`.
    pub fn visit(&self, k: usize, n: i64) -> Visit {
        let (site, port) = self.berth(k, n);
        let plain = Visit { site, port, waits: false };
        if self.holds.iter().all(|h| h.site != site || h.port != port) {
            return plain;
        }
        let a = self.comes(k, n);
        if !self.holds.iter().any(|h| h.covers(site, port, a)) {
            return plain;
        }
        // The player has the port: the next one, which at Harbor 1 the partner never uses.
        let other = (port + 1) % site.ports().len();
        let waits = !fits(site, (kind(k), other), (self.player, port));
        Visit { site, port: other, waits }
    }

    /// The good ship `k` takes on at boundary `n`, and how many tonnes.
    pub fn cargo(&self, k: usize, n: i64) -> (market::Good, u32) {
        cargo(self.seed, self.berth(k, n).0, k, n)
    }

    /// Ship `k` at time `t` (s since J2000).
    pub fn sail(&self, k: usize, t: f64) -> Sail {
        let n = self.slot(k, t);
        let leg = self.leg(k, n);
        let (from, to) = (self.visit(k, n), self.visit(k, n + 1));
        let resting = |v: Visit| if v.waits { OUT } else { 0.0 };
        // At which end of the flight the ship is, and how far from its port.
        let (phase, here, distance) = if t < leg.t0 - UNDOCK {
            (Phase::Docked, from, resting(from))
        } else if t < leg.t0 {
            let share = smooth((t - (leg.t0 - UNDOCK)) / UNDOCK);
            (Phase::Leaving, from, resting(from) + (OUT - resting(from)) * share)
        } else if t < leg.t1 {
            (Phase::Flying, from, f64::INFINITY)
        } else if t < leg.t1 + UNDOCK {
            let share = smooth((t - leg.t1) / UNDOCK);
            (Phase::Arriving, to, OUT + (resting(to) - OUT) * share)
        } else {
            (Phase::Docked, to, resting(to))
        };
        let arrived = matches!(phase, Phase::Arriving) || (phase == Phase::Docked && t > leg.t0);
        let (visit_n, next) = if arrived { (n + 1, leg) } else { (n, leg) };
        let cargo = self.cargo(k, visit_n);
        let mut sail = Sail {
            ship: k,
            pos: Vec3::ZERO,
            vel: Vec3::ZERO,
            attitude: Quat::identity(),
            thrust: Vec3::ZERO,
            phase,
            from: here,
            to: if arrived { self.visit(k, n + 2) } else { to },
            departs: next.t0 - UNDOCK,
            arrives: next.t1 + UNDOCK,
            port_distance: distance,
            cargo,
        };
        // A ship that has arrived looks forward to its next flight.
        if arrived && phase == Phase::Docked {
            let onward = self.leg(k, n + 1);
            (sail.departs, sail.arrives) = (onward.t0 - UNDOCK, onward.t1 + UNDOCK);
        }
        if phase != Phase::Flying {
            let (state, attitude) = self.berthed(k, here, distance, t);
            (sail.pos, sail.vel, sail.attitude) = (state.pos, state.vel, attitude);
            // The speed along the axis.
            let (begin, whole) = match phase {
                Phase::Leaving => (leg.t0 - UNDOCK, OUT - resting(here)),
                Phase::Arriving => (leg.t1, resting(here) - OUT),
                _ => (0.0, 0.0),
            };
            if whole != 0.0 {
                let x = ((t - begin) / UNDOCK).clamp(0.0, 1.0);
                let rate = whole * 6.0 * x * (1.0 - x) / UNDOCK;
                let axis = here.site.ports()[here.port].axis;
                sail.vel += self.station(here.site).attitude(t).rotate(axis) * rate;
            }
            // Coming in: turning from the braking attitude.
            if phase == Phase::Arriving && t < leg.t1 + TURN {
                let (a, b) = self.ends(k, from, to, leg);
                let (_, brake) = burns(a, b, leg.tau);
                let share = smooth((t - leg.t1) / TURN);
                sail.attitude = slerp(facing(brake), attitude, share);
            }
            return sail;
        }
        let (a, b) = self.ends(k, from, to, leg);
        let (pos, vel, thrust) = fly(a, b, leg, t);
        let (boost, brake) = burns(a, b, leg.tau);
        let (u, whole) = (t - leg.t0, leg.t1 - leg.t0);
        let flip = whole - leg.tau - FLIP;
        let attitude = if u < TURN {
            let start = self.berthed(k, from, OUT, leg.t0).1;
            slerp(start, facing(boost), smooth(u / TURN))
        } else if u < flip {
            facing(boost)
        } else {
            slerp(facing(boost), facing(brake), smooth((u - flip) / FLIP))
        };
        (sail.pos, sail.vel, sail.thrust, sail.attitude) = (pos, vel, thrust, attitude);
        sail
    }

    /// The two ends of a flight.
    fn ends(&self, k: usize, from: Visit, to: Visit, leg: Leg) -> (State, State) {
        (self.berthed(k, from, OUT, leg.t0).0, self.berthed(k, to, OUT, leg.t1).0)
    }

    /// Where every ship is at `t`.
    pub fn sails(&self, t: f64) -> [Sail; SHIPS] {
        std::array::from_fn(|k| self.sail(k, t))
    }
}

/// Nose along the thrust.
fn facing(dir: Vec3) -> Quat {
    Quat::look_along(dir, Vec3::Z)
}

/// The accelerations of the two burns of `tau` seconds from `a` to `b`, without a bend: they
/// meet place and velocity at both ends.
fn burns(a: State, b: State, tau: f64) -> (Vec3, Vec3) {
    let whole = b.t - a.t;
    let dv = b.vel - a.vel;
    let way = b.pos - a.pos - a.vel * whole;
    let boost = (way - dv * (0.5 * tau)) * (1.0 / (tau * (whole - tau)));
    (boost, dv * (1.0 / tau) - boost)
}

/// Value, first and second derivative (per share of the flight) of the shape of a bend: 0 with
/// no speed at both ends, 1 in the middle.
fn hump(s: f64) -> (f64, f64, f64) {
    let q = s * (1.0 - s);
    let dq = 1.0 - 2.0 * s;
    (64.0 * q.powi(3), 192.0 * q * q * dq, 192.0 * (2.0 * q * dq * dq - 2.0 * q * q))
}

/// Place, velocity and engine acceleration of a flight at `t` between its start and end.
pub fn fly(a: State, b: State, leg: Leg, t: f64) -> (Vec3, Vec3, Vec3) {
    let tau = leg.tau;
    let whole = b.t - a.t;
    let u = (t - a.t).clamp(0.0, whole);
    let (boost, brake) = burns(a, b, tau);
    let (mut pos, mut vel, thrust) = if u <= tau {
        (a.pos + a.vel * u + boost * (0.5 * u * u), a.vel + boost * u, boost)
    } else if u < whole - tau {
        let speed = a.vel + boost * tau;
        let pos = a.pos + a.vel * tau + boost * (0.5 * tau * tau) + speed * (u - tau);
        (pos, speed, Vec3::ZERO)
    } else {
        let w = whole - u;
        (b.pos - b.vel * w + brake * (0.5 * w * w), b.vel - brake * w, brake)
    };
    if leg.bend != Vec3::ZERO {
        let (v, d, _) = hump(u / whole);
        pos += leg.bend * v;
        vel += leg.bend * (d / whole);
    }
    (pos, vel, thrust)
}

/// The acceleration the hull feels at `u` seconds of a burn: engine and bend together.
fn felt(burn: Vec3, bend: Vec3, u: f64, whole: f64) -> f64 {
    (burn + bend * (hump(u / whole).2 / (whole * whole))).length()
}

/// The burn length whose thrust lies within the engine's range and comes closest to `wanted`.
fn burn_length(a: State, b: State, bend: Vec3, wanted: f64) -> Option<f64> {
    const STEPS: i32 = 200;
    const SHORTEST: f64 = 3_000.0;
    let whole = b.t - a.t;
    let (least, most) = (1.04 * THRUST_LEAST, 0.97 * THRUST_MOST);
    let ratio = (2.0 * SHORTEST / whole).powf(1.0 / f64::from(STEPS));
    let mut best: Option<(f64, f64)> = None;
    for i in 0..=STEPS {
        let tau = 0.5 * whole * ratio.powi(i);
        let (boost, brake) = burns(a, b, tau);
        let (x, y) = (boost.length(), brake.length());
        let off = (x.max(y) - wanted).abs();
        if x.min(y) < least || x.max(y) > most || best.is_some_and(|best| best.0 <= off) {
            continue;
        }
        let within = (0..=8).all(|j| {
            let u = tau * f64::from(j) / 8.0;
            let first = felt(boost, bend, u, whole);
            let last = felt(brake, bend, whole - u, whole);
            [first, last].iter().all(|&g| (least..=most).contains(&g))
        });
        if within {
            best = Some((off, tau));
        }
    }
    best.map(|best| best.1)
}

/// The distance from the origin of the segment from `p` to `q`.
fn segment(p: Vec3, q: Vec3) -> f64 {
    let way = q - p;
    let share = (-p.dot(way) / way.dot(way).max(f64::MIN_POSITIVE)).clamp(0.0, 1.0);
    (p + way * share).length()
}

/// Samples of a flight in [`clear`].
const SAMPLES: u32 = 500;

/// Whether the flight keeps away from the Sun, the planets and the two bodies of its ends.
fn clear(a: State, b: State, leg: Leg, ends: [Body; 2]) -> bool {
    let bodies =
        Body::ALL.into_iter().filter(|body| !Body::SMALL.contains(body) || ends.contains(body));
    let bodies: Vec<(Body, f64)> = bodies
        .map(|body| {
            let least = if body == Body::Sun { SUN_CLEAR } else { PLANET_CLEAR * body.radius() };
            (body, least)
        })
        .collect();
    let mut last: Vec<Vec3> = Vec::with_capacity(bodies.len());
    for i in 0..=SAMPLES {
        // Dense at both ends, where the ship is close to a planet.
        let t = a.t + (b.t - a.t) * smooth(f64::from(i) / f64::from(SAMPLES));
        let pos = fly(a, b, leg, t).0;
        for (j, &(body, least)) in bodies.iter().enumerate() {
            let off = pos - body.position(t);
            match last.get_mut(j) {
                Some(before) => {
                    if segment(*before, off) < least {
                        return false;
                    }
                    *before = off;
                }
                None => last.push(off),
            }
        }
    }
    true
}

/// What ship `k` takes on at boundary `n` at `site`: something that is cheap there.
fn cargo(seed: u64, site: Site, k: usize, n: i64) -> (market::Good, u32) {
    let nature = market::market_of(site).nature;
    let cheap: Vec<market::Good> =
        market::Good::ALL.into_iter().filter(|g| nature[g.index()] < 1.0).collect();
    let h = hash(&[seed, 6, k as u64, n as u64]);
    let good = cheap[h as usize % cheap.len()];
    let hold = kind(k).spec().hold / 1e3;
    let share = 0.3 + 0.6 * unit(&[seed, 7, k as u64, n as u64]);
    (good, (hold * share).ceil() as u32)
}

/// Half of what a ship brought or took is made up after this many seconds.
const SUPPLY_HALF_LIFE: f64 = 10.0 * DAY;

/// What the other ships have brought to `site` and not yet been used up, in tonnes per good in the
/// order of [`market::Good::ALL`]; negative: taken away. A function of the seed and the time alone
/// (the hours a flight is moved by are left out).
pub fn supply(seed: u64, site: Site, t: f64) -> [f64; market::GOODS] {
    let memory = RefCell::default();
    let stations = [Station::circular(Body::Earth, 0.0, 1e7, Vec3::new(1.0, 0.0, 0.0), Vec3::Z); 4];
    let table = Timetable { seed, stations, player: ShipId::Kestrel, holds: &[], memory: &memory };
    let mut out = [0.0; market::GOODS];
    let mut add = |good: market::Good, k: usize, n: i64, since: f64, sign: f64| {
        if since < 0.0 {
            return;
        }
        let amount = good.lot() * (0.04 + 0.06 * unit(&[seed, 8, k as u64, n as u64]));
        out[good.index()] +=
            sign * amount * (-std::f64::consts::LN_2 * since / SUPPLY_HALF_LIFE).exp();
    };
    for k in 0..SHIPS {
        let slot = table.slot(k, t);
        for n in slot - 2..=slot + 1 {
            if table.berth(k, n).0 != site {
                continue;
            }
            let (arrived, left) = (
                table.boundary(k, n) - table.stay(k, n, 0),
                table.boundary(k, n) + table.stay(k, n, 1),
            );
            let brought = cargo(seed, table.berth(k, n - 1).0, k, n - 1).0;
            add(brought, k, n, t - arrived, 1.0);
            add(cargo(seed, site, k, n).0, k, n, t - left, -1.0);
        }
    }
    out
}
