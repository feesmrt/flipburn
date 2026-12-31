//! What would happen if: a flight computed ahead with a list of burns, the closest approach to a
//! body, and the braking burn that ends in an orbit around it. Nothing here touches the ship; the
//! result depends on the given states and choices only.
//!
//! A [`Burn`] says when the main engine runs, how strong and where it points ([`Rule`]). [`fly`]
//! flies a list of them, the braking search [`braking`] looks for the one burn against the velocity
//! relative to the destination that ends captured, so that the same list can later be filled by
//! hand.
//!
//! The search flies many trial burns, so it uses a cheap model of the sky: the places of the bodies
//! are sampled once a day or less often and interpolated, gravity is that of all of them, the
//! thrust has a constant acceleration (the mass only matters for the propellant, after the rocket
//! equation). Steps are those of classical Runge-Kutta, shorter the faster things change.
//!
//! **The search.** A burn begins somewhere on the unpowered path (the coast) and ends as soon as the
//! ship is bound to the body with its highest point inside [`Goal::limit`]. Starting later moves
//! the place where the ship would stop further along its path, so whether a trial *overshoots*
//! (ends moving away, without a good orbit) switches only once with the start time: that is
//! bisected. The latest start that ends in an orbit that strikes nothing lies at this switch or
//! shortly before it, where the search then looks in short steps, and at last over the whole range.
//! The result is the latest such start to about one second.

use crate::{
    AU, Body, State, Vec3,
    ephemeris::faint,
    integrator::{Tolerance, dopri5_bounded},
    ship::Ship,
    time::DAY,
    track::hermite,
    vessel::orbit_floor,
};
use std::cell::RefCell;

/// How far the coast is followed to find the closest approach, in s.
pub const COAST_REACH: f64 = 400.0 * DAY;
/// Start of a burn is found to this many seconds.
const TOLERANCE: f64 = 1.0;
/// Step attempts allowed for one piece of the extended coast.
const ATTEMPTS: u64 = 4000;
/// A coast that passes further than this many limits is given up without a search.
const FAR: f64 = 2.0;
/// Short steps back from the switch before the whole range is searched.
const NEAR_STEPS: u32 = 12;
/// Samples of the whole range.
const WIDE_STEPS: u32 = 24;
/// The lowest point asked for is at most this many radii from the centre.
const COMFORT: f64 = 1.25;
/// A burn longer than this is given up, in s.
const LONGEST: f64 = 200.0 * DAY;

/// Where a burn points.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rule {
    /// Against the velocity relative to [`Burn::body`] (retrograde).
    AgainstVelocity,
}

/// One burn of the main engine.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Burn {
    /// Time of ignition in s since J2000.
    pub start: f64,
    /// Time of cut-off in s since J2000.
    pub end: f64,
    /// Acceleration in m/s², constant over the burn.
    pub accel: f64,
    /// The body the rule refers to.
    pub body: Body,
    /// Where the nose points.
    pub rule: Rule,
}

/// A path with burns.
#[derive(Clone, Debug)]
pub struct Flight {
    /// The nodes, in time order, from the start to `t_end` or to the strike.
    pub path: Vec<State>,
    /// Propellant left at the end in kg; zero if it ran out, the path then coasts on from there.
    pub propellant: f64,
    /// The body struck, if one was.
    pub strike: Option<Body>,
}

/// The closest approach of a path to a body.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Approach {
    /// Time in s since J2000.
    pub t: f64,
    /// Distance from the centre of the body in m.
    pub distance: f64,
    /// Speed relative to the body in m/s.
    pub speed: f64,
    /// State of the ship there, heliocentric.
    pub state: State,
    /// The path only moves away: the nearest point is its start.
    pub receding: bool,
}

/// What the braking burn shall end in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Goal {
    /// The body to be captured by.
    pub body: Body,
    /// Largest distance of the highest point from the centre in m.
    pub limit: f64,
    /// A wider limit for [`burn_now`], when the narrow one can no longer be met.
    pub wide: f64,
}

/// An orbit around the body, as distances from its centre in m.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Extent {
    /// Lowest point.
    pub low: f64,
    /// Highest point.
    pub high: f64,
}

/// A braking burn that works.
#[derive(Clone, Debug)]
pub struct Braking {
    /// The burns to fly, in order; here one.
    pub burns: Vec<Burn>,
    /// The path during the burns, from the ignition to the cut-off.
    pub path: Vec<State>,
    /// The orbit at the cut-off.
    pub orbit: Extent,
    /// Propellant left at the cut-off in kg.
    pub propellant: f64,
}

impl Braking {
    /// State at the cut-off.
    pub fn end(&self) -> State {
        self.path[self.path.len() - 1]
    }
}

/// Why there is no braking burn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Refusal {
    /// The last moment has passed, or none would be in time. With `full` the whole thrust of the
    /// ship would still do.
    TooLate {
        /// The full thrust would still be in time.
        full: bool,
    },
    /// The tank does not hold enough; `missing` in kg.
    Propellant {
        /// Propellant lacking.
        missing: f64,
    },
    /// The path passes the body too far away, `distance` from its centre in m.
    TooFar {
        /// Closest distance.
        distance: f64,
    },
    /// The path, or every orbit one could brake into, strikes this body.
    Hits(Body),
}

/// Places and velocities of the bodies, sampled when asked for and interpolated in between.
struct Sky {
    t0: f64,
    nodes: RefCell<[Vec<Option<State>>; Body::ALL.len()]>,
    /// Numbers in [`Body::ALL`] of the bodies whose gravity and surface count.
    near: Vec<usize>,
}

/// A body whose gravity counts only if the path comes this close to it, in m.
const NOTICED: f64 = 0.1 * AU;

/// Places of the bodies that count at one time.
type Places = [Vec3; Body::ALL.len()];

/// Spacing of the samples in s: short enough for errors of a few km.
fn spacing(body: Body) -> f64 {
    match body {
        Body::Mercury | Body::Earth | Body::Moon => DAY,
        Body::Venus | Body::Mars => 2.0 * DAY,
        Body::Ceres | Body::Vesta | Body::Pallas | Body::Hygiea => 2.0 * DAY,
        _ => 16.0 * DAY,
    }
}

impl Sky {
    /// The sky from the first node of `path` on. The Sun, `body`, the Earth with its Moon and
    /// Jupiter count, other bodies only if the path comes near them.
    fn new(path: &[State], body: Body) -> Self {
        let t0 = path[0].t;
        let mut sky = Self { t0, nodes: Default::default(), near: Vec::new() };
        let always = [Body::Sun, body, Body::Earth, Body::Moon, Body::Jupiter];
        sky.near = (0..Body::ALL.len())
            .filter(|&i| {
                always.contains(&Body::ALL[i])
                    || path.iter().any(|s| (s.pos - Body::ALL[i].position(s.t)).length() < NOTICED)
            })
            .collect();
        sky
    }

    fn node(&self, i: usize, body: Body, k: usize) -> State {
        let mut nodes = self.nodes.borrow_mut();
        let list = &mut nodes[i];
        if list.len() <= k {
            list.resize(k + 1, None);
        }
        *list[k].get_or_insert_with(|| body.state(self.t0 + k as f64 * spacing(body)))
    }

    /// Place and velocity of body number `i` of [`Body::ALL`] at `t`; for times before the start,
    /// those at the start.
    fn state(&self, i: usize, t: f64) -> State {
        let body = Body::ALL[i];
        if body == Body::Sun {
            return State { t, pos: Vec3::ZERO, vel: Vec3::ZERO };
        }
        let h = spacing(body);
        let k = ((t - self.t0) / h).max(0.0).floor();
        let (a, b) = (self.node(i, body, k as usize), self.node(i, body, k as usize + 1));
        hermite(a, b, t.max(a.t))
    }

    fn of(&self, body: Body, t: f64) -> State {
        self.state(index(body), t)
    }

    fn places(&self, t: f64) -> Places {
        let mut out = [Vec3::ZERO; Body::ALL.len()];
        for &i in &self.near {
            out[i] = self.state(i, t).pos;
        }
        out
    }

    /// Gravity with the indirect terms, damped deep inside a body.
    fn gravity(&self, places: &Places, pos: Vec3) -> Vec3 {
        let mut acc = Vec3::ZERO;
        for &i in &self.near {
            let (body, at) = (Body::ALL[i], places[i]);
            let d = at - pos;
            let core = 0.5 * body.radius();
            // As the flight takes them, see [`faint`].
            if body.is_small() {
                acc += faint(body, if d.dot(d) < core * core { d.normalize() * core } else { d });
                continue;
            }
            let r2 = d.dot(d).max(core * core);
            acc += d * (body.mu() / (r2 * r2.sqrt()));
            if body != Body::Sun {
                let r2 = at.dot(at);
                acc += at * (-body.mu() / (r2 * r2.sqrt()));
            }
        }
        acc
    }

    /// The body that the straight piece from `a` to `b` runs into, with the places at both times.
    fn struck(&self, a: (Vec3, &Places), b: (Vec3, &Places)) -> Option<Body> {
        self.near.iter().find_map(|&i| {
            let body = Body::ALL[i];
            let p = a.0 - a.1[i];
            let d = b.0 - b.1[i] - p;
            let k = (-p.dot(d) / d.dot(d).max(f64::MIN_POSITIVE)).clamp(0.0, 1.0);
            let off = p + d * k;
            (off.dot(off) < body.radius() * body.radius()).then_some(body)
        })
    }
}

fn index(body: Body) -> usize {
    Body::ALL.iter().position(|&b| b == body).unwrap_or(0)
}

/// Acceleration by a burn at the velocity `vel`, the body moving at `body`.
fn thrust(burn: &Burn, body: Vec3, vel: Vec3) -> Vec3 {
    match burn.rule {
        Rule::AgainstVelocity => -(vel - body).normalize() * burn.accel,
    }
}

/// A state on a trial path with the places of the bodies at its time.
#[derive(Clone, Copy)]
struct Node {
    s: State,
    places: Places,
}

impl Node {
    fn new(sky: &Sky, s: State) -> Self {
        Self { s, places: sky.places(s.t) }
    }
}

/// One step of classical Runge-Kutta of length `h`.
fn step(sky: &Sky, from: &Node, h: f64, burn: Option<&Burn>) -> Node {
    let s = from.s;
    let (t, mid) = (s.t, s.t + 0.5 * h);
    let moving = |t: f64| burn.map_or(Vec3::ZERO, |b| sky.of(b.body, t).vel);
    let acc = |places: &Places, moving: Vec3, pos: Vec3, vel: Vec3| {
        sky.gravity(places, pos) + burn.map_or(Vec3::ZERO, |b| thrust(b, moving, vel))
    };
    let (half, end) = (sky.places(mid), sky.places(t + h));
    let (at_start, at_mid, at_end) = (moving(t), moving(mid), moving(t + h));
    let k1 = acc(&from.places, at_start, s.pos, s.vel);
    let v2 = s.vel + k1 * (0.5 * h);
    let k2 = acc(&half, at_mid, s.pos + s.vel * (0.5 * h), v2);
    let v3 = s.vel + k2 * (0.5 * h);
    let k3 = acc(&half, at_mid, s.pos + v2 * (0.5 * h), v3);
    let v4 = s.vel + k3 * h;
    let k4 = acc(&end, at_end, s.pos + v3 * h, v4);
    let next = State {
        t: t + h,
        pos: s.pos + (s.vel + (v2 + v3) * 2.0 + v4) * (h / 6.0),
        vel: s.vel + (k1 + (k2 + k3) * 2.0 + k4) * (h / 6.0),
    };
    Node { s: next, places: end }
}

/// A step length at which the path stays accurate: a part of the time in which the direction of
/// flight, the pull of a near body or the braked speed changes.
fn length(sky: &Sky, node: &Node, burn: Option<&Burn>) -> f64 {
    let s = node.s;
    let mut h: f64 = DAY;
    for &i in &sky.near {
        let body = Body::ALL[i];
        let d = (s.pos - node.places[i]).length().max(body.radius());
        // The bodies' own speeds are small against what makes a step long.
        let v = s.vel.length().max(1.0);
        h = h.min(0.2 * (d * d * d / body.mu()).sqrt()).min((0.2 * d / v).max(20.0));
    }
    if let Some(b) = burn {
        let v = (s.vel - sky.of(b.body, s.t).vel).length();
        h = h.min(0.25 * v / b.accel);
    }
    h.max(1.0)
}

/// Flies from `start` to `t_end` with these burns, which must be in time order and must not
/// overlap; the ship is the one that pays for them.
pub fn fly(start: State, burns: &[Burn], t_end: f64, mut ship: Ship) -> Flight {
    let body = burns.first().map_or(Body::Sun, |b| b.body);
    let sky = Sky::new(&[start], body);
    let mut path = vec![start];
    let mut node = Node::new(&sky, start);
    let mut strike = None;
    while node.s.t < t_end && strike.is_none() {
        let s = node.s;
        let burn = burns.iter().find(|b| s.t >= b.start && s.t < b.end && ship.propellant > 0.0);
        let mut h = length(&sky, &node, burn).min(t_end - s.t);
        let next_start = burns.iter().map(|b| b.start).filter(|&t| t > s.t);
        h = h.min(next_start.fold(f64::INFINITY, f64::min) - s.t);
        if let Some(b) = burn {
            h = h.min(b.end - s.t).min(ship.delta_v() / b.accel);
            if !ship.burn((b.accel * h).min(ship.delta_v())) {
                ship.propellant = 0.0;
            }
        }
        let next = step(&sky, &node, h.max(1e-3), burn);
        strike = sky.struck((s.pos, &node.places), (next.s.pos, &next.places));
        node = next;
        path.push(node.s);
    }
    Flight { path, propellant: ship.propellant, strike }
}

/// State at `t` on a path; outside it, its first or last node.
pub fn sample(path: &[State], t: f64) -> State {
    let i = path.partition_point(|s| s.t <= t);
    match (i.checked_sub(1).map(|i| path[i]), path.get(i)) {
        (Some(a), Some(&b)) => hermite(a, b, t),
        (Some(a), None) => a,
        _ => path[0],
    }
}

/// The closest approach of the path to `body`, looked for between the nodes, not only at them.
/// For a path that only moves away that is its start, with [`Approach::receding`].
pub fn closest_approach(path: &[State], body: Body) -> Option<Approach> {
    path.first()?;
    Some(approach_in(&Sky::new(path, body), path, body))
}

fn approach_in(sky: &Sky, path: &[State], body: Body) -> Approach {
    let relative = |s: State| {
        let b = sky.of(body, s.t);
        (s.pos - b.pos, s.vel - b.vel)
    };
    let radial = |s: State| {
        let (r, v) = relative(s);
        r.dot(v)
    };
    let mut best = (relative(path[0]).0.length(), path[0]);
    let mut take = |s: State| {
        let d = relative(s).0.length();
        if d < best.0 {
            best = (d, s);
        }
    };
    for w in path.windows(2) {
        take(w[1]);
        if radial(w[0]) < 0.0 && radial(w[1]) > 0.0 {
            let (mut a, mut b) = (w[0].t, w[1].t);
            for _ in 0..50 {
                let mid = 0.5 * (a + b);
                if radial(hermite(w[0], w[1], mid)) < 0.0 {
                    a = mid;
                } else {
                    b = mid;
                }
            }
            take(hermite(w[0], w[1], 0.5 * (a + b)));
        }
    }
    let (distance, state) = best;
    let speed = relative(state).1.length();
    let receding = state.t <= path[0].t && radial(path[0]) >= 0.0;
    Approach { t: state.t, distance, speed, state, receding }
}

/// Follows the unpowered path beyond its last node until it has passed `body` and moves clearly
/// away, at most [`COAST_REACH`] after its start. `true` if it ends at a body it strikes.
///
/// The added piece is computed more coarsely than the given path.
pub fn extend_coast(path: &mut Vec<State>, body: Body, limit: f64) -> Option<Body> {
    let first = *path.first()?;
    let sky = Sky::new(path, body);
    let end = first.t + COAST_REACH;
    let tolerance = Tolerance { pos: 1e3, vel: 1e-2 };
    let distance = |s: State| (s.pos - sky.of(body, s.t).pos).length();
    let mut nearest = path.iter().map(|&s| distance(s)).fold(f64::INFINITY, f64::min);
    let mut chunk = 2.0 * DAY;
    let mut last = *path.last()?;
    while last.t < end {
        let before = path.len();
        let to = (last.t + chunk).min(end);
        // Gives up on a path that would take too many steps, such as one around a body.
        let gravity = |t, p| sky.gravity(&sky.places(t), p);
        dopri5_bounded(last, to, tolerance, ATTEMPTS, gravity, |s| path.push(*s))?;
        for i in before..path.len() {
            nearest = nearest.min(distance(path[i]));
            let (a, b) = (path[i - 1], path[i]);
            if let Some(struck) = sky.struck((a.pos, &sky.places(a.t)), (b.pos, &sky.places(b.t))) {
                path.truncate(i + 1);
                return Some(struck);
            }
        }
        last = path[path.len() - 1];
        let away = sky.of(body, last.t);
        if distance(last) > 2.0 * nearest + 4.0 * limit
            && (last.pos - away.pos).dot(last.vel - away.vel) > 0.0
        {
            break;
        }
        chunk *= 1.6;
    }
    None
}

/// The orbit from place and velocity relative to the body; `None` if the ship is not bound.
pub fn extent(pos: Vec3, vel: Vec3, mu: f64) -> Option<Extent> {
    let r = pos.length();
    let inverse = 2.0 / r - vel.dot(vel) / mu;
    if inverse <= 0.0 {
        return None;
    }
    let h = pos.cross(vel);
    let e = (1.0 - h.dot(h) / mu * inverse).max(0.0).sqrt();
    let a = 1.0 / inverse;
    Some(Extent { low: a * (1.0 - e), high: a * (1.0 + e) })
}

/// How a trial burn ended.
enum Trial {
    /// Bound inside the limit, clear of everything.
    Good(Braking),
    /// Past the body and moving away without a good orbit: started too late.
    Late,
    /// Stopping before the body is reached: a later start may do.
    Short,
    /// Into the body, or into an orbit that would strike it.
    Other,
}

/// The burn from the state `from`, until the ship is bound inside `limit`.
struct Brake<'a> {
    sky: &'a Sky,
    body: Body,
    accel: f64,
    ship: Ship,
    limit: f64,
    /// Lowest acceptable lowest point.
    floor: f64,
}

impl Brake<'_> {
    /// Flies it. With `keep` the path of a good trial is recorded.
    fn run(&self, from: State, keep: bool) -> Trial {
        let burn = Burn {
            start: from.t,
            end: f64::INFINITY,
            accel: self.accel,
            body: self.body,
            rule: Rule::AgainstVelocity,
        };
        let relative = |s: State| {
            let b = self.sky.of(self.body, s.t);
            (s.pos - b.pos, s.vel - b.vel)
        };
        let captured = |s: State| {
            let (r, v) = relative(s);
            extent(r, v, self.body.mu()).filter(|o| o.high <= self.limit)
        };
        let receding = |s: State| {
            let (r, v) = relative(s);
            r.dot(v) > 0.0
        };
        let ended = |s: State| if receding(s) { Trial::Late } else { Trial::Short };
        let mut node = Node::new(self.sky, from);
        let mut before: Option<Node> = None;
        let mut path = Vec::new();
        let longest = (3.0 * relative(from).1.length() / self.accel + 20.0 * DAY).min(LONGEST);
        loop {
            let mut s = node.s;
            if keep {
                path.push(s);
            }
            if let Some(mut orbit) = captured(s) {
                if let Some(before) = before {
                    // The moment within the last step: the result must not depend on where the
                    // steps fell.
                    let (mut low, mut high) = (0.0, s.t - before.s.t);
                    for _ in 0..16 {
                        let mid = 0.5 * (low + high);
                        if captured(step(self.sky, &before, mid, Some(&burn)).s).is_some() {
                            high = mid;
                        } else {
                            low = mid;
                        }
                    }
                    s = step(self.sky, &before, high, Some(&burn)).s;
                    orbit = captured(s).unwrap_or(orbit);
                    if let Some(last) = path.last_mut() {
                        *last = s;
                    }
                }
                if orbit.low < self.floor {
                    return ended(s);
                }
                let dv = self.accel * (s.t - from.t);
                let mut ship = self.ship;
                if !ship.burn(dv) {
                    // Judged by the caller, from the time of the burn.
                    ship.propellant = 0.0;
                }
                let burns = vec![Burn { end: s.t, ..burn }];
                return Trial::Good(Braking { burns, path, orbit, propellant: ship.propellant });
            }
            let (r, v) = relative(s);
            if v.length() < 2.0 * self.accel || s.t - from.t > longest {
                return ended(s);
            }
            if r.length() > self.limit && receding(s) {
                return Trial::Late;
            }
            let h = length(self.sky, &node, Some(&burn));
            let next = step(self.sky, &node, h, Some(&burn));
            if self.sky.struck((s.pos, &node.places), (next.s.pos, &next.places)).is_some() {
                return Trial::Other;
            }
            before = Some(node);
            node = next;
        }
    }
}

/// Finds the latest start on the `coast` from which a burn at `accel` against the velocity
/// relative to the goal's body ends captured inside [`Goal::limit`], strikes nothing and leaves a
/// lowest point clear of the body. `full` is the largest acceleration the ship can give.
///
/// `coast` is the unpowered path from now, ending where it strikes a body (`strike`), and long
/// enough to pass the body ([`extend_coast`]).
pub fn braking(
    coast: &[State],
    strike: Option<Body>,
    goal: Goal,
    accel: f64,
    full: f64,
    ship: Ship,
) -> Result<Braking, Refusal> {
    let Goal { body, limit, .. } = goal;
    let Some(&now) = coast.first() else { return Err(Refusal::TooFar { distance: 0.0 }) };
    let sky = Sky::new(coast, body);
    let near = approach_in(&sky, coast, body);
    let floor = orbit_floor(body);
    if let Some(hit) = strike.filter(|&b| b == body || near.distance > FAR * limit) {
        return Err(Refusal::Hits(hit));
    }
    if near.distance < body.radius() {
        return Err(Refusal::Hits(body));
    }
    if near.distance > FAR * limit {
        return Err(Refusal::TooFar { distance: near.distance });
    }
    // Where the coast passes close, an orbit of about that lowest point will do.
    let floor = (0.7 * near.distance).clamp(floor, (COMFORT * body.radius()).max(floor));
    let brake = Brake { sky: &sky, body, accel, ship, limit, floor };
    let run = |t: f64| brake.run(sample(coast, t), false);
    let speed = near.speed.max(100.0);
    let last = coast[coast.len() - 1].t;
    let low = now.t;
    let high = (near.t + 2.0 * limit / speed + 600.0).min(last).max(low);

    // The switch from "not yet past" to "past".
    let switch = match (run(low), run(high)) {
        (Trial::Late, _) => {
            let full = full > accel
                && matches!(
                    Brake { accel: full, ..brake }.run(sample(coast, low), false),
                    Trial::Good(_) | Trial::Short
                );
            return Err(Refusal::TooLate { full });
        }
        (_, Trial::Late) => {
            let (mut a, mut b) = (low, high);
            while b - a > TOLERANCE {
                let mid = 0.5 * (a + b);
                if matches!(run(mid), Trial::Late) {
                    b = mid;
                } else {
                    a = mid;
                }
            }
            a
        }
        _ => high,
    };

    // The latest good start at or before the switch: close by, then anywhere.
    let room = (limit * limit - near.distance.min(0.9 * limit).powi(2)).sqrt();
    let short = (0.4 * room / speed).clamp(TOLERANCE, 3600.0);
    let near_by = (0..=NEAR_STEPS).map(|k| switch - f64::from(k) * short);
    let anywhere =
        (1..WIDE_STEPS).map(|k| switch - (switch - low) * f64::from(k) / f64::from(WIDE_STEPS));
    let mut found = None;
    let mut later = None;
    for (k, t) in near_by.chain(anywhere).enumerate() {
        if k == NEAR_STEPS as usize + 1 {
            later = None;
        }
        if t < low {
            continue;
        }
        if matches!(run(t), Trial::Good(_)) {
            found = Some((t, later));
            break;
        }
        later = Some(t);
    }
    if found.is_none() && matches!(run(low), Trial::Good(_)) {
        found = Some((low, later));
    }
    let Some((mut good, bad)) = found else {
        let stop = near.speed * near.speed / (2.0 * accel);
        return Err(if stop > near.speed * (near.t - low) {
            let full = full > accel
                && near.speed * near.speed / (2.0 * full) < near.speed * (near.t - low);
            Refusal::TooLate { full }
        } else if near.distance > limit {
            Refusal::TooFar { distance: near.distance }
        } else {
            Refusal::Hits(body)
        });
    };
    if let Some(mut bad) = bad {
        while bad - good > TOLERANCE {
            let mid = 0.5 * (good + bad);
            if matches!(run(mid), Trial::Good(_)) {
                good = mid;
            } else {
                bad = mid;
            }
        }
    }
    let Trial::Good(braking) = brake.run(sample(coast, good), true) else {
        return Err(Refusal::Hits(body));
    };
    in_tank(braking, ship)
}

/// Refuses a burn that needs more than the tank holds.
fn in_tank(braking: Braking, ship: Ship) -> Result<Braking, Refusal> {
    let dv: f64 = braking.burns.iter().map(|b| b.accel * (b.end - b.start)).sum();
    if dv > ship.delta_v() {
        let needed = ship.mass() * -(-dv / ship.exhaust_velocity).exp_m1();
        return Err(Refusal::Propellant { missing: needed - ship.propellant });
    }
    Ok(braking)
}

/// The burn from the present state `now`, for a ship that is braking already or has just missed
/// the latest start: until it is bound inside [`Goal::limit`], or, if that no longer works, inside
/// [`Goal::wide`]. `None` if neither ends in an orbit that is clear of the body.
pub fn burn_now(
    now: State,
    goal: Goal,
    accel: f64,
    ship: Ship,
) -> Option<Result<Braking, Refusal>> {
    let sky = Sky::new(&[now], goal.body);
    let floor = orbit_floor(goal.body);
    [goal.limit, goal.wide].into_iter().find_map(|limit| {
        let brake = Brake { sky: &sky, body: goal.body, accel, ship, limit, floor };
        match brake.run(now, true) {
            Trial::Good(braking) => Some(in_tank(braking, ship)),
            _ => None,
        }
    })
}
