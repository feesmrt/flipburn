//! The engine program during a system failure: the player's program sets the thrust in every
//! control step, together with a simple temperature model. The flight physics in `sim` knows
//! nothing about it.
//!
//! Time is counted in clock ticks of 1/64 s, temperature in °C, thrust from 0 to 1 and speed in
//! m/s. The temperature follows its goal exponentially, so the result does not depend on the step
//! size.

use sim::clock::TICKS_PER_SECOND;
use std::fmt::Debug;

/// The program behind the engine. The answer may depend only on the values of the call, as with
/// [`sim::vessel::Helm`]; `None`: no answer.
pub trait Program: Send + Sync + Debug {
    /// Thrust 0 to 1 at this speed gained since ignition and this goal in m/s and this temperature
    /// in °C.
    fn thrust(&self, gained: f64, goal: f64, temperature: f64) -> Option<f64>;
}

/// Temperature without thrust in °C.
pub const COLD: f64 = 20.0;
/// What full thrust adds to [`COLD`] in °C.
pub const HEAT: f64 = 1380.0;
/// Time constant in s.
pub const TAU: f64 = 20.0;
/// From this temperature (°C) the protection shuts down; it only ignites again below [`RESTART`].
pub const LIMIT: f64 = 1000.0;
/// Below this temperature (°C) the engine can be ignited again after a shutdown.
pub const RESTART: f64 = 600.0;
/// From this temperature (°C) on the display warns.
pub const WARM: f64 = 850.0;
/// The goals in seconds of full acceleration: the short one stays cool at full thrust, the long one
/// is twice as far as full thrust gets before the shutdown (24.8 s).
pub const SHORT: f64 = 15.0;
/// The long goal in seconds of full acceleration, see [`SHORT`].
pub const LONG: f64 = 50.0;
/// This long 0.0 at the goal ends the program, in ticks (3 s).
const QUIET: u64 = 3 * TICKS_PER_SECOND as u64;
/// This long the display still shows a finished run, in ticks (10 s).
const SHOWN: u64 = 10 * TICKS_PER_SECOND as u64;

/// The temperature (°C) after `seconds` of constant thrust, starting at `from`; exact, so the step
/// size changes nothing.
pub fn temperature(from: f64, thrust: f64, seconds: f64) -> f64 {
    let goal = COLD + HEAT * thrust;
    goal + (from - goal) * (-seconds / TAU).exp()
}

/// Why a run is over.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    /// The goal is reached and the program keeps quiet.
    Done,
    /// Aborted or taken over by hand.
    Abort,
    /// Protective shutdown.
    Overheat,
}

/// One run of the program from ignition.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Burn {
    /// Speed gained from the actual thrust in m/s; gravity does not count.
    pub gained: f64,
    /// Speed to be gained in m/s.
    pub goal: f64,
    /// Ignited with the long goal.
    pub long: bool,
    /// Thrust in the last step, 0 to 1.
    pub thrust: f64,
    /// Duration in ticks.
    pub ticks: u64,
    /// Highest temperature in °C.
    pub peak: f64,
    /// Why the run ended; `None` while it is running.
    pub end: Option<End>,
    /// The program asked for 0.0 in the last step.
    pub(crate) rest: bool,
}

impl Burn {
    /// Duration of the run in s.
    pub fn seconds(&self) -> f64 {
        self.ticks as f64 / f64::from(TICKS_PER_SECOND)
    }

    /// Speed beyond the goal in m/s, otherwise 0.
    pub fn over(&self) -> f64 {
        (self.gained - self.goal).max(0.0)
    }
}

/// Temperature and run of the main engine.
#[derive(Clone, Debug)]
pub struct Engine {
    pub(crate) temperature: f64,
    /// The running or the last run.
    pub(crate) burn: Option<Burn>,
    /// How long the program has been quiet at the goal, in ticks.
    pub(crate) quiet: u64,
    /// Since the end of the run, in ticks.
    pub(crate) idle: u64,
    /// After a protective shutdown, until it is cool enough.
    pub(crate) locked: bool,
    /// Finished runs that nobody has collected yet.
    pub(crate) finished: Vec<Burn>,
}

impl Default for Engine {
    fn default() -> Self {
        Self { temperature: COLD, burn: None, quiet: 0, idle: 0, locked: false, finished: vec![] }
    }
}

impl Engine {
    /// Current temperature in °C.
    pub fn temperature(&self) -> f64 {
        self.temperature
    }

    /// Still too hot to ignite after the protective shutdown.
    pub fn locked(&self) -> bool {
        self.locked
    }

    /// The run that is going on, if any.
    pub fn burning(&self) -> Option<Burn> {
        self.burn.filter(|b| b.end.is_none())
    }

    /// For the display: the running run, the last one for a short while, and as long as it cannot
    /// be ignited again.
    pub fn shown(&self) -> Option<Burn> {
        self.burn.filter(|b| b.end.is_none() || self.idle < SHOWN || self.locked)
    }

    /// Hands out the finished runs and forgets them.
    pub fn take_finished(&mut self) -> Vec<Burn> {
        std::mem::take(&mut self.finished)
    }

    /// Ignites with a goal in m/s; `long` marks the long goal. Replaces a running run without
    /// finishing it.
    pub fn start(&mut self, goal: f64, long: bool) {
        self.quiet = 0;
        self.burn = Some(Burn {
            gained: 0.0,
            goal,
            long,
            thrust: 0.0,
            ticks: 0,
            peak: self.temperature,
            end: None,
            rest: false,
        });
    }

    /// Ends the running run; without one nothing happens.
    pub fn stop(&mut self, end: End) {
        let Some(burn) = self.burn.as_mut().filter(|b| b.end.is_none()) else { return };
        (burn.end, burn.thrust) = (Some(end), 0.0);
        self.finished.push(*burn);
        self.idle = 0;
    }

    /// Asks the program for the thrust of the next step. No answer, or no finite one, is thrust 0.
    pub fn ask(&mut self, program: Option<&dyn Program>) -> f64 {
        let temperature = self.temperature;
        let Some(burn) = self.burn.as_mut().filter(|b| b.end.is_none()) else { return 0.0 };
        let answer = program
            .and_then(|p| p.thrust(burn.gained, burn.goal, temperature))
            .filter(|t| t.is_finite())
            .map(|t| t.clamp(0.0, 1.0));
        burn.thrust = answer.unwrap_or(0.0);
        burn.rest = answer == Some(0.0);
        burn.thrust
    }

    /// One flown step of `ticks` ticks with a full-thrust acceleration of `max_accel` in m/s^2;
    /// `fuel`: the thrust from [`Engine::ask`] arrived. `true` if the run ends with it.
    pub fn step(&mut self, max_accel: f64, ticks: u64, fuel: bool) -> bool {
        let seconds = ticks as f64 / f64::from(TICKS_PER_SECOND);
        let thrust = self.burning().map_or(0.0, |b| if fuel { b.thrust } else { 0.0 });
        self.temperature = temperature(self.temperature, thrust, seconds);
        self.locked &= self.temperature >= RESTART;
        self.idle = self.idle.saturating_add(ticks);
        let Some(burn) = self.burn.as_mut().filter(|b| b.end.is_none()) else { return false };
        burn.gained += thrust * max_accel * seconds;
        burn.ticks += ticks;
        burn.peak = burn.peak.max(self.temperature);
        let quiet = burn.rest && burn.gained >= burn.goal;
        self.quiet = if quiet { self.quiet + ticks } else { 0 };
        let end = if self.temperature >= LIMIT {
            self.locked = true;
            End::Overheat
        } else if self.quiet >= QUIET {
            End::Done
        } else {
            return false;
        };
        self.stop(end);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug)]
    struct Fixed(f64);
    impl Program for Fixed {
        fn thrust(&self, _: f64, _: f64, _: f64) -> Option<f64> {
            Some(self.0)
        }
    }

    fn run(program: &dyn Program, step: u64, ticks: u64) -> Engine {
        let mut engine = Engine::default();
        engine.start(1e9, false);
        for _ in 0..ticks / step {
            engine.ask(Some(program));
            engine.step(3.0, step, true);
        }
        engine
    }

    #[test]
    fn temperature_follows_the_closed_solution_at_any_step() {
        for thrust in [0.0, 0.3, 0.7] {
            let goal = 20.0 + 1380.0 * thrust;
            for step in [1, 8, 64] {
                let engine = run(&Fixed(thrust), step, 64 * 40);
                let exact = goal + (20.0 - goal) * f64::exp(-40.0 / 20.0);
                assert!((engine.temperature() - exact).abs() < 1e-9, "{thrust} {step}");
            }
        }
        // Cooling without a run: the same.
        assert!((temperature(1000.0, 0.0, 20.0) - (20.0 + 980.0 / 1f64.exp())).abs() < 1e-9);
    }

    #[test]
    fn full_thrust_from_cold_trips_after_almost_25_seconds() {
        // 20 ln(1380 / 400)
        let exact = 20.0 * (1380.0_f64 / 400.0).ln();
        let mut engine = run(&Fixed(1.0), 8, 64 * 60);
        let burn = engine.take_finished()[0];
        assert_eq!(burn.end, Some(End::Overheat));
        assert!(burn.seconds() >= exact && burn.seconds() < exact + 0.125, "{}", burn.seconds());
        assert!((burn.gained - 3.0 * burn.seconds()).abs() < 1e-9);
        // 0.71 would work permanently.
        let engine = run(&Fixed(0.71), 8, 64 * 1000);
        assert!(engine.burning().is_some() && engine.temperature() < LIMIT);
    }

    #[test]
    fn answers_are_limited_and_missing_ones_are_off() {
        for (answer, thrust) in [(7.0, 1.0), (-3.0, 0.0), (f64::NAN, 0.0), (f64::INFINITY, 0.0)] {
            let mut engine = Engine::default();
            engine.start(0.0, false);
            assert_eq!(engine.ask(Some(&Fixed(answer))), thrust, "{answer}");
        }
        let mut engine = Engine::default();
        engine.start(0.0, false);
        assert_eq!(engine.ask(None), 0.0);
        // Without an answer nothing ends by itself.
        for _ in 0..1000 {
            engine.ask(None);
            assert!(!engine.step(3.0, 8, true));
        }
    }

    #[test]
    fn three_quiet_seconds_at_the_goal_end_it_and_heat_locks_until_600() {
        let mut engine = Engine::default();
        engine.start(0.0, false);
        for i in 1..=24 {
            engine.ask(Some(&Fixed(0.0)));
            assert_eq!(engine.step(3.0, 8, true), i == 24);
        }
        assert_eq!(engine.take_finished()[0].end, Some(End::Done));
        assert!(!engine.locked());
        // After 10 s the display disappears.
        assert!(engine.shown().is_some());
        engine.step(3.0, SHOWN, true);
        assert!(engine.shown().is_none());

        let mut engine = run(&Fixed(1.0), 8, 64 * 30);
        assert!(engine.locked());
        let mut waited = 0;
        while engine.locked() {
            engine.step(3.0, 8, true);
            waited += 1;
        }
        assert!(engine.temperature() < RESTART);
        // 20 ln(980 / 580) = 10.5 s, minus the 5 s cooled since then.
        assert!(f64::from(waited) * 0.125 < 10.6);
    }
}
