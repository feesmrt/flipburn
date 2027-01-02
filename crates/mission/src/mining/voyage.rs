//! Mining as part of a [`Voyage`]: finding the field, the guns on its rocks, the beam, the hold,
//! the trial of the beam program and what the displays need.
//!
//! While a field is around (or a trial runs), ship and rocks are advanced tick by tick, so the
//! result does not depend on frames or time warp. Nothing is simulated before the ship is within
//! [`PRESENT`] of the middle; until then the rocks are a function of the time alone.

use super::{
    BeamProgram, Builtin, FieldSite, LEAVE, LOST, PRESENT, ROCKS, WARP, anchor,
    beam::{CATCH, CATCH_SPEED, HoldView, Memory, PROGRAM_TICKS, PieceView, RANGE, force},
    centre, good, layout, period,
};
use crate::{Crash, Stage, Voyage, defence::Target, fleet::design, story::Message, trade::Program};
use lang::Text;
use sim::{
    Obstacle, Quat, State, Vec3,
    clock::TICKS_PER_SECOND,
    debris::{Rng, Round, TICK},
    mining::{Cloud, Event, Kind, Piece},
};
use std::{collections::BTreeMap, sync::Arc};

/// Hint: the field is around; time runs no faster than [`WARP`].
pub const FIELD_HINT: Text =
    Text::new("Feld erreicht: Zeitraffer bis 10x", "In the field: time warp up to 10x");
/// Hint: nothing more fits.
pub const FULL_HINT: Text = Text::new("Frachtraum voll", "The hold is full");
/// Hint: a piece came in too fast, or a rock was touched.
pub const HULL_HINT: Text = Text::new("Rumpf angeschlagen", "Hull scraped");
/// Hint: the beam has been switched. Only saves of earlier versions still show it.
pub const BEAM_HINT: Text =
    Text::new("Traktorstrahl umgeschaltet", "Tractor beam switched on or off");
/// Hint: the beam is on now.
pub const BEAM_ON_HINT: Text = Text::new(
    "Traktorstrahl an: holt Stücke bis 400 m von selbst",
    "Tractor beam on: hauls in pieces up to 400 m away by itself",
);
/// Hint: the beam is off now.
pub const BEAM_OFF_HINT: Text =
    Text::new("Traktorstrahl aus (Shift+T: an)", "Tractor beam off (Shift+T: on)");
/// Hint: there is nothing to haul here.
pub const NO_FIELD_HINT: Text = Text::new(
    "Der Traktorstrahl arbeitet nur in einem Asteroidenfeld (Z: Ziel wählen)",
    "The tractor beam only works in an asteroid field (Z: choose destination)",
);

/// Hull lost by a piece that comes in too fast, percent.
const BOUNCE_DAMAGE: u32 = 1;
/// Hull lost per m/s with which the ship meets a rock, percent.
const ROCK_DAMAGE: f64 = 4.0;
/// Slower meetings with a rock leave no mark, m/s.
const SOFT: f64 = 0.3;
/// A trial ends after this many ticks.
const TRIAL_TICKS: u64 = 300 * TICKS_PER_SECOND as u64;
/// Free room and load of the hold in a trial, t: roomy, so that every piece is worth taking.
const TRIAL_HOLD: (f64, f64) = (30.0, 30.0);

/// What a field has lost in the period it was mined in: the rocks broken, by bit.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Mined {
    pub period: u64,
    pub broken: u64,
}

/// What the beam is doing.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Grab {
    /// The piece it holds.
    pub lock: Option<u32>,
    /// The program's memory for it.
    pub memory: Memory,
    /// The pull in force, -1 to 1.
    pub pull: f64,
}

/// The field around the ship.
#[derive(Clone, Debug)]
pub(crate) struct Active {
    pub site: FieldSite,
    /// The period its rocks belong to.
    pub period: u64,
    pub cloud: Cloud,
    pub grab: Grab,
    /// The rock or piece the player has chosen, see [`super::mark`].
    pub pick: Option<u32>,
}

/// A trial of a beam program: pieces around the ship that cost nothing.
#[derive(Clone, Debug)]
pub(crate) struct Trial {
    cloud: Cloud,
    grab: Grab,
    program: Arc<dyn BeamProgram>,
    start: u64,
    /// The attitude the trial began with; the ship stays out of it.
    attitude: Quat,
    loaded: u32,
    /// Pieces that should be loaded.
    wanted: u32,
    bounced: u32,
    pulled: bool,
    hold: HoldView,
}

/// Why a trial was not passed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrialFlaw {
    /// Nothing was ever pulled.
    NeverPulled,
    /// A piece came in too fast.
    TooFast,
    /// The time ran out with pieces still out there.
    Missed,
}

/// How a trial went.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TrialReport {
    /// Pieces loaded.
    pub loaded: u32,
    /// Of this many.
    pub wanted: u32,
    /// Pieces that came in too fast.
    pub bounced: u32,
    /// Nothing went wrong.
    pub passed: bool,
    /// The first thing that did.
    pub flaw: Option<TrialFlaw>,
}

/// What was loaded last.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Loaded {
    /// What.
    pub kind: Kind,
    /// kg.
    pub mass: f64,
    /// Pieces loaded since the field was found.
    pub count: u32,
}

/// Everything about mining that a voyage keeps.
#[derive(Clone, Debug, Default)]
pub(crate) struct Mining {
    /// Per field ([`FieldSite::ALL`]).
    pub mined: [Mined; 4],
    /// kg per kind on board that does not make a tonne yet.
    pub loose: [f64; 3],
    pub active: Option<Active>,
    /// The player has switched the beam off.
    pub off: bool,
    pub trial: Option<Box<Trial>>,
    report: Option<TrialReport>,
    loaded: Option<Loaded>,
}

impl Mining {
    /// A field or a trial has to be advanced tick by tick.
    pub(crate) fn running(&self) -> bool {
        self.active.is_some() || self.trial.is_some()
    }

    /// What goes on to a fresh journey: the memory of the fields and the switch.
    pub(crate) fn carried(&self) -> Self {
        Self { mined: self.mined, off: self.off, ..Self::default() }
    }

    /// kg on board that does not make a tonne yet.
    pub(crate) fn loose_mass(&self) -> f64 {
        self.loose.iter().sum()
    }

    fn broken(&self, site: FieldSite, period: u64) -> u64 {
        let mined = self.mined[site.index()];
        if mined.period == period { mined.broken } else { 0 }
    }
}

/// A rock as the displays need it.
#[derive(Clone, Copy, Debug)]
pub struct FieldRock {
    /// Its id in the field.
    pub id: u32,
    /// Centre relative to the ship, ecliptic axes, m.
    pub pos: Vec3,
    /// m.
    pub radius: f64,
    /// Axis times rate, rad/s.
    pub spin: Vec3,
    /// Relative velocity, m/s.
    pub vel: Vec3,
    /// What it is made of, if the scanner can tell.
    pub kind: Option<Kind>,
}

/// A piece as the displays need it.
#[derive(Clone, Copy, Debug)]
pub struct PiecePin {
    /// Its id in the field.
    pub id: u32,
    /// Relative to the ship, ecliptic axes, m.
    pub pos: Vec3,
    /// m.
    pub radius: f64,
    /// kg.
    pub mass: f64,
    /// From the hatch, m.
    pub distance: f64,
    /// How fast it moves, seen from the ship, m/s.
    pub speed: f64,
    /// What it is made of.
    pub kind: Kind,
    /// The beam holds it.
    pub locked: bool,
}

/// The field or trial around the ship.
#[derive(Clone, Debug)]
pub struct FieldView {
    /// `None` in a trial.
    pub site: Option<FieldSite>,
    /// In the order of the field.
    pub rocks: Vec<FieldRock>,
    /// In the order of the field.
    pub pieces: Vec<PiecePin>,
    /// The hatch relative to the ship, ecliptic axes.
    pub hatch: Vec3,
    /// The beam: the piece it holds and how hard it pulls.
    pub beam: Option<(Vec3, f64)>,
    /// A beam program is at work (or waiting for a piece).
    pub powered: bool,
    /// The rounds in flight, relative to the ship.
    pub rounds: Vec<Round>,
}

/// What a tick of the beam did.
#[derive(Default)]
struct Hauled {
    /// Momentum the ship takes, N·s, equal and opposite to that of the pieces.
    impulse: Vec3,
    caught: Vec<Piece>,
    /// Pieces that came in too fast.
    hard: u32,
    /// A piece did not fit.
    full: bool,
    pulling: bool,
}

/// One tick of the beam on the pieces of `cloud`, all in one frame: `ship` is the ship's place and
/// velocity in it.
#[allow(clippy::too_many_arguments)]
fn haul(
    cloud: &mut Cloud,
    grab: &mut Grab,
    ship: (Vec3, Vec3),
    hatch: Vec3,
    program: Option<&dyn BeamProgram>,
    tick: u64,
    hold: HoldView,
    price: impl Fn(Kind) -> f64,
) -> Hauled {
    let mut out = Hauled::default();
    let (ship_pos, ship_vel) = ship;
    let door = ship_pos + hatch;
    let view = |p: &Piece| PieceView {
        id: p.id,
        distance: (p.pos - door).length(),
        speed: (p.vel - ship_vel).length(),
        mass: p.mass / 1e3,
        price: price(p.kind),
        kind: p.kind,
    };
    let Some(program) = program else {
        *grab = Grab::default();
        return out;
    };
    let holds = grab.lock.and_then(|id| cloud.pieces.iter().find(|p| p.id == id));
    if holds.is_none_or(|p| (p.pos - door).length() > RANGE) {
        *grab = Grab::default();
    }
    if tick.is_multiple_of(PROGRAM_TICKS) {
        if grab.lock.is_none() {
            let near: Vec<PieceView> =
                cloud.pieces.iter().map(view).filter(|p| p.distance <= RANGE).collect();
            let chosen = program.choose(&near, hold).and_then(|i| near.get(i));
            grab.lock = chosen.map(|p| p.id);
        }
        if let Some(piece) = grab.lock.and_then(|id| cloud.pieces.iter().find(|p| p.id == id)) {
            match program.pull(&view(piece), grab.memory) {
                Some((pull, memory)) => (grab.pull, grab.memory) = (pull, memory),
                None => *grab = Grab::default(),
            }
        }
    }
    let Some(at) = grab.lock.and_then(|id| cloud.pieces.iter().position(|p| p.id == id)) else {
        return out;
    };
    let piece = &mut cloud.pieces[at];
    let pushed = force(piece.mass, piece.pos - door, piece.vel - ship_vel, grab.pull);
    out.pulling = grab.pull > 0.0;
    let gain = pushed * (TICK / piece.mass);
    piece.vel += gain;
    out.impulse = out.impulse - pushed * TICK;
    let offset = piece.pos - door;
    if offset.length() > CATCH {
        return out;
    }
    let approach = piece.vel - ship_vel;
    let fits = piece.mass <= hold.free * 1e3;
    if approach.length() < CATCH_SPEED && fits {
        out.caught.push(cloud.pieces.remove(at));
    } else {
        // Bounces off: back where it came from at half speed, and out of the beam's reach of
        // the hatch.
        if fits {
            out.hard += 1;
        } else {
            out.full = true;
        }
        let away = if offset.length() > 0.0 { offset.normalize() } else { Vec3::Z };
        let back = away * (0.5 * approach.length()).max(0.5);
        let change = ship_vel + back - piece.vel;
        piece.vel += change;
        out.impulse = out.impulse - change * piece.mass;
        piece.pos = door + away * (CATCH + 1.0);
    }
    *grab = Grab::default();
    out
}

/// Pieces that the beam does not hold bounce off the hull. Returns the momentum the ship takes.
fn bounce_off_hull(
    cloud: &mut Cloud,
    held: Option<u32>,
    ship: (Vec3, Vec3),
    attitude: Quat,
    hull: &sim::hull::Hull,
) -> Vec3 {
    let (ship_pos, ship_vel) = ship;
    let back = attitude.inverse();
    let mut impulse = Vec3::ZERO;
    for piece in &mut cloud.pieces {
        let offset = piece.pos - ship_pos;
        if Some(piece.id) == held || offset.length() > hull.reach() + 2.0 {
            continue;
        }
        let rel = piece.vel - ship_vel;
        let next = offset + rel * TICK;
        let radius = piece.radius();
        if offset.dot(rel) >= 0.0
            || hull.sweep(back.rotate(offset), back.rotate(next), radius).is_none()
        {
            continue;
        }
        let out = offset.normalize();
        let change = out * (-1.5 * rel.dot(out));
        piece.vel += change;
        impulse = impulse - change * piece.mass;
    }
    impulse
}

/// The pieces of a trial, around a ship at rest in the origin.
fn trial_cloud(number: u64, hatch: Vec3) -> Cloud {
    let mut rng = Rng(crate::defence::swarm::seed(&[number, 0x7472_6163]));
    let mut cloud = Cloud::default();
    // Kind, mass in kg and distance from the hatch in m.
    let list = [
        (Kind::Iron, 1200.0, 90.0),
        (Kind::Ice, 900.0, 60.0),
        (Kind::Iron, 400.0, 160.0),
        (Kind::Platinum, 250.0, 230.0),
        (Kind::Ice, 1500.0, 140.0),
        (Kind::Iron, 1900.0, 280.0),
    ];
    let outward = hatch.normalize();
    for (i, (kind, mass, distance)) in list.into_iter().enumerate() {
        // On the side of the hatch, so that the way is clear of the hull.
        let mut dir = outward + rng.direction() * 0.6;
        dir = dir.normalize();
        let speed = rng.range(0.1, 0.5);
        let vel = rng.direction() * speed;
        let id = i as u32 + 1;
        cloud.pieces.push(Piece { id, mass, kind, pos: hatch + dir * distance, vel });
        cloud.last_id = id;
    }
    cloud
}

impl Voyage {
    /// The program behind the beam: the built-in one in the free flight and once bought, else the
    /// player's own if solved ([`Voyage::set_beam_program`]). `None`: the beam does nothing.
    fn beam_program(&self) -> Option<Arc<dyn BeamProgram>> {
        if self.mining.off {
            return None;
        }
        match self.stage {
            Stage::Free => Some(Arc::new(Builtin)),
            Stage::Open if self.bought(Program::Tractor) => Some(Arc::new(Builtin)),
            Stage::Open => self.beam.clone(),
            Stage::Outage => None,
        }
    }

    /// Puts the player's beam program behind the beam, or takes it away. It is used only when
    /// no bought one is.
    pub fn set_beam_program(&mut self, program: Option<Arc<dyn BeamProgram>>) {
        self.beam = program;
    }

    /// How hard the tractor beam pulls the piece it holds, -1 (push) to 1; `None` if it holds
    /// none.
    pub fn beam_pull(&self) -> Option<f64> {
        let grab = match (&self.mining.trial, &self.mining.active) {
            (Some(trial), _) => &trial.grab,
            (None, Some(active)) => &active.grab,
            _ => return None,
        };
        grab.lock.map(|_| grab.pull)
    }

    /// Whether the beam is switched on.
    pub fn beam_on(&self) -> bool {
        !self.mining.off
    }

    /// Switches the beam on or off; in a field only. It is on at first.
    pub fn toggle_beam(&mut self) {
        if self.crash.is_some() || self.stage == Stage::Outage {
            return;
        }
        if self.mining.active.is_none() {
            return self.show_hint(NO_FIELD_HINT);
        }
        self.mining.off = !self.mining.off;
        self.show_hint(if self.mining.off { BEAM_OFF_HINT } else { BEAM_ON_HINT });
    }

    /// The middle of a field now: where the autopilot holds the ship after a flight there.
    pub fn field_centre(&self, site: FieldSite) -> State {
        let t = self.render_state().0.t;
        centre(&anchor(&self.origin, site), t)
    }

    /// The field around the ship, if any.
    pub fn field(&self) -> Option<FieldSite> {
        self.mining.active.as_ref().map(|a| a.site)
    }

    /// The rocks of a field broken in the current period, as a count.
    pub fn broken_rocks(&self, site: FieldSite) -> u32 {
        self.mining.broken(site, period(self.clock.time())).count_ones()
    }

    /// Whole tonnes of a good on board, also in the free flight.
    pub fn cargo_of(&self, good: crate::trade::market::Good) -> u32 {
        self.trade.cargo(good)
    }

    /// kg of each kind on board that does not make a tonne yet ([`Kind::ALL`]).
    pub fn loose(&self) -> [f64; 3] {
        self.mining.loose
    }

    /// What was loaded last.
    pub fn loaded(&self) -> Option<Loaded> {
        self.mining.loaded
    }

    /// Room left in the hold, kg.
    pub fn hold_room(&self) -> f64 {
        let full = f64::from(self.hold_tonnes()) * 1e3;
        (full - f64::from(self.trade.load()) * 1e3 - self.mining.loose_mass()).max(0.0)
    }

    fn hold_view(&self) -> HoldView {
        let free = self.hold_room() / 1e3;
        HoldView { free, load: f64::from(self.hold_tonnes()) - free }
    }

    /// A trial of a beam program is running.
    pub fn trying_beam(&self) -> bool {
        self.mining.trial.is_some()
    }

    /// Starts a trial of `program`: six pieces around the ship and a nearly full hold, costing
    /// nothing. `number` picks the pieces. `false` if it cannot run now: not in the story, docked,
    /// or rocks around.
    pub fn start_beam_trial(&mut self, number: u64, program: Arc<dyn BeamProgram>) -> bool {
        if !self.story()
            || self.crash.is_some()
            || self.vessel.docking().is_some()
            || self.departing()
            || self.defence.running()
            || self.mining.active.is_some()
        {
            return false;
        }
        while self.clock.warp() > 1 {
            self.clock.slower();
        }
        self.stop_exercise();
        let (_, attitude) = self.render_state();
        let hatch = attitude.rotate(self.ship_id().spec().hatch.position);
        let cloud = trial_cloud(number, hatch);
        let wanted = cloud.pieces.len() as u32;
        self.mining.report = None;
        let (free, load) = TRIAL_HOLD;
        let start = self.clock.ticks();
        self.defence.set_tick(start);
        self.mining.trial = Some(Box::new(Trial {
            cloud,
            grab: Grab::default(),
            program,
            start,
            attitude,
            loaded: 0,
            wanted,
            bounced: 0,
            pulled: false,
            hold: HoldView { free, load },
        }));
        true
    }

    /// Ends the trial without a report.
    pub fn stop_beam_trial(&mut self) {
        self.mining.trial = None;
    }

    /// How the trial went that ended since the last call, if one did.
    pub fn take_trial_report(&mut self) -> Option<TrialReport> {
        self.mining.report.take()
    }

    /// The rocks and pieces around the ship for the displays.
    pub fn field_view(&self) -> Option<FieldView> {
        let hatch_body = self.ship_id().spec().hatch.position;
        let known = self.scans_rocks();
        let (ship, attitude) = self.render_state();
        if let Some(trial) = &self.mining.trial {
            let hatch = trial.attitude.rotate(hatch_body);
            return Some(view_of(
                None,
                &trial.cloud,
                &trial.grab,
                (Vec3::ZERO, Vec3::ZERO),
                hatch,
                known,
                true,
            ));
        }
        let active = self.mining.active.as_ref()?;
        let anchor = anchor(&self.origin, active.site);
        let middle = centre(&anchor, ship.t);
        let rel = (ship.pos - middle.pos, ship.vel - middle.vel);
        let powered = self.beam_program().is_some();
        Some(view_of(
            Some(active.site),
            &active.cloud,
            &active.grab,
            rel,
            attitude.rotate(hatch_body),
            known,
            powered,
        ))
    }

    /// Whether the scanner can tell what the rocks are made of: in the free flight, or with the
    /// player's scanner program solved or a bought one.
    pub fn scans_rocks(&self) -> bool {
        match self.stage {
            Stage::Free => !self.learning(),
            _ => self.bought(Program::Scanner) || self.own_solved(Program::Scanner),
        }
    }

    /// The speed of the ship relative to the field's middle, m/s, and its distance from it, m.
    pub fn field_motion(&self) -> Option<(f64, f64)> {
        let active = self.mining.active.as_ref()?;
        let (ship, _) = self.render_state();
        let middle = centre(&anchor(&self.origin, active.site), ship.t);
        Some(((ship.vel - middle.vel).length(), (ship.pos - middle.pos).length()))
    }

    /// Breaking rocks and sparks since the last call, relative to the ship.
    pub fn take_field_events(&mut self) -> Vec<Event> {
        let events = match (&mut self.mining.trial, &mut self.mining.active) {
            (Some(trial), _) => trial.cloud.take_events(),
            (None, Some(active)) => active.cloud.take_events(),
            _ => return Vec::new(),
        };
        if self.mining.trial.is_some() || events.is_empty() {
            return events;
        }
        let Some(active) = &self.mining.active else { return events };
        let (ship, _) = self.render_state();
        let middle = centre(&anchor(&self.origin, active.site), ship.t);
        let rel = ship.pos - middle.pos;
        events
            .into_iter()
            .map(|e| match e {
                Event::Spark { pos } => Event::Spark { pos: pos - rel },
                Event::Break { pos, radius, id } => Event::Break { pos: pos - rel, radius, id },
            })
            .collect()
    }

    /// Chooses the next rock of the field by distance, or the one before.
    pub(crate) fn select_next_boulder(&mut self, back: bool) {
        let Some(view) = self.field_view() else { return };
        let mut rocks: Vec<(f64, u32)> =
            view.rocks.iter().map(|r| (r.pos.length() - r.radius, r.id)).collect();
        rocks.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        let count = rocks.len();
        let gun = self.defence.selected().filter(|_| self.armed());
        let at = gun.or_else(|| self.field_pick());
        let at = rocks.iter().position(|r| Some(r.1) == at);
        let next = match at {
            Some(at) => (at + if back { count - 1 } else { 1 }) % count,
            None if back => count.saturating_sub(1),
            None => 0,
        };
        if let Some(&(_, id)) = rocks.get(next) {
            self.pick_in_field(id);
        }
    }

    /// Finds the field the ship is in, or leaves it. Called before the ship is flown.
    pub(crate) fn find_field(&mut self) {
        if self.mining.active.is_some() {
            return;
        }
        if self.stage == Stage::Outage
            || self.learning()
            || self.crash.is_some()
            || self.mining.trial.is_some()
            || self.vessel.docking().is_some()
            || self.defence.running()
        {
            return;
        }
        let tick = self.defence.tick_now();
        let (ship, _) = self.vessel.render_state(tick);
        let body = |site: FieldSite| {
            (ship.pos - site.body().position(ship.t)).length() < super::ORBIT + 2.0 * PRESENT
        };
        let Some(site) = FieldSite::ALL.into_iter().find(|&site| {
            body(site)
                && (ship.pos - centre(&anchor(&self.origin, site), ship.t).pos).length() < PRESENT
        }) else {
            return;
        };
        let period = period(ship.t);
        let seed = self.market_seed();
        let broken = self.mining.broken(site, period);
        let rng = Rng(crate::defence::swarm::seed(&[seed, site.index() as u64, period, 99]));
        let mut cloud = Cloud::new(rng, ROCKS as u32);
        cloud.boulders = layout(seed, site, period, ship.t);
        cloud.boulders.retain(|b| broken & (1 << (b.id - 1)) == 0);
        let grab = Grab::default();
        self.mining.active = Some(Active { site, period, cloud, grab, pick: None });
        self.mining.loaded = None;
        self.defence.set_selected(None);
        while self.clock.warp() > WARP {
            self.clock.slower();
        }
        self.show_hint(FIELD_HINT);
    }

    /// One tick of the ship with the rocks around it.
    pub(crate) fn mining_tick(&mut self) {
        let tick = self.defence.tick_now() + 1;
        if self.mining.trial.is_some() {
            self.fly_to(tick);
            self.defence.set_tick(tick);
            return self.trial_tick(tick);
        }
        // The ship takes the reference from the field as it is at the start of the tick.
        self.sync_reference();
        if self.mining.active.is_none() {
            return;
        }
        let (before, from) = self.vessel.render_state(tick - 1);
        // The field is still there while the ship flies: who asks about it then gets an answer.
        self.fly_to(tick);
        let Some(mut active) = self.mining.active.take() else { return };
        let anchor = anchor(&self.origin, active.site);
        let field_rel = |s: State| {
            let middle = centre(&anchor, s.t);
            (s.pos - middle.pos, s.vel - middle.vel)
        };
        let (start, start_vel) = field_rel(before);
        let (after, to) = self.vessel.render_state(tick);
        let (place, vel) = field_rel(after);

        // The guns, on the rocks as they are at the start of the tick.
        let targets: Vec<Target> = active
            .cloud
            .boulders
            .iter()
            .map(|b| Target {
                id: b.id,
                pos: b.pos - start,
                vel: b.vel - start_vel,
                radius: b.radius,
            })
            .collect();
        let mut rng = active.cloud.rng;
        let rounds = self.defence.field_tick(&targets, from, tick - 1, &mut rng);
        active.cloud.rng = rng;
        for round in rounds {
            let shot = Round { pos: round.pos + start, vel: round.vel + start_vel, ..round };
            active.cloud.fire(shot);
        }
        self.defence.set_tick(tick);

        let places: BTreeMap<u32, Vec3> =
            active.cloud.boulders.iter().map(|b| (b.id, b.pos - start)).collect();
        let broken = active.cloud.step(after.t);
        for id in broken.into_iter().filter(|&id| id as usize <= ROCKS) {
            let mined = &mut self.mining.mined[active.site.index()];
            if mined.period != active.period {
                *mined = super::voyage::Mined { period: active.period, broken: 0 };
            }
            mined.broken |= 1 << (id - 1);
        }

        // The beam.
        let hatch = to.rotate(self.ship_id().spec().hatch.position);
        let program = self.beam_program();
        let mass = self.vessel.ship().mass();
        let hauled = haul(
            &mut active.cloud,
            &mut active.grab,
            (place, vel),
            hatch,
            program.as_deref(),
            tick,
            self.hold_view(),
            |k| good(k).usual(),
        );
        let mut impulse = hauled.impulse;
        let hull = self.ship_id().spec().hull;
        impulse += bounce_off_hull(&mut active.cloud, active.grab.lock, (place, vel), to, hull);

        // The ship against the rocks: the autopilot keeps clear of them by itself.
        let mut damage = 0;
        let mut struck = None;
        if self.vessel.mode() != sim::Mode::Autopilot && self.vessel.docking().is_none() {
            let (back_from, back_to) = (from.inverse(), to.inverse());
            for rock in &active.cloud.boulders {
                let was = places.get(&rock.id).copied().unwrap_or(rock.pos - place);
                let now = rock.pos - place;
                if now.length() > hull.reach() + rock.radius + 5.0
                    || hull.sweep(back_from.rotate(was), back_to.rotate(now), rock.radius).is_none()
                {
                    continue;
                }
                let normal = now.normalize();
                let closing = (rock.vel - vel).dot(normal);
                if closing < 0.0 {
                    impulse += normal * (closing * 1.3 * mass);
                    if -closing > SOFT {
                        damage += (-closing * ROCK_DAMAGE).ceil() as u32;
                        struck = Some((rock.vel - vel, tick));
                    }
                }
            }
        }

        // What the beam pushes, the ship is pushed back by.
        self.vessel.kick(impulse * (1.0 / mass));

        for piece in hauled.caught {
            // It still has up to CATCH_SPEED: ship and piece go on with the common momentum.
            let now = vel + impulse * (1.0 / mass);
            self.vessel.kick((piece.vel - now) * (piece.mass / (mass + piece.mass)));
            self.load_piece(piece);
        }
        if hauled.full {
            self.show_hint(FULL_HINT);
        }
        damage += hauled.hard * BOUNCE_DAMAGE;
        if damage > 0 {
            self.show_hint(HULL_HINT);
        }

        // What drifts too far is lost.
        active.cloud.pieces.retain(|p| (p.pos - place).length() <= LOST);
        active.cloud.boulders.retain(|b| b.sway.is_some() || (b.pos - place).length() <= LOST);
        let gone = active.pick.is_some_and(|id| {
            !active.cloud.boulders.iter().any(|r| r.id == id)
                && !active.cloud.pieces.iter().any(|p| p.id == id)
        });
        if gone {
            active.pick = None;
        }
        if place.length() > LEAVE {
            self.defence.set_selected(None);
            self.drop_field_aids(true);
            self.sync_reference();
        } else {
            self.mining.active = Some(active);
            if gone {
                self.lose_pick();
            }
        }
        if damage > 0 {
            self.defence.scrape(damage);
            if let (Some((velocity, tick)), 0) = (struck, self.defence.hull()) {
                self.wreck(
                    Crash { obstacle: Obstacle::Rock, velocity, normal: Vec3::ZERO, since: 0.0 },
                    tick,
                );
            }
        }
    }

    /// Puts a piece into the hold: whole tonnes of a kind become goods of the market.
    fn load_piece(&mut self, piece: Piece) {
        let kind = piece.kind.index();
        self.mining.loose[kind] += piece.mass;
        while self.mining.loose[kind] >= 1000.0 {
            self.mining.loose[kind] -= 1000.0;
            self.trade.cargo[good(piece.kind).index()] += 1;
        }
        self.set_hold_mass();
        let count = self.mining.loaded.map_or(0, |l| l.count) + 1;
        self.mining.loaded = Some(Loaded { kind: piece.kind, mass: piece.mass, count });
        if self.stage == Stage::Open {
            self.story.tell(Message::FirstPiece);
        }
    }

    /// The ship carries the goods and the loose pieces.
    pub(crate) fn set_hold_mass(&mut self) {
        let mass = f64::from(self.trade.load()) * 1e3 + self.mining.loose_mass();
        self.vessel.set_cargo(mass.min(self.ship_id().spec().hold));
        self.forget_estimates();
    }

    /// One tick of the trial; the ship is not touched.
    fn trial_tick(&mut self, tick: u64) {
        let Some(mut trial) = self.mining.trial.take() else { return };
        let hatch = trial.attitude.rotate(self.ship_id().spec().hatch.position);
        trial.cloud.step(tick as f64 * TICK);
        let hauled = haul(
            &mut trial.cloud,
            &mut trial.grab,
            (Vec3::ZERO, Vec3::ZERO),
            hatch,
            Some(&*trial.program),
            tick - trial.start,
            trial.hold,
            |k| good(k).usual(),
        );
        trial.pulled |= hauled.pulling;
        trial.bounced += hauled.hard;
        for piece in hauled.caught {
            trial.hold.free -= piece.mass / 1e3;
            trial.hold.load += piece.mass / 1e3;
            trial.loaded += 1;
        }
        let hull = self.ship_id().spec().hull;
        bounce_off_hull(
            &mut trial.cloud,
            trial.grab.lock,
            (Vec3::ZERO, Vec3::ZERO),
            trial.attitude,
            hull,
        );
        trial.cloud.pieces.retain(|p| p.pos.length() <= LOST);
        let done = trial.loaded >= trial.wanted;
        let over = done
            || trial.bounced >= 2
            || tick - trial.start >= TRIAL_TICKS
            || trial.cloud.pieces.is_empty();
        if !over {
            self.mining.trial = Some(trial);
            return;
        }
        let flaw = if trial.bounced > 0 {
            Some(TrialFlaw::TooFast)
        } else if !trial.pulled {
            Some(TrialFlaw::NeverPulled)
        } else if !done {
            Some(TrialFlaw::Missed)
        } else {
            None
        };
        self.mining.report = Some(TrialReport {
            loaded: trial.loaded,
            wanted: trial.wanted,
            bounced: trial.bounced,
            passed: flaw.is_none(),
            flaw,
        });
    }

    /// The ship is gone or far away: the field and the trial with it.
    pub(crate) fn leave_field(&mut self) {
        self.mining.active = None;
        self.mining.trial = None;
        self.vessel.set_local(None);
    }

    /// While a field is around, time runs no faster than [`WARP`]; a trial runs at 1x.
    pub(crate) fn hold_for_field(&mut self) {
        let most = if self.mining.trial.is_some() {
            1
        } else if self.mining.active.is_some() {
            WARP
        } else {
            return;
        };
        while self.clock.warp() > most {
            self.clock.slower();
        }
    }

    /// Whether the guns are for rocks of a field: the ship is in one.
    pub fn in_field(&self) -> bool {
        self.mining.active.is_some()
    }

    /// The largest time warp a field or trial allows.
    pub(crate) fn field_warp(&self) -> Option<u32> {
        if self.mining.trial.is_some() {
            Some(1)
        } else {
            self.mining.active.as_ref().map(|_| WARP)
        }
    }

    /// Rounds the guns carry when full.
    pub fn magazine(&self) -> u32 {
        design(self.ship_id()).ammunition
    }
}

/// The view of a cloud for a ship at `ship` (place and velocity in the cloud's frame).
fn view_of(
    site: Option<FieldSite>,
    cloud: &Cloud,
    grab: &Grab,
    ship: (Vec3, Vec3),
    hatch: Vec3,
    known: bool,
    powered: bool,
) -> FieldView {
    let (place, vel) = ship;
    let rocks = cloud
        .boulders
        .iter()
        .map(|b| FieldRock {
            id: b.id,
            pos: b.pos - place,
            radius: b.radius,
            spin: b.spin,
            vel: b.vel - vel,
            kind: known.then_some(b.kind),
        })
        .collect();
    let pieces: Vec<PiecePin> = cloud
        .pieces
        .iter()
        .map(|p| PiecePin {
            id: p.id,
            pos: p.pos - place,
            radius: p.radius(),
            mass: p.mass,
            distance: (p.pos - place - hatch).length(),
            speed: (p.vel - vel).length(),
            kind: p.kind,
            locked: grab.lock == Some(p.id),
        })
        .collect();
    let beam = pieces.iter().find(|p| p.locked).map(|p| (p.pos, grab.pull));
    let rounds =
        cloud.rounds.iter().map(|r| Round { pos: r.pos - place, vel: r.vel - vel, ..*r }).collect();
    FieldView { site, rocks, pieces, hatch, beam, powered, rounds }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug)]
    struct Fixed(f64);
    impl BeamProgram for Fixed {
        fn choose(&self, pieces: &[PieceView], _: HoldView) -> Option<usize> {
            (!pieces.is_empty()).then_some(0)
        }
        fn pull(&self, _: &PieceView, memory: Memory) -> Option<(f64, Memory)> {
            Some((self.0, memory))
        }
    }

    const HATCH: Vec3 = Vec3::new(0.0, -10.0, 0.0);
    const ROOMY: HoldView = HoldView { free: 30.0, load: 30.0 };

    fn cloud(pos: Vec3, vel: Vec3) -> Cloud {
        let mut cloud = Cloud::default();
        cloud.pieces.push(Piece { id: 1, mass: 800.0, kind: Kind::Iron, pos, vel });
        cloud
    }

    fn run(cloud: &mut Cloud, pull: f64, hold: HoldView, ticks: u64) -> (Hauled, Vec3) {
        let (mut grab, mut total) = (Grab::default(), Vec3::ZERO);
        for tick in 0..ticks {
            let program = Fixed(pull);
            let out = haul(
                cloud,
                &mut grab,
                (Vec3::ZERO, Vec3::ZERO),
                HATCH,
                Some(&program),
                tick,
                hold,
                |_| 90.0,
            );
            cloud.step(0.0);
            total += out.impulse;
            if !out.caught.is_empty() || out.hard > 0 || out.full {
                return (out, total);
            }
        }
        (Hauled::default(), total)
    }

    #[test]
    fn momentum_is_conserved() {
        let start = Vec3::new(0.3, 0.4, -0.2);
        let mut c = cloud(Vec3::new(150.0, -40.0, 20.0), start);
        let (_, ship) = run(&mut c, 0.8, ROOMY, 64 * 5);
        let piece = (c.pieces[0].vel - start) * c.pieces[0].mass;
        assert!((piece + ship).length() < 1e-6 * piece.length(), "{piece:?} {ship:?}");
        assert!(piece.length() > 1000.0);
    }

    #[test]
    fn slow_pieces_are_loaded_fast_ones_bounce() {
        // Gently: from 8 m at rest the piece reaches the hatch below 3 m/s.
        let mut c = cloud(HATCH + Vec3::new(0.0, -8.0, 0.0), Vec3::ZERO);
        let (out, _) = run(&mut c, 0.5, ROOMY, 64 * 30);
        assert_eq!(out.caught.len(), 1);
        assert!(c.pieces.is_empty());
        // Full force over 300 m arrives at almost 40 m/s.
        let mut c = cloud(HATCH + Vec3::new(0.0, -300.0, 0.0), Vec3::ZERO);
        let (out, total) = run(&mut c, 1.0, ROOMY, 64 * 60);
        assert_eq!((out.hard, out.caught.len()), (1, 0));
        let p = c.pieces[0];
        assert!(p.vel.y < 0.0 && (p.pos - HATCH).length() > CATCH);
        // Also over the bounce the momentum stays.
        assert!((p.vel * p.mass + total).length() < 1e-6);
    }

    #[test]
    fn a_full_hold_takes_nothing_and_the_beam_ends_at_its_range() {
        let mut c = cloud(HATCH + Vec3::new(0.0, -8.0, 0.0), Vec3::ZERO);
        let full = HoldView { free: 0.5, load: 59.5 };
        let (out, _) = run(&mut c, 0.5, full, 64 * 30);
        assert!(out.full && out.hard == 0 && out.caught.is_empty() && c.pieces.len() == 1);
        let mut c = cloud(HATCH + Vec3::new(0.0, -(RANGE + 1.0), 0.0), Vec3::ZERO);
        let (_, total) = run(&mut c, 1.0, ROOMY, 64);
        assert_eq!((c.pieces[0].vel, total), (Vec3::ZERO, Vec3::ZERO));
    }
}
