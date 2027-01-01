//! The rules of the docking mode: how close it has to be, how fast time may run and which port is
//! chosen first, and what the docking display shows ([`display`]). Docked, the player picks from
//! the services of the station ([`Service`], [`panel`]). The control law, contact and clamps are in
//! `sim`, switching and the locks in [`crate::voyage`]. What the 3D view shows of the chosen dock
//! (marks, hatch camera, rings) is in [`view`], what the thruster keys do in [`keys`]. The
//! player's own docking program is in [`program`], its trial in [`trial`], the built-in helper that
//! flies round the station (and is the bought program) in [`pilot`].
//!
//! The disc of the display looks out of the hatch (-Y of the body frame) with +Z at the top, so
//! the nose is on the left. Its coordinates are those of [`crate::lens`]: x to the right, y up,
//! 1 is the rim of the area for cross and ring.

use crate::{
    Voyage, defence, hud,
    leg::{NextLeg, Outlook},
    lens,
    station::{self, Site},
    trade,
};
use lang::t;
use sim::{
    Quat, ShipId, State, Station, Vec3,
    attitude::NOSE,
    docking::{DOCK_ANGLE, DOCK_ASIDE, DOCK_CLOSING, Docking, HATCH_AXIS, Relative},
};

pub mod keys;
pub mod pilot;
pub mod program;
pub mod trial;
pub mod view;

pub use sim::docking::distance;

pub use view::Heading;

/// Docking mode can be switched on up to this distance from the hatch to the centre of the
/// station, in m.
pub const RANGE: f64 = 5e3;
/// Highest time warp while docking.
pub const WARP: u32 = 10;
/// Within this distance in front of the port only the speed with which the clamps catch counts
/// as safe, in m.
const FINAL: f64 = 10.0;
/// Sideways offset at which the cross reaches the rim of the disc, in m.
const CROSS_RIM: f64 = 500.0;
/// The hatch counts as behind the port when it is this far behind it, in m.
const BEHIND: f64 = 1.0;
/// The port (index into [`Site::ports`]) of the station closest to the hatch. Ports whose front
/// side the hatch is on come first.
pub fn nearest(id: ShipId, site: Site, station: &Station, ship: State, attitude: Quat) -> usize {
    let rank = |port| {
        let docking = Docking { station: *station, port, align: false, ship: id };
        let r = docking.relative(ship, attitude, Vec3::ZERO);
        (r.along < 0.0, r.offset.length())
    };
    let ranks = site.ports().iter().map(|p| rank(*p));
    let order = |a: &(usize, (bool, f64)), b: &(usize, (bool, f64))| {
        a.1.0.cmp(&b.1.0).then(a.1.1.total_cmp(&b.1.1))
    };
    ranks.enumerate().min_by(order).map_or(0, |(i, _)| i)
}

/// How the closing speed compares with what the thrusters can still brake.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Closing {
    /// The fine thrusters stop the ship in front of the port.
    Safe,
    /// Only full force (Shift) still does.
    Brake,
    /// Not even full force does.
    Collision,
}

/// Judges the closing speed. Behind the port there is nothing to run into from this side. Close to
/// the port more than [`DOCK_CLOSING`] would end in a bump, so it is no longer safe.
pub fn closing(r: &Relative) -> Closing {
    let braking = |accel: f64| r.closing * r.closing / (2.0 * accel);
    if r.closing <= 0.0 || r.along < 0.0 {
        Closing::Safe
    } else if braking(r.ship.spec().rcs_manual) > r.along {
        Closing::Collision
    } else if braking(r.ship.spec().dock_accel) > r.along
        || r.along <= FINAL && r.closing > DOCK_CLOSING
    {
        Closing::Brake
    } else {
        Closing::Safe
    }
}

/// Whether the hatch is behind the port, on the side of the station.
pub fn behind(r: &Relative) -> bool {
    r.along < -BEHIND
}

/// Place in the disc of a vector of the body frame: (x, z) seen from the hatch, scaled to the
/// radius `radius`. A vector along the hatch axis lies in the middle.
fn in_disc(v: Vec3, radius: f64) -> [f64; 2] {
    let flat = v.x.hypot(v.z);
    if flat < 1e-9 { [0.0, 0.0] } else { [-v.x / flat * radius, v.z / flat * radius] }
}

/// "H: braking on", for the docking display and fine control.
pub(crate) fn braking_note(on: bool) -> &'static str {
    if on { t!("H: Bremsen an", "H: braking on") } else { t!("H: Bremsen aus", "H: braking off") }
}

/// The cross: where the approach axis is as seen from the hatch. Fly towards it.
pub fn cross(aside: Vec3) -> [f64; 2] {
    let radius = (aside.x.hypot(aside.z) / CROSS_RIM).min(1.0).powf(0.3);
    in_disc(aside, radius)
}

/// `v` turned by the rotation vector `turn`.
fn turned(turn: Vec3, v: Vec3) -> Vec3 {
    let angle = turn.length();
    if angle < 1e-12 { v } else { Quat::from_axis_angle(turn * (1.0 / angle), angle).rotate(v) }
}

/// The ring: where the hatch has to look, as a mark of the course lens. In the middle means the
/// hatch looks straight at the port.
pub fn ring(turn: Vec3) -> [f64; 2] {
    let wanted = turned(turn, HATCH_AXIS);
    let flat = wanted.x.hypot(wanted.z);
    let angle = flat.atan2(wanted.dot(HATCH_AXIS));
    // Exactly backwards there is no direction: the bottom of the rim.
    if flat < 1e-9 && angle > 1.0 { [0.0, -1.0] } else { in_disc(wanted, lens::radius(angle)) }
}

/// The notch on the ring: where the nose has to point, as a unit vector. On the left, where the
/// nose is, means nothing is left to turn about the hatch axis.
pub fn notch(turn: Vec3) -> [f64; 2] {
    match in_disc(turned(turn, NOSE), 1.0) {
        [0.0, 0.0] => [-1.0, 0.0],
        at => at,
    }
}

/// Everything the docking display shows, with texts in the chosen language. Positions are in the
/// disc.
#[derive(Clone, Debug, PartialEq)]
pub struct Display {
    /// The cross of the sideways offset.
    pub cross: [f64; 2],
    /// Radius of the circle around the middle within which the cross is good enough.
    pub tolerance: f64,
    /// The sideways offset is good enough.
    pub cross_good: bool,
    /// The ring of the angle error.
    pub ring: [f64; 2],
    /// Direction of the notch on the ring.
    pub notch: [f64; 2],
    /// The angle error is good enough.
    pub ring_good: bool,
    /// Where the hatch passes the plane of the port if nothing changes; `None` at rest.
    pub heading: Option<Heading>,
    /// Which of the keys on the rim ([`keys::RIM`]) bring the ship to the cross.
    pub keys: [bool; 4],
    /// Closing speed, negative while moving away.
    pub closing: String,
    /// Colour kind of the closing speed.
    pub closing_kind: Closing,
    /// Label of the closing speed.
    pub closing_name: String,
    /// Sideways offset.
    pub offset: String,
    /// Label of the offset.
    pub offset_name: String,
    /// "Winkel 3,2°".
    pub angle: String,
    /// What key 7 does.
    pub align: String,
    /// Distance from hatch to port.
    pub distance: String,
    /// "ABSTAND · DOCK 2".
    pub distance_name: String,
    /// Sideways speed.
    pub drift: String,
    /// Label of the sideways speed.
    pub drift_name: String,
    /// "Treibstoff 250 t".
    pub propellant: String,
    /// "H: Bremsen an": whether the ship brakes by itself without a thruster key.
    pub braking: &'static str,
    /// Whether it does.
    pub braking_on: bool,
    /// The keys towards the port and back, once the ship is lined up.
    pub approach: String,
    /// Label of aid button 7.
    pub button: &'static str,
    /// Label of the button of the hatch camera.
    pub hatch: &'static str,
    /// Label of the button that switches the arrows at the ship.
    pub arrows: &'static str,
}

/// Metres with one decimal near by, further out as [`station::distance_text`].
pub(crate) fn metres(value: f64) -> String {
    if value < 99.95 {
        format!("{} m", hud::decimal(value, 1))
    } else {
        station::distance_text(value)
    }
}

/// The display for the port with index `port`; `propellant` in kg, `aligning`: the ship turns
/// itself, `braking`: it brakes by itself (H).
pub fn display(
    port: usize,
    r: &Relative,
    propellant: f64,
    aligning: bool,
    braking: bool,
) -> Display {
    let (aside, angle) = (r.aside.length(), r.turn.length());
    let ring_good = angle <= DOCK_ANGLE;
    let speed = station::speed_text(r.closing.abs());
    let away = r.closing < -0.005;
    let degrees = angle.to_degrees();
    let degrees = hud::decimal(degrees, usize::from(degrees < 99.95));
    let number = port + 1;
    let tons = hud::grouped(propellant / 1e3, 0);
    let approach: String = if behind(r) {
        "".into()
    } else if ring_good && r.along <= FINAL {
        t!("höchstens 0,3 m/s", "at most 0.3 m/s").into()
    } else if ring_good {
        let (near, far) = (keys::ThrusterKey::O.letter(), keys::ThrusterKey::U.letter());
        t!(format!("{near}: näher · {far}: zurück"), format!("{near}: closer · {far}: back"))
    } else {
        t!("erst 7: ausrichten", "first 7: line up").into()
    };
    Display {
        cross: cross(r.aside),
        tolerance: (DOCK_ASIDE / CROSS_RIM).powf(0.3),
        cross_good: aside <= DOCK_ASIDE && !behind(r),
        ring: ring(r.turn),
        notch: notch(r.turn),
        ring_good,
        heading: view::heading(r),
        keys: keys::RIM.map(|k| keys::lit(k, r)),
        closing: if away { format!("-{speed}") } else { speed },
        closing_kind: closing(r),
        closing_name: t!("ANNÄHERUNG", "CLOSING").into(),
        offset: metres(aside),
        offset_name: t!("VERSATZ", "OFFSET").into(),
        angle: t!(format!("Winkel {degrees}°"), format!("Angle {degrees}°")),
        align: if aligning {
            t!("7: richtet aus", "7: lining up").into()
        } else {
            t!("7: zum Dock drehen", "7: turn to the dock").into()
        },
        distance: metres(r.offset.length()),
        distance_name: t!(format!("ABSTAND · DOCK {number}"), format!("DISTANCE · DOCK {number}")),
        drift: station::speed_text(r.drift),
        drift_name: t!("SEITLICH", "SIDEWAYS").into(),
        propellant: t!(format!("Treibstoff {tons} t"), format!("Propellant {tons} t")),
        braking: braking_note(braking),
        braking_on: braking,
        approach,
        button: "DOCK",
        hatch: t!("LUKE", "HATCH"),
        arrows: t!("PFEILE", "ARROWS"),
    }
}

/// What the station offers a docked ship. A new one needs a variant, its place in [`Service::ALL`]
/// and its arm in each method here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Service {
    /// Filling the tank.
    Refuel,
    /// Repairing the hull.
    Repair,
    /// Loading rounds for the guns.
    Reload,
}

/// Where a row of the panel stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowState {
    /// Can be started.
    Ready,
    /// Under way; the key stops it.
    Running,
    /// Nothing left to do.
    Done,
    /// Cannot be done: the tank is too small for the leg.
    Short,
}

impl Service {
    /// All of them, in the order of the list.
    pub const ALL: [Self; 3] = [Self::Refuel, Self::Repair, Self::Reload];

    /// The name in the current language.
    pub fn name(self) -> &'static str {
        match self {
            Self::Refuel => t!("Auftanken", "Refuel"),
            Self::Repair => t!("Rumpf reparieren", "Repair hull"),
            Self::Reload => t!("Munition laden", "Reload guns"),
        }
    }

    /// How far it is with this ship.
    pub fn state(self, voyage: &Voyage) -> RowState {
        let (vessel, defence) = (voyage.vessel(), voyage.defence());
        let (running, done) = match self {
            Self::Refuel => {
                (vessel.refuelling(), vessel.ship().propellant >= vessel.ship().id.spec().tank)
            }
            Self::Repair => (defence.repairing(), defence.hull() >= defence::HULL),
            Self::Reload => {
                let full = crate::fleet::design(voyage.ship_id()).ammunition;
                (defence.reloading(), defence.ammunition() >= full)
            }
        };
        match (running, done) {
            (true, _) => RowState::Running,
            (false, true) => RowState::Done,
            // Without money only the propellant for the next station is to be had.
            (false, false) if self.penniless(voyage) => RowState::Short,
            (false, false) => RowState::Ready,
        }
    }

    /// Whether the free game's money does not pay a single unit and nothing is given on credit.
    fn penniless(self, voyage: &Voyage) -> bool {
        let Some(trade) = voyage.trade() else { return false };
        let price = match self {
            Self::Refuel => trade::FUEL_PRICE,
            Self::Repair => trade::REPAIR_PRICE,
            Self::Reload => trade::ROUNDS_PRICE,
        };
        trade.free_money() < price && !(self == Self::Refuel && voyage.emergency())
    }

    /// The word for that, in the current language.
    pub fn status(self, voyage: &Voyage) -> String {
        let defence = voyage.defence();
        let paid = voyage.trade();
        match self.state(voyage) {
            RowState::Ready => match paid {
                Some(trade) if self == Self::Refuel && trade.free_money() < trade::FUEL_PRICE => {
                    t!("auf Kredit", "on credit").into()
                }
                Some(_) => Voyage::price_label(self),
                None => t!("bereit", "ready").into(),
            },
            RowState::Short => t!("kein Geld", "no money").into(),
            RowState::Running => match self {
                Self::Refuel => t!("läuft", "running").into(),
                Self::Repair => {
                    let hull = defence.hull();
                    t!(format!("läuft · {hull} %"), format!("running · {hull}%"))
                }
                Self::Reload => {
                    let rounds = hud::grouped(f64::from(defence.ammunition()), 0);
                    t!(format!("läuft · {rounds}"), format!("running · {rounds}"))
                }
            },
            RowState::Done => match self {
                Self::Refuel => t!("Tank voll", "tank full"),
                Self::Repair => t!("Rumpf heil", "hull whole"),
                Self::Reload => t!("Magazin voll", "magazine full"),
            }
            .into(),
        }
    }
}

/// One line of the panel.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    /// The key that does it.
    pub key: String,
    /// What it does.
    pub name: String,
    /// How far it is.
    pub status: String,
    /// The same as a kind, for the colour.
    pub state: RowState,
}

/// What a docked ship is offered, with texts in the chosen language.
#[derive(Clone, Debug, PartialEq)]
pub struct Panel {
    /// "Angedockt · Dock 2".
    pub title: String,
    /// The tank as text.
    pub tank: String,
    /// Fill level of the tank, 0 to 1.
    pub share: f64,
    /// The services in the order of [`Service::ALL`], in the free game the trade, then the
    /// departure for the chosen destination, then undocking.
    pub rows: Vec<Row>,
}

/// Most rows a [`Panel`] has.
pub const PANEL_ROWS: usize = Service::ALL.len() + 3;

/// Key of the first service; the next ones follow.
const FIRST_KEY: usize = 5;

/// Does what row `index` of the [`panel`] stands for: the services first, in the free game then
/// the trade, then the departure, then undocking.
pub fn choose(voyage: &mut Voyage, index: usize) {
    if !voyage.docked() {
        return;
    }
    let services = Service::ALL.len();
    if index < services {
        return voyage.serve(index);
    }
    let index = match voyage.trade() {
        Some(_) if index == services => return voyage.ask_trade(),
        Some(_) => index - services - 1,
        None => index - services,
    };
    match index {
        0 => voyage.depart(),
        1 => voyage.toggle_docking(),
        _ => {}
    }
}

/// The text with its first letter as a capital.
fn capitalised(text: &str) -> String {
    let mut letters = text.chars();
    letters.next().map(|first| first.to_uppercase().chain(letters).collect()).unwrap_or_default()
}

/// The row of the departure: where Enter leads and what it takes.
fn departure(voyage: &Voyage) -> Row {
    // While a departure is being checked, its destination counts.
    let checking = voyage.pending_leg();
    let destination = checking.unwrap_or(voyage.pending.destination);
    let towards = destination.towards();
    let (status, state) = match checking {
        Some(_) => (t!("wird geprüft", "checking").into(), RowState::Running),
        None => outlook(voyage.next_leg()),
    };
    Row { key: "Enter".into(), name: capitalised(&towards), status, state }
}

fn outlook(leg: NextLeg) -> (String, RowState) {
    match leg.outlook {
        Outlook::Ready => {
            let fuel = hud::grouped(leg.propellant / 1e3, 0);
            (format!("{} · {fuel} t", hud::travel(leg.seconds)), RowState::Ready)
        }
        Outlook::Short => (t!("Tank zu klein", "tank too small").into(), RowState::Short),
        Outlook::Here => (t!("du bist da", "you are there").into(), RowState::Done),
        Outlook::Own => (t!("dein Autopilot", "your autopilot").into(), RowState::Ready),
        Outlook::Unknown => (t!("keine Flugbahn", "no trajectory").into(), RowState::Short),
    }
}

/// The panel of a docked ship.
pub fn panel(voyage: &Voyage) -> Option<Panel> {
    if !voyage.docked() {
        return None;
    }
    let vessel = voyage.vessel();
    let number = voyage.docking()?.0 + 1;
    // While the ship is pulled in nothing can be started yet.
    let status = |text: &str| {
        if vessel.secured() { text.into() } else { t!("zieht ein", "pulling in").into() }
    };
    let mut rows: Vec<Row> = Service::ALL
        .into_iter()
        .enumerate()
        .map(|(i, s)| Row {
            key: (FIRST_KEY + i).to_string(),
            name: s.name().into(),
            status: status(&s.status(voyage)),
            state: s.state(voyage),
        })
        .collect();
    if let Some(trade) = voyage.trade() {
        let load = trade.load();
        let hold = voyage.hold_tonnes();
        rows.push(Row {
            key: (FIRST_KEY + Service::ALL.len()).to_string(),
            name: t!("Handel und Programme", "Trade and programs").into(),
            status: status(&t!(
                format!("Fracht {load}/{hold} t"),
                format!("cargo {load}/{hold} t")
            )),
            state: RowState::Ready,
        });
    }
    let mut departure = departure(voyage);
    departure.status = status(&departure.status);
    rows.push(departure);
    rows.push(Row {
        key: "G".into(),
        name: t!("Ablegen", "Undock").into(),
        status: status(t!("bereit", "ready")),
        state: RowState::Ready,
    });
    let (propellant, tank) = (vessel.ship().propellant, vessel.ship().id.spec().tank);
    let (now, full) = (hud::grouped(propellant / 1e3, 0), hud::grouped(tank / 1e3, 0));
    let mut line =
        t!(format!("Treibstoff {now} t von {full} t"), format!("Propellant {now} t of {full} t"));
    if let Some(trade) = voyage.trade() {
        let money = hud::grouped(trade.money() as f64, 0);
        line += &format!("   ·   {money} Cr");
        if trade.debt() > 0 {
            let debt = hud::grouped(trade.debt() as f64, 0);
            line += &t!(format!("   ·   Schulden {debt}"), format!("   ·   debt {debt}"));
        }
    }
    Some(Panel {
        title: t!(format!("Angedockt · Dock {number}"), format!("Docked · Dock {number}")),
        tank: line,
        share: (propellant / tank).clamp(0.0, 1.0),
        rows,
    })
}
