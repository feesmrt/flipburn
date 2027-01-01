//! Money, goods and programs of the free game: what the player owns ([`Trade`]) and what the
//! stations charge. The prices are in [`market`], the methods of the voyage in `voyage`, saving
//! in `save`, the page the game shows in [`page`].
//!
//! Money is in whole credits and belongs to the journey and its save, as do the cargo, the bought
//! programs and the price memory of the board computer. The cargo has mass and belongs to the
//! ship: the voyage keeps [`sim::ship::Ship::cargo`] equal to it. Money and prices count only in
//! [`Stage::Open`](crate::Stage::Open); in the free flight and during the prologue everything is
//! free.
//!
//! Station services are charged per whole unit as they go (a tonne of propellant, a percent of
//! hull, ten rounds). What one costs at most is set aside when it starts ([`Bill`]), so that
//! several running at once never spend the same money and the frame rate does not matter.

use lang::t;

pub mod market;
pub mod page;
mod save;
mod voyage;

pub(crate) use save::{read, write};
pub use voyage::MONEY_HINT;

use market::{Dealer, GOODS, Good, MARKETS, Market, Own};

/// Money at the start of the free game, credits.
pub const START_MONEY: u64 = 2_000;
/// Price of a tonne of propellant, credits.
pub const FUEL_PRICE: u64 = 12;
/// Price of a percent of hull, credits.
pub const REPAIR_PRICE: u64 = 60;
/// Price of [`ROUNDS_PER_UNIT`] rounds, credits.
pub const ROUNDS_PRICE: u64 = 1;
/// Rounds in one unit of loading.
pub const ROUNDS_PER_UNIT: u64 = 10;
/// Without money the stations still hand out goods up to this value (times the size of the ship,
/// [`Dealer::size_for`]), written down as debt: so nobody is left with nothing to trade with. The
/// next sales pay it first.
pub const GOODS_CREDIT: u64 = 2_000;
/// Most the bought autopilot accelerates, g.
pub const BOUGHT_G: f64 = 0.3;

/// A program that can be bought.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Program {
    /// The scanner, as chapter 5 solved.
    Scanner,
    /// The solar arrays, as chapter 7 solved.
    Arrays,
    /// The defence, as chapter 6 solved: the built-in fire control.
    Defence,
    /// The autopilot up to [`BOUGHT_G`].
    Autopilot,
    /// The tractor beam's program: the built-in one.
    Tractor,
    /// A docking program: the built-in helper ([`crate::docking::pilot`]).
    Docking,
}

impl Program {
    /// All of them, in the order of the list.
    pub const ALL: [Self; 6] =
        [Self::Scanner, Self::Arrays, Self::Defence, Self::Autopilot, Self::Tractor, Self::Docking];
    /// Those that the player can also write: they can be switched between own and bought.
    pub const SWITCHABLE: [Self; 5] =
        [Self::Scanner, Self::Arrays, Self::Defence, Self::Tractor, Self::Docking];

    /// Its place in [`Program::ALL`].
    pub fn index(self) -> usize {
        self as usize
    }

    /// The price in credits.
    pub fn price(self) -> u64 {
        match self {
            Self::Scanner => 15_000,
            Self::Arrays => 20_000,
            Self::Defence => 30_000,
            Self::Autopilot => 45_000,
            Self::Tractor => 25_000,
            Self::Docking => 35_000,
        }
    }

    /// The name in the current language.
    pub fn name(self) -> &'static str {
        match self {
            Self::Scanner => t!("Scanner", "Scanner"),
            Self::Arrays => t!("Solarzellen", "Solar arrays"),
            Self::Defence => t!("Abwehr", "Defence"),
            Self::Autopilot => t!("Autopilot bis 0,3 g", "Autopilot up to 0.3 g"),
            Self::Tractor => t!("Traktorstrahl", "Tractor beam"),
            Self::Docking => t!("Andockprogramm", "Docking program"),
        }
    }

    /// One line on what it does, in the current language.
    pub fn does(self) -> &'static str {
        match self {
            Self::Scanner => {
                t!("Namen und Entfernungen der Himmelskörper", "Names and distances of the bodies")
            }
            Self::Arrays => {
                t!("Klappt und dreht die Solarzellen", "Folds and turns the solar arrays")
            }
            Self::Defence => {
                t!("Geschütze schießen von selbst", "The guns fire by themselves")
            }
            Self::Autopilot => {
                t!("Hebt die Grenze des Notautopiloten", "Lifts the emergency autopilot's limit")
            }
            Self::Tractor => {
                t!("Holt Brocken mit dem Strahl ein", "Hauls in pieces with the beam")
            }
            Self::Docking => {
                t!("Fliegt um die Station und dockt an", "Flies round the station and docks")
            }
        }
    }
}

/// What the prices were at a station.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Seen {
    /// When, s since J2000.
    pub t: f64,
    /// What a tonne cost there, per good.
    pub buy: [u64; GOODS],
    /// What the station paid for one.
    pub sell: [u64; GOODS],
}

/// A service under way: how far it has been charged.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bill {
    /// What there was when it started: kg of propellant, percent of hull or rounds.
    pub start: f64,
    /// Units charged.
    pub billed: u64,
    /// Units it goes to at most.
    pub limit: u64,
    /// The first this many are paid from money, the rest is written down as debt.
    pub cash: u64,
}

impl Bill {
    /// Money still set aside for it at `price` per unit.
    fn committed(self, price: u64) -> u64 {
        self.cash.saturating_sub(self.billed) * price
    }
}

/// Which service a bill belongs to; the index into [`Trade::bills`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Billed {
    Fuel,
    Repair,
    Reload,
}

impl Billed {
    pub(crate) const ALL: [Self; 3] = [Self::Fuel, Self::Repair, Self::Reload];
    pub(crate) fn price(self) -> u64 {
        match self {
            Self::Fuel => FUEL_PRICE,
            Self::Repair => REPAIR_PRICE,
            Self::Reload => ROUNDS_PRICE,
        }
    }
}

/// What the player owns and the stations remember of it.
#[derive(Clone, Debug, PartialEq)]
pub struct Trade {
    pub(crate) money: u64,
    pub(crate) debt: u64,
    /// The part of the debt that is goods taken on credit.
    pub(crate) lent: u64,
    /// Tonnes on board per good.
    pub(crate) cargo: [u32; GOODS],
    /// Own influence on the prices, per market.
    pub(crate) influence: [[Own; GOODS]; MARKETS],
    pub(crate) seen: [Option<Seen>; MARKETS],
    pub(crate) owned: [bool; 6],
    /// The player has switched back to the own program ([`Program::SWITCHABLE`]).
    pub(crate) prefer_own: [bool; 6],
    pub(crate) bills: [Option<Bill>; 3],
}

impl Default for Trade {
    /// The start of the free game.
    fn default() -> Self {
        Self {
            money: START_MONEY,
            debt: 0,
            lent: 0,
            cargo: [0; GOODS],
            influence: Default::default(),
            seen: [None; MARKETS],
            owned: [false; 6],
            prefer_own: [false; 6],
            bills: [None; 3],
        }
    }
}

impl Trade {
    /// Money in credits.
    pub fn money(&self) -> u64 {
        self.money
    }
    /// What the stations have written down; paid from the next sale.
    pub fn debt(&self) -> u64 {
        self.debt
    }
    /// Money that no running service has set aside.
    pub fn free_money(&self) -> u64 {
        let committed: u64 = Billed::ALL
            .into_iter()
            .filter_map(|b| self.bills[b as usize].map(|bill| bill.committed(b.price())))
            .sum();
        self.money.saturating_sub(committed)
    }
    /// What goods can be had for: the free money, or the credit for goods if that is more.
    pub fn buying_power(&self, size: f64) -> u64 {
        let free = self.free_money();
        let line = (GOODS_CREDIT as f64 * size) as u64;
        free + line.saturating_sub(self.lent).saturating_sub(free)
    }
    /// Tonnes of a good on board.
    pub fn cargo(&self, good: Good) -> u32 {
        self.cargo[good.index()]
    }
    /// Tonnes of all goods on board.
    pub fn load(&self) -> u32 {
        self.cargo.iter().sum()
    }
    /// Whether the program has been bought.
    pub fn owns(&self, program: Program) -> bool {
        self.owned[program.index()]
    }
    /// Whether the player has switched back to the own program.
    pub fn prefers_own(&self, program: Program) -> bool {
        self.prefer_own.get(program.index()).copied().unwrap_or(false)
    }
    /// The prices last seen at a market.
    pub fn seen(&self, market: &Market) -> Option<&Seen> {
        self.seen[market.key as usize].as_ref()
    }
    /// The own influence on a price of `market` at `t`, in tonnes.
    pub fn taken(&self, market: &Market, good: Good, t: f64) -> f64 {
        self.influence[market.key as usize][good.index()].at(t)
    }

    /// Buys up to `tonnes` at `market`, one after the other: as many as the station has, the
    /// money pays and `room` (tonnes left in the hold) takes. Returns how many and what they
    /// cost.
    pub fn buy(&mut self, at: Dealer, good: Good, tonnes: u32, room: u32) -> (u32, u64) {
        let Dealer { market, t, .. } = at;
        let (mut bought, mut cost) = (0, 0);
        while bought < tonnes.min(room) {
            let taken = self.taken(market, good, t);
            let price = at.buy_price(good, taken);
            if at.available(good, taken) == 0 || self.buying_power(at.size) < price {
                break;
            }
            let credit = price.saturating_sub(self.free_money());
            self.money -= price - credit;
            self.debt += credit;
            self.lent += credit;
            self.cargo[good.index()] += 1;
            self.influence[market.key as usize][good.index()].add(t, 1.0);
            bought += 1;
            cost += price;
        }
        (bought, cost)
    }

    /// Sells up to `tonnes` at `market`: as many as are on board and the station takes. The money
    /// pays off debt first. Returns how many and what they brought.
    pub fn sell(&mut self, at: Dealer, good: Good, tonnes: u32) -> (u32, u64) {
        let Dealer { market, t, .. } = at;
        let (mut sold, mut revenue) = (0, 0);
        while sold < tonnes && self.cargo(good) > 0 {
            let taken = self.taken(market, good, t);
            if at.wanted(good, taken) == 0 {
                break;
            }
            let price = at.sell_price(good, taken);
            self.cargo[good.index()] -= 1;
            self.influence[market.key as usize][good.index()].add(t, -1.0);
            sold += 1;
            revenue += price;
        }
        let paid = revenue.min(self.debt);
        self.debt -= paid;
        // Goods on credit are settled first, so that the next can be had.
        self.lent = self.lent.saturating_sub(paid);
        self.money += revenue - paid;
        (sold, revenue)
    }

    /// Remembers the prices of a dock.
    pub fn look(&mut self, at: Dealer) {
        let Dealer { market, t, .. } = at;
        let taken = |good| self.taken(market, good, t);
        let seen = Seen {
            t,
            buy: Good::ALL.map(|g| at.buy_price(g, taken(g))),
            sell: Good::ALL.map(|g| at.sell_price(g, taken(g))),
        };
        self.seen[market.key as usize] = Some(seen);
    }

    /// Charges a running bill up to `due` units.
    pub(crate) fn charge(&mut self, which: Billed, due: u64) {
        let Some(bill) = self.bills[which as usize].as_mut() else { return };
        let due = due.min(bill.limit);
        if due <= bill.billed {
            return;
        }
        let cash = due.min(bill.cash).saturating_sub(bill.billed);
        let credit = due - bill.billed - cash;
        bill.billed = due;
        self.money = self.money.saturating_sub(cash * which.price());
        self.debt += credit * which.price();
    }
}

#[cfg(test)]
mod tests;
