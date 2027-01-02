//! The trial of a captain: one round trip in a world of its own, starting docked at Harbor 1.
//! It costs nothing and changes nothing real. The ship has the bought docking program there, so
//! the captain can be tried before there is one of the player's own.
//!
//! The captain need not earn; the trial fails only if the program crashes, gets nowhere or runs
//! out of propellant. It passes once the ship has docked at another station and back at
//! Harbor 1. It ends early at the limits below, so that it never takes long.

use super::{CaptainProgram, Last, Notice, Offer, Why};
use crate::{
    Destination, Flight, FlightConfig, Systems, Voyage,
    docking::pilot,
    station::Site,
    trade::{Program, START_MONEY, market::Good},
    trail::Trail,
};
use sim::{
    G0, ShipId, State, Vessel, clock::TICKS_PER_SECOND, docking::Docking, ship::Ship,
    time::from_date,
};
use std::{sync::Arc, thread, time::Duration};

/// Longest flight time of the trial, days.
pub const DAYS: f64 = 60.0;
/// Most of it spent other than on the way, days: a captain that waits that long is stuck. Time
/// beside or at a station is by far the slowest to compute, so this also keeps the trial short.
pub const IDLE_DAYS: f64 = 3.0;
/// Most calls of the program.
const CALLS: u64 = 20_000;
/// Most instructions of all calls together.
pub const FUEL: u64 = 300_000_000;
/// Most flights ordered; each one takes a planning. A round needs two.
const FLIGHTS: u32 = 6;
/// Most times the propellant may be refused.
const DRY: u32 = 3;
/// Most flights for which there may be no way: such a plan takes the longest to search.
const NO_WAY: u32 = 2;

/// The money of [`playground`], Cr.
const PLAYGROUND_MONEY: u64 = 1_000_000;
/// This far in front of the port the ship of [`playground`] begins, m.
const AHEAD: f64 = 150.0;

/// Why the trial failed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failure {
    /// The program itself failed.
    Program,
    /// It got no further: refused again and again, or no round trip in the time.
    Stuck(Option<Why>),
    /// The propellant ran out.
    Propellant,
    /// All calls together take too much computing.
    TooMuchWork,
}

/// The result of a trial.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Report {
    /// Goods have been bought at the dock.
    pub dealt: bool,
    /// The ship has docked at another station.
    pub arrived: bool,
    /// It has docked at Harbor 1 again.
    pub round: bool,
    /// `None`: it passed.
    pub failure: Option<Failure>,
    /// Flight time, days.
    pub days: f64,
    /// Deals made.
    pub deals: u32,
    /// Money gained or lost, Cr. Goods still aboard at the end count with what the dock there
    /// pays for them, as far as it takes them.
    pub profit: i64,
    /// Goods aboard have been counted in [`Report::profit`].
    pub cargo_counted: bool,
    /// Calls of the program.
    pub calls: u64,
}

impl Report {
    /// Whether the captain may run the real ship.
    pub fn passed(&self) -> bool {
        self.failure.is_none() && self.round
    }

    /// The three milestones: traded, reached another station, made the round.
    pub fn milestones(&self) -> [bool; 3] {
        [self.dealt, self.arrived, self.passed()]
    }
}

/// Counts the calls and the instructions of the program under trial.
#[derive(Default)]
struct Meter {
    calls: std::sync::atomic::AtomicU64,
    spent: std::sync::atomic::AtomicU64,
}

struct Metered {
    inner: Arc<dyn CaptainProgram>,
    meter: Arc<Meter>,
}

struct MeteredInstance {
    inner: Box<dyn super::CaptainInstance>,
    meter: Arc<Meter>,
    spent: u64,
}

impl CaptainProgram for Metered {
    fn fingerprint(&self) -> u64 {
        self.inner.fingerprint()
    }

    fn start(&self) -> Option<Box<dyn super::CaptainInstance>> {
        let inner = self.inner.start()?;
        Some(Box::new(MeteredInstance { inner, meter: self.meter.clone(), spent: 0 }))
    }
}

impl super::CaptainInstance for MeteredInstance {
    fn step(&mut self, view: &super::View) -> Option<super::Order> {
        use std::sync::atomic::Ordering::Relaxed;
        let order = self.inner.step(view);
        let spent = self.inner.spent();
        self.meter.calls.fetch_add(1, Relaxed);
        self.meter.spent.fetch_add(spent - self.spent, Relaxed);
        self.spent = spent;
        order
    }

    fn snapshot(&self) -> Vec<u8> {
        self.inner.snapshot()
    }

    fn restore(&mut self, state: &[u8]) -> bool {
        self.inner.restore(state)
    }
}

/// The world of the trial: the free game after the prologue, the ship docked at Harbor 1.
pub fn world(ship: ShipId) -> Option<Voyage> {
    let mut voyage = open_game(ship, None)?;
    voyage.trade.owned[Program::Docking.index()] = true;
    dock(voyage)
}

/// The free game after the prologue for trying things out: the ship docked at `site`, every
/// program bought and a lot of money. `None` if it cannot be set up.
pub fn playground(ship: ShipId, site: Site) -> Option<Voyage> {
    let mut voyage = open_game(ship, Some(site))?;
    voyage.trade.owned = [true; Program::ALL.len()];
    voyage.trade.money = PLAYGROUND_MONEY;
    let mut voyage = dock(voyage)?;
    voyage.keep_checkpoint();
    Some(voyage)
}

/// The free game with all systems repaired, the ship at its start or in front of a port of `site`.
fn open_game(ship: ShipId, site: Option<Site>) -> Option<Voyage> {
    let config = FlightConfig {
        date: from_date(2035, 9, 10),
        g: crate::voyage::EMERGENCY_G,
        destination: Destination::usual(sim::Body::Mars),
    };
    let flight = Flight::new(config).ok()?;
    let mut voyage = Voyage::with_ship(flight, ship);
    if let Some(site) = site {
        let t = voyage.vessel.state().t;
        let station = voyage.station(site);
        let docking = Docking { station, port: *site.ports().first()?, align: true, ship };
        let out = pilot::docked_centre(&docking) + docking.port.axis * AHEAD;
        let home = station.state(t);
        let pos = home.pos + station.attitude(t).rotate(out);
        let state = State { t, pos, vel: home.vel };
        voyage.vessel = Vessel::new(state, Ship::new(ship), config.g * G0);
        voyage.trail = Trail::new(pos);
    }
    voyage.start_outage();
    voyage.set_systems(Some(Systems {
        yaw: true,
        thrusters: true,
        hold: true,
        throttle: true,
        boost: true,
        aim: true,
        engine: true,
        drill: true,
        guns: true,
        arrays: true,
        repaired: true,
    }));
    voyage.open_up();
    Some(voyage)
}

/// Lets the bought docking program bring the ship in.
pub(crate) fn dock(mut voyage: Voyage) -> Option<Voyage> {
    voyage.toggle_docking();
    voyage.toggle_program();
    for _ in 0..4000 {
        if voyage.vessel().docked().is_some() && voyage.vessel().secured() {
            return Some(voyage);
        }
        voyage.run_on(60.0);
    }
    None
}

impl Voyage {
    /// Flies on by `seconds` of flight time at once, without what only the displays need.
    pub fn run_on(&mut self, seconds: f64) {
        self.poll();
        self.tend_program();
        if self.crash.is_some() {
            return;
        }
        if self.is_replanning()
            || self.autodock.waiting()
            || self.captain.waiting()
            || self.own_waiting()
        {
            // The planning threads need real time.
            thread::sleep(Duration::from_millis(1));
            return;
        }
        let ticks = self.clock.ticks() + (seconds * f64::from(TICKS_PER_SECOND)) as u64;
        self.clock.skip_to(ticks);
        self.fly_defended();
        self.settle();
        if self.vessel.secured() {
            self.look_at_prices();
        }
        self.finish_departure();
        self.note_touch();
        self.hold_port();
        self.check_crash(0.0);
        self.keep_checkpoint();
    }
}

/// The trial of `program` with `ship`.
pub fn run(program: Arc<dyn CaptainProgram>, ship: ShipId) -> Report {
    use std::sync::atomic::Ordering::Relaxed;
    let mut report = Report::default();
    let Some(mut voyage) = world(ship) else {
        report.failure = Some(Failure::Stuck(None));
        return report;
    };
    let meter = Arc::new(Meter::default());
    let metered = Arc::new(Metered { inner: program, meter: meter.clone() });
    voyage.set_captain_program(Offer::Ready(metered));
    voyage.toggle_captain();
    if !voyage.captain_active() {
        report.failure = Some(Failure::Program);
        return report;
    }
    let start = voyage.clock.elapsed();
    let mut idle = 0.0;
    let end = loop {
        // Short steps while the ship moves by a port, long ones while it flies.
        let step = if voyage.docking().is_some() { 60.0 } else { 3600.0 };
        let before = voyage.clock.elapsed();
        voyage.run_on(step);
        let under_way = voyage.departing()
            || voyage.mode() == sim::Mode::Autopilot && !voyage.vessel().arrived();
        if !under_way {
            idle += (voyage.clock.elapsed() - before) / 86_400.0;
        }
        report.days = (voyage.clock.elapsed() - start) / 86_400.0;
        report.deals = voyage.captain_log().len() as u32;
        report.dealt |= voyage.captain_log().iter().any(|d| d.bought);
        if voyage.vessel().secured()
            && let Some(docking) = voyage.vessel().docking()
        {
            let here = Site::of(&docking.station);
            report.arrived |= here != Site::Harbor1;
            report.round |= report.arrived && here == Site::Harbor1;
        }
        if report.round {
            break None;
        }
        if !voyage.captain_active() {
            break Some(match voyage.captain_notice() {
                Some(Notice::Failed) => Failure::Program,
                _ => Failure::Stuck(match voyage.captain_last() {
                    Some(Last::Refused(why)) => Some(why),
                    _ => None,
                }),
            });
        }
        if voyage.captain.no_way >= NO_WAY {
            break Some(Failure::Stuck(Some(Why::NoWay)));
        }
        if voyage.captain.dry >= DRY || voyage.vessel().ship().propellant <= 0.0 {
            break Some(Failure::Propellant);
        }
        if meter.spent.load(Relaxed) > FUEL {
            break Some(Failure::TooMuchWork);
        }
        if report.days >= DAYS
            || idle >= IDLE_DAYS
            || meter.calls.load(Relaxed) >= CALLS
            || voyage.captain.departures > FLIGHTS
            || voyage.crash().is_some()
        {
            let why = match voyage.captain_last() {
                Some(Last::Refused(why)) => Some(why),
                _ => None,
            };
            break Some(Failure::Stuck(why));
        }
    };
    report.failure = end;
    report.calls = meter.calls.load(Relaxed);
    // The round ends before the cargo home is sold: it is sold in a copy.
    let mut trade = voyage.trade.clone();
    if let Some(dealer) = voyage.dealer() {
        for good in Good::ALL {
            report.cargo_counted |= trade.sell(dealer, good, u32::MAX).0 > 0;
        }
    }
    report.profit = trade.money() as i64 - trade.debt() as i64 - START_MONEY as i64;
    report
}
