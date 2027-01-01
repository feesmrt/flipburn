//! The next leg of the journey, flown on from here and now: what it would take ([`NextLeg`]), why
//! it is refused ([`Refusal`]), the departure from a port and the guard against starting over by
//! accident. One ship, one clock and one tank stay for as many legs as the player likes.
//!
//! [`Voyage::depart`] first plans in a thread of its own while the clock stands, as a replanning
//! does, and changes nothing if the leg is refused. Docked, a trial plan from the port comes first,
//! then the ship moves straight out ([`sim::Vessel::depart`]) and the leg is planned from where it
//! comes to rest. That moment is a control step of the ship, so the flight does not depend on frame
//! rate or time warp.

use crate::{
    DESTINATIONS, Destination, Flight, FlightConfig, Voyage, around,
    autopilot::StartError,
    closest,
    control::thrust_steps,
    docking,
    fleet::design,
    flight::parking_radius,
    hud, orbit,
    scene::reference_body,
    station::{BESIDE, Site},
    voyage::{CONFIRM_TIME, EMERGENCY_G, FRESH_HINT, MANUAL_WARP, RESTART_HINT, anchor_of},
};
use lang::t;
use serde_json::Value;
use sim::{
    Body, G0, ShipId, State, Station, Vec3, Vessel,
    autopilot::{
        FALLBACK_MARGINS, PLAN_MARGIN, Plan, REPLAN_FLIP_TIME, Target, estimate, replan_moving_at,
        replan_moving_near,
    },
    docking::DEPART_DELTA_V,
    impact::find_impact,
    time::from_date,
    vessel::coast_path,
};
use std::{
    f64::consts::TAU,
    sync::{
        Arc, Mutex, PoisonError,
        atomic::{AtomicBool, AtomicUsize, Ordering},
        mpsc::{Receiver, TryRecvError, channel},
    },
    thread,
};

/// A leg needs its Δv times this: the reserve that stays in the tank.
pub const RESERVE: f64 = 1.02;
/// The estimate may be short of the solved plan by this share; the suggestion of a thrust step
/// leaves that room.
pub const ESTIMATE_ERROR: f64 = 0.03;
/// Within this speed relative to a station in m/s, and in docking range, the ship is there.
const THERE_SPEED: f64 = 1.0;
/// On an orbit whose lowest and highest point are within this share of the parking orbit's radius,
/// the ship is at the planet.
pub const THERE_ORBIT: f64 = 0.05;
/// Shares of the thrust tried first. A slightly gentler one arrives hours later, when a station
/// has moved on round its planet and may be reached without passing through it.
const NEAR_MARGINS: [f64; 7] = [PLAN_MARGIN, 0.94, 0.93, 0.92, 0.91, 0.8, 0.6];
/// With a body in the way, the start is tried at this many places round its orbit.
const WAITS: u32 = 8;
/// Step attempts for the coast before a plan starts.
const ATTEMPTS: u64 = 100_000;
/// Of the plans whose way is blocked, so many are tried to lead round the body.
const ROUNDS: usize = 2;
/// A leg around one planet keeps at least this many of its radii from its centre, the limit below
/// which a flight carries a warning.
const SKIM: f64 = 1.05;
/// [`coast_hit`] looks at this many seconds of the coast at a time.
const COAST_PIECE: f64 = 600.0;
/// [`doomed`] looks this far ahead, in s; later the thrust can always have made the difference.
const DOOM_HORIZON: f64 = 3600.0;
/// The length of its steps in s.
const DOOM_STEP: f64 = 10.0;
/// The preview of the next leg is computed again after this many seconds of real time.
const PREVIEW_PERIOD: f64 = 0.25;
/// The line about the fresh journey stays this long after its date has changed, in s.
const DATE_TIME: f64 = 5.0;

/// Why a leg is not flown. Nothing changes then.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Refusal {
    /// Too little propellant; the highest thrust step in g that suffices, `None`: no step does.
    Fuel(Option<f64>),
    /// Not even a full tank is enough for the destination, at any thrust.
    Range(ShipId),
    /// Every way found leads through this body.
    Through(Body),
    /// Arrival after the end of the orbit data.
    ArrivalDate,
    /// The ship is at the destination already.
    Here(Destination),
    /// A fresh journey starts at the Earth, so that cannot be its destination.
    FromEarth,
    /// The autopilot found no trajectory.
    NoWay,
    /// The planning thread ended without a result.
    Aborted,
    /// Too far with what is in the hold.
    Laden,
}

/// "durch die Erde": the German accusative of a body.
fn through(body: Body) -> String {
    let name = hud::body_name(body);
    let article = match body {
        Body::Sun | Body::Venus | Body::Earth => "die",
        _ if body.is_small() => return format!("durch {name}"),
        _ => "den",
    };
    format!("durch {article} {name}")
}

impl Refusal {
    /// The message in the current language.
    pub fn text(self) -> String {
        match self {
            Self::Fuel(Some(g)) => {
                let g = hud::grouped(g, 2);
                t!(
                    format!("Treibstoff reicht nicht: höchstens {g} g (Umschalt+C)"),
                    format!("Not enough propellant: at most {g} g (Shift+C)")
                )
            }
            Self::Fuel(None) => {
                t!("Treibstoff reicht nicht: erst auftanken", "Not enough propellant: refuel first")
                    .into()
            }
            Self::Range(ship) => {
                let name = design(ship).name.get();
                t!(
                    format!("Zu weit für die {name}: anderes Ziel wählen"),
                    format!("Out of range for the {name}: choose another destination")
                )
            }
            Self::Through(body) => t!(
                format!("Der Weg führt {}", through(body)),
                format!(
                    "The way leads through {}{}",
                    if matches!(body, Body::Sun | Body::Moon) { "the " } else { "" },
                    hud::body_name(body)
                )
            ),
            Self::ArrivalDate => {
                t!("Ankunft außerhalb 1800 bis 2050", "Arrival outside 1800 to 2050").into()
            }
            Self::Here(destination) => {
                let name = destination.name();
                t!(format!("Schon da: {name}"), format!("Already there: {name}"))
            }
            Self::FromEarth => t!(
                "Die Reise beginnt an der Erde: anderes Ziel wählen",
                "The journey starts at Earth: choose another destination"
            )
            .into(),
            Self::NoWay => t!("keine Flugbahn gefunden", "no trajectory found").into(),
            Self::Aborted => t!("Planung abgebrochen", "Planning aborted").into(),
            Self::Laden => t!(
                "Mit dieser Fracht zu weit: erst verkaufen",
                "Too far with this cargo: sell some first"
            )
            .into(),
        }
    }
}

/// How the next leg looks from here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outlook {
    /// The own autopilot would fly it: nothing is known about time and propellant.
    Own,
    /// The propellant suffices.
    Ready,
    /// It does not.
    Short,
    /// The ship is there already.
    Here,
    /// There is no estimate.
    Unknown,
}

/// What [`Voyage::depart`] would fly: an estimate, see [`sim::autopilot::estimate`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NextLeg {
    /// Where to.
    pub destination: Destination,
    /// Thrust in g.
    pub g: f64,
    /// Flight time from now in s.
    pub seconds: f64,
    /// Propellant needed in kg.
    pub propellant: f64,
    /// Whether it can be flown.
    pub outlook: Outlook,
}

/// Where a leg stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LegStage {
    /// Docked: a trial plan is being computed.
    Check,
    /// Moving out from the port.
    Departing,
    /// The plan is being computed; time stands still.
    Planning,
}

/// The stages as saved.
pub(crate) const STAGES: [LegStage; 3] = [LegStage::Check, LegStage::Departing, LegStage::Planning];

/// A leg that has been asked for and does not fly yet.
pub(crate) struct Leg {
    /// Destination and thrust; the date is that of the request.
    pub(crate) config: FlightConfig,
    pub(crate) stage: LegStage,
    /// The own autopilot flies it: nothing is planned.
    pub(crate) own: bool,
    /// The planning thread; none while departing.
    job: Option<Receiver<Result<Flight, Refusal>>>,
}

/// A state to return to after a crash.
pub(crate) struct Checkpoint {
    /// Docked there; otherwise the state was loaded.
    pub(crate) dock: bool,
    /// Tick of the capture of the clamps, so that each dock is kept once.
    pub(crate) since: Option<u64>,
    pub(crate) save: Value,
}

/// Everything a voyage keeps for the legs.
#[derive(Default)]
pub(crate) struct Legs {
    pub(crate) pending: Option<Leg>,
    pub(crate) refusal: Option<Refusal>,
    /// A leg has been flown or the ship has docked: starting over asks first.
    pub(crate) flown: bool,
    pub(crate) checkpoint: Option<Checkpoint>,
    /// What has been pressed once and the real time left to press it again, in s.
    pub(crate) confirm: Option<f64>,
    /// The estimate shown and its age in s of real time.
    pub(crate) preview: Mutex<Option<(NextLeg, f64)>>,
    /// The date of the fresh journey as last seen, and how long its line is still shown.
    pub(crate) date: f64,
    pub(crate) date_left: f64,
}

/// What a plan is computed from.
#[derive(Clone)]
struct Problem {
    vessel: Vessel,
    /// The station flown to.
    station: Option<Station>,
    destination: Destination,
    /// Radius of the parking orbit, if a planet is flown to.
    radius: f64,
    /// Δv needed before the leg, m/s.
    extra: f64,
}

/// What the autopilot aims for.
#[derive(Clone, Copy)]
struct Goal {
    /// The station flown to; otherwise the parking orbit.
    station: Option<Station>,
    body: Body,
    /// Radius of the parking orbit in m.
    radius: f64,
}

/// The places the autopilot may aim for from `now`: beside the station, or on the parking orbit
/// sideways to the way there, on either side.
fn goals(now: State, goal: Goal) -> Vec<Box<dyn Fn(f64) -> Target>> {
    let Goal { station, body, radius } = goal;
    if let Some(station) = station {
        return vec![Box::new(move |t| station.alongside(t, -BESIDE))];
    }
    let way = body.position(now.t) - now.pos;
    let mut side = way.cross(Vec3::Z);
    if side.length() < 1.0 {
        side = Vec3::new(1.0, 0.0, 0.0);
    }
    [side, -side]
        .map(|side| {
            let target = Target::circular_orbit(body, radius, side, Vec3::Z);
            Box::new(move |_| target) as Box<dyn Fn(f64) -> Target>
        })
        .into()
}

/// The body the ship hits when it coasts for `wait` s from `now`. The coast is looked at in
/// pieces and ends with the first hit, well before the middle of the body.
fn coast_hit(mut now: State, wait: f64) -> Option<Body> {
    let end = now.t + wait;
    while now.t < end {
        let states = coast_path(now, end.min(now.t + COAST_PIECE), ATTEMPTS)?;
        if let Some(hit) = find_impact(&states, |_| Vec3::ZERO) {
            return hit.obstacle.body();
        }
        now = *states.last()?;
    }
    None
}

/// The body the ship falls into whatever it does with `accel` m/s²: its coast goes deeper below
/// the surface than that thrust can have carried it aside by then. Every plan would be rejected
/// for hitting it, but the thorough search takes up to a minute to work that out.
///
/// With thrust the ship is at most `d` from where it would have coasted, `d'' = accel + k²·d`,
/// `k²` being the steepest change of gravity on the way there, that at the coasting ship's
/// distance.
fn doomed(start: State, accel: f64) -> Option<Body> {
    let body = reference_body(start.pos, start.t);
    let (mut s, mut aside, mut speed, mut inside) = (start, 0.0, 0.0, false);
    while s.t < start.t + DOOM_HORIZON {
        s = *coast_path(s, s.t + DOOM_STEP, ATTEMPTS)?.last()?;
        // Gravity is held constant below half the radius.
        let r = (s.pos - body.position(s.t)).length().max(0.5 * body.radius());
        speed += (accel + 2.0 * body.mu() / r.powi(3) * aside) * DOOM_STEP;
        aside += speed * DOOM_STEP;
        let depth = body.radius() - (s.pos - body.position(s.t)).length();
        if depth > aside {
            return Some(body);
        }
        // Grazed and out again.
        if inside && depth < 0.0 {
            break;
        }
        inside |= depth > 0.0;
    }
    None
}

/// One attempt of the search for a plan.
#[derive(Clone, Copy)]
struct Trial {
    /// Which of the [`goals`].
    side: usize,
    /// Share of the thrust.
    margin: f64,
    /// The quick search of [`replan_moving_near`], otherwise the thorough one.
    quick: bool,
}

/// What a trial finds.
type Found = Option<(Plan, Target)>;

/// What all trials of a search start from.
#[derive(Clone)]
struct Search {
    vessel: Vessel,
    goal: Goal,
    wait: f64,
    /// Leave out the thorough searches, whose failures take seconds.
    brief: bool,
}

impl Search {
    /// The quick search on every side, then the thorough one of a replanning, unless brief.
    fn trials(&self) -> Vec<Trial> {
        let sides = goals(self.vessel.state(), self.goal).len();
        let near = (0..sides)
            .flat_map(|side| NEAR_MARGINS.map(|m| Trial { side, margin: m, quick: true }));
        let full = (0..sides)
            .flat_map(|side| FALLBACK_MARGINS.map(|m| Trial { side, margin: m, quick: false }));
        near.chain(full.take(if self.brief { 0 } else { usize::MAX })).collect()
    }

    fn run(&self, Trial { side, margin, quick }: Trial) -> Found {
        let goal = goals(self.vessel.state(), self.goal).swap_remove(side);
        let replan = if quick { replan_moving_near } else { replan_moving_at };
        replan(&self.vessel, goal, margin, self.wait).ok()
    }
}

/// The results of the trials in their order. The first, which mostly succeeds, runs right here; if
/// it is not enough, the others run side by side, since a thorough search that fails takes seconds.
/// Each result depends on its trial alone, so what is found is the same as one after another.
fn search(vessel: &Vessel, goal: Goal, wait: f64, brief: bool) -> impl Iterator<Item = Found> {
    let search = Search { vessel: vessel.clone(), goal, wait, brief };
    let mut trials = search.trials();
    let rest = trials.split_off(1.min(trials.len()));
    let first = search.clone();
    let now = trials.into_iter().map(move |t| first.run(t));
    now.chain(std::iter::once_with(move || InOrder::spawn(search, rest)).flatten())
}

/// Results of trials that run in threads of their own, handed out in the order of the trials.
struct InOrder {
    results: Receiver<(usize, Found)>,
    /// Those that came in before their turn.
    early: Vec<Option<Found>>,
    next: usize,
    /// Set when nobody waits any more: no further trial is begun.
    done: Arc<AtomicBool>,
}

impl InOrder {
    fn spawn(search: Search, trials: Vec<Trial>) -> Self {
        let (sender, results) = channel();
        let done = Arc::new(AtomicBool::new(false));
        let early = vec![None; trials.len()];
        let trials = Arc::new(trials);
        let taken = Arc::new(AtomicUsize::new(0));
        // Two cores stay free for the game, which draws on while the clock stands.
        let cores = thread::available_parallelism().map_or(1, usize::from);
        for _ in 0..cores.saturating_sub(2).clamp(1, trials.len().max(1)) {
            let (search, trials, taken) = (search.clone(), trials.clone(), taken.clone());
            let (sender, done) = (sender.clone(), done.clone());
            thread::spawn(move || {
                while !done.load(Ordering::Relaxed) {
                    let i = taken.fetch_add(1, Ordering::Relaxed);
                    let Some(&trial) = trials.get(i) else { break };
                    // A send error means that the answer has been found.
                    if sender.send((i, search.run(trial))).is_err() {
                        break;
                    }
                }
            });
        }
        Self { results, early, next: 0, done }
    }
}

impl Iterator for InOrder {
    type Item = Found;

    fn next(&mut self) -> Option<Found> {
        let i = self.next;
        if i >= self.early.len() {
            return None;
        }
        while self.early[i].is_none() {
            // A trial panicked; the caller reports the planning as aborted.
            let (k, found) = self.results.recv().expect("a trial of the search was lost");
            self.early[k] = Some(found);
        }
        self.next += 1;
        self.early[i].take()
    }
}

impl Drop for InOrder {
    fn drop(&mut self) {
        self.done.store(true, Ordering::Relaxed);
    }
}

/// Flight time in s and Δv in m/s from `now` with the thrust `g`, estimated.
fn estimated(now: State, goal: Goal, g: f64) -> (f64, f64) {
    let Some(goal) = goals(now, goal).into_iter().next() else {
        return (f64::INFINITY, f64::INFINITY);
    };
    let accel = PLAN_MARGIN * g * G0;
    estimate(now, |t| goal(t).state(t), accel, REPLAN_FLIP_TIME)
}

/// Whether a tank with `available` m/s of Δv holds `needed` m/s with the reserve.
fn holds(available: f64, needed: f64) -> bool {
    needed * RESERVE <= available
}

impl Problem {
    fn goal(&self) -> Goal {
        Goal { station: self.station, body: self.destination.body(), radius: self.radius }
    }

    /// Flight time in s and Δv in m/s with the thrust `g`, estimated.
    fn estimate(&self, g: f64) -> (f64, f64) {
        estimated(self.vessel.state(), self.goal(), g)
    }

    /// Whether the tank holds `delta_v` m/s with the reserve.
    fn holds(&self, delta_v: f64) -> bool {
        holds(self.vessel.ship().delta_v(), delta_v + self.extra)
    }

    /// The flight with the thrust `g`: the first plan, gentler ones after it, whose way is free.
    /// `Fuel(None)` stands for too little propellant.
    ///
    /// If the body the ship orbits is in the way, it waits on its orbit until it has come round.
    /// Also if nothing is found at all from here: from another place of the orbit the quick
    /// search often succeeds.
    ///
    /// A path that only just clears a planet or asteroid, closer than 1.05 radii, counts as
    /// blocked: other plans and places of the orbit are tried, then a path that leans round
    /// ([`around`]). Only if nothing keeps clear, the first such path is flown after all.
    fn solve(&self, g: f64) -> Result<Flight, Refusal> {
        let mut grazing = None;
        let straight = self.solve_straight(g, &mut grazing);
        let result = match straight {
            Err(Refusal::Through(body)) if body != Body::Sun => {
                self.solve_round(g).unwrap_or(Err(Refusal::Through(body)))
            }
            result => result,
        };
        match (result, grazing) {
            (Err(_), Some(flight)) => Ok(flight),
            (result, _) => result,
        }
    }

    /// The quick search again, its plans made to lean round what is in their way; `None` if that
    /// helps none of them.
    fn solve_round(&self, g: f64) -> Option<Result<Flight, Refusal>> {
        let mut vessel = self.vessel.clone();
        vessel.set_max_accel(g * G0);
        let now = vessel.state();
        if coast_hit(now, 0.0).or_else(|| doomed(now, g * G0)).is_some() {
            return None;
        }
        let station = self.station;
        for (plan, target) in search(&vessel, self.goal(), 0.0, true).flatten().take(ROUNDS) {
            let config = FlightConfig { date: plan.start.t, g, destination: self.destination };
            let Ok(flight) = Flight::from_plan(config, plan) else { continue };
            let round = around::go_around(&flight.aimed(target), |t| match station {
                Some(station) => station.alongside(t, -BESIDE).state(t),
                None => target.state(t),
            });
            let Some(round) = round else { continue };
            // Until the plan starts the ship coasts.
            let coast = coast_path(now, plan.start.t, ATTEMPTS).unwrap_or_default();
            if find_impact(&coast, |_| Vec3::ZERO).is_some() {
                continue;
            }
            return Some(if self.holds(round.plan.delta_v()) {
                Ok(round)
            } else {
                Err(Refusal::Fuel(None))
            });
        }
        None
    }

    /// [`Problem::solve`] with paths that do not lean.
    /// The first path found that only just clears a body is kept in `grazing`.
    fn solve_straight(&self, g: f64, grazing: &mut Option<Flight>) -> Result<Flight, Refusal> {
        let now = self.vessel.state();
        let home = reference_body(now.pos, now.t);
        let period = TAU * ((now.pos - home.position(now.t)).length().powi(3) / home.mu()).sqrt();
        let mut result = self.solve_after(0.0, g, false, grazing);
        let lost = result.as_ref().err() == Some(&Refusal::NoWay) && home != Body::Sun;
        for k in 1..WAITS {
            if !lost && result.as_ref().err() != Some(&Refusal::Through(home)) {
                break;
            }
            let wait = period * f64::from(k) / f64::from(WAITS);
            let found = self.solve_after(wait, g, lost, grazing);
            // What has been refused from here stays the reason.
            if !lost || found.is_ok() {
                result = found;
            }
            if lost && result.is_ok() {
                break;
            }
        }
        result
    }

    /// [`Problem::solve`] after a coast of at least `wait` s.
    fn solve_after(
        &self,
        wait: f64,
        g: f64,
        brief: bool,
        grazing: &mut Option<Flight>,
    ) -> Result<Flight, Refusal> {
        // A plan after a wait that ends in a body is of no use, and working out its start through
        // the middle of that body would take minutes.
        let now = self.vessel.state();
        if let Some(body) = coast_hit(now, wait).or_else(|| doomed(now, g * G0)) {
            return Err(Refusal::Through(body));
        }
        let mut vessel = self.vessel.clone();
        vessel.set_max_accel(g * G0);
        // Between the orbits of one planet there is room enough to keep clear of it: a plan that
        // only just misses it is as good as one through it.
        let home = reference_body(now.pos, now.t);
        let above = |distance: f64| distance >= SKIM * home.radius();
        let local = home != Body::Sun
            && home == self.destination.body()
            && above((now.pos - home.position(now.t)).length());
        let mut struck = None;
        for (plan, target) in search(&vessel, self.goal(), wait, brief).flatten() {
            let config = FlightConfig { date: plan.start.t, g, destination: self.destination };
            let flight = Flight::from_plan(config, plan).map_err(|_| Refusal::ArrivalDate)?;
            // Until the plan starts the ship coasts.
            let coast = coast_path(vessel.state(), plan.start.t, ATTEMPTS).unwrap_or_default();
            let hit = find_impact(&coast, |_| Vec3::ZERO)
                .or_else(|| find_impact(flight.track.states(), |t| plan.thrust(t)));
            let skims = local && !above(closest(flight.track.states(), home));
            if let Some(body) = hit.and_then(|h| h.obstacle.body()).or(skims.then_some(home)) {
                struck = Some(body);
                continue;
            }
            if !self.holds(plan.delta_v()) {
                return Err(Refusal::Fuel(None));
            }
            if let Some(body) = around::obstacle(&flight) {
                grazing.get_or_insert_with(|| flight.aimed(target));
                struck = Some(body);
                continue;
            }
            return Ok(flight.aimed(target));
        }
        Err(struck.map_or(Refusal::NoWay, Refusal::Through))
    }

    /// Why `g` takes too much propellant, with the highest thrust step below it that can be flown.
    /// If the propellant would do for a step but something else stands in its way, that is the
    /// reason.
    fn suggestion(&self, g: f64) -> Refusal {
        let mut other = None;
        for step in thrust_steps(self.vessel.ship().id).rev().filter(|&s| s < g - 1e-9) {
            // The estimate has to pass as it will when the step is asked for.
            let (_, delta_v) = self.estimate(step);
            if !self.holds(delta_v * (1.0 + ESTIMATE_ERROR)) {
                continue;
            }
            match self.solve(step) {
                Ok(_) => return Refusal::Fuel(Some(step)),
                Err(Refusal::Fuel(_)) => {}
                Err(refusal) => {
                    other.get_or_insert(refusal);
                }
            }
        }
        other.unwrap_or(Refusal::Fuel(None))
    }

    fn full(&self) -> bool {
        let ship = self.vessel.ship();
        ship.propellant >= 0.99 * ship.id.spec().tank
    }

    /// The flight with the thrust `g`, or why there is none.
    fn plan(&self, g: f64) -> Result<Flight, Refusal> {
        let (_, delta_v) = self.estimate(g);
        let short = delta_v.is_finite() && !self.holds(delta_v);
        match if short { Err(Refusal::Fuel(None)) } else { self.solve(g) } {
            Err(Refusal::Fuel(_)) => Err(match self.suggestion(g) {
                // With a full tank there is nothing to refuel.
                Refusal::Fuel(None) if self.full() && self.vessel.ship().cargo > 0.0 => {
                    Refusal::Laden
                }
                Refusal::Fuel(None) if self.full() => Refusal::Range(self.vessel.ship().id),
                refusal => refusal,
            }),
            other => other,
        }
    }

    fn spawn(self, g: f64) -> Receiver<Result<Flight, Refusal>> {
        let (sender, receiver) = channel();
        // A send error only means that the leg was dropped.
        thread::spawn(move || drop(sender.send(self.plan(g))));
        receiver
    }
}

impl Voyage {
    /// The learning mode ([`crate::Stage::Outage`]) keeps its own way: `Enter` starts a fresh
    /// journey and nothing asks.
    pub fn learning(&self) -> bool {
        match self.stage {
            crate::Stage::Outage => true,
            crate::Stage::Open => false,
            // What tests set up by hand.
            crate::Stage::Free => self.systems.is_some() || self.attitude_failed(),
        }
    }

    /// Whether the ship is moving out from a port by itself.
    pub fn departing(&self) -> bool {
        self.legs.pending.as_ref().is_some_and(|l| l.stage == LegStage::Departing)
    }

    /// Where the leg leads that has been asked for and does not fly yet.
    pub fn pending_leg(&self) -> Option<Destination> {
        self.legs.pending.as_ref().map(|l| l.config.destination)
    }

    /// Why the last leg asked for is not flown.
    pub fn refusal(&self) -> Option<Refusal> {
        self.legs.refusal
    }

    /// Whether the line about the fresh journey is shown, because its date has just changed.
    pub(crate) fn date_shown(&self) -> bool {
        self.legs.date_left > 0.0
    }

    /// Whether the ship is at `destination` already: in docking range of the station and at rest
    /// beside it, or on the parking orbit of the planet ([`THERE_ORBIT`]).
    pub(crate) fn there(&self, destination: Destination) -> bool {
        let (ship, attitude) = self.render_state();
        match destination {
            Destination::Station(site) => {
                let station = self.station(site);
                let speed = (ship.vel - station.state(ship.t).vel).length();
                docking::distance(self.ship_id(), &station, ship, attitude) <= docking::RANGE
                    && speed < THERE_SPEED
            }
            Destination::Field(field) => {
                let middle =
                    crate::mining::centre(&crate::mining::anchor(&self.origin, field), ship.t);
                (ship.pos - middle.pos).length() <= 1e3
                    && (ship.vel - middle.vel).length() < THERE_SPEED
            }
            Destination::Planet(body) => {
                let Some(radius) = parking_radius(body) else { return false };
                let o = orbit::around(body, ship);
                let off = |height: f64| (height + body.radius() - radius).abs() / radius;
                off(o.periapsis) <= THERE_ORBIT
                    && o.apoapsis.is_some_and(|high| off(high) <= THERE_ORBIT)
            }
        }
    }

    fn goal(&self, destination: Destination) -> Goal {
        Goal {
            station: anchor_of(&self.origin, destination),
            body: destination.body(),
            radius: destination.orbit_radius().unwrap_or_default(),
        }
    }

    fn problem(&self, destination: Destination, extra: f64) -> Problem {
        let Goal { station, radius, .. } = self.goal(destination);
        Problem { vessel: self.vessel.clone(), station, destination, radius, extra }
    }

    /// Whether `destination` can be chosen. The learning mode chooses a body as before, and with
    /// it its station, and leaves out the asteroids: a fresh journey there takes more propellant
    /// than the tank holds.
    pub fn offers(&self, destination: Destination) -> bool {
        let body = destination.body();
        !self.learning() || destination == Destination::usual(body) && !body.is_small()
    }

    /// Chooses where `Enter` flies to, without setting off; nothing if it is not offered.
    pub fn choose_destination(&mut self, destination: Destination) {
        if self.offers(destination) {
            debug_assert!(DESTINATIONS.contains(&destination));
            self.pending.destination = destination;
        }
    }

    /// Chooses the next destination in [`DESTINATIONS`] that is offered: the key Z.
    pub fn choose_next_destination(&mut self) {
        let mut next = self.pending.destination.next();
        while !self.offers(next) {
            next = next.next();
        }
        self.choose_destination(next);
    }

    /// Distance in m from the ship to `destination` now: to the station, the middle of the field
    /// or the centre of the planet.
    pub fn destination_distance(&self, destination: Destination) -> f64 {
        let ship = self.render_state().0;
        let there = match destination {
            Destination::Station(site) => self.station(site).state(ship.t).pos,
            Destination::Field(field) => {
                crate::mining::centre(&crate::mining::anchor(&self.origin, field), ship.t).pos
            }
            Destination::Planet(body) => body.position(ship.t),
        };
        (there - ship.pos).length()
    }

    /// The next leg as chosen ([`Voyage::pending`]), from here. Cheap enough to ask in every
    /// frame: the estimate is computed again four times a second.
    pub fn next_leg(&self) -> NextLeg {
        let destination = self.pending.destination;
        let g = self.capped(self.pending.g);
        let mut preview = self.legs.preview.lock().unwrap_or_else(PoisonError::into_inner);
        match *preview {
            Some((leg, age))
                if (leg.g, leg.destination) == (g, destination) && age < PREVIEW_PERIOD =>
            {
                leg
            }
            _ => {
                let leg = self.estimate_leg(destination);
                *preview = Some((leg, 0.0));
                leg
            }
        }
    }

    /// Propellant in kg that the way to `site` from here needs with the emergency autopilot,
    /// the departure and the reserve included; infinite without an estimate.
    pub(crate) fn emergency_propellant(&self, site: Site) -> f64 {
        let goal = self.goal(Destination::Station(site));
        let (_, delta_v) = estimated(self.vessel.state(), goal, EMERGENCY_G);
        let ship = self.vessel.ship();
        let needed = (delta_v + DEPART_DELTA_V) * RESERVE;
        ship.empty_mass() * (needed / ship.exhaust_velocity).exp_m1()
    }

    /// What was computed for the ship's mass or thrust before goes.
    pub(crate) fn forget_estimates(&mut self) {
        *self.legs.preview.lock().unwrap_or_else(PoisonError::into_inner) = None;
        self.prediction_age = None;
    }

    /// Like [`Voyage::next_leg`] for any destination, computed at once.
    pub fn estimate_leg(&self, destination: Destination) -> NextLeg {
        let g = self.capped(self.pending.g);
        let extra = if self.docked() { DEPART_DELTA_V } else { 0.0 };
        let now = self.vessel.state();
        let (seconds, delta_v) = estimated(now, self.goal(destination), g);
        let ship = self.vessel.ship();
        let propellant = ship.mass() * -(-(delta_v + extra) / ship.exhaust_velocity).exp_m1();
        let outlook = if self.there(destination) {
            Outlook::Here
        } else if self.own_wanted(destination).is_some() {
            Outlook::Own
        } else if !delta_v.is_finite() {
            Outlook::Unknown
        } else if holds(ship.delta_v(), delta_v + extra) {
            Outlook::Ready
        } else {
            Outlook::Short
        };
        NextLeg { destination, g, seconds, propellant, outlook }
    }

    /// Chooses `destination` and flies there, as [`Voyage::depart`]: the button of the map.
    pub fn fly_there(&mut self, destination: Destination) {
        self.pending.destination = destination;
        self.depart();
    }

    /// Flies on to the chosen destination with the chosen thrust, from here and now and with the
    /// propellant on board; docked, the ship leaves the port first. In the learning mode this
    /// starts a fresh journey, after a crash it is [`Voyage::press_fresh`].
    pub fn depart(&mut self) {
        self.interrupt_captain();
        if self.crash.is_some() {
            return if self.learning() { self.plan_new() } else { self.press_fresh() };
        }
        if self.learning() {
            return self.plan_new();
        }
        if self.legs.pending.is_some() || self.is_replanning() {
            return;
        }
        let docked = self.docked();
        // Still being pulled in.
        if docked && !self.vessel.secured() {
            return;
        }
        self.error = None;
        self.legs.refusal = None;
        let g = self.capped(self.pending.g);
        let config = FlightConfig { date: self.clock.time(), g, ..self.pending };
        if self.there(config.destination) {
            self.legs.refusal = Some(Refusal::Here(config.destination));
            return;
        }
        self.new_flight.cancel();
        // The ship is about to fly on by itself.
        self.end_fine();
        if let Some(site) = self.own_wanted(config.destination) {
            // The own autopilot needs no plan. Docked, the ship leaves the port first.
            if docked {
                self.leave_port(config, true);
            } else {
                let _ = self.start_own(site);
            }
            return;
        }
        let stage = if docked { LegStage::Check } else { LegStage::Planning };
        self.ask(config, stage, false);
    }

    /// Takes up a leg in this stage, starting its planning thread if it has one.
    pub(crate) fn ask(&mut self, config: FlightConfig, stage: LegStage, own: bool) {
        let extra = if stage == LegStage::Check { DEPART_DELTA_V } else { 0.0 };
        let job = (stage != LegStage::Departing)
            .then(|| self.problem(config.destination, extra).spawn(config.g));
        self.legs.pending = Some(Leg { config, stage, own, job });
    }

    /// Whether a leg is being planned; the clock stands meanwhile.
    pub(crate) fn planning_leg(&self) -> bool {
        self.legs.pending.as_ref().is_some_and(|l| l.job.is_some())
    }

    /// Drops a leg that does not fly yet. A departure ends where it is.
    pub(crate) fn drop_leg(&mut self) {
        let Some(leg) = self.legs.pending.take() else { return };
        if leg.stage == LegStage::Departing {
            self.vessel.end_departure();
            while self.vessel.docking().is_some() && self.clock.warp() > docking::WARP {
                self.clock.slower();
            }
        }
    }

    /// Collects a planned leg.
    pub(crate) fn poll_leg(&mut self) {
        let Some(job) = self.legs.pending.as_ref().and_then(|l| l.job.as_ref()) else { return };
        let result = match job.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Empty) => return,
            // The thread panicked.
            Err(TryRecvError::Disconnected) => Err(Refusal::Aborted),
        };
        let Some(leg) = self.legs.pending.take() else { return };
        match result {
            Ok(_) if leg.stage == LegStage::Check => self.leave_port(leg.config, false),
            Ok(flight) => self.take_leg(flight),
            Err(refusal) => {
                self.error = None;
                self.legs.refusal = Some(refusal);
            }
        }
    }

    fn leave_port(&mut self, config: FlightConfig, own: bool) {
        while self.clock.warp() > MANUAL_WARP {
            self.clock.slower();
        }
        self.input.throttle = 0.0;
        self.input.rotate = Vec3::ZERO;
        self.input.translate = Vec3::ZERO;
        self.input.full = false;
        self.input.hold = true;
        self.vessel.set_input(self.input);
        self.vessel.depart();
        // The plan knows nothing of this place.
        self.left_plan = true;
        self.prediction_age = None;
        self.ask(config, LegStage::Departing, own);
    }

    /// The departure has ended: the clock goes back to that step, and the leg is planned from there.
    pub(crate) fn finish_departure(&mut self) {
        if !self.vessel.departed() {
            return;
        }
        let ticks = self.vessel.ticks();
        self.clock.stop_at(ticks);
        let epoch = self.clock.time() - self.clock.elapsed();
        self.clock.set_limit(Some(from_date(2050, 1, 1) - epoch));
        self.vessel.end_departure();
        if let Some(leg) = self.legs.pending.take() {
            // A program that fails at the start leaves the ship coasting, as its notice says.
            if leg.own
                && let Some(site) = self.own_wanted(leg.config.destination)
                && self.start_own(site) != Err(StartError::NotWanted)
            {
                return;
            }
            // Without the own program after all, the built-in autopilot flies.
            self.ask(leg.config, LegStage::Planning, false);
        }
    }

    /// Puts the ship on the planned leg.
    fn take_leg(&mut self, flight: Flight) {
        self.vessel.set_max_accel(flight.config.g * G0);
        self.engage(flight);
        self.legs.flown = true;
        self.defence.new_leg();
    }

    /// Once per frame: the guard's time, the fresh journey's date and the age of the preview.
    pub(crate) fn tend_legs(&mut self, dt: f64) {
        let legs = &mut self.legs;
        legs.confirm = legs.confirm.map(|left| left - dt).filter(|left| *left > 0.0);
        legs.date_left = (legs.date_left - dt).max(0.0);
        if legs.date != self.pending.date {
            legs.date = self.pending.date;
            legs.date_left = DATE_TIME;
        }
        if let Ok(Some((_, age))) = self.legs.preview.get_mut() {
            *age += dt;
        }
    }

    /// Keeps the state of a new dock once the clamps have pulled the ship in.
    pub(crate) fn keep_checkpoint(&mut self) {
        if self.learning() || !self.vessel.secured() {
            return;
        }
        let since = self.vessel.docked().map(|d| d.since);
        if self.legs.checkpoint.as_ref().is_some_and(|c| c.since == since) {
            return;
        }
        if let Some(save) = self.to_json() {
            self.legs.checkpoint = Some(Checkpoint { dock: true, since, save });
        }
    }

    /// The dock's state has changed by more than time (a trade): it is kept anew.
    pub(crate) fn renew_checkpoint(&mut self) {
        if let Some(checkpoint) = self.legs.checkpoint.as_mut().filter(|c| c.dock) {
            checkpoint.since = None;
        }
    }

    /// Where a crash leads back to: `Some(true)` the last dock, `Some(false)` the loaded state.
    pub(crate) fn return_point(&self) -> Option<bool> {
        self.legs.checkpoint.as_ref().map(|c| c.dock)
    }

    /// Whether there is progress that starting over would throw away.
    fn asks(&self) -> bool {
        self.legs.flown || self.docked() || self.vessel.arrived()
    }

    /// `true` on the second press within [`CONFIRM_TIME`], otherwise it shows the hint.
    fn confirmed(&mut self) -> bool {
        if self.legs.confirm.take().is_some() {
            return true;
        }
        self.legs.confirm = Some(CONFIRM_TIME);
        self.show_hint(FRESH_HINT);
        false
    }

    /// The key R. After a crash back to the last dock, or else to the start; otherwise it only says
    /// where to start over. In the learning mode always the start: the restart in the menu would
    /// also delete the programs there.
    pub fn press_restart(&mut self) {
        if self.learning() {
            self.restart();
        } else if self.crash.is_none() {
            self.show_hint(RESTART_HINT);
        } else if !self.go_back() {
            self.restart();
        }
    }

    /// Shift+Enter: a fresh journey from the Earth on the chosen date with a full tank
    /// ([`Voyage::plan_new`]); with progress only on the second press.
    pub fn press_fresh(&mut self) {
        self.interrupt_captain();
        let asks = !self.learning()
            && if self.crash.is_some() { self.legs.checkpoint.is_some() } else { self.asks() };
        if !asks || self.confirmed() {
            self.plan_new();
        }
    }

    /// The voyage as it was at the checkpoint, with what the player has chosen and been told
    /// since; `None` if there is none.
    pub(crate) fn at_checkpoint(&self) -> Option<Self> {
        // It was written by this very program.
        let mut back = Voyage::from_json(&self.legs.checkpoint.as_ref()?.save).ok()?;
        back.pending = self.pending;
        back.legs.date = self.pending.date;
        back.journey = self.journey + 1;
        back.set_pilot(self.vessel.pilot());
        back.set_helm(self.vessel.helm());
        back.set_engine_program(self.program.clone(), self.long_burn);
        back.defence.keep_choices(&self.defence);
        back.array_program = self.array_program.clone();
        // What has been told stays told.
        back.story = self.story.clone();
        back.own = self.own;
        // The captain must not fly on by itself after a crash; its log stays.
        back.captain = self.captain.carried();
        back.autodock = self.autodock.carried();
        back.own_pilot = self.own_pilot.carried();
        // A state of the learning mode is never returned to from the free game.
        if self.stage == crate::Stage::Open {
            back.systems = self.systems;
        }
        if back.clock.is_paused() {
            back.clock.toggle_pause();
        }
        Some(back)
    }

    /// Returns to the checkpoint; `false` if there is none.
    fn go_back(&mut self) -> bool {
        let Some(mut back) = self.at_checkpoint() else { return false };
        back.legs.checkpoint = self.legs.checkpoint.take();
        *self = back;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{flight::FLIP_TIME, flight::START_RADIUS, flight::orbits, station::Site};
    use sim::{
        autopilot::{flip_and_burn, flip_and_burn_near},
        ship::Ship,
        time::DAY,
    };

    /// How many flights of the current case passed below 1.05 radii of a planet or asteroid.
    static GRAZED: AtomicUsize = AtomicUsize::new(0);

    /// Lowest height above the surface in m, flight time in s and Δv in m/s; or why it failed.
    type Outcome = Result<(f64, f64, f64), String>;

    /// What a scan of one case found.
    #[derive(Default)]
    struct Tally {
        flown: usize,
        /// Refused, or the plan passes through the planet: date number and why.
        failed: Vec<(usize, String)>,
        /// Smallest height above the surface on the way, m.
        lowest: f64,
        longest: f64,
        shortest: f64,
        dearest: f64,
    }

    impl Tally {
        fn add(&mut self, k: usize, outcome: Outcome) {
            match outcome {
                Ok((low, seconds, delta_v)) => {
                    if self.flown == 0 {
                        (self.lowest, self.shortest) = (f64::MAX, f64::MAX);
                    }
                    self.flown += 1;
                    self.lowest = self.lowest.min(low);
                    self.longest = self.longest.max(seconds);
                    self.shortest = self.shortest.min(seconds);
                    self.dearest = self.dearest.max(delta_v);
                }
                Err(why) => self.failed.push((k, why)),
            }
        }

        fn line(&self) -> String {
            format!(
                "{:4}/{:<4} low {:8.0} km  time {:8.2} to {:8.2} h  Δv max {:6.1} km/s  {:?}",
                self.flown,
                self.flown + self.failed.len(),
                self.lowest / 1e3,
                self.shortest / 3600.0,
                self.longest / 3600.0,
                self.dearest / 1e3,
                self.failed.iter().take(4).collect::<Vec<_>>()
            )
        }
    }

    /// Height of the lowest point of the track above the body; negative: through it.
    fn lowest(flight: &Flight, body: Body) -> f64 {
        closest(flight.track.states(), body) - body.radius()
    }

    /// On the circular orbit of radius `r` around `body`, at the angle `a` in the ecliptic.
    fn on_orbit(body: Body, r: f64, a: f64, t: f64) -> State {
        Target::circular_orbit(body, r, Vec3::new(a.cos(), a.sin(), 0.0), Vec3::Z).state(t)
    }

    /// Where a leg of the scan starts.
    #[derive(Clone, Copy, Debug)]
    enum From {
        /// On the circular orbit of this radius.
        Orbit(Body, f64),
        /// Beside a station.
        Beside(Site),
    }

    /// The leg from `from` to `to`, a planet with the parking orbit `radius` or a station.
    fn leg_from(from: From, to: Destination, radius: f64, g: f64, k: usize) -> Outcome {
        // Dates over 17 years, places over the whole orbit.
        let t = from_date(2028, 2, 1) + k as f64 * 51.7 * DAY + k as f64 * 4321.0;
        let a = k as f64 * 2.399_963;
        let around = |site: Site, a: f64| {
            let x = Vec3::new(a.cos(), a.sin(), 0.0);
            let y = Vec3::new(-a.sin(), a.cos(), 0.0);
            Station::circular(site.body(), t, site.orbit_radius(), x, y)
        };
        let state = match from {
            From::Orbit(body, r) => on_orbit(body, r, a, t),
            From::Beside(site) => around(site, a).alongside(t, -BESIDE).state(t),
        };
        let station = to.site().map(|site| around(site, 1.7 * a + 1.0));
        let radius = to.site().map_or(radius, Site::orbit_radius);
        let problem = Problem {
            vessel: Vessel::new(state, Ship::default(), g * G0),
            station,
            destination: to,
            radius,
            // Whether there is a way, not whether the tank holds it: that is reported as Δv.
            extra: -1e12,
        };
        let flight = problem.solve(g).map_err(|r| format!("{r:?}"))?;
        let body = to.body();
        let mut low = lowest(&flight, body);
        // The planet left is not to be passed through either.
        if let From::Orbit(home, _) = from {
            low = low.min(lowest(&flight, home));
        }
        if low <= 0.0 {
            return Err(format!("through: {low:.0} m"));
        }
        if around::obstacle(&flight).is_some() {
            GRAZED.fetch_add(1, Ordering::Relaxed);
        }
        Ok((low, flight.track.end().t - t, flight.plan.delta_v()))
    }

    /// A fresh journey from the Earth, as [`Flight::new`] plans it, with this radius.
    fn fresh(to: Body, radius: f64, g: f64, k: usize) -> Outcome {
        let date = from_date(2035, 1, 1) + k as f64 * 3.0 * DAY;
        let config = FlightConfig { date, g, destination: Destination::Planet(to) };
        let (start, target) = orbits(config, radius);
        let accel = PLAN_MARGIN * g * G0;
        let plan = flip_and_burn(start, &target, accel, FLIP_TIME)
            .or_else(|_| flip_and_burn_near(start, &target, accel, FLIP_TIME))
            .map_err(|e| e.to_string())?;
        let flight = Flight::from_plan(config, plan).map_err(|e| e.to_string())?;
        let low = lowest(&flight, to);
        if low <= 0.0 {
            return Err(format!("through: {low:.0} m"));
        }
        Ok((low, plan.duration(), plan.delta_v()))
    }

    fn scan(dates: usize, case: impl Fn(usize) -> Outcome + Sync) -> Tally {
        let next = AtomicUsize::new(0);
        let found = Mutex::new(Vec::new());
        thread::scope(|s| {
            for _ in 0..6 {
                s.spawn(|| {
                    loop {
                        let k = next.fetch_add(1, Ordering::Relaxed);
                        if k >= dates {
                            break;
                        }
                        let outcome = case(k);
                        found.lock().unwrap().push((k, outcome));
                    }
                });
            }
        });
        let mut found = found.into_inner().unwrap();
        found.sort_by_key(|f| f.0);
        let mut tally = Tally::default();
        for (k, outcome) in found {
            tally.add(k, outcome);
        }
        tally
    }

    /// The radius of the parking orbit at the Earth and Mars: every candidate with the real
    /// planner over many dates, there and away. `cargo test --release -p mission parking_orbit_scan
    /// -- --ignored --nocapture`; `FLIPBURN_SCAN=quick` for a tenth of the dates, `low` for gentle
    /// thrust only.
    #[test]
    #[ignore = "many minutes even in release"]
    fn parking_orbit_scan() {
        if std::env::var("FLIPBURN_SCAN").as_deref() == Ok("low") {
            return low_thrust();
        }
        if std::env::var("FLIPBURN_SCAN").as_deref() == Ok("belt") {
            return belt_scan();
        }
        let many = if std::env::var("FLIPBURN_SCAN").as_deref() == Ok("quick") { 12 } else { 120 };
        let few = many / 10;
        let venus = From::Orbit(Body::Venus, 40_000e3);
        let mercury = From::Orbit(Body::Mercury, 20_000e3);
        let jupiter = From::Orbit(Body::Jupiter, 1_882_700e3);
        // The last radius of each is that of the station, for comparison.
        for (to, radii) in [
            (Body::Mars, vec![6_000e3, 9_000e3, 10_000e3, 11_000e3, 12_000e3, 15_000e3, 20_428e3]),
            (Body::Earth, vec![12_000e3, 15_000e3, 20_000e3, 30_000e3, START_RADIUS]),
        ] {
            let site = Site::at(to).unwrap();
            let (planet, station) = (Destination::Planet(to), Destination::Station(site));
            let other = if to == Body::Mars { Body::Earth } else { Body::Mars };
            let other_radius = if other == Body::Mars { 12_000e3 } else { 20_000e3 };
            for radius in radii.into_iter().filter(|&r| wanted(r)) {
                println!("== {to:?}, radius {:.0} km", radius / 1e3);
                if to == Body::Mars {
                    // Every third day from 2035, as the scan for the other planets.
                    let t =
                        scan(if many > 100 { 261 } else { many }, |k| fresh(to, radius, 0.3, k));
                    println!("  fresh from Earth   0.30 g {}", t.line());
                }
                let far = [From::Orbit(other, other_radius), venus];
                for (name, from) in
                    [("there, far", far), ("there, inner/outer", [mercury, jupiter])]
                {
                    let t = scan(many, |k| leg_from(from[k % 2], planet, radius, 0.3, k));
                    println!("  {name:18} 0.30 g {}", t.line());
                }
                let near = From::Beside(site);
                let low = From::Orbit(to, radius);
                let t = scan(many, |k| leg_from(near, planet, radius, 0.3, k));
                println!("  station to planet  0.30 g {}", t.line());
                let t = scan(many, |k| leg_from(low, station, radius, 0.3, k));
                println!("  planet to station  0.30 g {}", t.line());
                let away = [Destination::Planet(other), Destination::Planet(Body::Venus)];
                let t = scan(many, |k| {
                    leg_from(low, away[k % 2], other_radius.max(40_000e3 * (k % 2) as f64), 0.3, k)
                });
                println!("  away from it       0.30 g {}", t.line());
                for g in [0.05, 0.15, 1.0] {
                    let t = scan(few, |k| leg_from(near, planet, radius, g, k));
                    println!("  station to planet  {g:.2} g {}", t.line());
                    let t = scan(few, |k| leg_from(low, station, radius, g, k));
                    println!("  planet to station  {g:.2} g {}", t.line());
                    let t = scan(few, |k| leg_from(far[k % 2], planet, radius, g, k));
                    println!("  there, far         {g:.2} g {}", t.line());
                    if to == Body::Mars {
                        let t = scan(few, |k| fresh(to, radius, g, k * 21));
                        println!("  fresh from Earth   {g:.2} g {}", t.line());
                    }
                }
            }
        }
    }

    /// Whether this radius is asked for: all, or those in `FLIPBURN_SCAN_RADII` (km, commas).
    fn wanted(radius: f64) -> bool {
        std::env::var("FLIPBURN_SCAN_RADII").map_or(true, |list| {
            list.split(',').any(|km| km.trim().parse() == Ok((radius / 1e3).round()))
        })
    }

    /// Real legs at 0.1 g where the first path that misses the asteroid they leave does so by
    /// less than 1.05 radii: the leg flown waits further and keeps clear.
    #[test]
    fn a_leg_that_would_graze_waits_on_its_orbit() {
        for (body, k) in [(Body::Pallas, 89), (Body::Vesta, 83), (Body::Ceres, 33)] {
            let problem = leaving(body, k);
            let mut grazing = None;
            assert!(problem.solve_straight(0.1, &mut grazing).is_ok(), "{body:?}");
            let grazed = grazing.expect("a path that only just clears");
            assert!(lowest(&grazed, body) < 0.05 * body.radius(), "{body:?}");
            let flight = problem.solve(0.1).unwrap();
            // It has waited on the orbit: for the first place, or for another one.
            let waited = flight.plan.start.t - problem.vessel.state().t;
            assert!(waited > 600.0, "{body:?}: {waited} s");
            assert_ne!(flight.plan.boost, grazed.plan.boost, "{body:?}");
            assert_eq!(around::obstacle(&flight), None, "{body:?}");
            assert!(lowest(&flight, body) > 0.05 * body.radius(), "{body:?}");
        }
    }

    /// The leg from the parking orbit of an asteroid to Depot 2 on date `k` of the belt scan.
    fn leaving(body: Body, k: usize) -> Problem {
        let t = from_date(2028, 2, 1) + k as f64 * 51.7 * DAY + k as f64 * 4321.0;
        let a = k as f64 * 2.399_963;
        let state = on_orbit(body, parking_radius(body).unwrap(), a, t);
        let b = 1.7 * a + 1.0;
        let x = Vec3::new(b.cos(), b.sin(), 0.0);
        let y = Vec3::new(-b.sin(), b.cos(), 0.0);
        let site = Site::Depot2;
        Problem {
            vessel: Vessel::new(state, Ship::default(), 0.1 * G0),
            station: Some(Station::circular(site.body(), t, site.orbit_radius(), x, y)),
            destination: Destination::Station(site),
            radius: site.orbit_radius(),
            extra: -1e12,
        }
    }

    /// Which ship reaches Ceres and Vesta with a full tank, at which highest thrust step, over 24
    /// dates; the table in the book's page on planning.
    /// `cargo test --release -p mission belt_range -- --ignored --nocapture`.
    #[test]
    #[ignore = "a few minutes even in release"]
    fn belt_range() {
        for id in [ShipId::Swift, ShipId::Kestrel, ShipId::Heron, ShipId::Albatross] {
            for (from, to) in [
                (Site::Harbor1, Site::CeresPort),
                (Site::Depot2, Site::CeresPort),
                (Site::Harbor1, Site::VestaPost),
                (Site::Depot2, Site::VestaPost),
            ] {
                let problem = |k: usize, g: f64| {
                    let t = from_date(2028, 2, 1) + k as f64 * 260.0 * DAY;
                    let a = k as f64 * 2.399_963;
                    let around = |site: Site, a: f64| {
                        let x = Vec3::new(a.cos(), a.sin(), 0.0);
                        let y = Vec3::new(-a.sin(), a.cos(), 0.0);
                        Station::circular(site.body(), t, site.orbit_radius(), x, y)
                    };
                    let state = around(from, a).alongside(t, -BESIDE).state(t);
                    Problem {
                        vessel: Vessel::new(state, Ship::new(id), g * G0),
                        station: Some(around(to, 1.7 * a + 1.0)),
                        destination: Destination::Station(to),
                        radius: to.orbit_radius(),
                        extra: 0.0,
                    }
                };
                let (mut low, mut high, mut never) = (f64::MAX, 0.0_f64, 0);
                let (mut short, mut long) = (f64::MAX, 0.0_f64);
                for k in 0..24 {
                    let found = thrust_steps(id).rev().find_map(|g| {
                        let problem = problem(k, g);
                        let (seconds, delta_v) = problem.estimate(g);
                        let fits = problem.holds(delta_v * (1.0 + ESTIMATE_ERROR));
                        (fits && problem.solve(g).is_ok()).then_some((g, seconds))
                    });
                    match found {
                        Some((g, seconds)) => {
                            (low, high) = (low.min(g), high.max(g));
                            (short, long) = (short.min(seconds), long.max(seconds));
                        }
                        None => never += 1,
                    }
                }
                println!(
                    "{id:?} {from:?} to {to:?}: highest step {low:.2} to {high:.2} g, {:.1} to {:.1} days, {never}/24 dates none",
                    short / DAY,
                    long / DAY
                );
            }
        }
    }

    /// To the asteroids and their stations from both inner stations, and back to Mars:
    /// `FLIPBURN_SCAN=belt`.
    fn belt_scan() {
        let near = [From::Beside(Site::Harbor1), From::Beside(Site::Depot2)];
        let depot = Destination::Station(Site::Depot2);
        let to_all = [Site::CeresPort, Site::VestaPost]
            .map(Destination::Station)
            .into_iter()
            .chain(Body::SMALL.map(Destination::Planet));
        for to in to_all {
            let radius = match to {
                Destination::Planet(body) => parking_radius(body).unwrap(),
                Destination::Station(site) => site.orbit_radius(),
                Destination::Field(_) => unreachable!("the scan has no fields"),
            };
            let back = match to {
                Destination::Planet(body) => From::Orbit(body, radius),
                Destination::Station(site) => From::Beside(site),
                Destination::Field(_) => unreachable!("the scan has no fields"),
            };
            for g in [0.3, 0.1] {
                let t = scan(60, |k| leg_from(near[k % 2], to, radius, g, k));
                let grazed = GRAZED.swap(0, Ordering::Relaxed);
                println!("to   {:20} {g:.2} g grazing {grazed:2} {}", to.name(), t.line());
                let t = scan(60, |k| leg_from(back, depot, 0.0, g, k));
                let grazed = GRAZED.swap(0, Ordering::Relaxed);
                println!("from {:20} {g:.2} g grazing {grazed:2} {}", to.name(), t.line());
            }
        }
    }

    /// Gentle thrust, where the radius matters most.
    fn low_thrust() {
        let venus = From::Orbit(Body::Venus, 40_000e3);
        for (to, radii) in [
            (Body::Mars, [10_000e3, 11_000e3, 12_000e3, 20_428e3]),
            (Body::Earth, [15_000e3, 20_000e3, 25_000e3, START_RADIUS]),
        ] {
            let other = if to == Body::Mars { Body::Earth } else { Body::Mars };
            let other_radius = if other == Body::Mars { 12_000e3 } else { 20_000e3 };
            let far = [From::Orbit(other, other_radius), venus];
            let planet = Destination::Planet(to);
            for radius in radii.into_iter().filter(|&r| wanted(r)) {
                for g in [0.05, 0.1, 0.15, 0.2] {
                    println!("== {to:?}, radius {:.0} km, {g} g", radius / 1e3);
                    let t = scan(12, |k| leg_from(far[k % 2], planet, radius, g, k));
                    println!("  there, far   {}", t.line());
                    if to == Body::Mars {
                        let t = scan(24, |k| fresh(to, radius, g, k * 11));
                        println!("  fresh        {}", t.line());
                    }
                }
            }
        }
    }
}
