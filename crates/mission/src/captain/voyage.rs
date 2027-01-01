//! The captain as part of a [`Voyage`]: when it is asked, how its orders are carried out and what
//! stops it.
//!
//! The captain looks at its order on a grid of clock ticks kept in its run: every 64 s of flight
//! time while flying, every second while docking or refuelling, every 1/8 s after an order that
//! was done at once, every 60 s while there is nothing to do. The program itself is asked when an
//! order has ended and otherwise only every 10 minutes of a flight or every minute. The flight is
//! brought to exactly that tick before, and the clock stands there while the captain acts, so
//! neither the frame rate nor the time warp changes anything.

use super::{
    CaptainInstance, Deal, LEAST_HULL, LOG, Last, MOST_REFUSALS, NOTICE, Notice, Offer, Order,
    Quote, Seen, View, Why,
};
use crate::{
    Destination, Stage, Voyage,
    docking::{self, view::dock_name},
    leg::Refusal,
    station::Site,
    trade::market::{GOODS, Good, market_of},
};
use lang::t;
use sim::{
    Mode, SimClock,
    clock::{ClockSnapshot, TICKS_PER_SECOND},
    docking::UNDOCK_DISTANCE,
    time::{DAY, from_date},
};
use std::sync::Arc;

const SECOND: u64 = TICKS_PER_SECOND as u64;
/// Ticks between two looks at a flight.
const FLIGHT_LOOK: u64 = 64 * SECOND;
/// Ticks between two calls during a flight.
const FLIGHT_BEAT: u64 = 600 * SECOND;
/// Ticks between two calls while nothing ends.
const BEAT: u64 = 60 * SECOND;
/// Ticks until the next call after an order that ended at once.
const SOON: u64 = 8;

/// A run from a save that waits for its program.
pub(super) struct Saved {
    pub(super) fingerprint: u64,
    pub(super) state: Vec<u8>,
}

pub(super) enum Flying {
    Waiting(Saved),
    Running { fingerprint: u64, instance: Box<dyn CaptainInstance> },
}

/// A captain at work, or stopped with its memory.
pub(super) struct Run {
    pub(super) flying: Flying,
    pub(super) paused: bool,
    /// Tick of the start.
    pub(super) since: u64,
    /// Tick of the next look.
    pub(super) next: u64,
    /// Tick of the last call.
    pub(super) asked: u64,
    /// The order given last, other than [`Order::Wait`].
    pub(super) order: Order,
    pub(super) last: Last,
    /// The last call answered [`Order::Wait`].
    pub(super) waiting: bool,
    pub(super) refusals: u32,
    /// Docking was refused for want of a program: the pilot docks.
    pub(super) by_hand: bool,
    /// The time warp the player has chosen.
    pub(super) warp: u32,
}

/// The trade captain of a voyage.
#[derive(Default)]
pub struct Captaincy {
    pub(super) run: Option<Run>,
    pub(super) offer: Option<Arc<dyn super::CaptainProgram>>,
    pub(super) notice: Option<(Notice, f64)>,
    pub(super) log: Vec<Deal>,
    /// Flights ordered so far; only the trial looks at it.
    pub(super) departures: u32,
    /// Flights refused for want of a way and of propellant; likewise.
    pub(super) no_way: u32,
    pub(super) dry: u32,
    /// The captain itself is carrying out an order.
    pub(super) acting: bool,
}

impl Captaincy {
    /// Whether the clock has to stand until the program of a save is there.
    pub(crate) fn waiting(&self) -> bool {
        matches!(&self.run, Some(Run { flying: Flying::Waiting(_), paused: false, .. }))
    }

    /// The tick of the next look, if the captain is at work.
    pub(crate) fn due(&self) -> Option<u64> {
        let run = self.run.as_ref()?;
        (!run.paused && matches!(run.flying, Flying::Running { .. })).then_some(run.next)
    }

    pub(crate) fn tick(&mut self, dt: f64) {
        self.notice = self.notice.map(|(n, left)| (n, left - dt)).filter(|n| n.1 > 0.0);
    }

    fn say(&mut self, notice: Notice) {
        self.notice = Some((notice, NOTICE));
    }

    /// What a fresh journey keeps: the program that is there and the log.
    pub(crate) fn carried(&self) -> Self {
        Self { offer: self.offer.clone(), log: self.log.clone(), ..Self::default() }
    }
}

impl Voyage {
    /// The game says what it has: a new program for a run, one to start, or none.
    pub fn set_captain_program(&mut self, offer: Offer) {
        let program = match offer {
            Offer::Pending => return,
            Offer::Unavailable => None,
            Offer::Ready(program) => Some(program),
        };
        self.captain.offer.clone_from(&program);
        let Some(run) = &mut self.captain.run else { return };
        let Some(program) = program else {
            // A stopped captain keeps its memory until there is a program again.
            if !run.paused {
                self.captain.run = None;
                self.captain.say(Notice::NotReady);
            }
            return;
        };
        let fingerprint = program.fingerprint();
        let (saved, mut notice) = match &run.flying {
            Flying::Running { fingerprint: old, .. } if old == &fingerprint => return,
            Flying::Running { .. } => (None, Some(Notice::Changed)),
            Flying::Waiting(s) if s.fingerprint == fingerprint => (Some(s.state.clone()), None),
            Flying::Waiting(_) => (None, Some(Notice::Changed)),
        };
        let mut instance = program.start();
        if let (Some(state), Some(running)) = (&saved, &mut instance)
            && !running.restore(state)
        {
            notice = Some(Notice::Lost);
            instance = program.start();
        }
        let Some(instance) = instance else {
            self.captain.run = None;
            return self.captain.say(Notice::Failed);
        };
        run.flying = Flying::Running { fingerprint, instance };
        if let Some(notice) = notice {
            self.captain.say(notice);
        }
    }

    /// Whether there is a captain that could be started, or one is there.
    pub fn captain_ready(&self) -> bool {
        self.captain.offer.is_some()
    }

    /// Whether a captain is at work.
    pub fn captain_active(&self) -> bool {
        self.captain.run.as_ref().is_some_and(|r| !r.paused)
    }

    /// Whether the captain has the ship: running and not waiting for the pilot to dock.
    pub(crate) fn captain_flying(&self) -> bool {
        self.captain.run.as_ref().is_some_and(|r| !r.paused && !r.by_hand)
    }

    /// Whether a captain is stopped and can go on.
    pub fn captain_paused(&self) -> bool {
        self.captain.run.as_ref().is_some_and(|r| r.paused)
    }

    /// The message about the captain, if one is up.
    pub fn captain_notice(&self) -> Option<Notice> {
        self.captain.notice.map(|n| n.0)
    }

    /// The deals the captain has made, the newest last.
    pub fn captain_log(&self) -> &[Deal] {
        &self.captain.log
    }

    /// What became of the last order.
    pub fn captain_last(&self) -> Option<Last> {
        self.captain.run.as_ref().map(|r| r.last)
    }

    /// The key Shift+H: starts the captain that passed its trial, stops it, or lets a stopped one
    /// go on.
    pub fn toggle_captain(&mut self) {
        if self.stage != Stage::Open || self.crash.is_some() {
            return;
        }
        let now = self.clock.ticks();
        let warp = self.clock.warp();
        match &mut self.captain.run {
            Some(run) if !run.paused => self.pause_captain(Notice::Paused),
            Some(run) => {
                if self.captain.offer.is_none() {
                    return self.captain.say(Notice::NotReady);
                }
                run.paused = false;
                run.refusals = 0;
                run.next = now;
                run.warp = warp;
                run.waiting = false;
                self.captain.say(Notice::Started);
                self.end_fine();
            }
            None => {
                let Some(program) = self.captain.offer.clone() else {
                    return self.captain.say(Notice::NotReady);
                };
                let Some(instance) = program.start() else {
                    return self.captain.say(Notice::Failed);
                };
                self.captain.run = Some(Run {
                    flying: Flying::Running { fingerprint: program.fingerprint(), instance },
                    paused: false,
                    since: now,
                    next: now,
                    asked: 0,
                    order: Order::Wait,
                    last: Last::Nothing,
                    waiting: false,
                    refusals: 0,
                    by_hand: false,
                    warp,
                });
                self.captain.say(Notice::Started);
                self.end_fine();
            }
        }
    }

    /// Stops the captain; it keeps its memory.
    fn pause_captain(&mut self, notice: Notice) {
        let Some(run) = &mut self.captain.run else { return };
        if run.paused {
            return;
        }
        run.paused = true;
        run.by_hand = false;
        let running = std::mem::replace(&mut run.order, Order::Wait);
        run.last = Last::Refused(Why::Interrupted);
        self.captain.say(notice);
        // A docking under way for the captain ends; a flight goes on.
        if running == Order::Dock {
            let acting = std::mem::replace(&mut self.captain.acting, true);
            self.stop_program();
            self.captain.acting = acting;
        }
    }

    /// The pilot has done something that is the captain's business: Enter or a deal.
    pub(crate) fn interrupt_captain(&mut self) {
        if !self.captain.acting && self.captain_active() {
            self.pause_captain(Notice::Paused);
        }
    }

    /// The pilot has steered. While the captain waits for the pilot to dock, that is wanted.
    pub(crate) fn interrupt_by_steering(&mut self) {
        if self.captain.run.as_ref().is_some_and(|r| !r.by_hand) {
            self.interrupt_captain();
        }
    }

    /// The player has chosen a time warp: the captain goes back to it.
    pub(crate) fn note_warp(&mut self) {
        let warp = self.clock.warp();
        if let Some(run) = &mut self.captain.run {
            run.warp = warp;
        }
    }

    /// Goes back to the chosen time warp once what slowed it is over.
    pub(crate) fn restore_warp(&mut self) {
        let Some(run) = &self.captain.run else { return };
        if run.paused || run.by_hand {
            return;
        }
        let wanted = run.warp;
        while self.clock.warp() < wanted && self.clock.warp() < self.warp_limit() {
            self.clock.faster();
        }
    }

    /// Looks at the captain's order at `tick`, up to which the ship has just flown. The clock
    /// stands at that tick meanwhile, and stays there if a flight has to be planned.
    pub(crate) fn captain_look(&mut self, tick: u64) {
        let before = self.clock.snapshot();
        self.clock.stop_at(tick);
        self.settle();
        self.note_touch();
        self.hold_port();
        // The prices as the captain finds them, and as it leaves them.
        if self.vessel.secured() {
            self.look_at_prices();
        }
        self.keep_checkpoint();
        self.captain.acting = true;
        self.captain_step(tick);
        self.captain.acting = false;
        self.hold_port();
        if self.is_replanning() {
            let epoch = self.clock.time() - self.clock.elapsed();
            self.clock.set_limit(Some(from_date(2050, 1, 1) - epoch));
        } else {
            let level = self.clock.snapshot().level;
            if let Some(clock) = SimClock::restore(ClockSnapshot { level, ..before }) {
                self.clock = clock;
            }
        }
    }

    fn captain_step(&mut self, tick: u64) {
        let docked = self.vessel.secured();
        let hull = self.defence.hull();
        let Some(run) = &mut self.captain.run else { return };
        // Never twice at the same tick.
        run.next = tick + SOON;
        if hull < LEAST_HULL {
            return self.pause_captain(Notice::Hull);
        }
        let mut finished = false;
        if run.by_hand && docked {
            run.by_hand = false;
            run.last = Last::Done;
            finished = true;
        } else if run.last == Last::Running {
            let order = run.order;
            let outcome = self.order_outcome(order);
            if outcome != Last::Running {
                self.finish_order(outcome);
                finished = true;
            }
        }
        let Some(run) = &mut self.captain.run else { return };
        if run.paused {
            return;
        }
        let running = run.last == Last::Running;
        let beat = if running && matches!(run.order, Order::FlyTo(_)) { FLIGHT_BEAT } else { BEAT };
        // After an order that ended at once the program is asked again right away.
        let idle = !running && !run.waiting && !run.by_hand;
        if finished || idle || tick.saturating_sub(run.asked) >= beat {
            self.ask_captain(tick);
        }
        let Some(run) = &mut self.captain.run else { return };
        let wait = match (run.last, run.order) {
            (Last::Running, Order::FlyTo(_)) => FLIGHT_LOOK,
            (Last::Running, _) => SECOND,
            _ if run.by_hand => SECOND,
            _ if run.waiting => BEAT,
            _ => SOON,
        };
        run.next = tick + wait;
    }

    /// Writes down how the order ended; ten refusals in a row stop the captain.
    fn finish_order(&mut self, outcome: Last) {
        match outcome {
            Last::Refused(Why::NoWay) => self.captain.no_way += 1,
            Last::Refused(Why::NoPropellant) => self.captain.dry += 1,
            _ => {}
        }
        let Some(run) = &mut self.captain.run else { return };
        run.last = outcome;
        match outcome {
            Last::Done => run.refusals = 0,
            Last::Refused(Why::NoDockingProgram | Why::Interrupted) => {}
            Last::Refused(why) => {
                run.refusals += 1;
                if run.refusals >= MOST_REFUSALS {
                    self.pause_captain(Notice::Stuck(why));
                    if let Some(run) = &mut self.captain.run {
                        run.last = outcome;
                    }
                }
            }
            Last::Nothing | Last::Running => {}
        }
    }

    fn ask_captain(&mut self, tick: u64) {
        let view = self.captain_view(tick);
        let Some(view) = view else { return };
        let Some(run) = &mut self.captain.run else { return };
        let Flying::Running { instance, .. } = &mut run.flying else { return };
        run.asked = tick;
        let Some(order) = instance.step(&view) else {
            self.captain.run = None;
            return self.captain.say(Notice::Failed);
        };
        run.waiting = order == Order::Wait;
        if order == Order::Wait || (run.last == Last::Running && run.order == order) {
            return;
        }
        if run.last == Last::Running {
            let old = run.order;
            self.cancel_order(old);
        }
        let outcome = self.begin_order(order);
        if let Some(run) = &mut self.captain.run {
            run.order = order;
            run.last = Last::Running;
        }
        if outcome != Last::Running {
            self.finish_order(outcome);
        }
    }

    /// Another order replaces `old`.
    fn cancel_order(&mut self, old: Order) {
        match old {
            Order::Dock => self.stop_program(),
            Order::FlyTo(_) => self.drop_leg(),
            Order::Wait | Order::Undock | Order::Buy(..) | Order::Sell(..) | Order::Refuel => {}
        }
    }

    /// The station the ship is held at.
    fn docked_site(&self) -> Option<Site> {
        let docking = self.vessel.docking().filter(|_| self.vessel.secured())?;
        Some(Site::of(&docking.station))
    }

    /// The nearest station within docking range.
    fn near_site(&self) -> Option<Site> {
        self.distances()
            .into_iter()
            .zip(Site::ALL)
            .filter(|(d, _)| *d <= docking::RANGE)
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, site)| site)
    }

    fn distances(&self) -> [f64; 4] {
        let (ship, attitude) = self.render_state();
        Site::ALL.map(|site| docking::distance(self.ship_id(), &self.station(site), ship, attitude))
    }

    /// Whether the autopilot is on its way to `site`.
    fn flying_to(&self, site: Site) -> bool {
        let destination = Destination::Station(site);
        self.pending_leg() == Some(destination)
            || self.own_flying_to(site)
            || self.mode() == Mode::Autopilot
                && self.flight.config.destination == destination
                && !self.vessel.arrived()
    }

    /// Starts an order; what is returned is how it stands right away.
    fn begin_order(&mut self, order: Order) -> Last {
        match order {
            Order::Wait => Last::Done,
            Order::FlyTo(site) => self.fly_for_captain(site),
            Order::Dock => {
                if self.vessel.docked().is_some() {
                    return if self.vessel.secured() { Last::Done } else { Last::Running };
                }
                if self.near_site().is_none() {
                    return Last::Refused(Why::NoStation);
                }
                if !self.docking_helper() {
                    if let Some(run) = &mut self.captain.run {
                        run.by_hand = true;
                    }
                    return Last::Refused(Why::NoDockingProgram);
                }
                if self.vessel.docking().is_none() {
                    self.toggle_docking();
                }
                if !self.program_flying() {
                    self.toggle_program();
                }
                if self.program_flying() {
                    Last::Running
                } else {
                    Last::Refused(Why::DockingFailed)
                }
            }
            Order::Undock => {
                if self.vessel.docked().is_none() {
                    Last::Done
                } else {
                    // Only once pulled in; the looks try again until then.
                    if self.vessel.secured() {
                        self.toggle_docking();
                    }
                    Last::Running
                }
            }
            Order::Buy(good, tonnes) => self.deal(good, tonnes, true),
            Order::Sell(good, tonnes) => self.deal(good, tonnes, false),
            Order::Refuel => {
                if !self.vessel.secured() {
                    return Last::Refused(Why::NotDocked);
                }
                let full = self.ship_id().spec().tank;
                if self.vessel.ship().propellant >= full - 1.0 {
                    return Last::Done;
                }
                if !self.vessel.refuelling() {
                    self.serve(0);
                }
                if self.vessel.refuelling() { Last::Running } else { Last::Refused(Why::NoMoney) }
            }
        }
    }

    fn fly_for_captain(&mut self, site: Site) -> Last {
        let destination = Destination::Station(site);
        if self.docked_site() == Some(site) {
            return Last::Done;
        }
        if self.flying_to(site) || self.vessel.docked().is_some() && !self.vessel.secured() {
            return Last::Running;
        }
        if self.vessel.docked().is_none() && self.there(destination) {
            return Last::Done;
        }
        self.pending.destination = destination;
        self.captain.departures += 1;
        self.depart();
        Last::Running
    }

    /// How a running order stands now.
    fn order_outcome(&mut self, order: Order) -> Last {
        match order {
            Order::Wait | Order::Buy(..) | Order::Sell(..) => Last::Done,
            Order::FlyTo(site) => self.flight_outcome(site),
            Order::Dock => {
                if self.vessel.docked().is_some() {
                    if self.vessel.secured() { Last::Done } else { Last::Running }
                } else if self.program_flying() {
                    Last::Running
                } else {
                    Last::Refused(Why::DockingFailed)
                }
            }
            Order::Undock => {
                if self.vessel.secured() {
                    self.toggle_docking();
                    return Last::Running;
                }
                let away = self.vessel.docked().is_none()
                    && self.docking().is_none_or(|d| d.1.along >= UNDOCK_DISTANCE - 0.5);
                if away { Last::Done } else { Last::Running }
            }
            Order::Refuel => {
                if self.vessel.refuelling() {
                    Last::Running
                } else {
                    Last::Done
                }
            }
        }
    }

    fn flight_outcome(&mut self, site: Site) -> Last {
        if self.is_replanning() || self.departing() || self.pending_leg().is_some() {
            return Last::Running;
        }
        let full = self.vessel.ship().propellant >= 0.99 * self.ship_id().spec().tank;
        match self.refusal() {
            Some(Refusal::Here(_)) => return Last::Done,
            // With a full tank only a gentler thrust helps.
            Some(Refusal::Fuel(Some(g))) if full && g < self.capped(self.pending.g) => {
                self.pending.g = g;
                self.pending.destination = Destination::Station(site);
                self.depart();
                return Last::Running;
            }
            Some(Refusal::Fuel(_) | Refusal::Range(_) | Refusal::Laden) => {
                self.legs.refusal = None;
                return Last::Refused(Why::NoPropellant);
            }
            Some(_) => {
                self.legs.refusal = None;
                return Last::Refused(Why::NoWay);
            }
            None => {}
        }
        if self.docked_site() == Some(site) {
            return Last::Done;
        }
        if self.vessel.docked().is_some() {
            // It was still being pulled in when the order came.
            return self.fly_for_captain(site);
        }
        if self.flying_to(site) {
            return Last::Running;
        }
        if self.there(Destination::Station(site)) {
            Last::Done
        } else if self.vessel.ship().propellant <= 0.0 {
            Last::Refused(Why::NoPropellant)
        } else {
            Last::Refused(Why::NoWay)
        }
    }

    fn deal(&mut self, good: Good, tonnes: u32, buying: bool) -> Last {
        let Some((site, _)) = self.market_here() else {
            return Last::Refused(Why::NotDocked);
        };
        if tonnes == 0 {
            return Last::Done;
        }
        let (money, debt, aboard) = (self.trade.money, self.trade.debt, self.trade.cargo(good));
        let done = if buying { self.buy(good, tonnes) } else { self.sell(good, tonnes) };
        if done == 0 {
            let Some(at) = self.dealer() else { return Last::Refused(Why::NotDocked) };
            let taken = self.trade.taken(at.market, good, at.t);
            return Last::Refused(match buying {
                true if self.hold_room() < 1e3 => Why::NoRoom,
                true if at.available(good, taken) == 0 => Why::SoldOut,
                true => Why::NoMoney,
                false if aboard == 0 => Why::NotAboard,
                false => Why::NotWanted,
            });
        }
        // Money paid or got, what went on or off the debt included.
        let credits = if buying {
            money + self.trade.debt - self.trade.money - debt
        } else {
            self.trade.money + debt - money - self.trade.debt
        };
        let t = self.clock.time();
        self.captain.log.push(Deal { t, site, good, tonnes: done, credits, bought: buying });
        let excess = self.captain.log.len().saturating_sub(LOG);
        self.captain.log.drain(..excess);
        Last::Done
    }

    /// What the captain is told at `tick`.
    fn captain_view(&self, tick: u64) -> Option<View> {
        let run = self.captain.run.as_ref()?;
        let trade = &self.trade;
        let here = self.dealer().map(|at| {
            Good::ALL.map(|good| {
                let taken = trade.taken(at.market, good, at.t);
                Quote {
                    buy: at.buy_price(good, taken),
                    sell: at.sell_price(good, taken),
                    stock: at.available(good, taken),
                    wanted: at.wanted(good, taken),
                }
            })
        });
        let now = self.clock.time();
        let seen = Site::ALL.map(|site| {
            let seen = trade.seen(market_of(site));
            std::array::from_fn::<_, GOODS, _>(|i| {
                seen.map(|s| Seen { buy: s.buy[i], sell: s.sell[i], days_ago: (now - s.t) / DAY })
            })
        });
        Some(View {
            docked: self.docked_site(),
            near: self.near_site(),
            money: trade.free_money(),
            debt: trade.debt,
            hold: self.hold_tonnes(),
            cargo: trade.cargo,
            fuel: self.vessel.ship().propellant / 1e3,
            tank: self.ship_id().spec().tank / 1e3,
            hull: self.defence.hull(),
            day: now / DAY,
            time: tick.saturating_sub(run.since) as f64 / SECOND as f64,
            here,
            seen,
            distance: self.distances(),
            can_dock: self.docking_helper(),
            last: run.last,
        })
    }

    /// One line on what the captain does, for the displays; `None` without a captain.
    pub fn captain_line(&self) -> Option<String> {
        let run = self.captain.run.as_ref()?;
        let what = if run.paused {
            t!("angehalten", "stopped").to_string()
        } else if matches!(run.flying, Flying::Waiting(_)) {
            t!("wird geladen", "loading").to_string()
        } else if run.by_hand {
            t!("wartet, bis du andockst", "waiting for you to dock").to_string()
        } else {
            let running = run.last == Last::Running;
            let site = self.docked_site().or(self.near_site()).map(Site::name);
            match run.order {
                Order::FlyTo(to) if running => {
                    let name = to.name();
                    let arriving = self.mode() == Mode::Autopilot
                        && self.flight.config.destination == Destination::Station(to);
                    let left = self.flight.track.end().t - self.clock.time();
                    if arriving && left > 0.0 {
                        let left = crate::hud::travel(left);
                        t!(format!("nach {name}, {left}"), format!("to {name}, {left}"))
                    } else {
                        t!(format!("nach {name}"), format!("to {name}"))
                    }
                }
                Order::Dock if running => {
                    let port = self.docking().map_or("", |d| dock_name(d.0));
                    t!(format!("dockt an, {port}"), format!("docking, {port}"))
                }
                Order::Undock if running => t!("legt ab", "undocking").to_string(),
                Order::Refuel if running => t!("tankt", "refuelling").to_string(),
                _ => match (self.docked_site(), site) {
                    (Some(site), _) => {
                        let name = site.name();
                        t!(format!("handelt bei {name}"), format!("trading at {name}"))
                    }
                    _ => t!("wartet", "waiting").to_string(),
                },
            }
        };
        Some(t!(format!("Kapitän: {what}"), format!("Captain: {what}")))
    }
}
