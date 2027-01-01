//! The trade captain: the player's program that runs a trade route. What it is told ([`View`]),
//! what it may order ([`Order`]) and what became of the order ([`Last`]).
//!
//! Orders are goals, not keys. They are carried out by the same methods of [`crate::Voyage`] as
//! the keys of the pilot, with the helpers the ship has (the autopilot, a docking program), in
//! `voyage`. The captain is asked on a fixed grid of clock ticks: when an order has ended, and
//! otherwise only on a slow beat, so its calls do not depend on frame rate or time warp and stay
//! few at the highest warp. Saving is in `save`, the trial in a world of its own in [`trial`].
//!
//! The compiled program comes from `bord` through [`CaptainProgram`].

use crate::{
    station::Site,
    trade::market::{GOODS, Good},
};
use lang::{Text, t};
use std::sync::Arc;

mod save;
#[cfg(test)]
mod tests;
pub mod trial;
mod voyage;

pub(crate) use save::{read, write};
pub(crate) use voyage::Captaincy;

/// How many stations there are.
pub const SITES: usize = 4;
/// Most deals the log keeps.
pub const LOG: usize = 30;
/// Below this hull in percent the captain stops.
pub const LEAST_HULL: u32 = 50;
/// An order refused this many times in a row stops the captain.
pub const MOST_REFUSALS: u32 = 10;
/// How long a message about the captain stays, in s of real time.
const NOTICE: f64 = 8.0;

/// Why an order was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    /// No docking program, neither bought nor of the player: dock by hand.
    NoDockingProgram,
    /// The order needs the ship in the clamps.
    NotDocked,
    /// There is no station near enough to dock.
    NoStation,
    /// Not enough money.
    NoMoney,
    /// The hold is full.
    NoRoom,
    /// The station has no more of the good.
    SoldOut,
    /// The good is not on board.
    NotAboard,
    /// The station takes no more of the good.
    NotWanted,
    /// Not enough propellant for the way.
    NoPropellant,
    /// The autopilot found no way.
    NoWay,
    /// The pilot took over.
    Interrupted,
    /// The docking program let go before the clamps caught.
    DockingFailed,
}

impl Why {
    /// All of them; [`Why::code`] is the place here plus 1.
    pub const ALL: [Self; 12] = [
        Self::NoDockingProgram,
        Self::NotDocked,
        Self::NoStation,
        Self::NoMoney,
        Self::NoRoom,
        Self::SoldOut,
        Self::NotAboard,
        Self::NotWanted,
        Self::NoPropellant,
        Self::NoWay,
        Self::Interrupted,
        Self::DockingFailed,
    ];

    /// Number in saves and in the buffer of the program, from 1.
    pub fn code(self) -> u64 {
        Self::ALL.iter().position(|&w| w == self).map_or(0, |i| i as u64 + 1)
    }

    /// The reason in the current language.
    pub fn text(self) -> &'static str {
        match self {
            Self::NoDockingProgram => t!("kein Andockprogramm", "no docking program"),
            Self::NotDocked => t!("nicht angedockt", "not docked"),
            Self::NoStation => t!("keine Station in der Nähe", "no station near"),
            Self::NoMoney => t!("zu wenig Geld", "not enough money"),
            Self::NoRoom => t!("Laderaum voll", "hold full"),
            Self::SoldOut => t!("ausverkauft", "sold out"),
            Self::NotAboard => t!("nichts davon an Bord", "none of it aboard"),
            Self::NotWanted => t!("die Station nimmt nichts mehr", "the station takes no more"),
            Self::NoPropellant => t!("zu wenig Treibstoff", "not enough propellant"),
            Self::NoWay => t!("kein Weg gefunden", "no way found"),
            Self::Interrupted => t!("du hast übernommen", "you took over"),
            Self::DockingFailed => t!("Andocken abgebrochen", "docking broke off"),
        }
    }
}

/// What became of the last order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Last {
    /// Nothing has been ordered yet.
    #[default]
    Nothing,
    /// Under way.
    Running,
    /// Done.
    Done,
    /// Not done.
    Refused(Why),
}

/// What the program orders.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Order {
    /// Nothing new; what runs goes on.
    #[default]
    Wait,
    /// Fly to beside a station.
    FlyTo(Site),
    /// Dock at the station the ship is at.
    Dock,
    /// Leave the port.
    Undock,
    /// Buy so many tonnes, as far as money, hold and stock go.
    Buy(Good, u32),
    /// Sell so many tonnes, as far as the cargo and the station go.
    Sell(Good, u32),
    /// Fill the tank, as far as the money goes.
    Refuel,
}

/// The prices of the dock for one good.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Quote {
    /// What a tonne costs, Cr.
    pub buy: u64,
    /// What the station pays for one, Cr.
    pub sell: u64,
    /// Tonnes it still sells.
    pub stock: u32,
    /// Tonnes it still takes.
    pub wanted: u32,
}

/// Prices seen at a station, as the trade page remembers them.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Seen {
    /// What a tonne cost there, Cr.
    pub buy: u64,
    /// What it brought, Cr.
    pub sell: u64,
    /// How long ago, in days.
    pub days_ago: f64,
}

/// What the program is told.
#[derive(Clone, Debug, PartialEq)]
pub struct View {
    /// The station the ship is held at, pulled in.
    pub docked: Option<Site>,
    /// The station within docking range.
    pub near: Option<Site>,
    /// Money not set aside, Cr.
    pub money: u64,
    /// Debt, Cr.
    pub debt: u64,
    /// Tonnes the hold takes.
    pub hold: u32,
    /// Tonnes on board per good.
    pub cargo: [u32; GOODS],
    /// Propellant, t.
    pub fuel: f64,
    /// A full tank, t.
    pub tank: f64,
    /// Hull in percent.
    pub hull: u32,
    /// The date in days since 2000.
    pub day: f64,
    /// Flight time since the captain was started, s.
    pub time: f64,
    /// Prices of the dock the ship is held at.
    pub here: Option<[Quote; GOODS]>,
    /// Prices seen last, per station of [`Site::ALL`] and good.
    pub seen: [[Option<Seen>; GOODS]; SITES],
    /// Distance to each station of [`Site::ALL`], m.
    pub distance: [f64; SITES],
    /// A docking program, bought or own, can take the ship in.
    pub can_dock: bool,
    /// What became of the last order.
    pub last: Last,
}

/// A compiled captain.
pub trait CaptainProgram: Send + Sync {
    /// Identifies the compiled code: a saved state only fits the same one.
    fn fingerprint(&self) -> u64;
    /// A fresh instance, its state just made by `new()`; `None` if it fails already there.
    fn start(&self) -> Option<Box<dyn CaptainInstance>>;
}

/// One running captain with its state.
pub trait CaptainInstance: Send {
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

/// What the game has to offer, said every frame ([`crate::Voyage::set_captain_program`]).
#[derive(Clone)]
pub enum Offer {
    /// Still being built and tried: a saved run waits for it, and the clock with it.
    Pending,
    /// There is none that passes its trial.
    Unavailable,
    /// The program that passed its trial.
    Ready(Arc<dyn CaptainProgram>),
}

/// A deal the captain made.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Deal {
    /// When, s since J2000.
    pub t: f64,
    /// Where.
    pub site: Site,
    /// What.
    pub good: Good,
    /// How much, t.
    pub tonnes: u32,
    /// What it cost or brought, Cr.
    pub credits: u64,
    /// Bought, otherwise sold.
    pub bought: bool,
}

impl Deal {
    /// One line of the log in the current language.
    pub fn text(&self) -> String {
        let (date, site, good) = (crate::hud::date(self.t), self.site.name(), self.good.name());
        let (tonnes, credits) = (self.tonnes, crate::hud::grouped(self.credits as f64, 0));
        if self.bought {
            t!(
                format!("{date} {site}: {tonnes} t {good} gekauft, -{credits} Cr"),
                format!("{date} {site}: bought {tonnes} t {good}, -{credits} Cr")
            )
        } else {
            t!(
                format!("{date} {site}: {tonnes} t {good} verkauft, +{credits} Cr"),
                format!("{date} {site}: sold {tonnes} t {good}, +{credits} Cr")
            )
        }
    }
}

/// What the ship says about the captain.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Notice {
    /// It has taken charge.
    Started,
    /// The pilot has taken over.
    Paused,
    /// The hull is below half.
    Hull,
    /// An order was refused again and again.
    Stuck(Why),
    /// The program has failed while running.
    Failed,
    /// It was changed and starts anew.
    Changed,
    /// The saved state could not be read: it starts anew.
    Lost,
    /// There is none that passes its trial.
    NotReady,
}

impl Notice {
    /// The message in the current language.
    pub fn text(self) -> Text {
        match self {
            Self::Started => Text::new(
                "Dein Kapitän übernimmt. Steuertasten, Enter oder ein Handel halten ihn an.",
                "Your captain takes charge. Steering keys, Enter or a deal stop it.",
            ),
            Self::Paused => Text::new(
                "Kapitän angehalten (Umschalt+H setzt ihn fort)",
                "Captain stopped (Shift+H goes on)",
            ),
            Self::Hull => Text::new(
                "Rumpf unter 50 %: Der Kapitän hält an.",
                "Hull below 50 %: the captain stops.",
            ),
            Self::Stuck(why) => stuck(why),
            Self::Failed => Text::new(
                "Dein Kapitän ist abgestürzt: Du hast das Schiff.",
                "Your captain has crashed: the ship is yours.",
            ),
            Self::Changed => Text::new(
                "Dein Kapitän wurde geändert: Er beginnt von vorn.",
                "Your captain was changed: it starts anew.",
            ),
            Self::Lost => Text::new(
                "Der gespeicherte Stand des Kapitäns passt nicht: Er beginnt von vorn.",
                "The saved state of the captain does not fit: it starts anew.",
            ),
            Self::NotReady => Text::new(
                "Kein Kapitän, der seine Probe besteht (Terminal: Handelskapitän)",
                "No captain that passes its trial (terminal: Trade captain)",
            ),
        }
    }
}

/// The message after ten refusals.
fn stuck(why: Why) -> Text {
    const STUCK: fn(&'static str, &'static str) -> Text = Text::new;
    match why {
        Why::NoMoney => STUCK(
            "Kapitän angehalten: zehnmal abgelehnt, zu wenig Geld",
            "Captain stopped: refused ten times, not enough money",
        ),
        Why::NoRoom => STUCK(
            "Kapitän angehalten: zehnmal abgelehnt, Laderaum voll",
            "Captain stopped: refused ten times, hold full",
        ),
        Why::NotDocked => STUCK(
            "Kapitän angehalten: zehnmal abgelehnt, nicht angedockt",
            "Captain stopped: refused ten times, not docked",
        ),
        Why::NotAboard => STUCK(
            "Kapitän angehalten: zehnmal abgelehnt, nichts davon an Bord",
            "Captain stopped: refused ten times, none of it aboard",
        ),
        Why::NotWanted | Why::SoldOut => STUCK(
            "Kapitän angehalten: zehnmal abgelehnt, die Station handelt nicht mehr",
            "Captain stopped: refused ten times, the station deals no more",
        ),
        Why::NoStation => STUCK(
            "Kapitän angehalten: zehnmal abgelehnt, keine Station in der Nähe",
            "Captain stopped: refused ten times, no station near",
        ),
        Why::NoWay => STUCK(
            "Kapitän angehalten: zehnmal abgelehnt, kein Weg gefunden",
            "Captain stopped: refused ten times, no way found",
        ),
        Why::NoPropellant => STUCK(
            "Kapitän angehalten: zehnmal abgelehnt, zu wenig Treibstoff",
            "Captain stopped: refused ten times, not enough propellant",
        ),
        _ => STUCK(
            "Kapitän angehalten: zehnmal hintereinander abgelehnt",
            "Captain stopped: refused ten times in a row",
        ),
    }
}
