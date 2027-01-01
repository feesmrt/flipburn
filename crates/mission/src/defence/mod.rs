//! The defence against loose rock: guns ([`mounts`], [`Turret`]), fire control ([`fire`]), swarms
//! ([`swarm`]), the hull and what the display shows of it ([`display`]). Rocks and rounds are in
//! [`sim::debris`].
//!
//! [`Defence`] is the whole state. [`Defence::tick`] advances it by one tick of 1/64 s and needs
//! only what the ship does in that tick ([`Env`]), so it can be tried without a voyage. How it
//! is part of a journey (schedule, alarm, time warp, crash) is in `voyage`.

pub mod display;
mod drill;
pub mod effects;
pub mod fire;
pub mod mounts;
pub mod radar;
mod save;
pub mod shapes;
pub mod swarm;
#[cfg(test)]
mod tests;
mod turret;
mod voyage;

pub use display::{Display, Mark};
pub use drill::{DrillReport, Flaw, PASS_HULL};
pub use fire::{Gunner, RockView};
pub(crate) use save::{read, read_turrets, real, row, turrets, whole, write};
pub use sim::debris::{Event, Rock, Round, Size, Strike};
pub use swarm::Frequency;
pub use turret::{TRAVERSE, Turret};
pub use voyage::{
    ALARM_HINT, EMPTY_HINT, HIT_HINT, NO_AUTOMATIC_HINT, NO_PRACTICE_HINT, OVER_HINT,
    PRACTICE_DISTANCE, SWARM_DISTANCE,
};

use crate::fleet::design;
use mounts::Mount;
use sim::{
    Quat, ShipId, Vec3,
    debris::{Field, Rng, TICK},
};
use std::sync::Arc;

/// The hull without damage, in percent.
pub const HULL: u32 = 100;
/// Rounds on board the Kestrel; the other ships carry their own
/// ([`crate::fleet::Design::ammunition`]).
pub const AMMUNITION: u32 = 6000;
/// Rounds in the magazines of a practice. So few that rounds fired past the rocks, or at rocks
/// that pass anyway, are missed at the end.
pub const DRILL_AMMUNITION: u32 = 1900;
/// Ticks of repair for one percent of hull: 2 % per second.
const REPAIR_TICKS: u32 = 32;
/// Rounds loaded per tick: 256 per second.
const RELOAD_PER_TICK: u64 = 4;
/// The course of the rocks is judged again every this many ticks.
const COURSE_TICKS: u64 = 8;
/// A rock that moves off and will not come back is forgotten beyond this distance, m.
const GONE: f64 = 1500.0;
/// After this many ticks even the last rock of a swarm is forgotten.
const SWARM_LIMIT: u64 = 240 * 64;

/// How much of the hull a rock of this size costs, in percent.
pub fn damage(size: Size) -> u32 {
    match size {
        Size::Small => 6,
        Size::Medium => 18,
        Size::Large => 45,
    }
}

/// What the ship does during one tick.
#[derive(Clone, Copy, Debug)]
pub struct Env {
    /// Acceleration by its own engines, m/s², ecliptic axes.
    pub thrust: Vec3,
    /// Attitude at the start of the tick.
    pub from: Quat,
    /// Attitude at its end.
    pub to: Quat,
}

/// Something to shoot at that is not a swarm: a rock of a field, relative to the ship in
/// ecliptic axes.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Target {
    pub id: u32,
    pub pos: Vec3,
    pub vel: Vec3,
    pub radius: f64,
}

/// What happened in a tick that the player should hear of.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Outcome {
    /// The hardest hit of the tick.
    pub strike: Option<Strike>,
    /// The last rock of the swarm is gone.
    pub over: bool,
    /// The last round has been fired.
    pub empty: bool,
}

/// When a rock would strike, as last judged.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Course {
    rock: u32,
    /// Tick of the hit; `None`: it passes.
    hit: Option<u64>,
}

/// Which swarms the current leg still expects.
#[derive(Clone, Debug, Default, PartialEq)]
struct Schedule {
    /// Legs flown before this one.
    leg: u64,
    /// The frequency `due` was made for; `None`: not made yet.
    planned: Option<Frequency>,
    /// Ticks at which swarms are due, in order.
    due: Vec<u64>,
}

/// What comes back after a practice.
#[derive(Clone, Debug)]
struct Before {
    hull: u32,
    ammunition: u32,
    automatic: bool,
    gunner: Option<Arc<dyn Gunner>>,
}

/// Hull, ammunition, guns and the swarm around the ship.
#[derive(Clone, Debug)]
pub struct Defence {
    /// Whose guns and hull these are.
    ship: ShipId,
    frequency: Frequency,
    automatic: bool,
    hull: u32,
    ammunition: u32,
    turrets: Vec<Turret>,
    field: Field,
    courses: Vec<Course>,
    /// The tick the state belongs to.
    tick: u64,
    /// Tick at which the swarm came.
    since: u64,
    /// The rest of the swarm, not in sight yet.
    stream: Option<swarm::Stream>,
    /// Rocks that would strike if the engine were switched off, or on; judged with the courses.
    evaded: usize,
    selected: Option<u32>,
    /// The fire key is held; input, not saved.
    fire: bool,
    schedule: Schedule,
    /// Practice alarms so far, for their seeds.
    practice: u64,
    /// The practice of the learning mode: the ship never explodes.
    drill: bool,
    gunner: Option<Arc<dyn Gunner>>,
    /// What the practice took the place of.
    before: Option<Before>,
    order: Option<fire::Order>,
    /// The acceleration a practice pretends, ecliptic axes.
    drill_thrust: Vec3,
    /// What the program did in the practice.
    record: drill::Record,
    /// How the practice that ended last went, until it is taken.
    report: Option<DrillReport>,
    repairing: bool,
    reloading: bool,
    /// Ticks of repair not yet turned into hull.
    repaired: u32,
    /// Repairing and loading stop here: what is paid for. Not saved.
    repair_to: u32,
    reload_to: u32,
}

impl Default for Defence {
    /// The Kestrel: whole, full, automatic, and no swarms.
    fn default() -> Self {
        Self::new(ShipId::Kestrel)
    }
}

impl Defence {
    /// Whole, full, automatic, and no swarms.
    pub fn new(ship: ShipId) -> Self {
        Self {
            ship,
            frequency: Frequency::Off,
            automatic: true,
            hull: HULL,
            ammunition: design(ship).ammunition,
            turrets: design(ship).mounts.iter().map(Turret::resting_on).collect(),
            field: Field::default(),
            courses: Vec::new(),
            tick: 0,
            since: 0,
            stream: None,
            evaded: 0,
            selected: None,
            fire: false,
            schedule: Schedule::default(),
            practice: 0,
            drill: false,
            gunner: None,
            before: None,
            order: None,
            drill_thrust: Vec3::ZERO,
            record: drill::Record::default(),
            report: None,
            repairing: false,
            reloading: false,
            repaired: 0,
            repair_to: HULL,
            reload_to: design(ship).ammunition,
        }
    }
}

impl Defence {
    /// A fresh ship at clock tick `tick`.
    pub(crate) fn at(ship: ShipId, tick: u64) -> Self {
        Self { tick, ..Self::new(ship) }
    }

    /// Hull left, 0 to [`HULL`] percent.
    pub fn hull(&self) -> u32 {
        self.hull
    }
    #[cfg(test)]
    pub(crate) fn set_hull(&mut self, hull: u32) {
        self.hull = hull;
    }
    /// Rounds left.
    pub fn ammunition(&self) -> u32 {
        self.ammunition
    }
    /// The guns fire by themselves.
    pub fn automatic(&self) -> bool {
        self.automatic
    }
    /// How often swarms come.
    pub fn frequency(&self) -> Frequency {
        self.frequency
    }
    /// The guns in the order of [`crate::fleet::Design::mounts`].
    pub fn turrets(&self) -> &[Turret] {
        &self.turrets
    }
    /// The rocks around, relative to the ship.
    pub fn rocks(&self) -> &[Rock] {
        &self.field.rocks
    }
    /// The rounds in flight, relative to the ship.
    pub fn rounds(&self) -> &[Round] {
        &self.field.rounds
    }
    /// The rock the player has chosen.
    pub fn selected(&self) -> Option<u32> {
        self.selected
    }
    /// A swarm is around the ship.
    pub fn running(&self) -> bool {
        !self.field.rocks.is_empty() || self.stream.as_ref().is_some_and(|s| !s.waves.is_empty())
    }
    /// The practice of the learning mode is on.
    pub fn drilling(&self) -> bool {
        self.drill
    }
    /// The practice that ended since the last call, once.
    pub(crate) fn take_report(&mut self) -> Option<DrillReport> {
        self.report.take()
    }
    /// Something is still flying and has to be advanced tick by tick.
    pub(crate) fn active(&self) -> bool {
        self.running() || !self.field.rounds.is_empty()
    }

    /// Time in s until a rock strikes, if it is on its way here.
    pub fn time_to_hit(&self, rock: u32) -> Option<f64> {
        let hit = self.courses.iter().find(|c| c.rock == rock)?.hit?;
        Some(hit.saturating_sub(self.tick) as f64 * TICK)
    }

    /// Rocks on their way to the ship as it flies now, and as it would fly with the engine
    /// switched off (or on, if it is off).
    pub fn threats(&self) -> (usize, usize) {
        (self.courses.iter().filter(|c| c.hit.is_some()).count(), self.evaded)
    }

    /// The rocks in the order of urgency: those on their way here by the time left, then the
    /// others by distance.
    pub fn by_urgency(&self) -> Vec<u32> {
        let mut rocks: Vec<(bool, f64, u32)> = self
            .field
            .rocks
            .iter()
            .map(|r| match self.time_to_hit(r.id) {
                Some(t) => (false, t, r.id),
                None => (true, r.pos.length(), r.id),
            })
            .collect();
        rocks.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)).then(a.2.cmp(&b.2)));
        rocks.into_iter().map(|r| r.2).collect()
    }

    /// Switches the automatic defence on or off.
    pub fn set_automatic(&mut self, on: bool) {
        self.automatic = on;
    }

    /// Chooses the next rock in the order of urgency, or the one before.
    pub fn select_next(&mut self, back: bool) {
        let order = self.by_urgency();
        let at = order.iter().position(|&id| Some(id) == self.selected);
        let count = order.len();
        self.selected = (count > 0).then(|| {
            let next = match at {
                Some(at) => (at + if back { count - 1 } else { 1 }) % count,
                None if back => count - 1,
                None => 0,
            };
            order[next]
        });
    }

    /// Chooses the rock with this id, if it is there.
    pub fn select(&mut self, rock: u32) {
        if self.field.rocks.iter().any(|r| r.id == rock) {
            self.selected = Some(rock);
        }
    }

    pub(crate) fn set_selected(&mut self, rock: Option<u32>) {
        self.selected = rock;
    }

    pub(crate) fn set_tick(&mut self, tick: u64) {
        self.tick = tick;
    }

    /// The hull takes `percent` of damage from something other than a swarm.
    pub(crate) fn scrape(&mut self, percent: u32) {
        self.hull = self.hull.saturating_sub(percent);
    }

    /// The fire key is held or let go.
    pub fn set_fire(&mut self, held: bool) {
        self.fire = held;
    }

    /// Puts a program behind the guns, or takes it away. The same one again changes nothing.
    pub fn set_gunner(&mut self, gunner: Option<Arc<dyn Gunner>>) {
        let address = |g: &Option<Arc<dyn Gunner>>| g.as_ref().map(|g| Arc::as_ptr(g).cast::<()>());
        if address(&self.gunner) == address(&gunner) {
            return;
        }
        // A first program keeps what a save says the program before the load had ordered.
        if self.gunner.is_some() || gunner.is_none() {
            self.order = None;
        }
        self.gunner = gunner;
    }

    /// The hull and the magazine of a practice, with `gunner` at the guns.
    pub(crate) fn start_drill(&mut self, number: u64, gunner: Option<Arc<dyn Gunner>>) {
        // A practice begun anew keeps what was there before the first.
        self.end_drill();
        self.before = Some(Before {
            hull: self.hull,
            ammunition: self.ammunition,
            automatic: self.automatic,
            gunner: self.gunner.clone(),
        });
        self.clear();
        (self.drill, self.hull, self.ammunition) = (true, HULL, DRILL_AMMUNITION);
        (self.automatic, self.fire) = (true, false);
        (self.gunner, self.order) = (gunner, None);
        self.practice = number;
        self.report = None;
        self.record = Default::default();
    }

    /// Takes back what the practice replaced; nothing outside of one.
    pub(crate) fn end_drill(&mut self) {
        let Some(before) = self.before.take() else { return };
        self.clear();
        self.drill = false;
        (self.hull, self.ammunition) = (before.hull, before.ammunition);
        self.automatic = before.automatic;
        (self.gunner, self.order) = (before.gunner, None);
    }

    /// What has happened since the last call: sparks, breaking rocks, hits.
    pub fn take_events(&mut self) -> Vec<Event> {
        self.field.take_events()
    }

    /// A swarm appears at tick `tick`, from `seed`. `thrust` and `attitude` are those of the
    /// ship now.
    pub fn start_swarm(&mut self, seed: u64, tick: u64, thrust: Vec3, attitude: Quat) {
        self.field = Field::new(seed);
        self.field.ship = self.ship;
        self.courses.clear();
        (self.selected, self.order) = (None, None);
        (self.tick, self.since) = (tick, tick);
        if self.drill {
            self.stream = None;
            swarm::spawn_drill(&mut self.field, thrust);
        } else {
            let mut stream = swarm::Stream::new(seed, tick);
            stream.advance(&mut self.field, tick, thrust, attitude);
            self.stream = Some(stream);
        }
        self.judge(thrust, attitude, true);
    }

    /// Rocks and rounds are gone, the guns go to rest.
    pub(crate) fn clear(&mut self) {
        self.field.rocks.clear();
        self.field.rounds.clear();
        self.stream = None;
        self.courses.clear();
        (self.selected, self.order) = (None, None);
        for turret in &mut self.turrets {
            (turret.wanted, turret.target, turret.flash) = (None, None, false);
        }
    }

    /// Judges the courses: all of them, or only those of new rocks.
    fn judge(&mut self, thrust: Vec3, attitude: Quat, all: bool) {
        if all {
            self.courses.clear();
        }
        for rock in &self.field.rocks {
            if self.courses.iter().any(|c| c.rock == rock.id) {
                continue;
            }
            let hit = fire::time_to_hit(self.ship.spec().hull, rock, thrust, attitude)
                .map(|t| self.tick + (t / TICK).ceil() as u64);
            self.courses.push(Course { rock: rock.id, hit });
        }
        if all {
            let other = swarm::switched(thrust, attitude);
            let hull = self.ship.spec().hull;
            let strikes = |r: &&Rock| fire::time_to_hit(hull, r, other, attitude).is_some();
            self.evaded = self.field.rocks.iter().filter(strikes).count();
        }
    }

    /// One tick: the guns decide, turn and fire, then everything moves.
    pub fn tick(&mut self, env: Env) -> Outcome {
        let mut out = Outcome::default();
        let running = self.running();
        if let Some(stream) = &mut self.stream {
            stream.advance(&mut self.field, self.tick, env.thrust, env.from);
        }
        self.judge(env.thrust, env.from, self.tick.is_multiple_of(COURSE_TICKS));
        self.shoot(env, &mut out);
        let strikes = self.field.step(env.thrust, env.from, env.to);
        self.tick += 1;
        for strike in strikes {
            let lost = (f64::from(damage(strike.size)) / design(self.ship).toughness).round();
            self.hull = self.hull.saturating_sub(lost as u32);
            if out.strike.is_none_or(|s| s.size < strike.size) {
                out.strike = Some(strike);
            }
        }
        // Forget what will not come back.
        let old = self.tick - self.since >= SWARM_LIMIT;
        let courses = &self.courses;
        self.field.rocks.retain(|r| {
            let coming = courses.iter().any(|c| c.rock == r.id && c.hit.is_some());
            !old && (coming || r.pos.dot(r.vel) < 0.0 || r.pos.length() < GONE)
        });
        if self.selected.is_some_and(|id| !self.field.rocks.iter().any(|r| r.id == id)) {
            self.selected = None;
        }
        out.over = running && !self.running();
        out
    }

    /// The tasks of the guns for the coming tick.
    fn tasks(&mut self, env: Env) -> Vec<Option<fire::Task>> {
        let attitude = env.from;
        let mounts = self.mounts();
        if !self.running() {
            return vec![None; mounts.len()];
        }
        // A program takes the place of the automatic defence.
        if let Some(gunner) = self.gunner.clone().filter(|_| self.automatic && !self.fire) {
            if self.tick.is_multiple_of(fire::GUNNER_TICKS) {
                self.order = self.ask(&*gunner, env);
            }
            return match &self.order {
                Some(order) => {
                    let rock = self.field.rocks.iter().find(|r| r.id == order.rock);
                    fire::ordered(rock.map(|r| (r.pos, r.vel)), order, self.tick, mounts, attitude)
                }
                None => vec![None; mounts.len()],
            };
        }
        if self.automatic && !self.fire {
            let urgent: Vec<u32> = self
                .by_urgency()
                .into_iter()
                .filter(|&id| self.time_to_hit(id).is_some())
                .collect();
            return fire::assign(&self.field, &urgent, &self.turrets, mounts, attitude);
        }
        // By hand: the chosen rock; with the key held and none chosen, the most urgent one.
        let target =
            self.selected.or_else(|| self.by_urgency().first().copied().filter(|_| self.fire));
        match target {
            Some(id) => match self.field.rocks.iter().find(|r| r.id == id) {
                Some(r) => fire::all_on((id, r.pos, r.vel), mounts, attitude, self.fire),
                None => vec![None; mounts.len()],
            },
            None => vec![None; mounts.len()],
        }
    }

    /// The places of the guns.
    fn mounts(&self) -> &'static [Mount] {
        design(self.ship).mounts
    }

    /// Asks the program of the player.
    fn ask(&mut self, gunner: &dyn Gunner, env: Env) -> Option<fire::Order> {
        let views: Vec<RockView> = self
            .field
            .rocks
            .iter()
            .map(|r| {
                let (miss, time) = fire::closest(r.pos, r.vel, env.thrust);
                RockView {
                    id: r.id,
                    position: r.pos,
                    velocity: r.vel,
                    radius: r.size.radius(),
                    time_to_hit: self.time_to_hit(r.id),
                    miss,
                    time,
                }
            })
            .collect();
        self.order_of(gunner, &views, env.from)
    }

    fn order_of(
        &mut self,
        gunner: &dyn Gunner,
        views: &[RockView],
        attitude: Quat,
    ) -> Option<fire::Order> {
        let chosen = gunner.choose(views);
        self.record.choice(views, chosen);
        let view = views.get(chosen?)?;
        let point = gunner.aim(view)?;
        let finite = [point.x, point.y, point.z].iter().all(|x| x.is_finite());
        if !finite {
            return None;
        }
        self.record.aim(view, point);
        let permit = self
            .mounts()
            .iter()
            .zip(&self.turrets)
            .map(|(mount, turret)| {
                let wanted = attitude.inverse().rotate(point) - mount.pivot();
                let error = sim::attitude::angle_between(turret.direction(mount), wanted);
                gunner.fire(view, error)
            })
            .collect();
        Some(fire::Order { rock: view.id, point, tick: self.tick, permit })
    }

    /// Turns the guns and fires the rounds due in this tick.
    fn shoot(&mut self, env: Env, out: &mut Outcome) {
        let tasks = self.tasks(env);
        let mut rng = self.field.rng;
        for round in self.fire_guns(tasks, env.from, &mut rng, &mut out.empty) {
            self.field.fire(round);
        }
        self.field.rng = rng;
    }

    /// Turns the guns towards their tasks and returns the rounds that leave them, relative to the
    /// ship.
    fn fire_guns(
        &mut self,
        tasks: Vec<Option<fire::Task>>,
        attitude: Quat,
        rng: &mut Rng,
        empty: &mut bool,
    ) -> Vec<Round> {
        let mut rounds = Vec::new();
        for (gun, task) in tasks.into_iter().enumerate() {
            let mount = &self.mounts()[gun];
            let turret = &mut self.turrets[gun];
            turret.target = task.map(|t| t.rock);
            turret.wanted = task.map(|t| mount.angles(t.direction));
            let firing = task.is_some_and(|t| t.fire) && self.ammunition > 0;
            let there = turret.turn(firing);
            turret.flash = false;
            // Not through the ship, also while the gun is still on its way.
            if !(firing && there && mount.reaches(turret.direction(mount))) {
                turret.load = 0.5;
                continue;
            }
            turret.load += fire::ROUNDS_PER_SECOND * TICK;
            if turret.load < 1.0 {
                continue;
            }
            turret.load -= 1.0;
            turret.flash = true;
            let aim = attitude.rotate(turret.direction(mount));
            // Two numbers from a normal distribution (Box and Muller).
            let size = (-2.0 * (1.0 - rng.unit()).ln()).sqrt() * fire::SPREAD;
            let (s, c) = (std::f64::consts::TAU * rng.unit()).sin_cos();
            let side = aim.cross(if aim.z.abs() < 0.9 { Vec3::Z } else { sim::attitude::NOSE });
            let side = side.normalize();
            let scattered = (aim + side * (size * c) + aim.cross(side) * (size * s)).normalize();
            rounds.push(Round {
                pos: attitude.rotate(mount.pivot()) + aim * mount.muzzle(),
                vel: scattered * fire::MUZZLE_SPEED,
                age: 0,
                target: turret.target.unwrap_or(0),
                gun: gun as u8,
            });
            self.ammunition -= 1;
            *empty |= self.ammunition == 0;
        }
        rounds
    }

    /// One tick of the guns on the rocks of a field: the chosen one, or the nearest while the
    /// fire key is held; a program of the player takes them instead while the automatic defence
    /// is on. Returns the rounds fired, relative to the ship.
    pub(crate) fn field_tick(
        &mut self,
        targets: &[Target],
        attitude: Quat,
        tick: u64,
        rng: &mut Rng,
    ) -> Vec<Round> {
        self.tick = tick;
        if self.selected.is_some_and(|id| !targets.iter().any(|t| t.id == id)) {
            self.selected = None;
        }
        let mounts = self.mounts();
        let tasks = if targets.is_empty() {
            vec![None; mounts.len()]
        } else if let Some(gunner) = self.gunner.clone().filter(|_| self.automatic && !self.fire) {
            if self.tick.is_multiple_of(fire::GUNNER_TICKS) {
                let views: Vec<RockView> = targets
                    .iter()
                    .map(|t| {
                        let (miss, time) = fire::closest(t.pos, t.vel, Vec3::ZERO);
                        RockView {
                            id: t.id,
                            position: t.pos,
                            velocity: t.vel,
                            radius: t.radius,
                            time_to_hit: None,
                            miss,
                            time,
                        }
                    })
                    .collect();
                self.order = self.order_of(&*gunner, &views, attitude);
            }
            match &self.order {
                Some(order) => {
                    let rock = targets.iter().find(|t| t.id == order.rock);
                    let rock = rock.map(|t| (t.pos, t.vel));
                    fire::ordered(rock, order, self.tick, mounts, attitude)
                }
                None => vec![None; mounts.len()],
            }
        } else {
            let nearest = || {
                targets
                    .iter()
                    .min_by(|a, b| {
                        (a.pos.length() - a.radius).total_cmp(&(b.pos.length() - b.radius))
                    })
                    .map(|t| t.id)
            };
            let chosen = self.selected.or_else(|| nearest().filter(|_| self.fire));
            match targets.iter().find(|t| Some(t.id) == chosen) {
                Some(t) => fire::all_on((t.id, t.pos, t.vel), mounts, attitude, self.fire),
                None => vec![None; mounts.len()],
            }
        };
        let mut empty = false;
        self.fire_guns(tasks, attitude, rng, &mut empty)
    }

    /// The tick the state belongs to.
    pub(crate) fn tick_now(&self) -> u64 {
        self.tick
    }

    /// Time passes without anything in flight: the guns go to rest and the station works.
    /// `served`: the clamps hold the ship.
    pub(crate) fn idle(&mut self, tick: u64, served: bool) {
        let ticks = tick.saturating_sub(self.tick);
        self.tick = self.tick.max(tick);
        // Three seconds are enough to reach any pose.
        for turret in &mut self.turrets {
            turret.flash = false;
            for _ in 0..ticks.min(3 * 64) {
                if turret.resting() {
                    break;
                }
                turret.turn(false);
            }
        }
        self.serve(ticks, served);
    }

    fn serve(&mut self, ticks: u64, served: bool) {
        if !served {
            (self.repairing, self.reloading, self.repaired) = (false, false, 0);
            return;
        }
        if self.repairing {
            let done = u64::from(self.repaired) + ticks;
            let percent = (done / u64::from(REPAIR_TICKS)).min(u64::from(HULL)) as u32;
            let most = self.repair_to.max(self.hull);
            self.hull = (self.hull + percent).min(most);
            self.repaired = (done % u64::from(REPAIR_TICKS)) as u32;
            if self.hull == most {
                (self.repairing, self.repaired) = (false, 0);
            }
        }
        if self.reloading {
            let full = self.reload_to.max(self.ammunition);
            let rounds = ticks.saturating_mul(RELOAD_PER_TICK).min(u64::from(full)) as u32;
            self.ammunition = (self.ammunition + rounds).min(full);
            self.reloading = self.ammunition < full;
        }
    }

    /// How far repairing and loading go: whole and full unless less is paid for.
    pub(crate) fn set_limits(&mut self, hull: u32, rounds: u32) {
        (self.repair_to, self.reload_to) = (hull, rounds);
    }

    /// The station is repairing the hull.
    pub fn repairing(&self) -> bool {
        self.repairing
    }
    /// The station is loading rounds.
    pub fn reloading(&self) -> bool {
        self.reloading
    }
    pub(crate) fn set_repairing(&mut self, on: bool) {
        (self.repairing, self.repaired) = (on && self.hull < HULL, 0);
    }
    pub(crate) fn set_reloading(&mut self, on: bool) {
        self.reloading = on && self.ammunition < design(self.ship).ammunition;
    }

    /// The ship takes the next leg: its own swarms.
    pub(crate) fn new_leg(&mut self) {
        self.schedule = Schedule { leg: self.schedule.leg + 1, ..Schedule::default() };
    }

    /// Takes over what the player has chosen from the journey before.
    pub(crate) fn keep_choices(&mut self, before: &Defence) {
        let choices = before.before.as_ref();
        self.frequency = before.frequency;
        self.automatic = choices.map_or(before.automatic, |b| b.automatic);
        self.gunner = choices.map_or_else(|| before.gunner.clone(), |b| b.gunner.clone());
    }
}
