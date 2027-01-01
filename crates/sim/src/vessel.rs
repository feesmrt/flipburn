//! The controllable ship: attitude, drive and autopilot in fixed control steps.
//!
//! Time counts in whole ticks of 1/64 s since the epoch. The state advances
//! only in full steps ([`STEP_AUTO`], by hand [`STEP_MANUAL`]), so it does not
//! depend on how the calls of [`Vessel::advance_to`] divide the time;
//! [`Vessel::render_state`] computes a partial step for the display without
//! keeping it. In each step a command (rotation rates and thrust) follows from
//! the [`Mode`], then the attitude is integrated and position and velocity take
//! one leapfrog step under gravity and thrust, which also uses up propellant. A
//! contact with a body ends the flight.
//!
//! Positions and velocities are heliocentric ecliptic J2000 (m, m/s), rotation
//! rates are in the body frame (rad/s), see [`crate::attitude`]. The main
//! engine pushes along the nose only; small thrusters (RCS) push in any
//! direction. Thrusters do not produce torque, and turning costs no propellant.
//!
//! A plan that ends beside a station ([`Vessel::keep_beside`]) leaves the
//! autopilot holding that place; any other plan holds the orbit of its final
//! state.
//!
//! Prograde and retrograde of the pointing assist refer to the orbit, or
//! beside a station to the velocity relative to it, as the [`Anchor`] says.
//! Retrograde relative to a station ends at rest: the main engine never gives
//! more in a step than takes out the remaining speed and only fires near the
//! wanted direction; below [`crate::aim::STOP_SPEED`] it stays off and the thrusters take
//! out the rest, difference of gravity included, and hold the ship there on
//! every axis without a thruster key. Nothing of this is remembered.
//!
//! In a field of rocks the reference is a [`crate::aim::Spot`] ([`Vessel::set_local`]): the
//! middle of the field, a rock or a piece. It works like a station, except that the thrusters
//! alone brake below [`crate::aim::SPOT_STOP_SPEED`], with the nose kept still. Whoever moves the
//! rocks sets it again before every tick; it is not part of a snapshot.
//!
//! In docking mode ([`Vessel::set_docking`], part of manual control) the main
//! engine stays off, the thrusters are fine ([`DOCK_ACCEL`]) unless
//! [`ManualInput::full`] is held, and the ship turns the slower
//! the closer the port is ([`turn_rate`]), by hand with `full` at least at [`DOCK_RATE_FULL`].
//! With hold, the axes without a thruster key brake the velocity relative to
//! the station.
//!
//! The hatch meeting the plane of the chosen port from the front, within
//! [`CONTACT_RADIUS`], is a contact; [`judge`] decides what follows. A bump
//! throws the ship back, a crash ends the flight, and a catch hands the ship to
//! the clamps: until [`Vessel::undock`] its place and attitude follow from the
//! time alone, and the tank can be filled.
//!
//! In fine control ([`Vessel::set_fine`], part of manual control as well) the main engine stays
//! off and the thrusters are fine as while docking, but there is no port and the ship turns at its
//! normal rate. With hold, the axes without a thruster key brake the velocity relative to the
//! reference: what [`Anchor::beside`] gives, a place of a field or a station, as long as it is at
//! most [`FINE_CATCH`] apart in speed; otherwise, and in open space, the free point. The free point
//! starts with the ship's position and velocity and falls like the coasting ship, with the same
//! integrator in the same steps; while another reference is in use it follows the ship.
//!
//! A departure ([`Vessel::depart`]) is part of docking mode: the ship undocks,
//! holds the docked attitude and moves straight out along the port axis until it
//! rests [`DEPART_DISTANCE`] in front of the port. There the ship stops
//! advancing ([`Vessel::departed`]) until [`Vessel::end_departure`], so that
//! what follows starts at that control step whatever the frames are.

use crate::{
    Aim, Anchor, Assist, Body, State, Station, Track, Vec3,
    aim::{Beside, Local},
    attitude::{self, Limits, NOSE, Quat, angle_between},
    autopilot::{PLAN_MARGIN, Plan, Target},
    clock::TICKS_PER_SECOND,
    docking::{
        CONTACT_RADIUS, DEPART_DISTANCE, DEPART_SPEED, DOCK_RATE, Docked, Docking, PULL_IN,
        REFUEL_RATE, Touch, UNDOCK_DISTANCE, UNDOCK_SPEED, judge, turn_rate,
    },
    ephemeris::{gravity, gravity_from, positions_near},
    impact::{self, Impact, Obstacle},
    integrator::{Tolerance, dopri5_bounded, leapfrog},
    shape::Shape,
    ship::Ship,
};
use std::{f64::consts::PI, fmt::Debug, sync::Arc};

/// Step in ticks in the autopilot, in orbit and coasting (1 s).
pub const STEP_AUTO: u64 = 64;
/// Step in ticks under manual control (1/8 s).
pub const STEP_MANUAL: u64 = 8;
/// Acceleration of the thrusters in m/s². Enough to make up residues of a few
/// m/s in minutes without turning the ship.
pub const RCS_ACCEL: f64 = 0.05;
/// Acceleration of the thrusters by hand in m/s²: stronger, so that one feels
/// the motion. The autopilot stays with [`RCS_ACCEL`].
pub const RCS_MANUAL: f64 = 0.5;
/// Below this speed (m/s) relative to the station a ship held by retrograde
/// counts as at rest, see [`Vessel::at_rest`].
pub const REST_SPEED: f64 = 0.02;
/// Fine control brakes towards a field or a station only if the ship is at most this far from it in
/// speed (m/s); beyond that it holds the free point, so that no burn of minutes starts by itself.
pub const FINE_CATCH: f64 = 50.0;

/// Share of the closing speed with which a bump throws the ship back.
const BOUNCE: f64 = 0.4;
/// The hatch leaves a bump at least this fast, in m/s.
const BOUNCE_LEAST: f64 = 0.1;
/// Distance in front of the port to which a bump sets the hatch, in m.
const BOUNCE_GAP: f64 = 1e-3;

/// Braking that a departure plans with near its end, in m/s²; below the full
/// thrusters, so that there is room to correct.
const DEPART_BRAKE: f64 = 0.2;
/// Speed per distance left at the very end of a departure, and per distance off
/// the port axis, in 1/s.
const DEPART_GAIN: f64 = 0.1;
/// A departure ends this close to its place in m and this slow in m/s.
const DEPART_DONE: (f64, f64) = (0.5, 0.02);

/// Position and velocity feedback: natural frequency 0.02 rad/s, critically
/// damped. Much slower than the attitude control.
const KP: f64 = 4e-4;
const KD: f64 = 4e-2;
/// The nose may not point further off than this for thrust of the main engine.
const THRUST_CONE: f64 = 5.0 * std::f64::consts::PI / 180.0;
/// Limits for [`Vessel::arrived`] in m and m/s.
const ARRIVED_POS: f64 = 1e3;
const ARRIVED_VEL: f64 = 1.0;
/// Time constant in s with which the velocity error is removed while entering
/// an orbit.
const ORBIT_TAU: f64 = 10.0;
/// Feedback while holding the circular orbit: velocity error in 1/s, radius
/// error in 1/s.
const ORBIT_KD: f64 = 0.05;
const ORBIT_KR: f64 = 0.005;
/// With an error this small (m/s) the circular orbit counts as reached.
const ORBIT_DONE: f64 = 1.0;
/// Largest share of the thrust for height, the rest gains orbital speed.
const ORBIT_RADIAL_SHARE: f64 = 0.9;

/// The target may lie at most this far (sine, 60°) off the pilot's plane of
/// rotation, otherwise the axis is chosen anew.
const OFF_PLANE: f64 = 0.866;
/// Below this (sine) `nose × target` is of no use as axis of rotation.
const MIN_AXIS: f64 = 1e-3;
/// Feedback into the plane of rotation, 1/s.
const PLANE_KP: f64 = 0.5;
/// Largest share of the acceleration that holding the plane gets.
const PLANE_SHARE: f64 = 0.3;

/// A foreign attitude program that replaces the failed control.
///
/// It is also called for discarded trial steps: the answer may only depend on
/// the two values.
pub trait Pilot: Send + Sync + Debug {
    /// `angle_deg`: angle to the target around the axis of rotation, positive
    /// if the target lies in the positive sense of rotation. `rate_deg`:
    /// rotation rate around that axis in °/s. Returns -1 to 1 of the angular
    /// acceleration; `None`: no torque.
    fn steer(&self, angle_deg: f64, rate_deg: f64) -> Option<f64>;
}

/// Foreign programs behind the keys of manual control. Every answer may only
/// depend on the values of the call, as with [`Pilot`]; `None`: no answer. The
/// vessel itself only calls [`Helm::brake`], the others are for whoever
/// produces the [`ManualInput`].
pub trait Helm: Send + Sync + Debug {
    /// The stick position -1 to 1 from the two keys of an axis.
    fn turn(&self, left: bool, right: bool) -> Option<f64>;
    /// -1 to 1 of the angular acceleration while holding, at this rotation rate
    /// around one axis in °/s.
    fn brake(&self, rate_deg: f64) -> Option<f64>;
    /// The thrust 0 to 1 from the position of the lever, which can go beyond
    /// that.
    fn lever(&self, lever: f64) -> Option<f64>;
}

/// Smallest radius (m, from the centre) on which [`Mode::Orbit`] sets up an
/// orbit: 2 % of the body radius, at least 30 km above the surface.
pub fn orbit_floor(body: Body) -> f64 {
    body.radius() + (0.02 * body.radius()).max(30e3)
}

/// Who commands drive and attitude.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    /// Engines off, the ship keeps rotating freely.
    #[default]
    Coast,
    /// Controlled by [`ManualInput`], optionally with a pointing assist.
    Manual,
    /// Follows the plan given to [`Vessel::engage`].
    Autopilot,
    /// Swing into a circular orbit and hold it, see [`Vessel::enter_orbit`].
    Orbit,
    /// A program of the player's own flies: the nose turns towards a fixed direction and the
    /// main engine pushes along it, see [`Vessel::burn_along`].
    Program,
}

/// Inputs of manual control.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ManualInput {
    /// Main engine, 0 to 1.
    pub throttle: f64,
    /// Torque around the body axes, each -1 to 1.
    pub rotate: Vec3,
    /// Thrusters in the body frame, length at most 1.
    pub translate: Vec3,
    /// Brakes the rotation around all axes without input, and while docking
    /// the motion relative to the dock along all axes without a thruster key.
    pub hold: bool,
    /// Full thruster force and faster turns by hand; only read while docking.
    pub full: bool,
}

/// The plan being followed, its target, the reference path and the end time of
/// the plan.
#[derive(Clone, Debug)]
struct Route {
    plan: Plan,
    target: Target,
    track: Track,
    end: f64,
    keep: Option<Keeping>,
}

/// A place beside a station that the autopilot holds after the end of a plan.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Keeping {
    /// The station flown beside.
    pub station: Station,
    /// Distance along the orbit in front of it in m, negative: behind.
    pub ahead: f64,
}

/// Goal of [`Mode::Orbit`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Insertion {
    /// The body to orbit.
    pub body: Body,
    /// Unit normal of the orbital plane, in the sense of the flight.
    pub normal: Vec3,
    /// Radius (m) of the circular orbit reached; `None` while still swinging
    /// in.
    pub radius: Option<f64>,
}

/// What cannot be recomputed of a [`Vessel`], for saving. Programs ([`Pilot`],
/// [`Helm`]) and an impact are not part of it.
#[derive(Clone, Copy, Debug)]
pub struct VesselSnapshot {
    /// Time of tick 0 in s since J2000.
    pub epoch: f64,
    /// Largest acceleration of the main engine in m/s².
    pub max_accel: f64,
    /// Tick of the last full control step.
    pub ticks: u64,
    /// Heliocentric position in m.
    pub pos: Vec3,
    /// Heliocentric velocity in m/s.
    pub vel: Vec3,
    /// Attitude, body to world.
    pub attitude: Quat,
    /// Rotation rates in the body frame in rad/s.
    pub rates: Vec3,
    /// Masses and drive.
    pub ship: Ship,
    /// State on the target orbit, or at the place beside a station, after the
    /// end of the plan.
    pub hold: Option<State>,
    /// Goal of the orbit mode.
    pub orbit: Option<Insertion>,
    /// Axis of rotation of the [`Pilot`], body frame.
    pub axis: Option<Vec3>,
    /// Current mode.
    pub mode: Mode,
    /// Current manual input.
    pub input: ManualInput,
    /// Pointing assist.
    pub assist: Option<Assist>,
    /// What prograde and retrograde refer to.
    pub anchor: Anchor,
    /// Plan and target being followed.
    pub route: Option<(Plan, Target)>,
    /// The place beside a station held after that plan.
    pub keeping: Option<Keeping>,
    /// The docking mode, if on.
    pub docking: Option<Docking>,
    /// Fine control, if on: its free point at the time of the ship.
    pub fine: Option<State>,
    /// Held by the clamps of the port in `docking`.
    pub docked: Option<Docked>,
    /// Just undocked and still moving away from the port.
    pub leaving: bool,
    /// Propellant is flowing into the tank.
    pub refuelling: bool,
    /// A departure from the port is under way.
    pub departing: bool,
    /// The built-in attitude control has failed.
    pub failed: bool,
}

/// Position and velocity relative to a body while entering an orbit.
struct Around {
    up: Vec3,
    distance: f64,
    vel: Vec3,
}

/// Fine control: the free point and the gravity there, for its next step.
#[derive(Clone, Copy, Debug)]
struct Fine {
    point: State,
    gravity: Vec3,
}

impl Fine {
    /// The point at `state`, whose bodies are looked up like those of a ship there.
    fn at(state: State) -> Self {
        let bodies = positions_near(state.t, state.pos);
        Self { point: state, gravity: gravity_from(&bodies, state.pos) }
    }

    /// The point after falling for `dt` s to the time `t`: the step of [`Vessel::fly`] without
    /// thrust.
    fn fall(self, t: f64, dt: f64) -> Self {
        let bodies = positions_near(t, self.point.pos);
        let half = self.point.vel + self.gravity * (0.5 * dt);
        let pos = self.point.pos + half * dt;
        let gravity = gravity_from(&bodies, pos);
        Self { point: State { t, pos, vel: half + gravity * (0.5 * dt) }, gravity }
    }
}

/// Everything that changes from step to step; copied to compute ahead without
/// changing the ship.
#[derive(Clone, Copy, Debug)]
struct Core {
    ticks: u64,
    state: State,
    /// Gravitational acceleration at the state, for the next step.
    gravity: Vec3,
    attitude: Quat,
    rates: Vec3,
    ship: Ship,
    /// Acceleration by the own engines in the last step (m/s², world).
    thrust: Vec3,
    /// The share of the main engine in it, m/s².
    main: f64,
    /// Target orbit from the end of the plan on.
    hold: Option<State>,
    /// Places of the bodies at `state.t`, for the contact test of the next
    /// step.
    bodies: [Vec3; Body::ALL.len()],
    orbit: Option<Insertion>,
    /// Set as soon as the ship is destroyed.
    impact: Option<Impact>,
    docked: Option<Docked>,
    leaving: bool,
    refuelling: bool,
    /// Refuelling stops at this much propellant, kg, if it is below the tank.
    fill_limit: f64,
    departing: bool,
    /// The departure has ended: the ship waits for [`Vessel::end_departure`].
    departed: bool,
    /// The last contact with the port and its tick.
    touch: Option<(u64, Touch)>,
    /// The pilot's axis of rotation in the body frame, across the nose.
    axis: Option<Vec3>,
    /// The reference of prograde and retrograde.
    anchor: Anchor,
    /// The places of a field around the ship.
    local: Option<Local>,
    /// Fine control, if on.
    fine: Option<Fine>,
}

/// What the engines do in the next control step.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Activity {
    /// Main engine, 0 to 1 of `max_accel`.
    pub main: f64,
    /// Acceleration by the thrusters in the body frame in m/s².
    pub rcs: Vec3,
    /// Angular acceleration in the body frame in rad/s².
    pub turn: Vec3,
}

/// Commanded values of one step.
struct Command {
    /// Rotation rates at the end of the full step.
    rates: Vec3,
    action: Action,
    /// New axis of rotation of the pilot; `None` leaves the old one.
    axis: Option<Vec3>,
}

enum Action {
    /// Main engine at `accel` m/s² along the nose once the nose is within the thrust cone of
    /// `along`; no thrusters.
    Along { along: Vec3, accel: f64 },
    /// Main engine at a fixed strength (m/s²), thrusters in the body frame.
    Direct { main: f64, rcs_body: Vec3 },
    /// Acceleration (world) that main engine and thrusters shall produce as
    /// well as they can.
    Track { accel: Vec3, main: bool },
}

/// A ship in flight: its state plus mode, inputs, plan and foreign programs.
#[derive(Clone, Debug)]
pub struct Vessel {
    core: Core,
    epoch: f64,
    max_accel: f64,
    limits: Limits,
    mode: Mode,
    input: ManualInput,
    assist: Option<Assist>,
    route: Option<Route>,
    docking: Option<Docking>,
    pilot: Option<Arc<dyn Pilot>>,
    helm: Option<Arc<dyn Helm>>,
    /// The built-in attitude control has failed.
    failed: bool,
    /// Direction and acceleration of [`Mode::Program`]. Not part of a snapshot: whoever runs the
    /// program gives it again.
    burn: Option<(Vec3, f64)>,
}

impl Vessel {
    /// `state.t` becomes the epoch, `max_accel` in m/s². The nose initially
    /// points along the velocity of `state`.
    pub fn new(state: State, ship: Ship, max_accel: f64) -> Self {
        let bodies = positions_near(state.t, state.pos);
        let core = Core {
            ticks: 0,
            state,
            gravity: gravity_from(&bodies, state.pos),
            attitude: Quat::look_along(state.vel, Vec3::Z),
            rates: Vec3::ZERO,
            ship,
            thrust: Vec3::ZERO,
            main: 0.0,
            hold: None,
            bodies,
            orbit: None,
            impact: None,
            docked: None,
            leaving: false,
            refuelling: false,
            fill_limit: f64::INFINITY,
            departing: false,
            departed: false,
            touch: None,
            axis: None,
            anchor: Anchor::default(),
            local: None,
            fine: None,
        };
        Self {
            core,
            epoch: state.t,
            max_accel,
            limits: ship.id.spec().limits,
            mode: Mode::Coast,
            input: ManualInput::default(),
            assist: None,
            route: None,
            docking: None,
            pilot: None,
            helm: None,
            failed: false,
            burn: None,
        }
    }

    /// The values to save.
    pub fn snapshot(&self) -> VesselSnapshot {
        let Self {
            core,
            epoch,
            max_accel,
            limits: _, // those of the ship
            mode,
            input,
            assist,
            route,
            docking,
            pilot: _,
            helm: _,
            failed,
            burn: _,
        } = self;
        let Core {
            ticks,
            state,      // `t` follows from the ticks
            gravity: _, // follows from place and time, like `bodies`
            attitude,
            rates,
            ship,
            thrust: _, // of the last step only
            main: _,   // likewise
            hold,
            bodies: _,
            orbit,
            impact: _,
            docked,
            leaving,
            refuelling,
            fill_limit: _, // set again by whoever set it
            departing,
            departed: _, // handled at once by whoever asked for the departure
            touch: _,    // only for the message at the time
            axis,
            anchor,
            local: _, // set again by whoever set it
            fine,
        } = *core;
        VesselSnapshot {
            epoch: *epoch,
            max_accel: *max_accel,
            ticks,
            pos: state.pos,
            vel: state.vel,
            attitude,
            rates,
            ship,
            hold,
            orbit,
            axis,
            mode: *mode,
            input: *input,
            assist: *assist,
            anchor,
            route: route.as_ref().map(|r| {
                let Route { plan, target, track: _, end: _, keep: _ } = r;
                (*plan, *target)
            }),
            keeping: route.as_ref().and_then(|r| r.keep),
            docking: *docking,
            fine: fine.map(|f| f.point),
            docked,
            leaving,
            refuelling,
            departing,
            failed: *failed,
        }
    }

    /// The ship for a snapshot, without programs. The reference path is
    /// computed anew from the plan; `None` if that takes more than `attempts`
    /// step attempts per phase.
    pub fn restore(s: VesselSnapshot, attempts: u64) -> Option<Self> {
        let route = match s.route {
            Some((plan, target)) => {
                let track = Track::from_plan_bounded(&plan, attempts)?;
                Some(Route { plan, target, track, end: plan.phases()[2].0, keep: s.keeping })
            }
            None => None,
        };
        let t = s.epoch + s.ticks as f64 / f64::from(TICKS_PER_SECOND);
        let bodies = positions_near(t, s.pos);
        let core = Core {
            ticks: s.ticks,
            state: State { t, pos: s.pos, vel: s.vel },
            gravity: gravity_from(&bodies, s.pos),
            attitude: s.attitude,
            rates: s.rates,
            ship: s.ship,
            thrust: Vec3::ZERO,
            main: 0.0,
            hold: s.hold,
            bodies,
            orbit: s.orbit,
            impact: None,
            docked: s.docked.filter(|_| s.docking.is_some()),
            leaving: s.leaving,
            refuelling: s.refuelling,
            fill_limit: f64::INFINITY,
            departing: s.departing && s.docking.is_some(),
            departed: false,
            touch: None,
            axis: s.axis,
            anchor: s.anchor,
            local: None,
            // Only a part of manual control outside docking mode.
            fine: s
                .fine
                .filter(|_| s.mode == Mode::Manual && s.docking.is_none())
                .map(|p| Fine::at(State { t, ..p })),
        };
        Some(Self {
            core,
            epoch: s.epoch,
            max_accel: s.max_accel,
            limits: s.ship.id.spec().limits,
            mode: s.mode,
            input: s.input,
            assist: s.assist,
            route,
            docking: s.docking,
            pilot: None,
            helm: None,
            failed: s.failed,
            burn: None,
        })
    }

    /// Acceleration of the main engine in the last full control step in m/s², without the
    /// thrusters. Zero after loading until the first step.
    pub fn main_engine(&self) -> f64 {
        self.core.main
    }
    /// Places of the bodies ([`Body::ALL`]) at the time of [`Vessel::state`].
    pub fn bodies(&self) -> &[Vec3; Body::ALL.len()] {
        &self.core.bodies
    }
    /// State at the last full control step.
    pub fn state(&self) -> State {
        self.core.state
    }
    /// Tick of the last full control step.
    pub fn ticks(&self) -> u64 {
        self.core.ticks
    }
    /// Attitude, body to world.
    pub fn attitude(&self) -> Quat {
        self.core.attitude
    }
    /// Rotation rates in the body frame in rad/s.
    pub fn rates(&self) -> Vec3 {
        self.core.rates
    }
    /// Masses and drive.
    pub fn ship(&self) -> &Ship {
        &self.core.ship
    }
    /// Largest acceleration of the main engine in m/s².
    pub fn max_accel(&self) -> f64 {
        self.max_accel
    }
    /// Changes the largest acceleration of the main engine (m/s², positive), from
    /// the next control step on. A plan already engaged keeps its own.
    pub fn set_max_accel(&mut self, max_accel: f64) {
        if max_accel.is_finite() && max_accel > 0.0 {
            self.max_accel = max_accel;
        }
    }
    /// Acceleration (m/s²) with which plans for this ship should compute.
    pub fn plan_accel(&self) -> f64 {
        PLAN_MARGIN * self.max_accel
    }
    /// Limits of the attitude control.
    pub fn limits(&self) -> Limits {
        self.limits
    }
    /// Current mode.
    pub fn mode(&self) -> Mode {
        self.mode
    }
    /// Current manual input.
    pub fn input(&self) -> ManualInput {
        self.input
    }
    /// The switched-on pointing assist; it only acts in manual control.
    pub fn assist(&self) -> Option<Assist> {
        self.assist
    }
    /// What prograde and retrograde refer to.
    pub fn anchor(&self) -> Anchor {
        self.core.anchor
    }
    /// Takes effect from the next control step; a switched-on assist follows.
    pub fn set_anchor(&mut self, anchor: Anchor) {
        self.core.anchor = anchor;
    }
    /// The places of a field around the ship.
    pub fn local(&self) -> Option<Local> {
        self.core.local
    }
    /// Takes effect from the next control step; a switched-on assist follows.
    pub fn set_local(&mut self, local: Option<Local>) {
        self.core.local = local;
    }
    /// Time of the tick `ticks` in s since J2000.
    pub fn time_at(&self, ticks: u64) -> f64 {
        self.time(ticks)
    }
    /// Whether retrograde relative to a station or a place of a field flies the ship, which
    /// brings it to rest there.
    pub fn stopping(&self) -> bool {
        self.stop_frame(&self.core).is_some()
    }
    /// What the ship is held at rest relative to: [`Vessel::stopping`], no thruster key and
    /// slower than [`REST_SPEED`].
    pub fn at_rest(&self) -> Option<Beside> {
        let beside = self.stop_frame(&self.core)?;
        let now = self.core.state;
        let speed = (now.vel - beside.state(now.t).vel).length();
        (self.input.translate == Vec3::ZERO && speed < REST_SPEED).then_some(beside)
    }
    fn beside(&self, core: &Core) -> Option<Beside> {
        core.anchor.beside(core.ship.id, core.state, core.attitude, core.local)
    }
    fn stop_frame(&self, core: &Core) -> Option<Beside> {
        let active = self.mode == Mode::Manual
            && self.docking.is_none()
            && core.fine.is_none()
            && core.impact.is_none()
            && self.input.rotate == Vec3::ZERO
            && self.assist.is_some_and(|a| a.aim == Aim::Retrograde);
        active.then(|| self.beside(core)).flatten()
    }
    /// The direction of `assist` for a ship in the state `at`, with the
    /// reference that holds for `core`.
    fn direction(&self, assist: Assist, core: &Core, at: State) -> Option<Vec3> {
        assist.direction_in(at, self.beside(core), core.local.map(|l| l.target))
    }
    /// The docking mode, if on.
    pub fn docking(&self) -> Option<Docking> {
        self.docking
    }
    /// Switches fine control on or off, from the next control step on. Switching on takes manual
    /// control, ends docking mode and puts the free point where the ship is; nothing after an
    /// impact or while the clamps hold the ship. Every change of mode ends it.
    pub fn set_fine(&mut self, on: bool) {
        if !on {
            self.core.fine = None;
            return;
        }
        if self.core.impact.is_some() || self.core.docked.is_some() {
            return;
        }
        self.set_mode(Mode::Manual);
        self.end_docking();
        self.core.fine = Some(Fine { point: self.core.state, gravity: self.core.gravity });
    }
    /// Whether fine control is on.
    pub fn fine(&self) -> bool {
        self.core.fine.is_some()
    }
    /// What fine control holds at rest relative to: `None` while it is off, `Some(None)` for the
    /// free point.
    pub fn fine_reference(&self) -> Option<Option<Beside>> {
        self.core.fine.map(|_| self.fine_beside(&self.core))
    }
    /// Fine control holds the free point although there is a field or station, since the ship is
    /// more than [`FINE_CATCH`] apart from it.
    pub fn fine_too_fast(&self) -> bool {
        self.fine_reference() == Some(None) && self.beside(&self.core).is_some()
    }
    /// The free point of fine control for the display at `ticks`, see [`Vessel::render_state`].
    pub fn render_point(&self, ticks: u64) -> Option<State> {
        self.render_core(ticks).fine.map(|f| f.point)
    }
    /// The field or station that fine control holds to.
    fn fine_beside(&self, core: &Core) -> Option<Beside> {
        let now = core.state;
        self.beside(core).filter(|b| (now.vel - b.state(now.t).vel).length() <= FINE_CATCH)
    }

    /// The plan last engaged, also after its end.
    pub fn plan(&self) -> Option<&Plan> {
        self.route.as_ref().map(|r| &r.plan)
    }
    /// The target of that plan.
    pub fn target(&self) -> Option<&Target> {
        self.route.as_ref().map(|r| &r.target)
    }

    /// Length of the next control step in ticks.
    pub fn step_ticks(&self) -> u64 {
        if self.mode == Mode::Manual { STEP_MANUAL } else { STEP_AUTO }
    }
    /// The attitude program in use.
    pub fn pilot(&self) -> Option<Arc<dyn Pilot>> {
        self.pilot.clone()
    }
    /// Whether the built-in attitude control has failed.
    pub fn attitude_failed(&self) -> bool {
        self.failed
    }
    /// Takes effect from the next control step.
    pub fn set_pilot(&mut self, pilot: Option<Arc<dyn Pilot>>) {
        self.pilot = pilot;
    }
    /// The programs behind the keys.
    pub fn helm(&self) -> Option<Arc<dyn Helm>> {
        self.helm.clone()
    }
    /// Takes effect from the next control step.
    pub fn set_helm(&mut self, helm: Option<Arc<dyn Helm>>) {
        self.helm = helm;
    }
    /// With failed attitude control only the [`Pilot`] points the ship by hand,
    /// and only the [`Helm`] brakes while holding.
    pub fn set_attitude_failure(&mut self, failed: bool) {
        self.failed = failed;
    }
    /// Angle in degrees and rotation rate in °/s as the [`Pilot`] gets them at
    /// the last control step. `None` while it is not being asked.
    pub fn steering(&self) -> Option<(f64, f64)> {
        let core = &self.core;
        let active = self.failed
            && self.mode == Mode::Manual
            && core.docked.is_none()
            && self.input.rotate == Vec3::ZERO
            && core.impact.is_none();
        let assist = self.assist.filter(|_| active)?;
        let dir = self.direction(assist, core, core.state)?;
        let d = core.attitude.inverse().rotate(dir);
        let (_, angle, rate) = sensors(core, d);
        Some((angle, rate))
    }

    /// How the clamps hold the ship, if they do.
    pub fn docked(&self) -> Option<Docked> {
        self.core.docked
    }
    /// Docked and pulled all the way in.
    pub fn secured(&self) -> bool {
        self.core.docked.is_some_and(|d| self.core.ticks.saturating_sub(d.since) >= PULL_IN)
    }
    /// Propellant is flowing into the tank.
    pub fn refuelling(&self) -> bool {
        self.core.refuelling
    }
    /// The last contact with the port and the tick at which it took effect. Not
    /// saved.
    pub fn touch(&self) -> Option<(u64, Touch)> {
        self.core.touch
    }
    /// Refuelling stops once the tank holds `kg`; infinity, the usual, fills it up. Not part of
    /// a snapshot.
    pub fn set_fill_limit(&mut self, kg: f64) {
        self.core.fill_limit = kg;
    }
    /// The mass of the goods in the hold, kg: from the next step on. Values out of range are
    /// ignored.
    pub fn set_cargo(&mut self, kg: f64) {
        if (0.0..=self.core.ship.id.spec().hold).contains(&kg) {
            self.core.ship.cargo = kg;
        }
    }
    /// Starts or stops refuelling. Starting needs a secured ship with room in
    /// the tank; it ends by itself when the tank is full.
    pub fn set_refuelling(&mut self, on: bool) {
        self.core.refuelling =
            on && self.secured() && self.core.ship.propellant < self.core.ship.id.spec().tank;
    }
    /// Opens the clamps of a secured ship and pushes it off along the port
    /// axis. Docking mode stays on; its braking lets the ship move away until
    /// the hatch is [`UNDOCK_DISTANCE`] out or a thruster key is pressed.
    pub fn undock(&mut self) {
        let Some(docking) = self.docking.filter(|_| self.secured()) else { return };
        let t = self.core.state.t;
        let out = docking.station.attitude(t).rotate(docking.port.axis);
        self.core.state.vel = docking.velocity(t) + out * UNDOCK_SPEED;
        self.release();
        self.core.leaving = true;
    }

    /// Undocks a secured ship ([`Vessel::undock`]) and lets it fly by itself
    /// straight out, see the module docs. Turning or pushing by hand, another
    /// port or another mode end it.
    pub fn depart(&mut self) {
        if !self.secured() {
            return;
        }
        self.undock();
        self.core.departing = true;
    }

    /// A departure is under way.
    pub fn departing(&self) -> bool {
        self.core.departing
    }

    /// The departure has reached its end; the ship does not advance until
    /// [`Vessel::end_departure`].
    pub fn departed(&self) -> bool {
        self.core.departed
    }

    /// Ends a departure, finished or not; docking mode stays on.
    pub fn end_departure(&mut self) {
        self.core.departing = false;
        self.core.departed = false;
    }

    /// Opens the clamps without a push.
    fn release(&mut self) {
        self.core.docked = None;
        self.core.leaving = false;
        self.core.refuelling = false;
        self.end_departure();
    }

    fn end_docking(&mut self) {
        self.docking = None;
        self.release();
    }

    /// The contact that destroyed the ship. Afterwards it rests relative to
    /// what it hit and all engines are off.
    pub fn impact(&self) -> Option<Impact> {
        self.core.impact
    }
    /// Body around which [`Mode::Orbit`] swings in.
    pub fn orbit_body(&self) -> Option<Body> {
        self.core.orbit.map(|o| o.body)
    }
    /// Radius (m) of the circular orbit reached, which is now held.
    pub fn orbit_radius(&self) -> Option<f64> {
        self.core.orbit.and_then(|o| o.radius)
    }

    /// Swings into a circular orbit around `body` from the next control step
    /// on, in the current orbital plane. `false` around the Sun and after an
    /// impact.
    pub fn enter_orbit(&mut self, body: Body) -> bool {
        if body == Body::Sun || self.core.impact.is_some() {
            return false;
        }
        let now = self.core.state;
        let center = body.state(now.t);
        let (r, v) = (now.pos - center.pos, now.vel - center.vel);
        let up = r.normalize();
        let momentum = up.cross(v);
        let circular = (body.mu() / r.length()).sqrt();
        let normal = if momentum.length() > 0.02 * circular {
            momentum.normalize()
        } else {
            // Almost vertical fall: without an orbital plane, choose one
            // prograde to the ecliptic.
            let north = if up.z.abs() < 0.99 { Vec3::Z } else { NOSE };
            (north - up * north.dot(up)).normalize()
        };
        self.core.orbit = Some(Insertion { body, normal, radius: None });
        self.mode = Mode::Orbit;
        self.assist = None;
        self.core.fine = None;
        self.end_docking();
        true
    }

    /// Sets the attitude directly and without rotation, for instance when
    /// setting up a scene.
    pub fn set_attitude(&mut self, attitude: Quat) {
        self.core.attitude = attitude.normalize();
        self.core.rates = Vec3::ZERO;
    }
    /// Sets attitude and body rates (rad/s) directly, for a scripted motion such as an
    /// exercise.
    pub fn set_motion(&mut self, attitude: Quat, rates: Vec3) {
        self.core.attitude = attitude.normalize();
        self.core.rates = rates;
    }
    /// Takes effect from the next control step. Every mode except manual
    /// control switches the pointing assist and docking off.
    pub fn set_mode(&mut self, mode: Mode) {
        self.mode = mode;
        self.core.fine = None;
        if mode != Mode::Manual {
            self.assist = None;
            self.end_docking();
        }
        if mode != Mode::Program {
            self.burn = None;
        }
    }
    /// Switches the docking mode on or off, from the next control step on.
    /// Switching on (or changing the port) takes manual control and switches
    /// the pointing assist off. Switching off opens the clamps; while they
    /// hold, nothing else can be changed.
    pub fn set_docking(&mut self, docking: Option<Docking>) {
        let id = self.core.ship.id;
        let docking = docking.map(|d| Docking { ship: id, ..d });
        if docking.is_none() {
            return self.end_docking();
        }
        if self.core.docked.is_some() {
            return;
        }
        self.mode = Mode::Manual;
        self.assist = None;
        self.core.fine = None;
        self.docking = docking;
        self.end_departure();
    }
    /// Takes effect from the next control step. Turning by hand switches the
    /// pointing assist and the alignment with the dock off.
    pub fn set_input(&mut self, input: ManualInput) {
        self.input = input;
        if input.rotate != Vec3::ZERO || input.translate != Vec3::ZERO {
            self.end_departure();
        }
        if input.rotate != Vec3::ZERO {
            self.assist = None;
            self.stop_aligning();
        }
    }
    /// Takes effect from the next control step: under manual control the nose
    /// follows the direction, thrust and thrusters stay with the player.
    pub fn set_assist(&mut self, assist: Option<Assist>) {
        // Newly switched on, the pilot chooses its axis of rotation anew.
        if assist != self.assist {
            self.core.axis = None;
        }
        self.assist = assist;
        if assist.is_some() {
            self.stop_aligning();
        }
    }

    fn stop_aligning(&mut self) {
        if let Some(docking) = &mut self.docking {
            docking.align = false;
        }
    }

    /// From the next control step on the ship turns its nose towards `along` (world axes) and
    /// pushes with `accel` m/s² along it once it points there (at most
    /// [`Vessel::max_accel`]). With a zero direction or `accel` 0 it only stops turning or turns.
    /// Switches to [`Mode::Program`] and drops plan, aiming aid and docking. The direction holds
    /// until the next call.
    pub fn burn_along(&mut self, along: Vec3, accel: f64) {
        self.mode = Mode::Program;
        self.assist = None;
        self.route = None;
        self.core.hold = None;
        self.core.fine = None;
        self.end_docking();
        let along = along.normalize();
        let accel = if accel.is_finite() && along != Vec3::ZERO { accel.max(0.0) } else { 0.0 };
        self.burn = Some((along, accel));
    }

    /// Follows the plan from now on and switches the autopilot on. The
    /// reference path is computed here.
    pub fn engage(&mut self, plan: Plan, target: Target) {
        let track = Track::from_plan(&plan);
        let end = plan.phases()[2].0;
        self.route = Some(Route { plan, target, track, end, keep: None });
        self.core.hold = None;
        self.mode = Mode::Autopilot;
        self.assist = None;
        self.core.fine = None;
        self.end_docking();
    }

    /// After the end of the engaged plan the autopilot holds the place `ahead`
    /// metres along the orbit in front of `station` (negative: behind it)
    /// instead of a free orbit. Nothing without a plan.
    pub fn keep_beside(&mut self, station: Station, ahead: f64) {
        if let Some(route) = &mut self.route {
            route.keep = Some(Keeping { station, ahead });
        }
    }

    /// Changes the velocity at once by `dv` (m/s, ecliptic axes): the push of something that is
    /// not an engine, such as the tractor beam, which pushes the ship back as much as it pulls.
    /// Nothing while the clamps of a port hold the ship or after an impact.
    pub fn kick(&mut self, dv: Vec3) {
        if self.core.impact.is_none() && self.core.docked.is_none() {
            self.core.state.vel += dv;
        }
    }

    /// Puts the ship somewhere else at once, at the tick `ticks` (never an earlier one than now):
    /// heliocentric `pos` and `vel`, `attitude` without rotation. Every autopilot, plan, aiming
    /// aid and docking is dropped; the ship coasts. Fuel, hull and programs stay. For the jump of a
    /// warp gate; `false`, and nothing happens, after an impact or while docked.
    pub fn jump(&mut self, ticks: u64, pos: Vec3, vel: Vec3, attitude: Quat) -> bool {
        if self.core.impact.is_some() || self.core.docked.is_some() {
            return false;
        }
        self.core.ticks = ticks.max(self.core.ticks);
        let t = self.time(self.core.ticks);
        let bodies = positions_near(t, pos);
        self.core.state = State { t, pos, vel };
        self.core.gravity = gravity_from(&bodies, pos);
        self.core.bodies = bodies;
        self.core.attitude = attitude.normalize();
        self.core.rates = Vec3::ZERO;
        self.core.thrust = Vec3::ZERO;
        self.core.hold = None;
        self.core.orbit = None;
        self.core.axis = None;
        self.core.touch = None;
        self.core.anchor = Anchor::default();
        self.core.local = None;
        self.core.fine = None;
        self.mode = Mode::Coast;
        self.input = ManualInput::default();
        self.assist = None;
        self.route = None;
        self.end_docking();
        true
    }

    fn time(&self, ticks: u64) -> f64 {
        self.epoch + ticks as f64 / f64::from(TICKS_PER_SECOND)
    }

    /// Computes all full steps that end by `ticks`, and a contact up to
    /// `ticks`.
    pub fn advance_to(&mut self, ticks: u64) {
        let mut core = self.core;
        self.run(&mut core, ticks);
        self.core = core;
        if core.impact.is_some() {
            self.core.fine = None;
            self.end_docking();
        }
    }

    /// State and attitude for the display at `ticks`, including the step in
    /// progress and without changing the ship.
    pub fn render_state(&self, ticks: u64) -> (State, Quat) {
        let core = self.render_core(ticks);
        (core.state, core.attitude)
    }

    fn render_core(&self, ticks: u64) -> Core {
        let mut core = self.core;
        self.run(&mut core, ticks);
        if core.impact.is_none() && !core.departed && core.ticks < ticks {
            let part = ticks - core.ticks;
            self.step(&mut core, self.step_ticks(), part);
        }
        core
    }

    /// Full steps up to `ticks`. If the first contact lies in the step in
    /// progress but before `ticks`, it counts already now: so its time does not
    /// depend on how the time is divided.
    fn run(&self, core: &mut Core, ticks: u64) {
        let step = self.step_ticks();
        while core.impact.is_none() && !core.departed && core.ticks.saturating_add(step) <= ticks {
            self.step(core, step, step);
        }
        if core.impact.is_none() && !core.departed && core.ticks < ticks {
            let mut next = *core;
            self.step(&mut next, step, step);
            if next.impact.is_some_and(|i| i.t <= self.time(ticks)) {
                *core = next;
            }
        }
        if let Some(hit) = core.impact {
            // Rests relative to what it hit, from the tick of the contact at the
            // earliest.
            let contact = ((hit.t - self.epoch) * f64::from(TICKS_PER_SECOND)).ceil() as u64;
            core.ticks = ticks.max(contact);
            let t = self.time(core.ticks);
            core.state = match hit.obstacle {
                Obstacle::Body(body) => {
                    let center = body.state(t);
                    // The wreck lies on the ground and turns with it.
                    let up = match Shape::of(body) {
                        Some(_) => (body.orientation(t) * body.orientation(hit.t).inverse())
                            .rotate(hit.normal),
                        None => hit.normal,
                    };
                    State { pos: center.pos + up * body.surface_radius(t, up), ..center }
                }
                Obstacle::Station { station, at } => {
                    let center = station.state(t);
                    State { pos: center.pos + station.attitude(t).rotate(at), ..center }
                }
                // Never an impact of the vessel.
                Obstacle::Rock => core.state,
            };
        }
    }

    /// Acceleration (m/s², world) that the ship's own engines give it during the control step in
    /// progress, the one that begins at [`Vessel::ticks`]. For things that move relative to the
    /// ship and are advanced tick by tick ([`crate::debris`]). Zero in the clamps and after an
    /// impact. The ship is not changed.
    pub fn thrust_ahead(&self) -> Vec3 {
        let mut core = self.core;
        if core.impact.is_some() || core.departed {
            return Vec3::ZERO;
        }
        let step = self.step_ticks();
        self.step(&mut core, step, step);
        core.thrust
    }

    /// Unpowered path from the last control step on, `duration` in s.
    pub fn predict_coast(&self, duration: f64) -> Vec<State> {
        let start = self.core.state;
        // No preview needs that many attempts.
        coast_path(start, start.t + duration, u64::MAX).unwrap_or_default()
    }

    /// Control step of length `control` ticks, of which `part` ticks are flown.
    /// A contact is only searched for in full steps.
    fn step(&self, core: &mut Core, control: u64, part: u64) {
        let ticks = core.ticks + part;
        let t = self.time(ticks);
        let bodies = positions_near(t, core.state.pos);
        match (core.docked, self.docking) {
            (Some(docked), Some(docking)) => self.held(core, docked, docking, ticks, &bodies),
            _ => self.fly(core, control, part, &bodies),
        }
        core.bodies = bodies;
        core.anchor.settle(core.ship.id, core.state, core.attitude, core.local.is_some());
        self.check_orbit(core);
        // After the end of the plan the reference is the place beside the
        // station, or an orbit of its own: the final target state, carried
        // along under gravity.
        if let Some(route) = self.route.as_ref().filter(|r| t >= r.end) {
            if let Some(Keeping { station, ahead }) = route.keep {
                core.hold = Some(station.alongside(t, ahead).state(t));
                return;
            }
            let (from, span) = match core.hold {
                Some(hold) => (hold, t - hold.t),
                None => (route.target.state(route.end), t - route.end),
            };
            let mut hold = leapfrog(from, span, gravity);
            hold.t = t;
            core.hold = Some(hold);
        }
    }

    /// One step in the clamps: place and attitude follow from the tick, and the
    /// tank fills.
    fn held(
        &self,
        core: &mut Core,
        docked: Docked,
        docking: Docking,
        ticks: u64,
        bodies: &[Vec3; Body::ALL.len()],
    ) {
        if core.refuelling {
            let span = (ticks - core.ticks) as f64 / f64::from(TICKS_PER_SECOND);
            let full = core.ship.id.spec().tank.min(core.fill_limit);
            let filled = (core.ship.propellant + REFUEL_RATE * span).min(full);
            // A limit that is already passed takes nothing back.
            core.ship.propellant = filled.max(core.ship.propellant);
            core.refuelling = core.ship.propellant < full;
        }
        (core.state, core.attitude) = docked.pose(&docking, ticks, self.time(ticks));
        core.rates = Vec3::ZERO;
        core.thrust = Vec3::ZERO;
        core.main = 0.0;
        core.gravity = gravity_from(bodies, core.state.pos);
        core.ticks = ticks;
    }

    /// One step in free flight, and the contact test at the end of a full one.
    fn fly(&self, core: &mut Core, control: u64, part: u64, bodies: &[Vec3; Body::ALL.len()]) {
        if core.leaving
            && let Some(docking) = self.docking
            && (self.input.translate != Vec3::ZERO
                || docking.hatch(core.state, core.attitude).dot(docking.port.axis)
                    >= UNDOCK_DISTANCE)
        {
            core.leaving = false;
        }
        let seconds = |n: u64| n as f64 / f64::from(TICKS_PER_SECOND);
        let (h, dt) = (seconds(control), seconds(part));
        // Whether the free point follows the ship in this step, decided before it like the thrust.
        let followed = core.fine.is_some() && self.fine_beside(core).is_some();
        let command = self.command(core, h);

        let rates = core.rates + (command.rates - core.rates) * (dt / h);
        let (middle, main, rcs) = self.engines(core, &command.action, rates, dt);
        let nose = middle.rotate(NOSE);
        let thrust = burn(&mut core.ship, nose * main + rcs, (main + rcs.length()) * dt);

        // Leapfrog as in `integrator`, reusing the gravity of the previous
        // step.
        let ticks = core.ticks + part;
        let (s, t) = (core.state, self.time(ticks));
        let half = s.vel + (core.gravity + thrust) * (0.5 * dt);
        let pos = s.pos + half * dt;
        let g = gravity_from(bodies, pos);
        let state = State { t, pos, vel: half + (g + thrust) * (0.5 * dt) };

        core.axis = command.axis.or(core.axis);
        let before = core.attitude;
        core.attitude = attitude::integrate(core.attitude, core.rates, rates, dt);
        core.rates = rates;
        core.ticks = ticks;
        core.state = state;
        core.thrust = thrust;
        // Nothing without propellant.
        core.main = if thrust == Vec3::ZERO { 0.0 } else { main };
        core.gravity = g;
        core.fine = core.fine.map(|fine| {
            if followed { Fine { point: state, gravity: g } } else { fine.fall(t, dt) }
        });
        if part == control {
            core.impact = impact::contact((s, &core.bodies), (state, bodies));
            if core.impact.is_some() {
                core.rates = Vec3::ZERO;
            } else if let Some(docking) = self.docking {
                self.meet_port(core, docking, (s, before), bodies);
                self.check_departure(core, docking);
            }
        }
    }

    /// Whether a departure has come to rest at its end.
    fn check_departure(&self, core: &mut Core, docking: Docking) {
        if !core.departing {
            return;
        }
        let t = core.state.t;
        let along = docking.hatch(core.state, core.attitude).dot(docking.port.axis);
        let speed = (core.state.vel - docking.velocity(t)).length();
        if (DEPART_DISTANCE - along).abs() < DEPART_DONE.0 && speed < DEPART_DONE.1 {
            core.departing = false;
            core.departed = true;
        }
    }

    /// Control of a departure: the docked attitude, and the thrusters follow a
    /// speed away from the port that depends on the distance, on the port axis.
    fn leave(&self, docking: Docking, core: &Core, h: f64) -> Command {
        let t = core.state.t;
        let limits = Limits { rate: DOCK_RATE, ..self.limits };
        let wanted = attitude::steer_to(core.attitude, core.rates, docking.attitude(t), limits, h);
        let rates = attitude::slew(core.rates, clamp_length(wanted, DOCK_RATE), limits.accel * h);

        let axis = docking.port.axis;
        let hatch = docking.hatch(core.state, core.attitude);
        let along = hatch.dot(axis);
        let left = DEPART_DISTANCE - along;
        let speed = if along < UNDOCK_DISTANCE {
            UNDOCK_SPEED
        } else {
            (2.0 * DEPART_BRAKE * left.abs())
                .sqrt()
                .min(DEPART_GAIN * left.abs())
                .min(DEPART_SPEED)
                .copysign(left)
        };
        let aside = clamp_length((hatch - axis * along) * DEPART_GAIN, UNDOCK_SPEED);
        let station = docking.station.attitude(t + h);
        let goal = docking.velocity(t + h) + station.rotate(axis * speed - aside);
        let need = (goal - core.state.vel) * (1.0 / h) - core.gravity;
        let middle = attitude::integrate(
            core.attitude,
            core.rates,
            core.rates + (rates - core.rates) * 0.5,
            0.5 * h,
        );
        let rcs_body = clamp_length(middle.inverse().rotate(need), core.ship.id.spec().rcs_manual);
        Command { rates, action: Action::Direct { main: 0.0, rcs_body }, axis: None }
    }

    /// Whether the hatch met the plane of the port from the front in the step
    /// that led from `from` to the state of `core`, and what follows.
    fn meet_port(
        &self,
        core: &mut Core,
        docking: Docking,
        from: (State, Quat),
        bodies: &[Vec3; Body::ALL.len()],
    ) {
        let axis = docking.port.axis;
        let (a, b) = (docking.hatch(from.0, from.1), docking.hatch(core.state, core.attitude));
        let (before, after) = (a.dot(axis), b.dot(axis));
        if !(before > 0.0 && after <= 0.0) {
            return;
        }
        // Where in the step, and how far from the middle of the port.
        let u = before / (before - after);
        let crossing = a + (b - a) * u;
        let aside = crossing - axis * crossing.dot(axis);
        if aside.length() > CONTACT_RADIUS {
            return;
        }
        let t = core.state.t;
        let station = docking.station.attitude(t);
        let mut r = docking.relative(core.state, core.attitude, core.rates);
        // The offset at the moment of the contact, everything else at the end.
        r.aside = core.attitude.inverse().rotate(station.rotate(aside));
        let touch = judge(&r);
        core.touch = Some((core.ticks, touch));
        let out = station.rotate(axis);
        match touch {
            Touch::Docked => {
                let goal = docking.attitude(t);
                let docked = Docked {
                    since: core.ticks,
                    offset: b,
                    turn: attitude::rotation_to(goal, core.attitude),
                };
                (core.state, core.attitude) = docked.pose(&docking, core.ticks, t);
                core.docked = Some(docked);
                core.leaving = false;
                core.rates = Vec3::ZERO;
            }
            Touch::Bump(_) => {
                let push = ((1.0 + BOUNCE) * r.closing).max(r.closing + BOUNCE_LEAST).max(0.0);
                core.state.vel += out * push;
                core.state.pos += out * (BOUNCE_GAP - after);
            }
            Touch::Crash => {
                let place = |s: State| {
                    let center = docking.station.state(s.t);
                    docking.station.attitude(s.t).inverse().rotate(s.pos - center.pos)
                };
                let (p, q) = (place(from.0), place(core.state));
                core.impact = Some(Impact {
                    t: from.0.t + (t - from.0.t) * u,
                    obstacle: Obstacle::Station { station: docking.station, at: p + (q - p) * u },
                    normal: Vec3::ZERO,
                    // Of the hatch, as judged.
                    velocity: (core.state.vel - docking.velocity(t))
                        + core.attitude.rotate(core.rates.cross(docking.hatch_of_ship().position)),
                });
                core.rates = Vec3::ZERO;
            }
        }
        core.gravity = gravity_from(bodies, core.state.pos);
    }

    /// Attitude in the middle of a piece of `dt` s, at whose end the rates
    /// `rates` hold, plus main engine in m/s² and thrusters (world). The main
    /// engine only fires if the nose is within the thrust cone; the thrusters
    /// take up the rest, up to [`RCS_ACCEL`].
    fn engines(&self, core: &Core, action: &Action, rates: Vec3, dt: f64) -> (Quat, f64, Vec3) {
        let middle = attitude::integrate(
            core.attitude,
            core.rates,
            core.rates + (rates - core.rates) * 0.5,
            0.5 * dt,
        );
        let (main, rcs) = match *action {
            Action::Along { along, accel } => {
                let aligned = angle_between(middle.rotate(NOSE), along) < THRUST_CONE;
                (if aligned { accel } else { 0.0 }, Vec3::ZERO)
            }
            Action::Direct { main, rcs_body } => (main, middle.rotate(rcs_body)),
            Action::Track { accel, main } => {
                let nose = middle.rotate(NOSE);
                let aligned = main && angle_between(nose, accel) < THRUST_CONE;
                let main = if aligned { accel.dot(nose).clamp(0.0, self.max_accel) } else { 0.0 };
                (main, clamp_length(accel - nose * main, core.ship.id.spec().rcs_accel))
            }
        };
        (middle, main, rcs)
    }

    /// Engines and rotation in the next full control step, without changing the
    /// ship. Turning costs no propellant; with an empty tank there is no
    /// thrust.
    pub fn activity(&self) -> Activity {
        let core = &self.core;
        let h = self.step_ticks() as f64 / f64::from(TICKS_PER_SECOND);
        let command = self.command(core, h);
        let (middle, main, rcs) = self.engines(core, &command.action, command.rates, h);
        // Share for which the propellant still suffices.
        let mut ship = core.ship;
        let share = burn(&mut ship, NOSE, (main + rcs.length()) * h).x;
        Activity {
            main: main / self.max_accel * share,
            rcs: middle.inverse().rotate(rcs) * share,
            turn: (command.rates - core.rates) * (1.0 / h),
        }
    }

    /// The command of the current mode for a step of `h` s.
    fn command(&self, core: &Core, h: f64) -> Command {
        let coast = Command {
            rates: core.rates,
            action: Action::Direct { main: 0.0, rcs_body: Vec3::ZERO },
            axis: None,
        };
        if core.impact.is_some() || core.docked.is_some() {
            return coast;
        }
        match self.mode {
            Mode::Coast => coast,
            Mode::Manual => match self.docking {
                Some(docking) if core.departing => self.leave(docking, core, h),
                Some(docking) => self.dock(docking, core, h),
                None => match core.fine {
                    Some(fine) => self.fine_control(fine, core, h),
                    None => self.manual(core, h),
                },
            },
            Mode::Autopilot => self.route.as_ref().map_or(coast, |r| self.guide(r, core, h)),
            Mode::Orbit => core.orbit.map_or(coast, |o| self.insert(o, core, h)),
            Mode::Program => self.burn.map_or(coast, |(along, accel)| Command {
                rates: attitude::steer(core.attitude, core.rates, along, self.limits, h),
                action: Action::Along { along, accel: accel.min(self.max_accel) },
                axis: None,
            }),
        }
    }

    /// Manual control: thrust as given; rotation from the assist or from the
    /// sticks, which change the rates by at most the angular acceleration.
    /// Retrograde beside a station limits the thrust, see [`Vessel::stop`].
    fn manual(&self, core: &Core, h: f64) -> Command {
        let input = &self.input;
        let main = input.throttle.clamp(0.0, 1.0) * self.max_accel;
        let rcs_body = clamp_length(input.translate, 1.0) * core.ship.id.spec().rcs_manual;
        let action = Action::Direct { main, rcs_body };
        if let Some(assist) = self.assist.filter(|_| input.rotate == Vec3::ZERO) {
            if let Some(beside) = self.stop_frame(core) {
                return self.stop(assist, beside, core, (main, rcs_body), h);
            }
            let thrust = core.attitude.rotate(NOSE * main + rcs_body);
            if self.failed {
                return self.piloted(assist, core, thrust, action, h);
            }
            return Command { rates: self.follow(assist, core, thrust, h), action, axis: None };
        }
        Command { rates: self.sticks(core, h), action, axis: None }
    }

    /// Retrograde relative to `beside`: the nose follows, and the engines
    /// only ever take speed out, see the module docs. `asked` is what the
    /// lever (m/s²) and the thruster keys (body frame) ask for.
    fn stop(
        &self,
        assist: Assist,
        beside: Beside,
        core: &Core,
        asked: (f64, Vec3),
        h: f64,
    ) -> Command {
        let (lever, keys) = asked;
        let t = core.state.t;
        let relative = core.state.vel - beside.state(t).vel;
        let slow = relative.length() < beside.stop_speed();
        // What brings the velocity at the end of the step to that of the
        // reference.
        let need = (beside.state(t + h).vel - core.state.vel) * (1.0 / h) - core.gravity;
        // The main engine with the nose along `nose`: only near the direction
        // against the motion, and no more than the need along the nose.
        let limited = |nose: Vec3| {
            let aligned = !slow && angle_between(nose, -relative) < THRUST_CONE;
            if aligned { lever.min(need.dot(nose).max(0.0)) } else { 0.0 }
        };
        let expected = core.attitude.rotate(NOSE * limited(core.attitude.rotate(NOSE)) + keys);
        // With failed attitude control the pilot points the nose here too.
        let idle = Action::Direct { main: 0.0, rcs_body: keys };
        let turning = if self.failed {
            self.piloted(assist, core, expected, idle, h)
        } else {
            // While the thrusters take out the rest of a field the nose keeps still.
            let rates = if slow && matches!(beside, Beside::Spot(_)) {
                attitude::steer(core.attitude, core.rates, Vec3::ZERO, self.limits, h)
            } else {
                self.follow(assist, core, expected, h)
            };
            Command { rates, action: idle, axis: None }
        };
        let rates = turning.rates;
        let middle = attitude::integrate(
            core.attitude,
            core.rates,
            core.rates + (rates - core.rates) * 0.5,
            0.5 * h,
        );
        let mut rcs_body = keys;
        if slow {
            let need = middle.inverse().rotate(need);
            let held = self.input.translate;
            let free = |key: f64, value: f64| if key == 0.0 { value } else { 0.0 };
            let brake = Vec3::new(free(held.x, need.x), free(held.y, need.y), free(held.z, need.z));
            rcs_body += clamp_length(brake, core.ship.id.spec().rcs_manual);
        }
        let main = limited(middle.rotate(NOSE));
        Command { rates, action: Action::Direct { main, rcs_body }, axis: turning.axis }
    }

    /// Rotation rates from the sticks and from holding.
    fn sticks(&self, core: &Core, h: f64) -> Vec3 {
        let input = &self.input;
        let max = self.limits.accel * h;
        let axis = |rate: f64, stick: f64| {
            if stick != 0.0 {
                rate + stick.clamp(-1.0, 1.0) * max
            } else if input.hold && self.failed {
                self.braked(rate, max)
            } else if input.hold {
                rate - rate.clamp(-max, max)
            } else {
                rate
            }
        };
        let (w, r) = (core.rates, input.rotate);
        let rates = Vec3::new(axis(w.x, r.x), axis(w.y, r.y), axis(w.z, r.z));
        clamp_length(rates, self.limits.rate)
    }

    /// Manual control while docking: no main engine, rotation as by hand or
    /// into the docked attitude but slow near the port, fine thrusters, and braking relative
    /// to the station on the axes without a key.
    fn dock(&self, docking: Docking, core: &Core, h: f64) -> Command {
        let input = &self.input;
        let t = core.state.t;
        let still = input.rotate == Vec3::ZERO;
        // Shift is also held to brake: only turning by hand gets faster with it.
        let spec = core.ship.id.spec();
        let least = if input.full && !still { spec.dock_rate_full } else { DOCK_RATE };
        let distance = docking.hatch(core.state, core.attitude).length();
        let rate = turn_rate(distance).max(least).min(self.limits.rate);
        let limits = Limits { rate, ..self.limits };
        let wanted = if still && docking.align {
            attitude::steer_to(core.attitude, core.rates, docking.attitude(t), limits, h)
        } else if let Some(assist) = self.assist.filter(|_| still) {
            self.follow(assist, core, Vec3::ZERO, h)
        } else {
            self.sticks(core, h)
        };
        // A ship that already turns faster is braked, not stopped at once.
        let rates = attitude::slew(core.rates, clamp_length(wanted, rate), limits.accel * h);

        // What brings the velocity at the end of the step to that of the station.
        let need = input.hold.then(|| {
            let mut goal = docking.velocity(t + h);
            if core.leaving {
                goal += docking.station.attitude(t + h).rotate(docking.port.axis) * UNDOCK_SPEED;
            }
            (goal - core.state.vel) * (1.0 / h) - core.gravity
        });
        let rcs_body = self.fine_thrusters(core, rates, need, h);
        Command { rates, action: Action::Direct { main: 0.0, rcs_body }, axis: None }
    }

    /// The thrusters while docking and in fine control, body frame in m/s²: the keys with the fine
    /// force or, with [`ManualInput::full`], the full one, and on the axes without a key what
    /// `need` (world) asks for, in the attitude in which the thrust will act.
    fn fine_thrusters(&self, core: &Core, rates: Vec3, need: Option<Vec3>, h: f64) -> Vec3 {
        let input = &self.input;
        let spec = core.ship.id.spec();
        let force = if input.full { spec.rcs_manual } else { spec.dock_accel };
        let keys = input.translate;
        let mut rcs_body = clamp_length(keys, 1.0) * force;
        if let Some(need) = need {
            let middle = attitude::integrate(
                core.attitude,
                core.rates,
                core.rates + (rates - core.rates) * 0.5,
                0.5 * h,
            );
            let need = middle.inverse().rotate(need);
            let free = |key: f64, value: f64| if key == 0.0 { value } else { 0.0 };
            let brake = Vec3::new(free(keys.x, need.x), free(keys.y, need.y), free(keys.z, need.z));
            rcs_body += clamp_length(brake, force);
        }
        rcs_body
    }

    /// Fine control: rotation as by hand or by a pointing assist, no main engine, and the
    /// thrusters brake towards the reference, see the module docs.
    fn fine_control(&self, fine: Fine, core: &Core, h: f64) -> Command {
        let input = &self.input;
        let t = core.state.t;
        let idle = Action::Direct { main: 0.0, rcs_body: Vec3::ZERO };
        let (rates, axis) = match self.assist.filter(|_| input.rotate == Vec3::ZERO) {
            Some(assist) if self.failed => {
                let turning = self.piloted(assist, core, Vec3::ZERO, idle, h);
                (turning.rates, turning.axis)
            }
            Some(assist) => (self.follow(assist, core, Vec3::ZERO, h), None),
            None => (self.sticks(core, h), None),
        };
        let need = input.hold.then(|| match self.fine_beside(core) {
            Some(beside) => (beside.state(t + h).vel - core.state.vel) * (1.0 / h) - core.gravity,
            // Only the difference of gravity between point and ship: on the point the thrusters
            // stay exactly off.
            None => (fine.point.vel - core.state.vel) * (1.0 / h) + (fine.gravity - core.gravity),
        });
        let rcs_body = self.fine_thrusters(core, rates, need, h);
        Command { rates, action: Action::Direct { main: 0.0, rcs_body }, axis }
    }

    /// A rotation rate after one step of holding with the [`Helm`], differing
    /// by at most `max`. The jets never brake beyond standstill.
    fn braked(&self, rate: f64, max: f64) -> f64 {
        let force = self.helm.as_ref().and_then(|h| h.brake(rate.to_degrees()));
        let change = force.filter(|f| f.is_finite()).map_or(0.0, |f| f.clamp(-1.0, 1.0) * max);
        if change * rate < 0.0 && change.abs() > rate.abs() { 0.0 } else { rate + change }
    }

    /// Rotation rates of the pointing assist. The direction wanders with orbit
    /// and thrust, so one step is computed ahead and its rotation fed forward:
    /// [`attitude::steer`] controls in the co-rotating frame.
    fn follow(&self, assist: Assist, core: &Core, thrust: Vec3, h: f64) -> Vec3 {
        let now = core.state;
        let Some(dir) = self.direction(assist, core, now) else {
            return attitude::steer(core.attitude, core.rates, Vec3::ZERO, self.limits, h);
        };
        let drift = self.drift(assist, core, thrust, dir, h);
        let drift = core.attitude.inverse().rotate(drift);
        // There is nothing to follow around the nose.
        let drift = Vec3::new(0.0, drift.y, drift.z);
        let rates = attitude::steer(core.attitude, core.rates - drift, dir, self.limits, h);
        clamp_length(rates + drift, self.limits.rate)
    }

    /// Rotation of the target direction `dir` in rad/s (world), computed one
    /// step ahead.
    fn drift(&self, assist: Assist, core: &Core, thrust: Vec3, dir: Vec3, h: f64) -> Vec3 {
        let now = core.state;
        let accel = core.gravity + thrust;
        let next = State {
            t: now.t + h,
            pos: now.pos + now.vel * h + accel * (0.5 * h * h),
            vel: now.vel + accel * h,
        };
        self.direction(assist, core, next).map_or(Vec3::ZERO, |to| {
            let angle = angle_between(dir, to);
            // A jump, for instance when passing through zero speed, is not a
            // rotation.
            if angle > self.limits.rate * h {
                Vec3::ZERO
            } else {
                dir.cross(to).normalize() * (angle / h)
            }
        })
    }

    /// Failed attitude control: the [`Pilot`] accelerates around its axis.
    /// Across it the ship holds the rotation calm and the target in the plane,
    /// without changing the pilot's angle and rate.
    fn piloted(
        &self,
        assist: Assist,
        core: &Core,
        thrust: Vec3,
        action: Action,
        h: f64,
    ) -> Command {
        let idle = |action, axis| Command { rates: core.rates, action, axis };
        let Some(dir) = self.direction(assist, core, core.state) else {
            return idle(action, None);
        };
        let d = core.attitude.inverse().rotate(dir).normalize();
        let (axis, angle, rate) = sensors(core, d);
        let answer = self.pilot.as_ref().and_then(|p| p.steer(angle, rate));
        let Some(force) = answer.filter(|f| f.is_finite()) else {
            return idle(action, Some(axis));
        };
        let max = self.limits.accel * h;

        // Across the axis: only rotation around `level` brings the target back
        // into the plane, everything else is braked.
        let along = core.rates.dot(axis);
        let across = core.rates - axis * along;
        let level = d.cross(axis).normalize();
        let off = d.dot(axis).clamp(-1.0, 1.0).asin();
        let drift = core.attitude.inverse().rotate(self.drift(assist, core, thrust, dir, h));
        let back = (PLANE_KP * off.abs())
            .min((self.limits.accel * PLANE_SHARE * off.abs()).sqrt())
            .copysign(off);
        let goal = level * (drift.dot(level) + back);
        let across = across + clamp_length(goal - across, PLANE_SHARE * max);
        let change = across - (core.rates - axis * along);

        // The rest of the acceleration and of the maximum rate belongs to the
        // pilot.
        let left = (max * max - change.dot(change)).max(0.0).sqrt();
        let top = (self.limits.rate.powi(2) - across.dot(across)).max(0.0).sqrt();
        let want = (along + force.clamp(-1.0, 1.0) * max).clamp(-top, top);
        let next = along + (want - along).clamp(-left, left);
        Command { rates: across + axis * next, action, axis: Some(axis) }
    }

    /// Autopilot: feed-forward from the plan plus PD feedback onto the
    /// reference path.
    fn guide(&self, route: &Route, core: &Core, h: f64) -> Command {
        let t = core.state.t;
        let plan = &route.plan;
        // Mean thrust of the plan over the step, so that phase changes come
        // out right.
        let mut feed = Vec3::ZERO;
        let mut from = plan.start.t;
        for (end, thrust) in plan.phases() {
            let overlap = (end.min(t + h) - from.max(t)).max(0.0);
            feed += thrust * (overlap / h);
            from = end;
        }

        let mut accel = feed;
        if let Some((pos, vel)) = self.deviation(route, core) {
            // With a large deviation approach only so fast that the thrusters
            // can still brake in time.
            let speed = (2.0 * core.ship.id.spec().rcs_accel * pos.length()).sqrt();
            accel += (vel + clamp_length(pos * (KP / KD), speed)) * KD;
        }

        let arrived = t >= route.end;
        let burning = feed != Vec3::ZERO;
        let correcting = arrived && accel.length() > core.ship.id.spec().rcs_accel;
        // While burning or correcting point along the acceleration; otherwise
        // turn early into the direction of the next burn.
        let aim = if burning || correcting {
            accel
        } else if t < plan.phases()[0].0 {
            plan.boost
        } else if !arrived {
            plan.brake
        } else {
            Vec3::ZERO
        };
        Command {
            rates: attitude::steer(core.attitude, core.rates, aim, self.limits, h),
            action: Action::Track { accel, main: burning || correcting },
            axis: None,
        }
    }

    /// Position and velocity relative to `body`.
    fn around(&self, body: Body, core: &Core) -> Around {
        let center = body.state(core.state.t);
        let r = core.state.pos - center.pos;
        Around { up: r.normalize(), distance: r.length(), vel: core.state.vel - center.vel }
    }

    /// Velocity error to the circular orbit: circular speed at the current
    /// radius across `up`. Below [`orbit_floor`] climbing in addition, while
    /// holding the return to the remembered radius.
    fn orbit_error(&self, goal: Insertion, at: &Around) -> Vec3 {
        let climb = match goal.radius {
            Some(radius) => (ORBIT_KR * (radius - at.distance)).clamp(-20.0, 20.0),
            None => (0.01 * (orbit_floor(goal.body) - at.distance)).clamp(0.0, 50.0),
        };
        let speed = (goal.body.mu() / goal.radius.unwrap_or(at.distance)).sqrt();
        goal.normal.cross(at.up).normalize() * speed + at.up * climb - at.vel
    }

    /// Control law of [`Mode::Orbit`]: remove the velocity error over
    /// [`ORBIT_TAU`] and carry what centrifugal force does not cancel of
    /// gravity.
    fn insert(&self, goal: Insertion, core: &Core, h: f64) -> Command {
        let at = self.around(goal.body, core);
        let (up, d, mu) = (at.up, at.distance, goal.body.mu());
        let error = self.orbit_error(goal, &at);
        let sink = at.vel.dot(up);
        let across = at.vel - up * sink;
        let weight = mu / (d * d) - across.dot(across) / d;

        // Orbit reached: hold it with the thrusters only.
        if goal.radius.is_some() {
            let accel = clamp_length(error * ORBIT_KD + up * weight, core.ship.id.spec().rcs_accel);
            return Command {
                rates: attitude::steer(core.attitude, core.rates, Vec3::ZERO, self.limits, h),
                action: Action::Track { accel, main: false },
                axis: None,
            };
        }

        let mut radial = error.dot(up) / ORBIT_TAU + weight;
        // While sinking: pull up in time before the surface.
        if sink < 0.0 {
            let room = (d - goal.body.radius() - 5e3).max(1e3);
            radial = radial.max(weight + sink * sink / (2.0 * room));
        }
        // With an impact threatening never push downwards. Only climbing above
        // the minimum radius may be braked, otherwise the ship shoots far out.
        let floor = orbit_floor(goal.body);
        if (sink <= 0.0 || d < floor)
            && d < 3.0 * goal.body.radius()
            && periapsis(up * d, at.vel, mu) < floor
        {
            radial = radial.max(0.0);
        }
        // Beyond the available thrust the height comes first.
        let limit = self.max_accel;
        let mut tangential = (error - up * error.dot(up)) * (1.0 / ORBIT_TAU);
        if (up * radial + tangential).length() > limit {
            radial = radial.clamp(-ORBIT_RADIAL_SHARE * limit, ORBIT_RADIAL_SHARE * limit);
            tangential = clamp_length(tangential, (limit * limit - radial * radial).sqrt());
        }
        let accel = up * radial + tangential;
        let main = accel.length() > core.ship.id.spec().rcs_accel;
        let aim = if main { accel } else { Vec3::ZERO };
        Command {
            rates: attitude::steer(core.attitude, core.rates, aim, self.limits, h),
            action: Action::Track { accel, main },
            axis: None,
        }
    }

    /// Remembers the radius as soon as the circular orbit is reached.
    fn check_orbit(&self, core: &mut Core) {
        let (Mode::Orbit, Some(goal @ Insertion { radius: None, .. })) = (self.mode, core.orbit)
        else {
            return;
        };
        let at = self.around(goal.body, core);
        if at.distance > orbit_floor(goal.body) - 1e3
            && self.orbit_error(goal, &at).length() < ORBIT_DONE
        {
            core.orbit = Some(Insertion { radius: Some(at.distance), ..goal });
        }
    }

    /// Deviation (wanted minus actual) in position and velocity from the
    /// reference; none before the plan starts.
    fn deviation(&self, route: &Route, core: &Core) -> Option<(Vec3, Vec3)> {
        let s = core.state;
        let goal = match core.hold {
            Some(hold) => hold,
            None if s.t >= route.plan.start.t => route.track.sample(s.t),
            None => return None,
        };
        Some((goal.pos - s.pos, goal.vel - s.vel))
    }

    /// Plan finished and at most 1 km and 1 m/s off the target orbit.
    pub fn arrived(&self) -> bool {
        let Some(route) = self.route.as_ref().filter(|r| self.core.state.t >= r.end) else {
            return false;
        };
        self.deviation(route, &self.core)
            .is_some_and(|(p, v)| p.length() < ARRIVED_POS && v.length() < ARRIVED_VEL)
    }

    /// The deviation is too large for the control to make up in the time left.
    pub fn needs_replan(&self) -> bool {
        let Some(route) = &self.route else { return false };
        let Some((pos, vel)) = self.deviation(route, &self.core) else { return false };
        let left = (route.end - self.core.state.t).max(0.0);
        let spare =
            (self.max_accel - route.plan.accel).max(0.0) + self.core.ship.id.spec().rcs_accel;
        pos.length() > (spare * left * left / 16.0).clamp(5e3, 1e6)
            || vel.length() > (spare * left / 4.0).clamp(5.0, 200.0)
    }
}

/// Unpowered path from `start` to `t_end`, as with [`Vessel::predict_coast`].
/// `None` after `attempts` step attempts.
pub fn coast_path(start: State, t_end: f64, attempts: u64) -> Option<Vec<State>> {
    let mut states = vec![start];
    let tol = Tolerance::default();
    dopri5_bounded(start, t_end, tol, attempts, impact::coast_gravity, |s| states.push(*s))?;
    Some(states)
}

/// Axis of rotation, angle in degrees and rate in °/s towards the target
/// direction `d` in the body frame. The remembered axis stays as long as the
/// target lies close to its plane.
///
/// A new axis is `±nose × target`. Its sign does not follow the target but the
/// ship (positive around the up axis +Z), so that the angle is positive or
/// negative depending on the side the target is on.
fn sensors(core: &Core, d: Vec3) -> (Vec3, f64, f64) {
    let d = d.normalize();
    let axis = match core.axis {
        Some(axis) if d.dot(axis).abs() < OFF_PLANE => axis,
        kept => {
            let cross = NOSE.cross(d);
            // At 0° and 180° any transverse axis will do, best that of the
            // current rotation.
            let turning = Vec3::new(0.0, core.rates.y, core.rates.z);
            let axis = if cross.length() > MIN_AXIS {
                cross.normalize()
            } else if turning.length() > MIN_AXIS {
                turning.normalize()
            } else {
                Vec3::Z
            };
            let flip = match kept {
                Some(old) => axis.dot(old) < 0.0,
                None if axis.z.abs() > 1e-6 => axis.z < 0.0,
                None => axis.y < 0.0,
            };
            if flip { -axis } else { axis }
        }
    };
    let angle = d.dot(axis.cross(NOSE)).atan2(d.dot(NOSE));
    (axis, angle * (180.0 / PI), core.rates.dot(axis) * (180.0 / PI))
}

/// Takes the propellant for `dv` and returns the acceleration achieved. If it
/// does not suffice, only the rest is burnt.
fn burn(ship: &mut Ship, accel: Vec3, dv: f64) -> Vec3 {
    if dv <= 0.0 {
        return Vec3::ZERO;
    }
    if ship.burn(dv) {
        return accel;
    }
    let rest = ship.delta_v();
    ship.propellant = 0.0;
    accel * (rest / dv)
}

/// Lowest distance from the centre on the current Keplerian orbit.
fn periapsis(r: Vec3, v: Vec3, mu: f64) -> f64 {
    let e = (r * (v.dot(v) - mu / r.length()) - v * r.dot(v)) * (1.0 / mu);
    let h = r.cross(v);
    h.dot(h) / mu / (1.0 + e.length())
}

/// The vector shortened to at most the length `max`.
fn clamp_length(v: Vec3, max: f64) -> Vec3 {
    let l = v.length();
    if l > max { v * (max / l) } else { v }
}
