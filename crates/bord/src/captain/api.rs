// What the captain is told and what it may order. The game compiles this file in front of the
// player's program, and writes it into the project folder for rust-analyzer.
//
// Growth rule: `Order`, `Why` may get new cases and `Ship` new values; nothing is renamed or
// removed, so programs written today go on working.

/// The stations.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// Harbor 1, around the Earth.
    Harbor1,
    /// Depot 2, around Mars.
    Depot2,
    /// Ceres Port.
    CeresPort,
    /// Vesta Post.
    VestaPost,
}

impl Place {
    /// All four.
    pub const ALL: [Place; 4] = [Place::Harbor1, Place::Depot2, Place::CeresPort, Place::VestaPost];
}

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
    /// All six.
    pub const ALL: [Good; 6] =
        [Good::Ice, Good::Food, Good::Ore, Good::Platinum, Good::Parts, Good::Medicine];
}

/// The prices of the dock for one good, in Cr per tonne.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Price {
    /// What a tonne costs.
    pub buy: u64,
    /// What the station pays for one.
    pub sell: u64,
    /// Tonnes it still sells.
    pub stock: u32,
    /// Tonnes it still takes.
    pub wanted: u32,
}

/// Prices seen at a station when the ship was there last.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Seen {
    /// What a tonne cost there.
    pub buy: u64,
    /// What it brought there.
    pub sell: u64,
    /// How many days ago.
    pub days_ago: f64,
}

/// What became of the last order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Last {
    /// Nothing ordered yet.
    Nothing,
    /// Under way.
    Running,
    /// Done.
    Done,
    /// Not done, and why.
    Refused(Why),
}

/// Why an order was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    /// No docking program, neither bought nor your own: the pilot docks by hand.
    NoDockingProgram,
    /// The order needs a ship in the clamps.
    NotDocked,
    /// No station near enough to dock.
    NoStation,
    /// Not enough money.
    NoMoney,
    /// The hold is full.
    NoRoom,
    /// The station has no more of the good.
    SoldOut,
    /// None of it aboard.
    NotAboard,
    /// The station takes no more of it.
    NotWanted,
    /// Not enough propellant for the way.
    NoPropellant,
    /// The autopilot found no way.
    NoWay,
    /// The pilot took over.
    Interrupted,
    /// Docking broke off.
    DockingFailed,
}

/// What the ship knows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ship {
    /// The station the ship is docked at.
    pub docked: Option<Place>,
    /// The station within 5 km.
    pub near: Option<Place>,
    /// Money you can spend, Cr.
    pub money: u64,
    /// Debt, Cr.
    pub debt: u64,
    /// Tonnes the hold takes.
    pub hold: u32,
    /// Propellant, t.
    pub fuel: f64,
    /// A full tank, t.
    pub tank: f64,
    /// Hull in percent.
    pub hull: u32,
    /// The date, in days since 2000.
    pub day: f64,
    /// Flight time since the captain was started, s.
    pub time: f64,
    /// A docking program, bought or your own, can take the ship in.
    pub can_dock: bool,
    /// What became of your last order.
    pub last: Last,
    cargo: [u32; 6],
    distance: [f64; 4],
    prices: Option<[Price; 6]>,
    seen: [[Option<Seen>; 6]; 4],
}

impl Ship {
    /// Tonnes of a good on board.
    pub fn cargo(&self, good: Good) -> u32 {
        self.cargo[good as usize]
    }

    /// Tonnes of all goods on board.
    pub fn load(&self) -> u32 {
        self.cargo.iter().sum()
    }

    /// The price of a good at the dock you are at; `None` if not docked.
    pub fn price(&self, good: Good) -> Option<Price> {
        self.prices.map(|p| p[good as usize])
    }

    /// The prices of a good as seen at a station; `None` if never been there.
    pub fn seen(&self, place: Place, good: Good) -> Option<Seen> {
        self.seen[place as usize][good as usize]
    }

    /// Distance to a station, km.
    pub fn distance(&self, place: Place) -> f64 {
        self.distance[place as usize]
    }
}

/// What the program answers: a goal, not a key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Order {
    /// Nothing new; what is under way goes on.
    Wait,
    /// Fly to a station, with the autopilot.
    FlyTo(Place),
    /// Dock at the station the ship is at, with a docking program.
    Dock,
    /// Leave the port.
    Undock,
    /// Buy so many tonnes, as far as money, hold and stock go.
    Buy(Good, u32),
    /// Sell so many tonnes, as far as your cargo and the station go.
    Sell(Good, u32),
    /// Fill the tank, as far as the money goes.
    Refuel,
}
