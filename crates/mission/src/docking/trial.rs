//! The trial of a docking program: a few approaches to ports of Harbor 1 and Depot 2, flown by a
//! ship of its own in a simulation. It costs nothing, and it uses the same view and the same
//! inputs as the real flight ([`super::program`]).

use super::program::{DockingProgram, inputs, view};
use crate::station::Site;
use sim::{
    Body, G0, Mode, Quat, ShipId, State, Station, Vec3, Vessel,
    clock::TICKS_PER_SECOND,
    docking::{Docking, Fault, Touch},
    ship::Ship,
    time::from_date,
};

/// Flight time a single approach may take, s.
pub const TIME_LIMIT: f64 = 900.0;
/// Most instructions of all calls of a trial together, so that it never takes long. A program
/// that only steers needs far less than a hundredth of it.
pub const FUEL: u64 = 1_000_000_000;
/// The hatch counts as having run into the station this far behind the port, m.
const BEHIND: f64 = 2.0;

/// One start of the trial: where and how the ship begins.
#[derive(Clone, Copy, Debug)]
pub struct Start {
    /// The station.
    pub site: Site,
    /// Index into [`Site::ports`].
    pub port: usize,
    /// The hatch in the port axes, m.
    pub pos: Vec3,
    /// Its velocity there, m/s.
    pub velocity: Vec3,
    /// Rotation away from the docked attitude: axis and angle in degrees.
    pub tilt: (Vec3, f64),
}

const fn start(
    site: Site,
    port: usize,
    pos: Vec3,
    velocity: Vec3,
    axis: Vec3,
    degrees: f64,
) -> Start {
    Start { site, port, pos, velocity, tilt: (axis, degrees) }
}

const STILL: Vec3 = Vec3::ZERO;

/// The approaches of the trial, in order.
pub const STARTS: [Start; 5] = [
    start(Site::Harbor1, 0, Vec3::new(8.0, 60.0, -6.0), STILL, Vec3::Z, 25.0),
    start(Site::Harbor1, 1, Vec3::new(-25.0, 120.0, 15.0), Vec3::new(0.2, -0.1, 0.0), X, -40.0),
    start(Site::Harbor1, 3, Vec3::new(0.0, 35.0, 2.0), Vec3::new(0.0, 0.0, 0.15), Y, 60.0),
    start(Site::Depot2, 0, Vec3::new(30.0, 90.0, 25.0), STILL, Vec3::new(1.0, 1.0, 1.0), 45.0),
    start(Site::Depot2, 1, Vec3::new(-6.0, 45.0, -20.0), Vec3::new(-0.1, 0.1, 0.1), Y, -15.0),
];

const X: Vec3 = Vec3::new(1.0, 0.0, 0.0);
const Y: Vec3 = Vec3::new(0.0, 1.0, 0.0);

/// Why an approach failed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Failure {
    /// Touched the port too fast, m/s.
    Fast(f64),
    /// Touched beside the middle, m.
    Aside(f64),
    /// Touched while sliding sideways, m/s.
    Drift(f64),
    /// Touched tilted, degrees.
    Tilted(f64),
    /// Ran into the station.
    Station,
    /// Did not dock in time; how far in front of the port the hatch was, m.
    TimedOut(f64),
    /// The program itself failed.
    Program,
    /// All calls together take too much computing.
    TooMuchWork,
}

/// What an approach achieved.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Approach {
    /// Lined up with the port and not turning.
    pub aligned: bool,
    /// Held in front of the port: lined up, in the middle, slow.
    pub held: bool,
    /// `None`: it docked.
    pub failure: Option<Failure>,
    /// Flight time it took, s.
    pub seconds: f64,
}

/// The result of a whole trial.
#[derive(Clone, Debug, PartialEq)]
pub struct Report {
    /// One per start of [`STARTS`].
    pub approaches: Vec<Approach>,
}

impl Report {
    /// Whether every approach docked: only then the program may fly the real ship.
    pub fn passed(&self) -> bool {
        self.approaches.iter().all(|a| a.failure.is_none())
    }

    /// The three milestones: lined up, held in front, docked, each in every approach. Docking
    /// includes the two before it.
    pub fn milestones(&self) -> [bool; 3] {
        let all = |f: fn(&Approach) -> bool| self.approaches.iter().all(f);
        [
            all(|a| a.aligned || a.failure.is_none()),
            all(|a| a.held || a.failure.is_none()),
            self.passed(),
        ]
    }

    /// The first approach that failed: its number from 1 and why.
    pub fn first_failure(&self) -> Option<(usize, Failure)> {
        self.approaches.iter().enumerate().find_map(|(i, a)| Some((i + 1, a.failure?)))
    }
}

/// The ship of a start at its place, in docking mode.
pub fn prepare(start: &Start, ship: ShipId) -> (Vessel, Docking) {
    let t = from_date(2035, 1, 1);
    let body: Body = start.site.body();
    let station = Station::circular(body, t, start.site.orbit_radius(), X, Y);
    let port = start.site.ports()[start.port];
    let docking = Docking { station, port, align: false, ship };
    let (axis, degrees) = start.tilt;
    let tilt = Quat::from_axis_angle(axis.normalize(), degrees.to_radians());
    let attitude = (docking.attitude(t) * tilt).normalize();
    let frame = station.attitude(t);
    let up = port.nose.cross(port.axis);
    let in_station = |v: Vec3| port.nose * v.x + port.axis * v.y + up * v.z;
    let home = station.state(t);
    let hatch = frame.rotate(port.position + in_station(start.pos));
    let pos = home.pos + hatch - attitude.rotate(docking.hatch_of_ship().position);
    let state = State { t, pos, vel: home.vel + frame.rotate(in_station(start.velocity)) };
    let mut vessel = Vessel::new(state, Ship::new(ship), 0.3 * G0);
    vessel.set_attitude(attitude);
    vessel.set_mode(Mode::Manual);
    vessel.set_docking(Some(docking));
    (vessel, docking)
}

/// Flies one approach.
pub fn approach(program: &dyn DockingProgram, ship: ShipId, start: &Start) -> Approach {
    flown(program, ship, start, &mut 0)
}

/// One approach; `spent` counts the instructions of the whole trial.
fn flown(program: &dyn DockingProgram, ship: ShipId, start: &Start, spent: &mut u64) -> Approach {
    let (mut vessel, docking) = prepare(start, ship);
    let mut out = Approach { aligned: false, held: false, failure: None, seconds: 0.0 };
    let Some(mut instance) = program.start() else {
        return Approach { failure: Some(Failure::Program), ..out };
    };
    let before_trial = *spent;
    loop {
        *spent = before_trial + instance.spent();
        let seconds = vessel.ticks() as f64 / f64::from(TICKS_PER_SECOND);
        out.seconds = seconds;
        let seen = view(&docking, &vessel, None, seconds);
        let speed = seen.velocity.length();
        let lined = seen.turn.length() <= 3.0 && seen.rates.length() <= 0.2;
        out.aligned |= lined;
        let middle = seen.pos.x.abs() <= 1.0 && seen.pos.z.abs() <= 1.0;
        out.held |= lined && middle && (5.0..=30.0).contains(&seen.pos.y) && speed <= 0.2;
        if seen.pos.y < -BEHIND {
            out.failure = Some(Failure::Station);
            return out;
        }
        if seconds >= TIME_LIMIT {
            out.failure = Some(Failure::TimedOut(seen.pos.y));
            return out;
        }
        let Some(order) = instance.step(&seen) else {
            out.failure = Some(Failure::Program);
            return out;
        };
        *spent = before_trial + instance.spent();
        if *spent > FUEL {
            out.failure = Some(Failure::TooMuchWork);
            return out;
        }
        vessel.set_input(inputs(order, &docking, &vessel));
        let before = (vessel.state(), vessel.attitude(), vessel.rates());
        vessel.advance_to(vessel.ticks() + vessel.step_ticks());
        match vessel.touch().map(|t| t.1) {
            Some(Touch::Docked) => return out,
            Some(Touch::Crash) => {
                out.failure = Some(Failure::Station);
                return out;
            }
            Some(Touch::Bump(fault)) => {
                let r = docking.relative(before.0, before.1, before.2);
                out.failure = Some(match fault {
                    Fault::Fast => Failure::Fast(r.closing),
                    Fault::Aside => Failure::Aside(r.aside.length()),
                    Fault::Drift => Failure::Drift(r.drift),
                    Fault::Tilted => Failure::Tilted(r.turn.length().to_degrees()),
                });
                return out;
            }
            None => {}
        }
        if vessel.impact().is_some() {
            out.failure = Some(Failure::Station);
            return out;
        }
    }
}

/// The whole trial of `program` with `ship`.
pub fn run(program: &dyn DockingProgram, ship: ShipId) -> Report {
    let mut approaches = Vec::new();
    let mut spent = 0;
    for start in &STARTS {
        let result = flown(program, ship, start, &mut spent);
        let crashed = matches!(result.failure, Some(Failure::Program | Failure::TooMuchWork));
        approaches.push(result);
        // A program that crashes is not tried further; what it died of stays to be told.
        if crashed {
            break;
        }
    }
    Report { approaches }
}
