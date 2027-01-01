//! The trial of an own autopilot: three flights of a ship in a world of its own, from beside one
//! station to beside another. It costs nothing and changes nothing real.
//!
//! The flights are flown as the real ones are, control step by control step, so a program that
//! passes here flies the same there. The trial stops at the first flight that fails, and every
//! flight has limits of time and calls, so that it never takes long.

use super::{
    ARRIVE_DISTANCE, ARRIVE_SPEED, AutopilotProgram, Order, STEP, apply, arrived, destination, view,
};
use crate::{Destination, Flight, FlightConfig, docking, station::Site, voyage::station_of};
use sim::{G0, ShipId, Vessel, clock::TICKS_PER_SECOND, ship::Ship, time::from_date};

/// Longest flight time of each flight, days.
pub const DAYS: f64 = 40.0;
/// Most calls of the program in one flight.
pub const CALLS: u64 = 20_000;
/// Most instructions of all calls of the trial together.
pub const FUEL: u64 = 600_000_000;
/// A ship that gets this much farther from its destination than it started has missed it, as a
/// factor.
const LOST: f64 = 1.5;
/// A pass closer than this share of the first distance, faster than [`PASSING`], is a pass.
const PASS: f64 = 0.05;
/// ... m/s.
const PASSING: f64 = 1000.0;
/// This close and this slow counts as braked in time, m.
const NEAR: f64 = 1e5;
/// The three flights: from, to, the day of departure and its hour. They are chosen so that no
/// body is in the way of a simple flip and burn.
type Plan = (Site, Site, (i64, i64, i64), f64);
const FLIGHTS: [Plan; 3] = [
    (Site::Harbor1, Site::Depot2, (2035, 9, 10), 0.0),
    (Site::Depot2, Site::Harbor1, (2035, 9, 20), 21.0),
    (Site::Harbor1, Site::CeresPort, (2035, 9, 10), 0.0),
];

/// Why a flight of the trial failed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Failure {
    /// The program itself failed.
    Program,
    /// It passed the destination, or said it had arrived there, at this speed, m/s.
    TooFast(f64),
    /// It never got closer than this, m, and flew off.
    Missed(f64),
    /// The propellant ran out.
    Propellant,
    /// It hit a body.
    Crash(sim::Obstacle),
    /// The time or the calls ran out this far from the destination, m.
    NoEnd(f64),
    /// All calls together take too much computing.
    TooMuchWork,
}

/// One flight of the trial.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Leg {
    /// Flown from.
    pub from: Site,
    /// Flown to.
    pub to: Site,
    /// Flight time, days.
    pub days: f64,
    /// Propellant used, t.
    pub fuel: f64,
    /// Calls of the program.
    pub calls: u64,
}

/// The result of a trial.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Report {
    /// The ship has set off towards the destination.
    pub set_off: bool,
    /// It has turned and braked in time: it came by slowly.
    pub braked: bool,
    /// The flights that arrived.
    pub legs: Vec<Leg>,
    /// `None`: it passed. Otherwise the flight with number `legs.len()` failed so.
    pub failure: Option<Failure>,
}

impl Report {
    /// Whether the autopilot may fly the real ship.
    pub fn passed(&self) -> bool {
        self.failure.is_none() && self.legs.len() == FLIGHTS.len()
    }

    /// The three milestones: set off, braked in time, came to rest beside the station.
    pub fn milestones(&self) -> [bool; 3] {
        [self.set_off, self.braked, !self.legs.is_empty()]
    }

    /// The flight that failed: from and to.
    pub fn failed_flight(&self) -> Option<(Site, Site)> {
        let (from, to, ..) = *FLIGHTS.get(self.legs.len())?;
        self.failure.map(|_| (from, to))
    }
}

/// The trial of `program` with `ship`.
pub fn run(program: &dyn AutopilotProgram, ship: ShipId) -> Report {
    let mut report = Report::default();
    let mut fuel = 0;
    for flight in FLIGHTS {
        match fly(program, ship, flight, &mut report, &mut fuel) {
            Ok(leg) => report.legs.push(leg),
            Err(failure) => {
                report.failure = Some(failure);
                break;
            }
        }
    }
    report
}

fn fly(
    program: &dyn AutopilotProgram,
    id: ShipId,
    (from, to, (year, month, day), hour): Plan,
    report: &mut Report,
    fuel: &mut u64,
) -> Result<Leg, Failure> {
    let date = from_date(year, month, day) + hour * 3600.0;
    // The stations hang on the start of the journey, as in the game.
    let destined = Destination::usual(sim::Body::Mars);
    let config = FlightConfig { date, g: 0.05, destination: destined };
    let origin = Flight::new(config).map_err(|_| Failure::Program)?;
    let station = station_of(&origin, to);
    let start = destination(&station_of(&origin, from), origin.plan.start.t);
    let mut vessel = Vessel::new(start, Ship::new(id), id.spec().thrust_g.1 * G0);
    let mut instance = program.start().ok_or(Failure::Program)?;
    let full = vessel.ship().propellant;
    let first = view(&station, &vessel, None, 0.0).pos.length();
    let end = (DAYS * 86_400.0) as u64 * u64::from(TICKS_PER_SECOND);
    let (mut order, mut calls, mut closest) = (None, 0, (first, 0.0));
    let mut spent = 0;
    loop {
        let time = vessel.ticks() as f64 / f64::from(TICKS_PER_SECOND);
        let seen = view(&station, &vessel, order, time);
        let distance = seen.pos.length();
        let next = instance.step(&seen).ok_or(Failure::Program)?.cleaned(seen.max_g);
        calls += 1;
        *fuel += instance.spent() - spent;
        spent = instance.spent();
        if *fuel > FUEL {
            return Err(Failure::TooMuchWork);
        }
        if next == Order::Arrived {
            if arrived(&seen) {
                let used = (full - vessel.ship().propellant) / 1e3;
                return Ok(Leg { from, to, days: time / 86_400.0, fuel: used, calls });
            }
            let speed = seen.velocity.length();
            return Err(if distance > ARRIVE_DISTANCE.max(docking::RANGE) {
                Failure::Missed(distance)
            } else {
                Failure::TooFast(speed)
            });
        }
        order = Some(next);
        apply(next, &mut vessel);
        let until = vessel.ticks() + next.ticks();
        while vessel.ticks() < until {
            vessel.advance_to(vessel.ticks() + STEP);
            if let Some(hit) = vessel.impact() {
                return Err(Failure::Crash(hit.obstacle));
            }
        }
        if vessel.ship().propellant <= 0.0 {
            return Err(Failure::Propellant);
        }
        let there = destination(&station, vessel.state().t);
        let away = (vessel.state().pos - there.pos).length();
        let speed = (vessel.state().vel - there.vel).length();
        report.set_off |= away < 0.5 * first;
        report.braked |= away < NEAR && speed < 100.0 * ARRIVE_SPEED;
        if away < closest.0 {
            closest = (away, speed);
        }
        let passed = closest.0 < PASS * first && closest.1 > PASSING;
        let gone = away > LOST * first || (passed && away > 10.0 * PASS * first);
        if gone || vessel.ticks() >= end || calls >= CALLS {
            let (near, fast) = closest;
            return Err(if passed {
                Failure::TooFast(fast)
            } else if gone {
                Failure::Missed(near)
            } else {
                Failure::NoEnd(away)
            });
        }
    }
}
