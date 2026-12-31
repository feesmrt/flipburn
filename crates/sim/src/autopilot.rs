//! "Flip and burn": accelerate, turn around, brake, at constant acceleration.
//!
//! Wanted are two Δv vectors in world coordinates, of the boost and of the
//! braking phase. Their lengths fix the burn times at the given acceleration,
//! their directions the attitude of the ship, which stays constant during each
//! burn; in between it coasts while turning. That makes six unknowns for six
//! conditions: position and velocity relative to the target. Newton's method
//! with a numerical Jacobian solves them under the full gravity of all bodies,
//! starting from a guess without gravity.
//!
//! The acceleration is taken as constant although the ship gets lighter, the
//! plan does not check the propellant, and the path is not checked for
//! collisions; a caller that finds one asks [`sidestep`] for a way past.

use crate::{
    Body, State, Vec3,
    attitude::{NOSE, angle_between, turn_time},
    ephemeris::{self, gravity},
    integrator::{Tolerance, dopri5, dopri5_bounded},
    vessel::Vessel,
};

/// Wanted final state relative to a body.
#[derive(Clone, Copy, Debug)]
pub struct Target {
    /// The body the offsets refer to.
    pub body: Body,
    /// Position relative to the body in m, ecliptic axes.
    pub offset: Vec3,
    /// Velocity relative to the body in m/s.
    pub velocity: Vec3,
}

impl Target {
    /// A point on a circular orbit of radius `r` in m. `radial` points from the
    /// body to the point, `normal` is the orbit normal (must not be parallel to
    /// it).
    pub fn circular_orbit(body: Body, r: f64, radial: Vec3, normal: Vec3) -> Self {
        let up = radial.normalize();
        Self {
            body,
            offset: up * r,
            velocity: normal.cross(up).normalize() * (body.mu() / r).sqrt(),
        }
    }

    /// The target at time `t`. Offset and velocity are fixed, so this is not an
    /// orbit: it only describes the arrival at one instant.
    pub fn state(&self, t: f64) -> State {
        let b = self.body.state(t);
        State { t, pos: b.pos + self.offset, vel: b.vel + self.velocity }
    }
}

/// A planned flight: boost, turn without thrust, braking burn.
#[derive(Clone, Copy, Debug)]
pub struct Plan {
    /// State at which the boost begins.
    pub start: State,
    /// Thrust acceleration in m/s².
    pub accel: f64,
    /// Duration of the turn without thrust in s.
    pub flip_time: f64,
    /// Δv of the first burn in m/s, world coordinates.
    pub boost: Vec3,
    /// Δv of the second burn in m/s, world coordinates.
    pub brake: Vec3,
    /// Way round a body: during the first half of the boost the thrust leans
    /// by this much to the side (the tangent of the angle), as a world vector
    /// across the boost. Zero for the usual flight.
    pub tilt: Vec3,
}

/// Why no plan came about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlanError {
    /// Acceleration not positive and finite, or flip time negative.
    InvalidInput,
    /// Newton's method did not converge, for instance with too little thrust.
    NoConvergence,
}

impl std::fmt::Display for PlanError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::InvalidInput => "invalid input",
            Self::NoConvergence => "no trajectory found",
        })
    }
}
impl std::error::Error for PlanError {}

/// Step attempts per phase for a trial plan of the search; a real flight needs
/// a few thousand.
const TRIAL_ATTEMPTS: u64 = 100_000;

impl Plan {
    /// Total Δv of both burns in m/s.
    pub fn delta_v(&self) -> f64 {
        self.boost.length() + self.brake.length()
    }
    /// Time from start to arrival in s.
    pub fn duration(&self) -> f64 {
        self.delta_v() / self.accel + self.flip_time
    }
    /// The three phases as (end time in s since J2000, thrust acceleration in
    /// m/s² as a world vector).
    pub fn phases(&self) -> [(f64, Vec3); 3] {
        let t1 = self.start.t + self.boost.length() / self.accel;
        let t2 = t1 + self.flip_time;
        [
            (t1, self.boost.normalize() * self.accel),
            (t2, Vec3::ZERO),
            (t2 + self.brake.length() / self.accel, self.brake.normalize() * self.accel),
        ]
    }
    /// Thrust acceleration at time `t`, zero before the start and after the
    /// end.
    pub fn thrust(&self, t: f64) -> Vec3 {
        if t < self.start.t {
            return Vec3::ZERO;
        }
        self.segments().into_iter().find(|p| t < p.0).map_or(Vec3::ZERO, |p| p.1)
    }
    /// The stretches of constant thrust as [`Plan::phases`] gives the phases,
    /// the boost in two halves: the first leans to the side by [`Plan::tilt`].
    /// Without tilt the first half is empty, so that the path is computed as
    /// without the split.
    pub fn segments(&self) -> [(f64, Vec3); 4] {
        let [(boost_end, boost), flip, brake] = self.phases();
        let (middle, leaning) = if self.tilt == Vec3::ZERO {
            (self.start.t, boost)
        } else {
            let half = self.start.t + 0.5 * (boost_end - self.start.t);
            (half, (self.boost.normalize() + self.tilt).normalize() * self.accel)
        };
        [(middle, leaning), (boost_end, boost), flip, brake]
    }
    /// Δv used up by time `t` in m/s.
    pub fn delta_v_used(&self, t: f64) -> f64 {
        let burn = |from: f64, dv: Vec3| ((t - from) * self.accel).clamp(0.0, dv.length());
        burn(self.start.t, self.boost) + burn(self.phases()[1].0, self.brake)
    }
    /// Flies the plan phase by phase with [`dopri5`], so that thrust changes
    /// fall on interval boundaries, and returns the final state.
    pub fn fly(&self, mut on_step: impl FnMut(&State)) -> State {
        let mut s = self.start;
        for (end, thrust) in self.segments() {
            s = dopri5(s, end, Tolerance::default(), |t, p| gravity(t, p) + thrust, &mut on_step);
        }
        s
    }

    /// Like [`Plan::fly`] with at most `attempts` step attempts per phase;
    /// `false` if they did not suffice.
    pub(crate) fn fly_bounded(&self, attempts: u64, mut on_step: impl FnMut(&State)) -> bool {
        let mut s = self.start;
        for (end, thrust) in self.segments() {
            let acc = |t, p| gravity(t, p) + thrust;
            let tol = Tolerance::default();
            let Some(next) = dopri5_bounded(s, end, tol, attempts, acc, &mut on_step) else {
                return false;
            };
            s = next;
        }
        true
    }

    /// Flies the plan and returns the error at its end: position (m) and
    /// velocity (m/s) minus the target. Infinite for a trial plan that cannot
    /// be flown within [`TRIAL_ATTEMPTS`]: through the middle of a body the
    /// steps shrink so far that it would take for ever.
    fn miss(&self, goal: &impl Fn(f64) -> State) -> [f64; 6] {
        let mut end = self.start;
        if !self.fly_bounded(TRIAL_ATTEMPTS, |s| end = *s) {
            return [f64::INFINITY; 6];
        }
        let goal = goal(end.t);
        let (p, v) = (end.pos - goal.pos, end.vel - goal.vel);
        [p.x, p.y, p.z, v.x, v.y, v.z]
    }

    /// The plan with unknown `i` changed by `d` m/s: 0 to 2 are the components
    /// of `boost`, 3 to 5 those of `brake`.
    fn nudge(&self, i: usize, d: f64) -> Self {
        let mut plan = *self;
        let v = if i < 3 { &mut plan.boost } else { &mut plan.brake };
        match i % 3 {
            0 => v.x += d,
            1 => v.y += d,
            _ => v.z += d,
        }
        plan
    }
}

/// Plans a flight from `start` to `target` with constant acceleration `accel`
/// (m/s²) and a turn of `flip_time` seconds.
///
/// Below about 0.1 g the method does not converge for every start date. The
/// path is not checked for collisions.
pub fn flip_and_burn(
    start: State,
    target: &Target,
    accel: f64,
    flip_time: f64,
) -> Result<Plan, PlanError> {
    solve_for(start, &|t| target.state(t), accel, flip_time)
}

/// [`flip_and_burn`] with the search of [`replan_moving_near`], from the guess
/// of [`estimate`]. Near a planet, where gravity is strong, it finds flights that
/// the guesses without gravity miss.
pub fn flip_and_burn_near(
    start: State,
    target: &Target,
    accel: f64,
    flip_time: f64,
) -> Result<Plan, PlanError> {
    let goal = |t| target.state(t);
    corrected_guess(start, &goal, accel, flip_time)
        .ok_or(PlanError::NoConvergence)
        .and_then(|guess| refine(guess, &goal, false, NEAR_STEPS, NEAR_REACH))
}

/// [`flip_and_burn`] to the state `goal` gives for the time of arrival, which
/// may move on any path.
fn solve_for(
    start: State,
    goal: &impl Fn(f64) -> State,
    accel: f64,
    flip_time: f64,
) -> Result<Plan, PlanError> {
    if !(accel.is_finite() && accel > 0.0 && flip_time.is_finite() && flip_time >= 0.0) {
        return Err(PlanError::InvalidInput);
    }
    // Full Newton steps are usually faster; damped ones also succeed when an
    // intermediate path passes close to the target body.
    let solve_from = |guess| {
        refine(guess, goal, false, FULL_STEPS, f64::INFINITY)
            .or_else(|_| refine(guess, goal, true, FULL_STEPS, f64::INFINITY))
    };
    bang_bang_guess(start, goal, accel, flip_time)
        .map_or(Err(PlanError::NoConvergence), solve_from)
        .or_else(|_| solve_from(symmetric_guess(start, goal, accel, flip_time)))
}

/// The plan like `plan` that leans by `tilt` to the side ([`Plan::tilt`]) and
/// still arrives where `goal` wants it: a path past a body that stands in the
/// way of `plan`. Newton's method starts from `plan`.
pub fn sidestep(plan: &Plan, goal: impl Fn(f64) -> State, tilt: Vec3) -> Result<Plan, PlanError> {
    let start = Plan { tilt, ..*plan };
    refine(start, &goal, false, NEAR_STEPS, NEAR_REACH)
        .or_else(|_| refine(start, &goal, true, FULL_STEPS, f64::INFINITY))
}

/// Share of the largest acceleration with which flights are replanned; the rest
/// is reserve for the control.
pub const PLAN_MARGIN: f64 = 0.95;
/// Fallbacks of [`replan`]: if the direction of approach goes through the
/// target body, gentler acceleration often turns it past.
pub const FALLBACK_MARGINS: [f64; 3] = [PLAN_MARGIN, 0.8, 0.6];
/// Flip time of new plans in s.
pub const REPLAN_FLIP_TIME: f64 = 120.0;
/// Time to settle after a turn in s.
const SETTLE_TIME: f64 = 15.0;

/// Plans anew from the current motion. The plan starts only when the ship can
/// have reached the new direction of thrust; until then it coasts.
///
/// The wait depends on the plan and the plan on the wait, so it is enlarged and
/// replanned, at most four times.
pub fn replan(vessel: &Vessel, target: &Target) -> Result<Plan, PlanError> {
    replan_for(vessel, &|t| target.state(t))
}

/// Like [`replan`] for a goal that moves, such as a place beside a station:
/// `goal` gives the target for an arrival time. Returns the plan and the target
/// at the time it arrives.
///
/// The arrival time is solved together with the burns, the goal moving along
/// while Newton's method searches. Planning to a fixed point, taking the goal
/// at the arrival and planning again would not settle for short flights: there
/// the goal moves further in the change of the flight time than the change of
/// the goal that caused it.
pub fn replan_moving(
    vessel: &Vessel,
    goal: impl Fn(f64) -> Target,
) -> Result<(Plan, Target), PlanError> {
    let plan = replan_for(vessel, &|t| goal(t).state(t))?;
    Ok((plan, goal(plan.phases()[2].0)))
}

/// [`replan_moving`] with one share `margin` of the largest acceleration and no
/// fallback to gentler ones, for a caller that checks each plan itself. The ship
/// coasts for at least `wait` s first, which lets it come round a body that is
/// in the way.
pub fn replan_moving_at(
    vessel: &Vessel,
    goal: impl Fn(f64) -> Target,
    margin: f64,
    wait: f64,
) -> Result<(Plan, Target), PlanError> {
    let plan = replan_with(vessel, &|t| goal(t).state(t), &[margin], Search::Full, wait)?;
    Ok((plan, goal(plan.phases()[2].0)))
}

/// Like [`replan_moving_at`], but Newton's method starts from the guess of
/// [`estimate`] only and gives up early. That guess is close to the solution
/// also where the guess without gravity is not, so this is tried first: a plan
/// is found in a fraction of the time, and failures cost little.
pub fn replan_moving_near(
    vessel: &Vessel,
    goal: impl Fn(f64) -> Target,
    margin: f64,
    wait: f64,
) -> Result<(Plan, Target), PlanError> {
    let plan = replan_with(vessel, &|t| goal(t).state(t), &[margin], Search::Near, wait)?;
    Ok((plan, goal(plan.phases()[2].0)))
}

/// How [`replan_with`] searches.
#[derive(Clone, Copy)]
enum Search {
    /// From the guesses without gravity, as [`flip_and_burn`].
    Full,
    /// From the guess of [`estimate`].
    Near,
}

/// Newton steps of [`replan_moving_near`]; from its guess a handful suffice.
const NEAR_STEPS: u32 = 16;
/// How far a trial change of the search from there moves the arrival at most, in
/// m. A change of 1 m/s moves it by 1,700 km after 20 days. That is no small
/// step beside a planet: the slopes come out wrong and the search creeps or
/// runs away. Much below 1 km the rounding of the flight shows instead.
const NEAR_REACH: f64 = 1e4;
/// The same for a flight that ends beside an asteroid. A few hundred kilometres from a small body
/// the arrival depends so bent on the burns that a trial of 10 km gives slopes that are a third
/// off, and the search creeps and runs out of steps.
const FINE_REACH: f64 = 1e3;
/// Newton steps of the other searches.
const FULL_STEPS: u32 = 60;

/// Pieces per burn of the rough flight in [`estimate`].
const ESTIMATE_PIECES: u32 = 24;
/// Corrections of the guess in [`estimate`].
const ESTIMATE_ROUNDS: u32 = 4;

/// Flight time in s and Δv in m/s of a flight from `start` to the state `goal`
/// gives for the arrival, without solving for the exact plan: fast enough to
/// show while the player chooses. Both are infinite if there is no such flight.
///
/// The guess without gravity is flown roughly under gravity, and what it misses
/// by is taken off the goal for the next guess.
pub fn estimate(
    start: State,
    goal: impl Fn(f64) -> State,
    accel: f64,
    flip_time: f64,
) -> (f64, f64) {
    corrected_guess(start, &goal, accel, flip_time)
        .map_or((f64::INFINITY, f64::INFINITY), |p| (p.duration(), p.delta_v()))
}

/// The guess without gravity, corrected by rough flights under gravity.
fn corrected_guess(
    start: State,
    goal: &impl Fn(f64) -> State,
    accel: f64,
    flip_time: f64,
) -> Option<Plan> {
    if !(accel.is_finite() && accel > 0.0 && flip_time.is_finite() && flip_time >= 0.0) {
        return None;
    }
    let (mut pos, mut vel) = (Vec3::ZERO, Vec3::ZERO);
    let mut result = None;
    for _ in 0..ESTIMATE_ROUNDS {
        let shifted = |t| {
            let g: State = goal(t);
            State { t, pos: g.pos - pos, vel: g.vel - vel }
        };
        let Some(plan) = bang_bang_guess(start, &shifted, accel, flip_time) else { break };
        if !(plan.delta_v().is_finite() && plan.duration().is_finite()) {
            break;
        }
        result = Some(plan);
        let end = fly_roughly(&plan);
        let wanted = goal(end.t);
        let (p, v) = (end.pos - wanted.pos, end.vel - wanted.vel);
        // Through the middle of a body the rough flight is of no use.
        if !(p.length().is_finite() && v.length() <= plan.delta_v()) {
            break;
        }
        (pos, vel) = (pos + p, vel + v);
    }
    result
}

/// The plan flown with a few fixed steps per phase, short at both ends of a
/// phase, where the ship may be close to a body.
fn fly_roughly(plan: &Plan) -> State {
    let mut s = plan.start;
    for (end, thrust) in plan.phases() {
        let (from, span) = (s.t, end - s.t);
        for k in 1..=ESTIMATE_PIECES {
            let u = f64::from(k) / f64::from(ESTIMATE_PIECES);
            let to = from + span * (0.5 - 0.5 * (std::f64::consts::PI * u).cos());
            s = runge_kutta(s, to - s.t, |t, p| gravity(t, p) + thrust);
        }
    }
    s
}

/// One classical Runge-Kutta step of `h` s.
fn runge_kutta(s: State, h: f64, acc: impl Fn(f64, Vec3) -> Vec3) -> State {
    let half = 0.5 * h;
    let a1 = acc(s.t, s.pos);
    let v2 = s.vel + a1 * half;
    let a2 = acc(s.t + half, s.pos + s.vel * half);
    let v3 = s.vel + a2 * half;
    let a3 = acc(s.t + half, s.pos + v2 * half);
    let v4 = s.vel + a3 * h;
    let a4 = acc(s.t + h, s.pos + v3 * h);
    State {
        t: s.t + h,
        pos: s.pos + (s.vel + (v2 + v3) * 2.0 + v4) * (h / 6.0),
        vel: s.vel + (a1 + (a2 + a3) * 2.0 + a4) * (h / 6.0),
    }
}

fn replan_for(vessel: &Vessel, goal: &impl Fn(f64) -> State) -> Result<Plan, PlanError> {
    replan_with(vessel, goal, &FALLBACK_MARGINS, Search::Full, 0.0)
        .or_else(|_| replan_with(vessel, goal, &FALLBACK_MARGINS, Search::Near, 0.0))
}

/// The first of `margins` for which a plan is found, after `wait` s and the time to turn.
fn replan_with(
    vessel: &Vessel,
    goal: &impl Fn(f64) -> State,
    margins: &[f64],
    search: Search,
    wait: f64,
) -> Result<Plan, PlanError> {
    let limits = vessel.limits();
    let now = vessel.state();
    let nose = vessel.attitude().rotate(NOSE);
    // Stop the current rotation and take back what it turned meanwhile.
    let stop = 2.0 * vessel.rates().length() / limits.accel;
    let mut delay = stop + SETTLE_TIME + wait;
    let mut round = 0;
    loop {
        let start = dopri5(now, now.t + delay, Tolerance::default(), gravity, |_| {});
        let mut result = Err(PlanError::NoConvergence);
        for margin in margins {
            let accel = margin * vessel.max_accel();
            let flip = REPLAN_FLIP_TIME;
            result = result.or_else(|_| match search {
                Search::Full => solve_for(start, goal, accel, flip),
                Search::Near => corrected_guess(start, goal, accel, flip)
                    .ok_or(PlanError::NoConvergence)
                    .and_then(|guess| refine(guess, goal, false, NEAR_STEPS, NEAR_REACH)),
            });
            if result.is_ok() {
                break;
            }
        }
        let plan = result?;
        let need = stop + turn_time(angle_between(nose, plan.boost), limits) + SETTLE_TIME;
        round += 1;
        if need <= delay || round == 4 {
            return Ok(plan);
        }
        delay = need + 5.0;
    }
}

/// Newton's method with a numerical Jacobian matrix, whose trial changes move
/// the arrival by at most about `reach` m.
fn refine(
    mut plan: Plan,
    goal: &impl Fn(f64) -> State,
    damped: bool,
    steps: u32,
    reach: f64,
) -> Result<Plan, PlanError> {
    let arrival = goal(plan.phases()[2].0);
    let beside_asteroid = Body::SMALL
        .into_iter()
        .any(|body| (arrival.pos - body.position(arrival.t)).length() < ephemeris::reach(body));
    let reach = if beside_asteroid { reach.min(FINE_REACH) } else { reach };
    for _ in 0..steps {
        let miss = plan.miss(goal);
        let (p, v) = split(miss);
        if !(p.is_finite() && v.is_finite()) {
            return Err(PlanError::NoConvergence);
        }
        // 10 m and 1 cm/s are enough; the control deals with the rest later.
        if p < 10.0 && v < 0.01 {
            return Ok(plan);
        }
        // Finite differences: change each unknown by at most 1 m/s and fly the
        // plan again.
        let d = (reach / plan.duration()).min(1.0);
        let mut m = [[0.0; 7]; 6];
        for col in 0..6 {
            let shifted = plan.nudge(col, d).miss(goal);
            for (row, line) in m.iter_mut().enumerate() {
                line[col] = (shifted[row] - miss[row]) / d;
            }
        }
        for row in 0..6 {
            m[row][6] = -miss[row];
            // Bring the rows to comparable size.
            let scale = m[row][..6].iter().fold(0.0_f64, |a, x| a.max(x.abs()));
            m[row].iter_mut().for_each(|x| *x /= scale);
        }
        let step = solve(m).ok_or(PlanError::NoConvergence)?;
        // A step is limited to half the Δv of the plan. Near the target the
        // gravity field is strongly non-linear, so the damped variant halves
        // the step until it really reduces the error.
        let norm = step.iter().map(|x| x * x).sum::<f64>().sqrt();
        let mut damping = (0.5 * plan.delta_v() / norm).min(1.0);
        let current = merit(miss);
        plan = loop {
            let trial = step.iter().enumerate().fold(plan, |q, (i, d)| q.nudge(i, d * damping));
            if !damped || merit(trial.miss(goal)) < current {
                break trial;
            }
            damping *= 0.5;
            if damping < 1e-4 {
                return Err(PlanError::NoConvergence);
            }
        };
    }
    Err(PlanError::NoConvergence)
}

/// Weighted error: 1 m/s counts as much as 10 km.
fn merit(m: [f64; 6]) -> f64 {
    let (p, v) = split(m);
    p + 1e4 * v
}

/// Lengths of the position and the velocity error.
fn split(m: [f64; 6]) -> (f64, f64) {
    (Vec3::new(m[0], m[1], m[2]).length(), Vec3::new(m[3], m[4], m[5]).length())
}

/// Initial guess without gravity for any initial velocity.
///
/// With `b1 + b2 = Δv(T)`, `t1 = |b1|/a`, `t2 = |b2|/a` and `T = t1 + flip +
/// t2` the position gives `b1 = (2d - Δv·t2) / (T + flip)` with `d = target(T)
/// - p0 - v0·T`. Then `|Δv - b1| = a·t2` is quadratic in `t2`; the total time
/// `T` is found by bisection.
fn bang_bang_guess(
    start: State,
    goal: &impl Fn(f64) -> State,
    accel: f64,
    flip_time: f64,
) -> Option<Plan> {
    // Excess of burn and flip time over `total`, along with the boost phase.
    let eval = |total: f64| {
        let goal = goal(start.t + total);
        let dv = goal.vel - start.vel;
        let d = goal.pos - start.pos - start.vel * total;
        let k = total + flip_time;
        let a = dv * k - d * 2.0;
        let c = (accel * k).powi(2) - dv.dot(dv);
        if c <= 0.0 {
            return (f64::INFINITY, Vec3::ZERO, dv);
        }
        let b = a.dot(dv);
        let t2 = (b + (b * b + c * a.dot(a)).sqrt()) / c;
        let boost = (d * 2.0 - dv * t2) * (1.0 / k);
        (boost.length() / accel + t2 + flip_time - total, boost, dv)
    };
    // Widen the interval until the time suffices, then bisect.
    let (mut low, mut high) = (flip_time, flip_time + 1.0);
    while eval(high).0 > 0.0 {
        (low, high) = (high, high * 1.1 + 1.0);
        if high > 1e9 {
            return None;
        }
    }
    for _ in 0..50 {
        let mid = 0.5 * (low + high);
        if eval(mid).0 > 0.0 {
            low = mid;
        } else {
            high = mid;
        }
    }
    let (_, boost, dv) = eval(high);
    Some(Plan { start, accel, flip_time, boost, brake: dv - boost, tilt: Vec3::ZERO })
}

/// Substitute guess for starts almost at rest: fixed-point iteration on `t =
/// 2·√(d(t)/a)`.
fn symmetric_guess(start: State, goal: &impl Fn(f64) -> State, accel: f64, flip_time: f64) -> Plan {
    let mut burn = 0.0;
    let mut dir = Vec3::ZERO;
    let mut dv = Vec3::ZERO;
    for _ in 0..50 {
        let total = burn + flip_time;
        let goal = goal(start.t + total);
        dv = goal.vel - start.vel;
        let d = goal.pos - start.pos - (start.vel + goal.vel) * (0.5 * total);
        dir = d.normalize();
        burn = 2.0 * (d.length() / accel).sqrt();
    }
    let half = dir * (0.5 * burn * accel);
    let (boost, brake) = (half + dv * 0.5, -half + dv * 0.5);
    Plan { start, accel, flip_time, boost, brake, tilt: Vec3::ZERO }
}

/// Gaussian elimination with partial pivoting on the augmented 6×7 matrix;
/// `None` if it is singular.
fn solve(mut m: [[f64; 7]; 6]) -> Option<[f64; 6]> {
    for c in 0..6 {
        let pivot = (c..6).max_by(|&a, &b| m[a][c].abs().total_cmp(&m[b][c].abs()))?;
        m.swap(c, pivot);
        if m[c][c].abs() < 1e-14 || !m[c][c].is_finite() {
            return None;
        }
        let pivot_row = m[c];
        for row in m.iter_mut().skip(c + 1) {
            let f = row[c] / pivot_row[c];
            row.iter_mut().zip(pivot_row).for_each(|(x, p)| *x -= f * p);
        }
    }
    let mut x = [0.0; 6];
    for r in (0..6).rev() {
        let sum: f64 = (r + 1..6).map(|c| m[r][c] * x[c]).sum();
        x[r] = (m[r][6] - sum) / m[r][r];
    }
    Some(x)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{G0, time::from_date};

    /// Departures from the orbit around Jupiter, three weeks and more at low thrust: with trial
    /// changes of 1 m/s only 5 of these 24 were found.
    #[test]
    fn long_flights_from_jupiter_are_found() {
        let x = Vec3::new(1.0, 0.0, 0.0);
        for k in 0..6 {
            let t = from_date(2028, 2, 1) + f64::from(k) * 2.63 * 365.25 * 86_400.0;
            let start = Target::circular_orbit(Body::Jupiter, 1_882_700e3, x, Vec3::Z).state(t);
            for (body, r) in [(Body::Venus, 40_000e3), (Body::Mercury, 20_000e3)] {
                let side = (body.state(t).pos - start.pos).cross(Vec3::Z);
                let target = Target::circular_orbit(body, r, side, Vec3::Z);
                let goal = |t| target.state(t);
                for g in [0.05, 0.1] {
                    let label = format!("{body:?}, {k}, {g}");
                    let guess =
                        corrected_guess(start, &goal, PLAN_MARGIN * g * G0, 120.0).expect(&label);
                    let plan = refine(guess, &goal, false, NEAR_STEPS, NEAR_REACH).expect(&label);
                    // Flown again, the plan really ends there.
                    let end = plan.fly(|_| {});
                    let off = (end.pos - target.state(end.t).pos).length();
                    assert!(off < 10.0, "{label}: {off} m");
                }
            }
        }
    }
}
