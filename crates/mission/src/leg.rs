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
    Flight, FlightConfig, Voyage, docking,
    flight::parking_radius,
    hud,
    scene::reference_body,
    station::{BESIDE, Site},
    voyage::{CONFIRM_TIME, FRESH_HINT, MANUAL_WARP, RESTART_HINT, station_of},
};
use lang::t;
use serde_json::Value;
use sim::{
    Body, G0, State, Station, Vec3, Vessel,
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
/// Shares of the thrust tried first. A slightly gentler one arrives hours later, when a station
/// has moved on round its planet and may be reached without passing through it.
const NEAR_MARGINS: [f64; 7] = [PLAN_MARGIN, 0.94, 0.93, 0.92, 0.91, 0.8, 0.6];
/// With a body in the way, the start is tried at this many places round its orbit.
const WAITS: u32 = 8;
/// Step attempts for the coast before a plan starts.
const ATTEMPTS: u64 = 100_000;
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

/// The destination as the player chooses it: a station and its planet are one.
pub fn destination_name(body: Body) -> String {
    match Site::at(body) {
        Some(site) => format!("{} ({})", site.name(), hud::body_name(body)),
        None => hud::body_name(body).into(),
    }
}

/// Why a leg is not flown. Nothing changes then.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Refusal {
    /// Too little propellant; the highest thrust step in g that suffices, `None`: no step does.
    Fuel(Option<f64>),
    /// Every way found leads through this body.
    Through(Body),
    /// Arrival after the end of the orbit data.
    ArrivalDate,
    /// The ship is at the station of the destination.
    Here(Site),
    /// A fresh journey starts at the Earth, so that cannot be its destination.
    FromEarth,
    /// The autopilot found no trajectory.
    NoWay,
    /// The planning thread ended without a result.
    Aborted,
}

/// "durch die Erde": the German accusative of a body.
fn through(body: Body) -> String {
    let article = match body {
        Body::Sun | Body::Venus | Body::Earth => "die",
        _ => "den",
    };
    format!("durch {article} {}", hud::body_name(body))
}

impl Refusal {
    /// The message in the current language.
    pub fn text(self) -> String {
        match self {
            Self::Fuel(Some(g)) => {
                let g = hud::grouped(g, 2);
                t!(
                    format!("Treibstoff reicht nicht: höchstens {g} g (Taste F)"),
                    format!("Not enough propellant: at most {g} g (key F)")
                )
            }
            Self::Fuel(None) => {
                t!("Treibstoff reicht nicht: erst auftanken", "Not enough propellant: refuel first")
                    .into()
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
            Self::Here(site) => {
                let name = destination_name(site.body());
                t!(format!("Schon da: {name}"), format!("Already there: {name}"))
            }
            Self::FromEarth => t!(
                "Die Reise beginnt an der Erde: anderes Ziel wählen",
                "The journey starts at Earth: choose another destination"
            )
            .into(),
            Self::NoWay => t!("keine Flugbahn gefunden", "no trajectory found").into(),
            Self::Aborted => t!("Planung abgebrochen", "Planning aborted").into(),
        }
    }
}

/// How the next leg looks from here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outlook {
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
    pub destination: Body,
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
pub(crate) enum Stage {
    /// Docked: a trial plan is being computed.
    Check,
    /// Moving out from the port.
    Departing,
    /// The plan is being computed; time stands still.
    Planning,
}

/// The stages as saved.
pub(crate) const STAGES: [Stage; 3] = [Stage::Check, Stage::Departing, Stage::Planning];

/// A leg that has been asked for and does not fly yet.
pub(crate) struct Leg {
    /// Destination and thrust; the date is that of the request.
    pub(crate) config: FlightConfig,
    pub(crate) stage: Stage,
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

/// What a second press within [`CONFIRM_TIME`] does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Ask {
    Restart,
    Fresh,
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
    pub(crate) confirm: Option<(Ask, f64)>,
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
    /// The station at the destination.
    station: Option<Station>,
    destination: Body,
    /// Δv needed before the leg, m/s.
    extra: f64,
}

/// The places the autopilot may aim for from `now`: beside the station, or on the parking orbit
/// of `destination` sideways to the way there, on either side.
fn goals(
    now: State,
    station: Option<Station>,
    destination: Body,
) -> Vec<Box<dyn Fn(f64) -> Target>> {
    if let Some(station) = station {
        return vec![Box::new(move |t| station.alongside(t, -BESIDE))];
    }
    let radius = parking_radius(destination).unwrap_or_default();
    let way = destination.position(now.t) - now.pos;
    let mut side = way.cross(Vec3::Z);
    if side.length() < 1.0 {
        side = Vec3::new(1.0, 0.0, 0.0);
    }
    [side, -side]
        .map(|side| {
            let target = Target::circular_orbit(destination, radius, side, Vec3::Z);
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
    station: Option<Station>,
    destination: Body,
    wait: f64,
}

impl Search {
    /// The quick search on every side, then the thorough one of a replanning.
    fn trials(&self) -> Vec<Trial> {
        let sides = goals(self.vessel.state(), self.station, self.destination).len();
        let near = (0..sides)
            .flat_map(|side| NEAR_MARGINS.map(|m| Trial { side, margin: m, quick: true }));
        let full = (0..sides)
            .flat_map(|side| FALLBACK_MARGINS.map(|m| Trial { side, margin: m, quick: false }));
        near.chain(full).collect()
    }

    fn run(&self, Trial { side, margin, quick }: Trial) -> Found {
        let goal = goals(self.vessel.state(), self.station, self.destination).swap_remove(side);
        let replan = if quick { replan_moving_near } else { replan_moving_at };
        replan(&self.vessel, goal, margin, self.wait).ok()
    }
}

/// The results of the trials in their order. The first, which mostly succeeds, runs right here; if
/// it is not enough, the others run side by side, since a thorough search that fails takes seconds.
/// Each result depends on its trial alone, so what is found is the same as one after another.
fn search(
    vessel: &Vessel,
    station: Option<Station>,
    destination: Body,
    wait: f64,
) -> impl Iterator<Item = Found> {
    let search = Search { vessel: vessel.clone(), station, destination, wait };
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
fn estimated(now: State, station: Option<Station>, destination: Body, g: f64) -> (f64, f64) {
    let Some(goal) = goals(now, station, destination).into_iter().next() else {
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
    /// Flight time in s and Δv in m/s with the thrust `g`, estimated.
    fn estimate(&self, g: f64) -> (f64, f64) {
        estimated(self.vessel.state(), self.station, self.destination, g)
    }

    /// Whether the tank holds `delta_v` m/s with the reserve.
    fn holds(&self, delta_v: f64) -> bool {
        holds(self.vessel.ship().delta_v(), delta_v + self.extra)
    }

    /// The flight with the thrust `g`: the first plan, gentler ones after it, whose way is free.
    /// `Fuel(None)` stands for too little propellant.
    ///
    /// If the body the ship orbits is in the way, it waits on its orbit until it has come round.
    fn solve(&self, g: f64) -> Result<Flight, Refusal> {
        let now = self.vessel.state();
        let home = reference_body(now.pos, now.t);
        let period = TAU * ((now.pos - home.position(now.t)).length().powi(3) / home.mu()).sqrt();
        let mut result = self.solve_after(0.0, g);
        for k in 1..WAITS {
            if result.as_ref().err() != Some(&Refusal::Through(home)) {
                break;
            }
            result = self.solve_after(period * f64::from(k) / f64::from(WAITS), g);
        }
        result
    }

    /// [`Problem::solve`] after a coast of at least `wait` s.
    fn solve_after(&self, wait: f64, g: f64) -> Result<Flight, Refusal> {
        // A plan after a wait that ends in a body is of no use, and working out its start through
        // the middle of that body would take minutes.
        let now = self.vessel.state();
        if let Some(body) = coast_hit(now, wait).or_else(|| doomed(now, g * G0)) {
            return Err(Refusal::Through(body));
        }
        let mut vessel = self.vessel.clone();
        vessel.set_max_accel(g * G0);
        let mut struck = None;
        for (plan, target) in search(&vessel, self.station, self.destination, wait).flatten() {
            let config = FlightConfig { date: plan.start.t, g, destination: self.destination };
            let flight = Flight::from_plan(config, plan).map_err(|_| Refusal::ArrivalDate)?;
            // Until the plan starts the ship coasts.
            let coast = coast_path(vessel.state(), plan.start.t, ATTEMPTS).unwrap_or_default();
            let hit = find_impact(&coast, |_| Vec3::ZERO)
                .or_else(|| find_impact(flight.track.states(), |t| plan.thrust(t)));
            if let Some(body) = hit.and_then(|h| h.obstacle.body()) {
                struck = Some(body);
                continue;
            }
            if !self.holds(plan.delta_v()) {
                return Err(Refusal::Fuel(None));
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
        for step in (1..=20_u32).rev().map(|k| f64::from(k) / 20.0).filter(|&s| s < g - 1e-9) {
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

    /// The flight with the thrust `g`, or why there is none.
    fn plan(&self, g: f64) -> Result<Flight, Refusal> {
        let (_, delta_v) = self.estimate(g);
        let short = delta_v.is_finite() && !self.holds(delta_v);
        match if short { Err(Refusal::Fuel(None)) } else { self.solve(g) } {
            Err(Refusal::Fuel(_)) => Err(self.suggestion(g)),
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
    /// The learning mode keeps its own way: `Enter` starts a fresh journey and nothing asks.
    pub(crate) fn learning(&self) -> bool {
        self.outage || self.systems.is_some() || self.attitude_failed()
    }

    /// Whether the ship is moving out from a port by itself.
    pub fn departing(&self) -> bool {
        self.legs.pending.as_ref().is_some_and(|l| l.stage == Stage::Departing)
    }

    /// Where the leg leads that has been asked for and does not fly yet.
    pub fn pending_leg(&self) -> Option<Body> {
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

    /// The station the ship is at, if it is that of `destination`: in docking range and at rest.
    pub(crate) fn there(&self, destination: Body) -> Option<Site> {
        let site = Site::at(destination)?;
        let (ship, attitude) = self.render_state();
        let station = self.station(site);
        let speed = (ship.vel - station.state(ship.t).vel).length();
        (docking::distance(&station, ship, attitude) <= docking::RANGE && speed < THERE_SPEED)
            .then_some(site)
    }

    fn goal_station(&self, destination: Body) -> Option<Station> {
        Site::at(destination).map(|s| station_of(&self.origin, s))
    }

    fn problem(&self, destination: Body, extra: f64) -> Problem {
        Problem {
            vessel: self.vessel.clone(),
            station: self.goal_station(destination),
            destination,
            extra,
        }
    }

    /// The next leg as chosen ([`Voyage::pending`]), from here. Cheap enough to ask in every
    /// frame: the estimate is computed again four times a second.
    pub fn next_leg(&self) -> NextLeg {
        let FlightConfig { g, destination, .. } = self.pending;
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

    /// Like [`Voyage::next_leg`] for any destination, computed at once.
    pub fn estimate_leg(&self, destination: Body) -> NextLeg {
        let g = self.pending.g;
        let extra = if self.docked() { DEPART_DELTA_V } else { 0.0 };
        let now = self.vessel.state();
        let (seconds, delta_v) = estimated(now, self.goal_station(destination), destination, g);
        let ship = self.vessel.ship();
        let propellant = ship.mass() * -(-(delta_v + extra) / ship.exhaust_velocity).exp_m1();
        let outlook = if self.there(destination).is_some() {
            Outlook::Here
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
    pub fn fly_there(&mut self, destination: Body) {
        self.pending.destination = destination;
        self.depart();
    }

    /// Flies on to the chosen destination with the chosen thrust, from here and now and with the
    /// propellant on board; docked, the ship leaves the port first. In the learning mode this
    /// starts a fresh journey, after a crash it is [`Voyage::press_fresh`].
    pub fn depart(&mut self) {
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
        let config = FlightConfig { date: self.clock.time(), ..self.pending };
        if let Some(site) = self.there(config.destination) {
            self.legs.refusal = Some(Refusal::Here(site));
            return;
        }
        self.new_flight.cancel();
        let stage = if docked { Stage::Check } else { Stage::Planning };
        self.ask(config, stage);
    }

    /// Takes up a leg in this stage, starting its planning thread if it has one.
    pub(crate) fn ask(&mut self, config: FlightConfig, stage: Stage) {
        let extra = if stage == Stage::Check { DEPART_DELTA_V } else { 0.0 };
        let job = (stage != Stage::Departing)
            .then(|| self.problem(config.destination, extra).spawn(config.g));
        self.legs.pending = Some(Leg { config, stage, job });
    }

    /// Whether a leg is being planned; the clock stands meanwhile.
    pub(crate) fn planning_leg(&self) -> bool {
        self.legs.pending.as_ref().is_some_and(|l| l.job.is_some())
    }

    /// Drops a leg that does not fly yet. A departure ends where it is.
    pub(crate) fn drop_leg(&mut self) {
        let Some(leg) = self.legs.pending.take() else { return };
        if leg.stage == Stage::Departing {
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
            Ok(_) if leg.stage == Stage::Check => self.leave_port(leg.config),
            Ok(flight) => self.take_leg(flight),
            Err(refusal) => {
                self.error = None;
                self.legs.refusal = Some(refusal);
            }
        }
    }

    fn leave_port(&mut self, config: FlightConfig) {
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
        self.ask(config, Stage::Departing);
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
            self.ask(leg.config, Stage::Planning);
        }
    }

    /// Puts the ship on the planned leg.
    fn take_leg(&mut self, flight: Flight) {
        self.vessel.set_max_accel(flight.config.g * G0);
        self.engage(flight);
        self.legs.flown = true;
    }

    /// Once per frame: the guard's time, the fresh journey's date and the age of the preview.
    pub(crate) fn tend_legs(&mut self, dt: f64) {
        let legs = &mut self.legs;
        legs.confirm = legs.confirm.map(|(a, left)| (a, left - dt)).filter(|c| c.1 > 0.0);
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

    /// Where a crash leads back to: `Some(true)` the last dock, `Some(false)` the loaded state.
    pub(crate) fn return_point(&self) -> Option<bool> {
        self.legs.checkpoint.as_ref().map(|c| c.dock)
    }

    /// Whether there is progress that starting over would throw away.
    fn asks(&self) -> bool {
        self.legs.flown || self.docked() || self.vessel.arrived()
    }

    /// `true` on the second press within [`CONFIRM_TIME`], otherwise it shows the hint.
    fn confirmed(&mut self, ask: Ask) -> bool {
        if self.legs.confirm.is_some_and(|c| c.0 == ask) {
            self.legs.confirm = None;
            return true;
        }
        self.legs.confirm = Some((ask, CONFIRM_TIME));
        self.show_hint(match ask {
            Ask::Restart => RESTART_HINT,
            Ask::Fresh => FRESH_HINT,
        });
        false
    }

    /// The key R. After a crash back to the last dock, or else to the start. Otherwise the journey
    /// starts over ([`Voyage::restart`]); with progress only on the second press.
    pub fn press_restart(&mut self) {
        if self.learning() {
            return self.restart();
        }
        if self.crash.is_some() {
            if !self.go_back() {
                self.restart();
            }
        } else if !self.asks() || self.confirmed(Ask::Restart) {
            self.restart();
        }
    }

    /// Shift+Enter: a fresh journey from the Earth on the chosen date with a full tank
    /// ([`Voyage::plan_new`]); with progress only on the second press.
    pub fn press_fresh(&mut self) {
        let asks = !self.learning()
            && if self.crash.is_some() { self.legs.checkpoint.is_some() } else { self.asks() };
        if !asks || self.confirmed(Ask::Fresh) {
            self.plan_new();
        }
    }

    /// Returns to the checkpoint; `false` if there is none.
    fn go_back(&mut self) -> bool {
        let Some(checkpoint) = self.legs.checkpoint.take() else { return false };
        // It was written by this very program.
        let Ok(mut back) = Voyage::from_json(&checkpoint.save) else { return false };
        back.pending = self.pending;
        back.legs.date = self.pending.date;
        back.legs.checkpoint = Some(checkpoint);
        back.journey = self.journey + 1;
        back.set_pilot(self.vessel.pilot());
        back.set_helm(self.vessel.helm());
        back.set_engine_program(self.program.clone(), self.long_burn);
        if back.clock.is_paused() {
            back.clock.toggle_pause();
        }
        *self = back;
        true
    }
}
