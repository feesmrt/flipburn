//! Trade as part of a [`Voyage`]: the market of the dock, buying and selling, programs, the bills
//! of the station services and the cargo's mass.

use super::{
    Bill, Billed, FUEL_PRICE, Program, REPAIR_PRICE, ROUNDS_PER_UNIT, ROUNDS_PRICE, Trade,
    market::{self, Dealer, Good, Market},
};
use crate::{
    Stage, Voyage,
    defence::HULL,
    docking::Service,
    fleet::design,
    station::Site,
    story::{self, Message},
};
use lang::Text;

/// Hint: not enough money.
pub const MONEY_HINT: Text = Text::new("Dafür fehlt das Geld", "Not enough money for that");
/// Share of extra propellant the emergency filling allows for.
const EMERGENCY_SPARE: f64 = 1.25;

impl Voyage {
    /// Money, cargo and programs; only the free game after the prologue has them.
    pub fn trade(&self) -> Option<&Trade> {
        (self.stage == Stage::Open).then_some(&self.trade)
    }

    /// The seed of the prices: it follows from the flight the journey began with, so a save
    /// gives the same prices.
    pub fn market_seed(&self) -> u64 {
        crate::defence::swarm::seed(&[self.origin.plan.start.t.to_bits()])
    }

    /// The station and market the ship can trade at: docked and pulled in, in the free game.
    pub fn market_here(&self) -> Option<(Site, &'static Market)> {
        if self.stage != Stage::Open || self.crash.is_some() || !self.vessel.secured() {
            return None;
        }
        let site = Site::of(&self.vessel.docking()?.station);
        Some((site, market::market_of(site)))
    }

    /// Where the hold ends, in tonnes.
    pub fn hold_tonnes(&self) -> u32 {
        (self.ship_id().spec().hold / 1e3) as u32
    }

    /// The dock's market as this ship finds it now.
    pub fn dealer(&self) -> Option<Dealer> {
        let (_, market) = self.market_here()?;
        let size = Dealer::size_for(self.hold_tonnes());
        let (seed, t) = (self.market_seed(), self.clock.time());
        let supply = crate::traffic::supply(seed, Site::of(&self.vessel.docking()?.station), t);
        Some(Dealer { market, seed, t, size, supply })
    }

    /// Asks the game to open the trade page; nothing unless docked in the free game.
    pub fn ask_trade(&mut self) {
        self.trade_wanted = self.market_here().is_some();
    }

    /// Whether the trade page has been asked for since the last call.
    pub fn take_trade_request(&mut self) -> bool {
        std::mem::take(&mut self.trade_wanted)
    }

    /// Remembers the prices of the dock.
    pub fn look_at_prices(&mut self) {
        if let Some(at) = self.dealer() {
            self.trade.look(at);
        }
    }

    /// Buys up to `tonnes` of a good at the dock; returns how many.
    pub fn buy(&mut self, good: Good, tonnes: u32) -> u32 {
        self.interrupt_captain();
        let Some(at) = self.dealer() else { return 0 };
        let room = (self.hold_room() / 1e3) as u32;
        let (bought, _) = self.trade.buy(at, good, tonnes, room);
        if bought > 0 {
            self.cargo_changed();
        }
        self.look_at_prices();
        bought
    }

    /// Sells up to `tonnes` of a good at the dock; returns how many.
    pub fn sell(&mut self, good: Good, tonnes: u32) -> u32 {
        self.interrupt_captain();
        let Some(at) = self.dealer() else { return 0 };
        let (sold, _) = self.trade.sell(at, good, tonnes);
        if sold > 0 {
            self.cargo_changed();
            self.story.tell(Message::FirstSale);
        }
        self.look_at_prices();
        sold
    }

    /// The mass of the hold follows the goods; what was computed with the old one goes.
    fn cargo_changed(&mut self) {
        self.set_hold_mass();
        self.renew_checkpoint();
    }

    /// Buys a program at the dock; `false` if there is no money for it or it is owned already.
    pub fn buy_program(&mut self, program: Program) -> bool {
        if self.market_here().is_none() || self.trade.owns(program) {
            return false;
        }
        if self.trade.free_money() < program.price() {
            self.show_hint(MONEY_HINT);
            return false;
        }
        self.trade.money -= program.price();
        self.trade.owned[program.index()] = true;
        self.trade.prefer_own[program.index()] = false;
        match program {
            Program::Defence => self.defence.set_automatic(true),
            Program::Arrays => self.power.open = true,
            Program::Scanner | Program::Tractor | Program::Docking => {}
            Program::Autopilot => self.forget_estimates(),
        }
        self.renew_checkpoint();
        true
    }

    /// Whether the bought program runs the system: it has been bought, and the player has not
    /// switched back to an own program that is solved.
    pub fn bought(&self, program: Program) -> bool {
        self.stage == Stage::Open
            && self.trade.owns(program)
            && !(self.trade.prefers_own(program) && self.own_solved(program))
    }

    /// Whether the player's own program for it is solved, as the game last said.
    pub fn own_solved(&self, program: Program) -> bool {
        match program {
            // The docking program counts once it has passed its trial.
            Program::Docking => self.autodock.has_own(),
            _ => self.own.get(program.index()).copied().unwrap_or(false),
        }
    }

    /// The terminal's switch between the own and the bought program; only for a bought one.
    pub fn switch_program(&mut self, program: Program) {
        if self.stage != Stage::Open
            || !self.trade.owns(program)
            || !Program::SWITCHABLE.contains(&program)
        {
            return;
        }
        let own = &mut self.trade.prefer_own[program.index()];
        *own = !*own;
    }

    /// Every frame of the story: whether the player has solved the tractor beam.
    pub fn set_tractor_solved(&mut self, solved: bool) {
        self.own[Program::Tractor.index()] = solved;
    }

    /// Every frame of the story: which of the first three projects (scanner, arrays, defence) the
    /// player has solved. Each one solved is remarked upon.
    pub fn set_own_solved(&mut self, solved: [bool; 3]) {
        self.own[..3].copy_from_slice(&solved);
        if self.stage != Stage::Open {
            return;
        }
        if solved[Program::Scanner.index()] {
            self.story.tell(Message::Recordings);
        }
        if solved[Program::Defence.index()] {
            self.story.tell(Message::Handwriting);
        }
        if solved == [true; 3] {
            self.story.tell(Message::Key);
        }
    }

    /// The story so far.
    pub fn story_log(&self) -> &crate::story::Story {
        &self.story
    }

    /// The story message to show, if any: only in the free game.
    pub fn story_message(&self) -> Option<Message> {
        self.story.message().filter(|_| self.stage == Stage::Open && self.crash.is_none())
    }

    /// Dismisses the story message shown.
    pub fn dismiss_story(&mut self) {
        self.story.dismiss();
    }

    /// The tab of project `n` (0 scanner, 1 defence, 2 arrays) is open; `true` the first time in
    /// the free game.
    pub fn open_project_tab(&mut self, n: usize) -> bool {
        self.stage == Stage::Open && self.story.open_tab(n)
    }

    /// The ship has docked at `site`.
    pub(crate) fn note_docked(&mut self, site: Site) {
        if self.stage == Stage::Open {
            self.story.tell(story::first_docking(site));
        }
    }

    /// Starts or stops a service of the dock and charges for it. Without money it does not
    /// start, but propellant up to what the way to the next station needs is written down as
    /// debt. In the free flight and in the prologue it costs nothing.
    pub(crate) fn toggle_service(&mut self, service: Service) {
        let which = match service {
            Service::Refuel => Billed::Fuel,
            Service::Repair => Billed::Repair,
            Service::Reload => Billed::Reload,
        };
        let running = self.running(which);
        self.settle();
        if running {
            self.set_service(which, false);
            self.trade.bills[which as usize] = None;
            self.apply_limits();
            return;
        }
        if self.stage != Stage::Open {
            return self.set_service(which, true);
        }
        let Some(bill) = self.open_bill(which) else { return };
        if bill.limit == 0 {
            return self.show_hint(MONEY_HINT);
        }
        self.trade.bills[which as usize] = Some(bill);
        self.apply_limits();
        self.set_service(which, true);
        if !self.running(which) {
            self.trade.bills[which as usize] = None;
            self.apply_limits();
        }
    }

    fn running(&self, which: Billed) -> bool {
        match which {
            Billed::Fuel => self.vessel.refuelling(),
            Billed::Repair => self.defence.repairing(),
            Billed::Reload => self.defence.reloading(),
        }
    }

    fn set_service(&mut self, which: Billed, on: bool) {
        match which {
            Billed::Fuel => self.vessel.set_refuelling(on),
            Billed::Repair => self.defence.set_repairing(on),
            Billed::Reload => self.defence.set_reloading(on),
        }
    }

    /// The units the service would take to finish.
    fn missing(&self, which: Billed) -> u64 {
        match which {
            Billed::Fuel => {
                let tank = self.ship_id().spec().tank;
                ((tank - self.vessel.ship().propellant) / 1e3).max(0.0).ceil() as u64
            }
            Billed::Repair => u64::from(HULL - self.defence.hull()),
            Billed::Reload => {
                let full = design(self.ship_id()).ammunition;
                u64::from(full.saturating_sub(self.defence.ammunition())).div_ceil(ROUNDS_PER_UNIT)
            }
        }
    }

    fn open_bill(&self, which: Billed) -> Option<Bill> {
        if !self.vessel.secured() {
            return None;
        }
        let missing = self.missing(which);
        let cash = missing.min(self.trade.free_money() / which.price());
        let emergency = match which {
            Billed::Fuel => self.emergency_units().min(missing),
            Billed::Repair | Billed::Reload => 0,
        };
        let start = match which {
            Billed::Fuel => self.vessel.ship().propellant,
            Billed::Repair => f64::from(self.defence.hull()),
            Billed::Reload => f64::from(self.defence.ammunition()),
        };
        Some(Bill { start, billed: 0, limit: cash.max(emergency), cash })
    }

    /// Tonnes that bring the tank up to what the way to the nearest other station needs.
    fn emergency_units(&self) -> u64 {
        let here = self.market_here().map(|(site, _)| site);
        let needed = Site::ALL
            .into_iter()
            .filter(|&site| Some(site) != here)
            .map(|site| self.emergency_propellant(site))
            .fold(f64::INFINITY, f64::min);
        let tank = self.ship_id().spec().tank;
        // Without any estimate half a tank.
        let needed = if needed.is_finite() { needed * EMERGENCY_SPARE } else { 0.5 * tank };
        ((needed.min(tank) - self.vessel.ship().propellant) / 1e3).max(0.0).ceil() as u64
    }

    /// Whether the propellant on board does not reach the next station, so that it is to be had
    /// without money.
    pub fn emergency(&self) -> bool {
        self.stage == Stage::Open && self.emergency_units() > 0
    }

    /// Hands the limits of the running bills to the ship and the guns. Without a bill there is no
    /// limit.
    pub(crate) fn apply_limits(&mut self) {
        let [fuel, repair, reload] = self.trade.bills;
        let tank = self.ship_id().spec().tank;
        let kg = fuel.map_or(f64::INFINITY, |b| (b.start + b.limit as f64 * 1e3).min(tank));
        self.vessel.set_fill_limit(kg);
        let hull = repair.map_or(HULL, |b| (b.start as u64 + b.limit).min(u64::from(HULL)) as u32);
        let full = design(self.ship_id()).ammunition;
        let rounds = reload.map_or(full, |b| {
            (b.start as u64 + b.limit * ROUNDS_PER_UNIT).min(u64::from(full)) as u32
        });
        self.defence.set_limits(hull, rounds);
    }

    /// Charges what the services have done since the last call; a service that has ended closes
    /// its bill. The amounts follow from the state alone, so the frames do not matter.
    pub(crate) fn settle(&mut self) {
        if self.stage != Stage::Open {
            return;
        }
        let mut closed = false;
        for which in Billed::ALL {
            let Some(bill) = self.trade.bills[which as usize] else { continue };
            let done = match which {
                Billed::Fuel => (self.vessel.ship().propellant - bill.start) / 1e3,
                Billed::Repair => f64::from(self.defence.hull()) - bill.start,
                Billed::Reload => {
                    (f64::from(self.defence.ammunition()) - bill.start) / ROUNDS_PER_UNIT as f64
                }
            };
            // Started units count; the margin forgives the last bits of the sums.
            self.trade.charge(which, (done - 1e-6).max(0.0).ceil() as u64);
            if !self.running(which) {
                self.trade.bills[which as usize] = None;
                closed = true;
            }
        }
        if closed {
            self.apply_limits();
        }
    }

    /// The price of a service per unit, as text for the panel.
    pub(crate) fn price_label(service: Service) -> String {
        match service {
            Service::Refuel => format!("{FUEL_PRICE} Cr/t"),
            Service::Repair => format!("{REPAIR_PRICE} Cr/%"),
            Service::Reload => format!("{ROUNDS_PRICE} Cr/{ROUNDS_PER_UNIT}"),
        }
    }
}
