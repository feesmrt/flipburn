//! The pure market model: goods, the nature of each station, the swing of the prices and what own
//! trade does to them. Everything is a function of seed, station, good, date and what the player
//! has bought or sold, so the same save gives the same prices at every frame rate and time warp.
//!
//! The price of a tonne is `usual price x nature of the station x swing x own influence`. The
//! swing is smooth, up to [`SWING`] either way, over 20 to 60 days. The influence grows with what
//! the player has taken from the station (or shrinks with what was sold to it), and half of it is
//! gone after [`HALF_LIFE`]. Buying costs [`SPREAD`] / 2 more than the middle, selling brings as
//! much less, so buying and selling at once always loses.
//!
//! The data of a station is a [`Market`]; [`market_of`] says which one a
//! [`crate::station::Site`] has. The markets of Ceres and Vesta are here already
//! ([`CERES`], [`VESTA`]): when their sites arrive, they only need a match arm each in
//! [`market_of`].

use crate::station::Site;
use lang::t;
use sim::time::DAY;
use std::f64::consts::{LN_2, TAU};

/// How many goods there are.
pub const GOODS: usize = 6;
/// How many markets there are, the ones of stations still to come included.
pub const MARKETS: usize = 4;
/// Largest swing of a price either way, as a share.
pub const SWING: f64 = 0.15;
/// Difference between buying and selling price, as a share of the middle.
pub const SPREAD: f64 = 0.04;
/// Half of the own influence on a price is gone after this many seconds (15 days).
pub const HALF_LIFE: f64 = 15.0 * DAY;
/// Buying the whole stock of a station makes its price this much dearer by the end; selling the
/// whole demand cheaper.
pub const INFLUENCE: f64 = 0.35;
/// The own influence is reckoned against at least this many tonnes, however small the lot: one
/// tonne then never moves a price by more than 3 %.
pub const MIN_DEPTH: f64 = 20.0;
/// Stock or demand of a good on the side the station is not made for, as a share of the lot.
const SCARCE: f64 = 0.4;

/// What can be traded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Good {
    /// Water ice.
    Ice,
    /// Food.
    Food,
    /// Iron and nickel ore.
    Ore,
    /// Platinum metals.
    Platinum,
    /// Machine parts.
    Parts,
    /// Medicine.
    Medicine,
}

impl Good {
    /// All of them, in the order of the list.
    pub const ALL: [Self; GOODS] =
        [Self::Ice, Self::Food, Self::Ore, Self::Platinum, Self::Parts, Self::Medicine];

    /// Its place in [`Good::ALL`].
    pub fn index(self) -> usize {
        self as usize
    }

    /// The name in the current language.
    pub fn name(self) -> &'static str {
        match self {
            Self::Ice => t!("Wassereis", "Water ice"),
            Self::Food => t!("Lebensmittel", "Food"),
            Self::Ore => t!("Eisen- und Nickelerz", "Iron/nickel ore"),
            Self::Platinum => t!("Platinmetalle", "Platinum metals"),
            Self::Parts => t!("Maschinenteile", "Machine parts"),
            Self::Medicine => t!("Medizin", "Medicine"),
        }
    }

    /// The usual price in credits per tonne.
    pub fn usual(self) -> f64 {
        match self {
            Self::Ice => 40.0,
            Self::Food => 180.0,
            Self::Ore => 90.0,
            Self::Platinum => 2_400.0,
            Self::Parts => 650.0,
            Self::Medicine => 3_000.0,
        }
    }

    /// Tonnes a station has of it when it is its specialty. Dear goods come in small lots, so
    /// ore and food fill the hold and medicine is the extra.
    pub fn lot(self) -> f64 {
        match self {
            Self::Ice | Self::Ore => 120.0,
            Self::Food => 60.0,
            Self::Platinum => 2.0,
            Self::Parts => 8.0,
            Self::Medicine => 2.0,
        }
    }
}

/// The market of one station: what is cheap and what is dear there.
#[derive(Debug, PartialEq)]
pub struct Market {
    /// Tells the markets apart, in the swing and in saves. Never reused.
    pub key: u64,
    /// Factor on the usual price per good, in the order of [`Good::ALL`].
    pub nature: [f64; GOODS],
}

/// Harbor 1, at the Earth: ice, ore and platinum are dear, food, parts and medicine cheap.
//                                        ice  food   ore  plat parts  medicine
pub const HARBOR: Market = Market { key: 0, nature: [1.0, 0.5, 1.6, 1.5, 0.65, 0.7] };
/// Depot 2, at Mars: it lacks food and water; platinum is cheaper than at the Earth.
pub const DEPOT: Market = Market { key: 1, nature: [1.8, 1.8, 1.0, 0.7, 1.5, 1.4] };
/// Ceres Port: cheap ice and ore. For the site still to come.
pub const CERES: Market = Market { key: 2, nature: [0.6, 1.6, 0.7, 1.0, 1.45, 1.45] };
/// Vesta Post: cheap ore and platinum. For the site still to come.
pub const VESTA: Market = Market { key: 3, nature: [1.4, 1.65, 0.6, 0.65, 1.45, 1.1] };

/// The market of a station. A new station needs an arm here (Ceres Port: [`CERES`], Vesta Post:
/// [`VESTA`]).
pub fn market_of(site: Site) -> &'static Market {
    match site {
        Site::Harbor1 => &HARBOR,
        Site::Depot2 => &DEPOT,
    }
}

/// Mixes the parts into a number that looks random.
fn hash(parts: [u64; 4]) -> u64 {
    crate::defence::swarm::seed(&parts)
}

/// A number from 0 to 1 out of a hash.
fn unit(x: u64) -> f64 {
    (x >> 11) as f64 / (1_u64 << 53) as f64
}

/// The swing of a price at time `t` (s since J2000): a factor between `1 - SWING` and
/// `1 + SWING`, made of two slow waves of 20 to 60 days.
pub fn swing(seed: u64, market: &Market, good: Good, t: f64) -> f64 {
    let wave = |n: u64| {
        let part = |k: u64| unit(hash([seed, market.key, good.index() as u64, 2 * n + k]));
        let period = (20.0 + 40.0 * part(0)) * DAY;
        (TAU * (t / period + part(1))).sin()
    };
    1.0 + SWING * (0.6 * wave(0) + 0.4 * wave(1))
}

/// A market as one ship finds it at one time.
#[derive(Clone, Copy, Debug)]
pub struct Dealer {
    /// Whose station.
    pub market: &'static Market,
    /// The journey's seed of the prices.
    pub seed: u64,
    /// Seconds since J2000.
    pub t: f64,
    /// Factor on stock and demand for the ship, see [`Dealer::size_for`].
    pub size: f64,
}

impl Dealer {
    /// The lots are made for a hold of 60 t; a bigger ship is offered bigger ones, or it could
    /// never earn its propellant.
    pub fn size_for(hold_tonnes: u32) -> f64 {
        (f64::from(hold_tonnes) / 60.0).max(1.0)
    }

    /// Tonnes the station can sell when nothing has been bought for long.
    pub fn stock(self, good: Good) -> f64 {
        let share = if self.market.nature[good.index()] < 1.0 { 1.0 } else { SCARCE };
        (good.lot() * share * self.size).floor().max(1.0)
    }

    /// Tonnes the station buys when nothing has been sold to it for long.
    pub fn demand(self, good: Good) -> f64 {
        let share = if self.market.nature[good.index()] > 1.0 { 1.0 } else { SCARCE };
        (good.lot() * share * self.size).floor().max(1.0)
    }

    /// The middle price of a tonne, with `taken` tonnes more bought than sold.
    pub fn middle(self, good: Good, taken: f64) -> f64 {
        let depth = if taken >= 0.0 { self.stock(good) } else { self.demand(good) };
        let depth = depth.max(MIN_DEPTH);
        let influence = 1.0 + INFLUENCE * (taken / depth).clamp(-1.0, 1.0);
        let nature = self.market.nature[good.index()];
        good.usual() * nature * swing(self.seed, self.market, good, self.t) * influence
    }

    /// What the next tonne costs, in whole credits.
    pub fn buy_price(self, good: Good, taken: f64) -> u64 {
        (self.middle(good, taken + 0.5) * (1.0 + 0.5 * SPREAD)).ceil() as u64
    }

    /// What the station pays for the next tonne, in whole credits.
    pub fn sell_price(self, good: Good, taken: f64) -> u64 {
        (self.middle(good, taken - 0.5) * (1.0 - 0.5 * SPREAD)).floor() as u64
    }

    /// Whole tonnes the station still has for sale.
    pub fn available(self, good: Good, taken: f64) -> u32 {
        (self.stock(good) - taken.max(0.0) + 1e-9).floor().max(0.0) as u32
    }

    /// Whole tonnes the station still buys.
    pub fn wanted(self, good: Good, taken: f64) -> u32 {
        (self.demand(good) - (-taken).max(0.0) + 1e-9).floor().max(0.0) as u32
    }
}

/// What the player has taken from a station and not yet been made up for: tonnes bought less
/// tonnes sold, as it was at [`Own::since`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Own {
    /// Net tonnes bought at that time.
    pub taken: f64,
    /// Seconds since J2000.
    pub since: f64,
}

impl Own {
    /// What is left of it at `t`: half after [`HALF_LIFE`].
    pub fn at(self, t: f64) -> f64 {
        if self.taken == 0.0 {
            return 0.0;
        }
        self.taken * (-LN_2 * (t - self.since).max(0.0) / HALF_LIFE).exp()
    }

    /// Adds `tonnes` (negative: sold) at `t`.
    pub fn add(&mut self, t: f64, tonnes: f64) {
        *self = Self { taken: self.at(t) + tonnes, since: t };
    }
}
