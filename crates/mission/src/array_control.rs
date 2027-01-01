//! The solar arrays run by a program (learning mode, chapter 7): what the program is told, what
//! it may command, and the exercise in which its work is checked.
//!
//! In the learning mode nothing folds or turns by itself. A program ([`ArrayProgram`]) says at
//! every control step whether the arrays are to be out and how fast each motor turns; the ship
//! only keeps to the speed of the motor, turns the arrays home while folding and never lets the
//! battery run empty. All of this advances with the control steps, so neither frame rate nor time
//! warp change it.
//!
//! The exercise ([`EXERCISE_TIME`] seconds) rolls the ship slowly, puts a shadow in front of the
//! Sun and pretends a burn, so that it can be seen within a minute or so whether the program
//! opens, turns and folds.

use crate::{Voyage, power::Power};
use sim::{Quat, Vec3, clock::TICKS_PER_SECOND, solar};

/// Fastest a program can turn an array about its mast, degrees per second.
pub const MOTOR_MAX: f64 = 15.0;
/// Above this acceleration (in g) the arrays belong in their boxes.
pub const THRUST_LIMIT_G: f64 = 0.05;
/// Charge of the ship battery when the chapter is reached, J (36 kWh, what chapter 1 left).
pub const START_ENERGY: f64 = 36.0 * 3.6e6;
/// In the learning mode the battery never runs below this, J (4.5 kWh).
pub const FLOOR_ENERGY: f64 = 4.5 * 3.6e6;

/// What the ship is doing, as the program is told.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Situation {
    /// Drive off, nothing around.
    Cruise,
    /// The main engine is burning with this acceleration in g.
    Thrust(f64),
    /// Docking or docked.
    Docking,
    /// Rocks are around.
    Alarm,
}

/// One array as the program sees it; degrees about its mast.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reading {
    /// Where the cells point now, -180 to 180.
    pub turn: f64,
    /// Where they would catch the most light, -180 to 180.
    pub sun: f64,
}

/// What a program commanded for one control step.
#[derive(Clone, Debug, PartialEq)]
pub struct Command {
    /// The arrays are to be out.
    pub open: bool,
    /// Speed of each motor in degrees per second.
    pub motors: Vec<f64>,
}

/// The player's control of the arrays.
pub trait ArrayProgram: Send + Sync {
    /// Whether the arrays are to be out; `None` without an answer.
    fn open(&self, situation: Situation) -> Option<bool>;
    /// The speed of every motor, degrees per second; `None` without an answer.
    fn motors(&self, arrays: &[Reading]) -> Option<Vec<f64>>;
}

/// The values are rounded to a tenth of a degree: a ship at rest asks the same question again and
/// again, which costs nothing, even at a high time warp.
fn tenth(x: f64) -> f64 {
    (x * 10.0).round() / 10.0
}

/// What the program sees of arrays turned by `turns` with the Sun at `sun` (body frame).
pub fn readings(ship: sim::ShipId, turns: &[f64], sun: Vec3) -> Vec<Reading> {
    ship.spec()
        .arrays
        .iter()
        .zip(turns)
        .map(|(array, &turn)| {
            let best = solar::best_turn(array.azimuth, sun).unwrap_or(turn);
            Reading { turn: tenth(turn.to_degrees()), sun: tenth(best.to_degrees()) }
        })
        .collect()
}

/// Angle between an array's cells and the Sun, degrees.
pub fn sun_angle(azimuth: f64, turn: f64, sun: Vec3) -> f64 {
    tenth(solar::normal(azimuth, turn).dot(sun).clamp(-1.0, 1.0).acos().to_degrees())
}

/// The sunlight on the arrays, as the display of the learning mode shows it.
#[derive(Clone, Debug, PartialEq)]
pub struct Sunlight {
    /// Area of each array in m² and how far its cells point past the Sun, degrees.
    pub arrays: Vec<(f64, f64)>,
    /// Distance to the Sun in AU.
    pub distance: f64,
    /// Share of the Sun hidden.
    pub shadow: f64,
    /// Reactor or station supply the ship: the arrays do not matter.
    pub supplied: bool,
    /// What the arrays really give just now, W.
    pub solar: f64,
}

/// Seconds the exercise takes.
pub const EXERCISE_TIME: f64 = 75.0;
/// Angle of the Sun off the nose in the exercise, degrees.
const TILT: f64 = 55.0;
/// Roll of the ship in the exercise, degrees per second.
const ROLL: f64 = 3.0;
/// The shadow of the exercise, from and to, s.
const SHADOW: (f64, f64) = (28.0, 34.0);
/// The pretended burn, from and to, s, and its acceleration in g.
const BURN: (f64, f64) = (34.0, 48.0);
const BURN_G: f64 = 0.3;
/// Times at which the arrays have to be out and facing the Sun.
const FACING: [(f64, f64); 2] = [(22.0, 28.0), (69.0, 75.0)];
/// Time at which they have to be folded.
const FOLDED: (f64, f64) = (46.5, 48.0);
/// Share of the best possible power they have to reach while they should face the Sun.
const ENOUGH: f64 = 0.97;

/// The phase of the exercise, for the display.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// The arrays open and find the Sun.
    Start,
    /// The ship rolls; the arrays follow.
    Roll,
    /// A shadow.
    Shadow,
    /// The drive pretends to burn.
    Burn,
}

/// The exercise that is running.
#[derive(Clone, Debug)]
pub struct Exercise {
    /// Tick of the ship at which it began.
    start: u64,
    /// Body to world at no roll.
    base: Quat,
    /// The attitude to return to.
    before: Quat,
    samples: Record,
}

/// What was seen.
#[derive(Clone, Copy, Debug, Default)]
struct Record {
    facing: u32,
    not_out: u32,
    /// Sum of the share of the best power, over the samples while out.
    power: f64,
    out_samples: u32,
    burning: u32,
    open_in_burn: u32,
    /// Sum of all motor speeds asked for.
    moved: f64,
}

/// Why an exercise was not passed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flaw {
    /// The arrays were not out although there was nothing in the way.
    NotOpen,
    /// They were still out during the burn.
    OpenInBurn,
    /// The motors never ran.
    NotTurned,
    /// The arrays turned away from the Sun.
    Away,
    /// They followed too slowly or stopped short.
    Lagging,
}

/// How an exercise went.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Report {
    /// Share of the best possible power while the arrays should face the Sun, percent.
    pub percent: u32,
    /// Enough of everything.
    pub passed: bool,
    /// Why not, if not passed.
    pub flaw: Option<Flaw>,
}

fn within(t: f64, (from, to): (f64, f64)) -> bool {
    t > from && t <= to
}

impl Record {
    fn report(&self) -> Report {
        let power = self.power / f64::from(self.out_samples.max(1));
        let percent = (power.max(0.0) * 100.0).round() as u32;
        let flaw = if self.not_out * 4 > self.facing {
            Some(Flaw::NotOpen)
        } else if self.open_in_burn > 0 {
            Some(Flaw::OpenInBurn)
        } else if power >= ENOUGH {
            None
        } else if self.moved == 0.0 {
            Some(Flaw::NotTurned)
        } else if power < 0.3 {
            Some(Flaw::Away)
        } else {
            Some(Flaw::Lagging)
        };
        Report { percent, passed: flaw.is_none(), flaw }
    }
}

impl Exercise {
    /// Begins at tick `start` with the Sun in the world direction `sun`; `before` is the
    /// attitude that comes back afterwards.
    pub(crate) fn new(start: u64, sun: Vec3, before: Quat) -> Self {
        let side = sun.cross(Vec3::Z).normalize();
        let (s, c) = TILT.to_radians().sin_cos();
        let nose = sun * c + side * s;
        let left = (sun - nose * c) * (1.0 / s);
        let base = Quat::look_along(nose, nose.cross(left));
        Self { start, base, before, samples: Record::default() }
    }

    /// Seconds flown at tick `ticks`.
    pub fn time(&self, ticks: u64) -> f64 {
        ticks.saturating_sub(self.start) as f64 / f64::from(TICKS_PER_SECOND)
    }

    /// Attitude and body rates of the ship at tick `ticks`.
    pub(crate) fn motion(&self, ticks: u64) -> (Quat, Vec3) {
        let half = -(ROLL * self.time(ticks)).to_radians() / 2.0;
        let roll = Quat { w: half.cos(), x: half.sin(), y: 0.0, z: 0.0 };
        ((self.base * roll).normalize(), Vec3::new(-ROLL.to_radians(), 0.0, 0.0))
    }

    /// The pretended shadow (share of the Sun hidden) and burn (in g) at tick `ticks`.
    pub(crate) fn pretend(&self, ticks: u64) -> (f64, Option<f64>) {
        let t = self.time(ticks);
        let covered = if within(t, SHADOW) { 1.0 } else { 0.0 };
        (covered, within(t, BURN).then_some(BURN_G))
    }

    /// The phase at tick `ticks`.
    pub fn phase(&self, ticks: u64) -> Phase {
        let t = self.time(ticks);
        if within(t, SHADOW) {
            Phase::Shadow
        } else if within(t, BURN) {
            Phase::Burn
        } else if t <= FACING[0].0 || within(t, (BURN.1, FACING[1].0)) {
            Phase::Start
        } else {
            Phase::Roll
        }
    }

    /// One control step that ended at `ticks` with the arrays as `power` has them.
    pub(crate) fn watch(&mut self, ticks: u64, power: &Power, sun: Vec3) {
        let t = self.time(ticks);
        let record = &mut self.samples;
        if let Some(command) = power.command() {
            record.moved += command.motors.iter().map(|m| m.abs()).sum::<f64>();
        }
        if FACING.iter().any(|&w| within(t, w)) {
            record.facing += 1;
            if power.share() < 1.0 {
                record.not_out += 1;
            } else {
                let (mut got, mut best) = (0.0, 0.0);
                for (array, &turn) in power.ship().spec().arrays.iter().zip(power.turns()) {
                    got += array.area * solar::normal(array.azimuth, turn).dot(sun);
                    best += array.area * solar::mast(array.azimuth).cross(sun).length();
                }
                record.power += got / best;
                record.out_samples += 1;
            }
        }
        if within(t, FOLDED) {
            record.burning += 1;
            if power.share() > 0.0 {
                record.open_in_burn += 1;
            }
        }
    }

    /// Whether the time is up.
    pub(crate) fn over(&self, ticks: u64) -> bool {
        self.time(ticks) >= EXERCISE_TIME
    }

    pub(crate) fn finish(&self) -> (Report, Quat) {
        (self.samples.report(), self.before)
    }
}

impl Voyage {
    /// The program behind the arrays of the learning mode. Handing over the same one again
    /// changes nothing, so it may be done every frame.
    pub fn set_array_program(&mut self, program: Option<std::sync::Arc<dyn ArrayProgram>>) {
        let address = |p: &Option<std::sync::Arc<dyn ArrayProgram>>| {
            p.as_ref().map(|p| std::sync::Arc::as_ptr(p).cast::<()>())
        };
        if address(&self.array_program) != address(&program) {
            self.array_program = program;
            self.power.forget_command();
            // Asked at once, as after the last step: after loading a save the next step then
            // gets the same command as if the game had gone on.
            if self.array_program.is_some() && self.arrays_running() {
                let env = self.power_env(self.vessel.state(), self.vessel.attitude());
                self.power.ask_now(&env, self.array_program.as_deref());
            }
        }
    }

    /// What the sunlight on the arrays depends on just now.
    pub fn sunlight(&self) -> Sunlight {
        let env = self.power_env(self.vessel.state(), self.vessel.attitude());
        let sun = env.sun();
        let arrays = self.ship_id().spec().arrays.iter().zip(self.power.turns());
        Sunlight {
            arrays: arrays.map(|(a, &turn)| (a.area, sun_angle(a.azimuth, turn, sun))).collect(),
            distance: (env.pos.length() / sim::AU * 1000.0).round() / 1000.0,
            shadow: (env.covered * 100.0).round() / 100.0,
            supplied: self.vessel.main_engine() > 0.0 || env.docked,
            solar: self.power.solar(&env),
        }
    }

    /// Whether the arrays and the ship battery run: always, in the learning mode from its chapter
    /// about them on.
    pub fn arrays_running(&self) -> bool {
        !self.story() || self.systems.is_some_and(|s| s.arrays)
    }

    /// The exercise that is running.
    pub fn exercise(&self) -> Option<&Exercise> {
        self.exercise.as_ref()
    }

    /// Starts the exercise for the arrays. `false` if it cannot run now: chapter not reached,
    /// the ship destroyed, docking, a burn or an autopilot at work, or rocks around.
    pub fn start_exercise(&mut self) -> bool {
        let free = self.vessel.docking().is_none()
            && !matches!(self.mode(), sim::Mode::Autopilot | sim::Mode::Orbit | sim::Mode::Program)
            && !self.departing()
            && !self.is_replanning()
            && !self.defence.running()
            && self.vessel.docked().is_none()
            && self.engine().burning().is_none()
            && self.vessel.main_engine() == 0.0;
        if !self.story() || !self.arrays_running() || self.crash.is_some() || !free {
            return false;
        }
        self.stop_exercise();
        self.coast();
        let ticks = self.vessel.ticks();
        let sun = (-self.vessel.state().pos).normalize();
        let exercise = Exercise::new(ticks, sun, self.vessel.attitude());
        let (attitude, rates) = exercise.motion(ticks);
        self.vessel.set_motion(attitude, rates);
        self.exercise = Some(exercise);
        self.exercise_report = None;
        true
    }

    /// Ends the exercise without a report; the ship lies as before.
    pub fn stop_exercise(&mut self) {
        if let Some(exercise) = self.exercise.take() {
            self.vessel.set_motion(exercise.before, Vec3::ZERO);
        }
    }

    /// How the exercise went that ended since the last call, if one did.
    pub fn take_exercise_report(&mut self) -> Option<Report> {
        self.exercise_report.take()
    }

    /// Before a control step: the roll of the exercise.
    pub(crate) fn drive_exercise(&mut self) {
        if let Some(exercise) = &self.exercise {
            let (attitude, rates) = exercise.motion(self.vessel.ticks());
            self.vessel.set_motion(attitude, rates);
        }
    }

    /// After the arrays have taken a step: what the exercise saw, and its end.
    pub(crate) fn watch_exercise(&mut self) {
        let ticks = self.vessel.ticks();
        let sun = self.power_env(self.vessel.state(), self.vessel.attitude()).sun();
        let Some(exercise) = &mut self.exercise else { return };
        exercise.watch(ticks, &self.power, sun);
        if exercise.over(ticks) {
            let (report, before) = exercise.finish();
            self.exercise = None;
            self.exercise_report = Some(report);
            self.vessel.set_motion(before, Vec3::ZERO);
        }
    }
}
