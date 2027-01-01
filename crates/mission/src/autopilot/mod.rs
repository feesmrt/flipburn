//! The player's own autopilot: a program that flies from beside one station to beside another.
//! What it is told ([`View`]), what it may order ([`Order`]), and how an order becomes the
//! command of the ship ([`apply`]).
//!
//! The program is asked when its last order is over, which is between one control step (1 s) and
//! an hour later. An order turns the nose and fires the main engine ([`sim::Vessel::burn_along`])
//! and holds until the next call, so the flight is the same at every frame rate and time warp.
//! The limit of the emergency autopilot does not apply: the full thrust of the ship does.
//!
//! The run inside a [`crate::Voyage`] and the ways it ends are in `voyage`, saving is in `save`,
//! and [`trial`] checks a program in a simulation that costs nothing. The compiled program comes
//! from `bord` through [`AutopilotProgram`].

use crate::station::BESIDE;
use lang::Text;
use sim::{
    Body, G0, State, Station, Vec3, Vessel,
    ephemeris::{gravity, gravity_from},
};
use std::{f64::consts::PI, sync::Arc};

mod save;
#[cfg(test)]
mod tests;
pub mod trial;
mod voyage;

pub(crate) use save::{read, write};
pub(crate) use voyage::OwnPilot;
pub use voyage::StartError;

/// A flight has arrived if the ship is at most this far from its destination, in m.
pub const ARRIVE_DISTANCE: f64 = 2000.0;
/// ... and slower than this relative to it, in m/s.
pub const ARRIVE_SPEED: f64 = 5.0;
/// Shortest time an order holds, s.
pub const SHORTEST: f64 = 1.0;
/// Longest time an order holds, s.
pub const LONGEST: f64 = 3600.0;
/// Ticks of one control step of the ship while a program flies.
pub(crate) const STEP: u64 = sim::vessel::STEP_AUTO;
/// A body counts as in the way if the ship would pass this many of its radii from its centre.
const CLEARANCE: f64 = 2.0;
/// How far ahead the ship's own motion is looked at for that, s.
const HEADING: f64 = 3.0 * 3600.0;
/// How long a message about the autopilot stays, in s of real time.
const NOTICE: f64 = 8.0;

/// What the program orders, until it is asked again.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Order {
    /// Turn the nose to `along` and fire the main engine with `g` once it points there.
    Burn {
        /// Direction in the fixed axes of the view; only its direction counts.
        along: Vec3,
        /// Acceleration in multiples of [`G0`]; at most the ship's full thrust.
        g: f64,
        /// How long the order holds, s, between [`SHORTEST`] and [`LONGEST`].
        seconds: f64,
    },
    /// Engines off and rotation stopped.
    Coast {
        /// How long the order holds, s.
        seconds: f64,
    },
    /// The ship is at rest at the destination: the ship holds it there.
    Arrived,
}

impl Order {
    /// How long the order holds, s, within the limits.
    pub fn seconds(self) -> f64 {
        let s = match self {
            Self::Burn { seconds, .. } | Self::Coast { seconds } => seconds,
            Self::Arrived => SHORTEST,
        };
        if s.is_nan() { SHORTEST } else { s.clamp(SHORTEST, LONGEST) }
    }

    /// How long the order holds, ticks: whole control steps.
    pub fn ticks(self) -> u64 {
        self.seconds().round() as u64 * STEP
    }

    /// The order as the ship flies it: `g` within the ship's thrust, the time within limits, and
    /// a burn without a direction or thrust is a coast.
    pub fn cleaned(self, most_g: f64) -> Self {
        match self {
            Self::Burn { along, g, seconds } => {
                let seconds = Self::Coast { seconds }.seconds().round();
                let g = if g.is_finite() { g.clamp(0.0, most_g) } else { 0.0 };
                if along.normalize() == Vec3::ZERO {
                    Self::Coast { seconds }
                } else {
                    Self::Burn { along: along.normalize(), g, seconds }
                }
            }
            Self::Coast { seconds } => {
                Self::Coast { seconds: Self::Coast { seconds }.seconds().round() }
            }
            Self::Arrived => Self::Arrived,
        }
    }
}

/// Gives the ship the command of `order`: it holds until the next one.
pub fn apply(order: Order, vessel: &mut Vessel) {
    match order {
        Order::Burn { along, g, .. } => vessel.burn_along(along, g * G0),
        Order::Coast { .. } | Order::Arrived => vessel.burn_along(Vec3::ZERO, 0.0),
    }
}

/// A body in the way to the destination.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Obstacle {
    /// Its centre seen from the destination, m.
    pub pos: Vec3,
    /// Its velocity relative to the destination, m/s.
    pub velocity: Vec3,
    /// Its radius, m.
    pub radius: f64,
}

/// What the program is told. Everything is in the fixed axes of the ecliptic (`z` towards its
/// north); places are seen from the destination, velocities are relative to it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    /// The ship seen from the destination, m.
    pub pos: Vec3,
    /// Its velocity relative to the destination, m/s.
    pub velocity: Vec3,
    /// The most thrust of the ship, g.
    pub max_g: f64,
    /// Propellant, t.
    pub fuel: f64,
    /// Speed the propellant is still good for, m/s.
    pub delta_v: f64,
    /// Time the ship needs to turn round, s.
    pub turn_seconds: f64,
    /// Gravity at the ship, m/s².
    pub gravity: Vec3,
    /// Gravity at the destination, m/s²: the destination falls with it.
    pub gravity_there: Vec3,
    /// The nearest body the straight line to the destination passes too close to, or towards
    /// which the ship is moving.
    pub obstacle: Option<Obstacle>,
    /// The order that has just ended.
    pub last: Option<Order>,
    /// Flight time since the program started, s.
    pub time: f64,
}

/// The place flown to, beside `station`, at time `t`.
pub fn destination(station: &Station, t: f64) -> State {
    station.alongside(t, -BESIDE).state(t)
}

/// Time for a turn of 180° of `vessel`, s.
fn half_turn(vessel: &Vessel) -> f64 {
    let limits = vessel.limits();
    let (rate, accel) = (limits.rate, limits.accel);
    if rate * rate / accel <= PI { PI / rate + rate / accel } else { 2.0 * (PI / accel).sqrt() }
}

/// The nearest body in the way of a ship at `ship` flying to `to`: the straight line there passes
/// it too closely, or the ship's own motion carries it that close to it within [`HEADING`].
///
/// The line alone warns too late: the destination circles its planet and may go behind it while
/// the ship is still on its way.
fn obstacle(ship: State, to: State) -> Option<Obstacle> {
    let way = to.pos - ship.pos;
    let length = way.dot(way);
    Body::ALL
        .into_iter()
        .filter_map(|body| {
            let there = body.state(ship.t);
            let near = CLEARANCE * body.radius();
            let k = if length > 0.0 { (there.pos - ship.pos).dot(way) / length } else { 0.0 };
            let in_line = (ship.pos + way * k.clamp(0.0, 1.0) - there.pos).length() < near;
            let (off, moving) = (ship.pos - there.pos, ship.vel - there.vel);
            let speed = moving.dot(moving);
            let seconds = if speed > 0.0 { -off.dot(moving) / speed } else { 0.0 };
            let heading =
                seconds > 0.0 && seconds < HEADING && (off + moving * seconds).length() < near;
            let away = off.length();
            (in_line || heading).then_some((away, there, body.radius()))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, body, radius)| Obstacle {
            pos: body.pos - to.pos,
            velocity: body.vel - to.vel,
            radius,
        })
}

/// What the program sees of `vessel` on the way to `station`: a function of the ship and the
/// clock alone.
pub fn view(station: &Station, vessel: &Vessel, last: Option<Order>, time: f64) -> View {
    let ship = vessel.state();
    let there = destination(station, ship.t);
    View {
        pos: ship.pos - there.pos,
        velocity: ship.vel - there.vel,
        max_g: vessel.ship().id.spec().thrust_g.1,
        fuel: vessel.ship().propellant / 1e3,
        delta_v: vessel.ship().delta_v(),
        turn_seconds: half_turn(vessel),
        gravity: gravity_from(vessel.bodies(), ship.pos),
        gravity_there: gravity(ship.t, there.pos),
        obstacle: obstacle(ship, there),
        last,
        time,
    }
}

/// Whether the ship counts as arrived.
pub fn arrived(view: &View) -> bool {
    view.pos.length() <= ARRIVE_DISTANCE && view.velocity.length() < ARRIVE_SPEED
}

/// A compiled autopilot.
pub trait AutopilotProgram: Send + Sync {
    /// Identifies the compiled code: a saved state only fits the same one.
    fn fingerprint(&self) -> u64;
    /// A fresh instance, its state just made by `new()`; `None` if it fails already there.
    fn start(&self) -> Option<Box<dyn AutopilotInstance>>;
}

/// One running autopilot with its state.
pub trait AutopilotInstance: Send {
    /// One call; `None` once the program has failed.
    fn step(&mut self, view: &View) -> Option<Order>;
    /// The state, compressed.
    fn snapshot(&self) -> Vec<u8>;
    /// Puts a saved state back; `false` if it does not fit, which leaves the instance unusable.
    fn restore(&mut self, state: &[u8]) -> bool;
    /// Instructions its calls have taken so far; only trials look at it.
    fn spent(&self) -> u64 {
        0
    }
}

/// What the game has to offer, said every frame
/// ([`crate::Voyage::set_autopilot_program`]).
#[derive(Clone)]
pub enum Offer {
    /// Still being built and tried: a saved run waits for it, and the clock with it.
    Pending,
    /// There is none that passes its trial.
    Unavailable,
    /// The program that passed its trial.
    Ready(Arc<dyn AutopilotProgram>),
}

/// What the ship says about the own autopilot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Notice {
    /// It flies from now on.
    SwitchedOn,
    /// The built-in one flies from now on.
    SwitchedOff,
    /// It has taken the ship.
    Flying,
    /// The pilot has taken over.
    TakenOver,
    /// The ship is at rest beside the station.
    Arrived,
    /// It said it had arrived, but had not.
    FalseArrival,
    /// The propellant is gone.
    Dry,
    /// It has failed while running.
    Failed,
    /// It was changed and starts anew.
    Changed,
    /// The saved state could not be read: it starts anew.
    Lost,
    /// There is none that passes its trial.
    NotReady,
    /// The one that was flying passes its trial no longer.
    Gone,
}

impl Notice {
    /// The message in the current language.
    pub fn text(self) -> Text {
        match self {
            Self::SwitchedOn => Text::new(
                "Ab jetzt fliegt dein eigener Autopilot (Enter und Kapitän).",
                "From now on your own autopilot flies (Enter and the captain).",
            ),
            Self::SwitchedOff => Text::new(
                "Ab jetzt fliegt wieder der eingebaute Autopilot.",
                "From now on the built-in autopilot flies again.",
            ),
            Self::Flying => Text::new(
                "Dein Autopilot fliegt. Jede Steuertaste übernimmt.",
                "Your autopilot flies. Any steering key takes over.",
            ),
            Self::TakenOver => Text::new("Du steuerst wieder", "You have the controls"),
            Self::Arrived => {
                Text::new("Dein Autopilot ist angekommen.", "Your autopilot has arrived.")
            }
            Self::FalseArrival => Text::new(
                "Dein Autopilot meldet Ankunft, aber das Schiff ist noch nicht am Ziel: Es treibt.",
                "Your autopilot says it has arrived, but the ship is not there yet: it coasts.",
            ),
            Self::Dry => Text::new(
                "Tank leer: Dein Autopilot gibt auf, das Schiff treibt.",
                "Tank empty: your autopilot gives up, the ship coasts.",
            ),
            Self::Failed => Text::new(
                "Dein Autopilot ist abgestürzt: Das Schiff treibt.",
                "Your autopilot has crashed: the ship coasts.",
            ),
            Self::Changed => Text::new(
                "Dein Autopilot wurde geändert: Er beginnt von vorn.",
                "Your autopilot was changed: it starts anew.",
            ),
            Self::Lost => Text::new(
                "Der gespeicherte Stand des Autopiloten passt nicht: Er beginnt von vorn.",
                "The saved state of the autopilot does not fit: it starts anew.",
            ),
            Self::NotReady => Text::new(
                "Dein Autopilot hat seine Probe noch nicht bestanden (Terminal: Autopilot).",
                "Your autopilot has not passed its trial yet (terminal: Autopilot).",
            ),
            Self::Gone => Text::new(
                "Dein Autopilot besteht seine Probe nicht mehr (Terminal: Autopilot): Das Schiff \
                 treibt.",
                "Your autopilot no longer passes its trial (terminal: Autopilot): the ship coasts.",
            ),
        }
    }
}
