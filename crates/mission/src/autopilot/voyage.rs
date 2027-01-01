//! The own autopilot as part of a [`Voyage`]: when it is asked, how a flight begins and ends and
//! what it does to time warp and swarms.
//!
//! The program is asked at the tick its last order is over, inside `Voyage::advance_vessel`, so
//! neither the frame rate nor the time warp changes the flight. `Enter` and the captain's
//! `FlyTo` come here when the player has switched it on ([`Voyage::toggle_own_autopilot`]) and it
//! has passed its trial; every other change of mode takes the ship from it.

use super::{
    AutopilotInstance, AutopilotProgram, NOTICE, Notice, Offer, Order, STEP, apply, arrived,
    destination, view,
};
use crate::{
    Destination, Flight, FlightConfig, Stage, Voyage, fleet::design, hud, station::Site,
    voyage::plan_path,
};
use lang::t;
use sim::{
    G0, Mode, Vec3,
    autopilot::{Plan, REPLAN_FLIP_TIME, estimate},
    clock::{TICKS_PER_SECOND, WARP_LEVELS},
};
use std::sync::Arc;

const SECOND: f64 = TICKS_PER_SECOND as f64;
/// Most calls of the program in one second of real time: the time warp falls while the orders
/// are so short that there would be more.
const CALLS: f64 = 2000.0;
/// Thrust for the guess of the flight time, which only swarms use, g.
const GUESS_G: f64 = 0.3;

/// A run from a save that waits for its program.
pub(super) struct Saved {
    pub(super) fingerprint: u64,
    pub(super) state: Vec<u8>,
}

pub(super) enum Flying {
    Waiting(Saved),
    Running { fingerprint: u64, instance: Box<dyn AutopilotInstance> },
}

/// A flight of the program.
pub(super) struct Run {
    pub(super) flying: Flying,
    /// Flown to.
    pub(super) site: Site,
    /// Tick of the start.
    pub(super) since: u64,
    /// Tick of the next call.
    pub(super) next: u64,
    /// The order in force.
    pub(super) order: Option<Order>,
    /// A guess of the whole flight time at the start, s.
    pub(super) estimate: f64,
    /// The time warp the player has chosen.
    pub(super) warp: u32,
}

/// The own autopilot of a voyage.
#[derive(Default)]
pub struct OwnPilot {
    /// The player wants it to fly instead of the built-in one.
    pub(super) on: bool,
    offer: Option<Arc<dyn AutopilotProgram>>,
    /// The program is still being built for the first time.
    pending: bool,
    pub(super) run: Option<Run>,
    notice: Option<(Notice, f64)>,
}

/// Why no flight of the program began.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StartError {
    /// It is not switched on, has not passed its trial or does not fly to this destination.
    NotWanted,
    /// The program failed at once.
    Failed,
}

impl OwnPilot {
    /// Whether a program flies (or waits to be built after loading).
    pub(crate) fn flying(&self) -> bool {
        self.run.is_some()
    }

    /// Takes over what does not belong to the journey: the choice and the program.
    pub(crate) fn carried(&self) -> Self {
        Self { on: self.on, offer: self.offer.clone(), ..Self::default() }
    }

    pub(crate) fn tick(&mut self, dt: f64) {
        self.notice = self.notice.map(|(n, left)| (n, left - dt)).filter(|n| n.1 > 0.0);
    }

    fn say(&mut self, notice: Notice) {
        self.notice = Some((notice, NOTICE));
    }
}

impl Voyage {
    /// The game says what it has: a new program for a running flight, one to start, or none.
    pub fn set_autopilot_program(&mut self, offer: Offer) {
        let program = match offer {
            Offer::Pending => {
                self.own_pilot.pending = self.own_pilot.offer.is_none();
                return;
            }
            Offer::Unavailable => None,
            Offer::Ready(program) => Some(program),
        };
        self.own_pilot.pending = false;
        if self.own_pilot.offer.is_some() != program.is_some() {
            self.forget_estimates();
        }
        self.own_pilot.offer.clone_from(&program);
        let Some(run) = &mut self.own_pilot.run else { return };
        let Some(program) = program else {
            return self.fail_own(Notice::Gone);
        };
        let fingerprint = program.fingerprint();
        let (saved, mut notice) = match &run.flying {
            Flying::Running { fingerprint: old, .. } if *old == fingerprint => return,
            Flying::Running { .. } => (None, Some(Notice::Changed)),
            Flying::Waiting(s) if s.fingerprint == fingerprint => (Some(s.state.clone()), None),
            Flying::Waiting(_) => (None, Some(Notice::Changed)),
        };
        let mut instance = program.start();
        let mut restored = false;
        if let (Some(state), Some(running)) = (&saved, &mut instance) {
            restored = running.restore(state);
            if !restored {
                notice = Some(Notice::Lost);
                instance = program.start();
            }
        }
        let Some(instance) = instance else {
            return self.fail_own(Notice::Failed);
        };
        run.flying = Flying::Running { fingerprint, instance };
        // A restored run goes on with the order it had; a new program is asked now.
        if !restored {
            run.since = self.vessel.ticks();
            run.next = run.since;
            run.order = None;
        }
        if let Some(notice) = notice {
            self.own_pilot.say(notice);
        }
    }

    /// Whether the player wants their own autopilot to fly.
    pub fn own_autopilot_on(&self) -> bool {
        self.own_pilot.on
    }

    /// Whether there is a program that has passed its trial.
    pub fn own_autopilot_ready(&self) -> bool {
        self.own_pilot.offer.is_some()
    }

    /// Switches between the own and the built-in autopilot, for `Enter` and the captain; a
    /// flight under way goes on as it is. Without a passed trial it cannot be switched on.
    pub fn toggle_own_autopilot(&mut self) {
        if self.stage != Stage::Open {
            return;
        }
        if self.own_pilot.on {
            self.own_pilot.on = false;
            self.forget_estimates();
            return self.own_pilot.say(Notice::SwitchedOff);
        }
        if self.own_pilot.offer.is_none() {
            return self.own_pilot.say(Notice::NotReady);
        }
        self.own_pilot.on = true;
        self.own_pilot.say(Notice::SwitchedOn);
        self.forget_estimates();
    }

    /// Whether the own autopilot flies the ship.
    pub fn own_flying(&self) -> bool {
        self.own_pilot.flying()
    }

    /// Whether it flies to `site`.
    pub(crate) fn own_flying_to(&self, site: Site) -> bool {
        self.own_pilot.run.as_ref().is_some_and(|r| r.site == site)
    }

    /// The message about the own autopilot, if one is up.
    pub fn own_notice(&self) -> Option<Notice> {
        self.own_pilot.notice.map(|n| n.0)
    }

    /// Whether the clock has to stand until the program is there: a loaded flight, or a captain
    /// that would order a flight with it.
    pub(crate) fn own_waiting(&self) -> bool {
        matches!(&self.own_pilot.run, Some(Run { flying: Flying::Waiting(_), .. }))
            || self.own_pilot.on && self.own_pilot.pending && self.captain_active()
    }

    /// The station the own autopilot would fly to, if it is the one to fly there.
    pub(crate) fn own_wanted(&self, goal: Destination) -> Option<Site> {
        let own = &self.own_pilot;
        let usable = self.stage == Stage::Open && own.on && own.offer.is_some();
        // Rocks are the business of the built-in one.
        goal.site().filter(|_| usable && !self.mining.running())
    }

    /// Starts a flight of the program to `site` from the ship as it is.
    pub(crate) fn start_own(&mut self, site: Site) -> Result<(), StartError> {
        if self.own_wanted(Destination::Station(site)).is_none() {
            return Err(StartError::NotWanted);
        }
        let Some(program) = self.own_pilot.offer.clone() else {
            return Err(StartError::NotWanted);
        };
        let now = self.vessel.state();
        let station = self.station(site);
        let config = FlightConfig {
            date: now.t,
            g: self.capped(self.pending.g),
            destination: Destination::Station(site),
        };
        let Some((instance, flight)) = program.start().zip(unpowered(config, now)) else {
            // As the notice says: whatever flew the ship before does not go on.
            self.replanning.cancel();
            self.set_mode(Mode::Coast);
            self.own_pilot.say(Notice::Failed);
            return Err(StartError::Failed);
        };
        let (guess, _) =
            estimate(now, |t| destination(&station, t), GUESS_G * G0, REPLAN_FLIP_TIME);
        // A fresh start: whatever else flew the ship ends.
        self.replanning.cancel();
        self.legs.pending = None;
        self.legs.refusal = None;
        self.error = None;
        self.end_burn();
        self.stop_exercise();
        self.stop_drill();
        (self.lever, self.lever_dir) = (None, 0.0);
        self.input.throttle = 0.0;
        self.input.rotate = Vec3::ZERO;
        self.input.translate = Vec3::ZERO;
        self.input.full = false;
        self.vessel.set_input(self.input);
        self.vessel.burn_along(Vec3::ZERO, 0.0);
        self.fit_thrust(Mode::Program);

        self.plan_path = plan_path(&flight);
        self.plan_hit = None;
        self.flight = flight;
        self.disturbed = false;
        self.left_plan = true;
        self.prediction_age = None;
        self.probe = None;
        self.legs.flown = true;
        self.defence.new_leg();
        let since = self.vessel.ticks();
        self.own_pilot.run = Some(Run {
            flying: Flying::Running { fingerprint: program.fingerprint(), instance },
            site,
            since,
            next: since,
            order: None,
            estimate: if guess.is_finite() { guess.clamp(0.0, 3e7) } else { 0.0 },
            warp: self.clock.warp(),
        });
        self.own_pilot.say(Notice::Flying);
        self.hold_port();
        self.ask_own();
        Ok(())
    }

    /// Takes the ship from the program without touching the mode: whoever does so sets it.
    pub(crate) fn drop_own(&mut self, notice: Option<Notice>) {
        if self.own_pilot.run.take().is_some()
            && let Some(notice) = notice
        {
            self.own_pilot.say(notice);
        }
    }

    /// The flight cannot go on: the ship coasts and says why.
    fn fail_own(&mut self, notice: Notice) {
        self.drop_own(Some(notice));
        self.vessel.set_mode(Mode::Coast);
        self.fit_thrust(Mode::Coast);
        self.prediction_age = None;
    }

    /// The program has reported its arrival rightly: the built-in autopilot holds the place
    /// beside the station, as after its own flights.
    fn arrive_own(&mut self) {
        let Some(run) = self.own_pilot.run.take() else { return };
        let now = self.vessel.state();
        let config = FlightConfig {
            date: now.t,
            g: self.capped(self.pending.g),
            destination: Destination::Station(run.site),
        };
        let target = self.station(run.site).alongside(now.t, -crate::station::BESIDE);
        let Some(flight) = unpowered(config, now) else {
            self.vessel.set_mode(Mode::Coast);
            return;
        };
        self.vessel.set_max_accel(config.g * G0);
        self.engage(flight.aimed(target));
        self.own_pilot.say(Notice::Arrived);
    }

    /// Asks the program for its next order, at the control step the ship is at.
    fn ask_own(&mut self) {
        if self.vessel.ship().propellant <= 0.0 {
            return self.fail_own(Notice::Dry);
        }
        let Some(run) = &self.own_pilot.run else { return };
        let station = self.station(run.site);
        let ticks = self.vessel.ticks();
        let time = ticks.saturating_sub(run.since) as f64 / SECOND;
        let seen = view(&station, &self.vessel, run.order, time);
        let Some(run) = &mut self.own_pilot.run else { return };
        let Flying::Running { instance, .. } = &mut run.flying else { return };
        let Some(order) = instance.step(&seen) else {
            return self.fail_own(Notice::Failed);
        };
        let order = order.cleaned(seen.max_g);
        if order == Order::Arrived {
            return if arrived(&seen) {
                self.arrive_own()
            } else {
                self.fail_own(Notice::FalseArrival)
            };
        }
        run.order = Some(order);
        run.next = ticks + order.ticks();
        apply(order, &mut self.vessel);
        self.prediction_age = None;
    }

    /// Flies full control steps up to `ticks` with the program, asking it whenever its order is
    /// over.
    pub(crate) fn fly_own(&mut self, ticks: u64) {
        while let Some(run) = &self.own_pilot.run {
            if matches!(run.flying, Flying::Waiting(_))
                || self.vessel.mode() != Mode::Program
                || self.vessel.impact().is_some()
                || self.vessel.departed()
            {
                return;
            }
            if self.vessel.ticks() >= run.next {
                self.ask_own();
                continue;
            }
            if self.vessel.ticks() + STEP > ticks {
                return;
            }
            self.vessel.advance_to(self.vessel.ticks() + STEP);
            self.tend_power();
        }
    }

    /// The highest time warp the orders of the program allow.
    pub(crate) fn own_warp_cap(&self) -> Option<u32> {
        let order = self.own_pilot.run.as_ref()?.order?;
        let most = CALLS * order.seconds();
        WARP_LEVELS.into_iter().rev().find(|&w| f64::from(w) <= most)
    }

    /// Goes back to the chosen time warp after short orders, and down for them.
    pub(crate) fn restore_own_warp(&mut self) {
        let Some(run) = &self.own_pilot.run else { return };
        let chosen = if self.captain_active() { self.clock.warp() } else { run.warp };
        let wanted = chosen.min(self.own_warp_cap().unwrap_or(u32::MAX));
        while self.clock.warp() > wanted {
            self.clock.slower();
        }
        while self.clock.warp() < wanted && self.clock.warp() < self.warp_limit() {
            self.clock.faster();
        }
    }

    /// The player has chosen a time warp: the flight goes back to it.
    pub(crate) fn note_own_warp(&mut self) {
        let warp = self.clock.warp();
        if let Some(run) = &mut self.own_pilot.run {
            run.warp = warp;
        }
    }

    /// For the swarms: ticks of the start, the middle and the expected end of a flight of the
    /// program, and that end in s since J2000.
    pub(crate) fn own_windows(&self) -> Option<([(u64, u64); 2], f64)> {
        let run = self.own_pilot.run.as_ref()?;
        let length = (run.estimate * SECOND) as u64;
        let (middle, end) = (run.since + length / 2, run.since + length);
        let epoch = self.clock.time() - self.clock.elapsed();
        Some(([(run.since, middle), (middle, end)], epoch + end as f64 / SECOND))
    }

    /// Where the flight of the program stands, for the displays: the destination, the distance
    /// to it in m, the speed relative to it in m/s and the time to the next call in s.
    pub fn own_status(&self) -> Option<(Site, f64, f64, f64)> {
        let run = self.own_pilot.run.as_ref()?;
        let (ship, _) = self.render_state();
        let there = destination(&self.station(run.site), ship.t);
        let next = run.next.saturating_sub(self.clock.ticks()) as f64 / SECOND;
        Some((run.site, (ship.pos - there.pos).length(), (ship.vel - there.vel).length(), next))
    }

    /// One line on the flight of the program; `None` while it does not fly.
    pub fn own_line(&self) -> Option<String> {
        let (site, distance, ..) = self.own_status()?;
        let name = site.name();
        if self.own_waiting() {
            return Some(t!(
                format!("Dein Autopilot: nach {name}, wird geladen"),
                format!("Your autopilot: to {name}, loading")
            ));
        }
        let distance = hud::distance(distance);
        let ship = design(self.ship_id()).name.get();
        Some(t!(
            format!("Dein Autopilot: {ship} nach {name}, noch {distance}"),
            format!("Your autopilot: {ship} to {name}, {distance} to go")
        ))
    }
}

/// A flight whose plan is over at once: what the displays and saves hold while no plan of the
/// built-in autopilot flies. `None` outside the dates of the orbit data.
fn unpowered(config: FlightConfig, start: sim::State) -> Option<Flight> {
    let plan = Plan {
        start,
        accel: 1.0,
        flip_time: 0.0,
        boost: Vec3::ZERO,
        brake: Vec3::ZERO,
        tilt: Vec3::ZERO,
    };
    Flight::from_plan(config, plan).ok()
}
