//! The solar arrays in flight and the battery they charge.
//!
//! With the main engine on the reactor supplies the ship and charges the battery, and docked the
//! station does. Otherwise the arrays and the battery supply it. The arrays unfold in 12 s and
//! turn about their masts towards the Sun; they fold by themselves where they would be in the way
//! ([`Forced`]) and go back to what the player chose afterwards. Before the panels reach their
//! box the arrays have turned home, so that stowed they are always at turn 0 (as `sim::hull` and
//! the fields of fire of the guns assume).
//!
//! Everything advances with the control steps of the ship, so it depends neither on frame rate
//! nor on time warp. The flight itself knows nothing of it: nothing here moves or delays the ship.

use crate::array_control::{self, ArrayProgram, Command, FLOOR_ENERGY, MOTOR_MAX, Situation};
use crate::{
    arrays::rise_out,
    fleet::{Battery, design},
};
use lang::t;
use sim::{G0, Quat, ShipId, Vec3, clock::TICKS_PER_SECOND, solar};

/// Ticks that folding or unfolding takes: 12 s.
pub const FOLD_TICKS: u32 = 12 * TICKS_PER_SECOND;
/// Turning after the Sun, degrees per second.
pub const TRACK_RATE: f64 = 3.0;
/// Turning home while folding, degrees per second: half a turn is done before the panels reach
/// the box.
pub const STOW_RATE: f64 = 18.0;
/// Above this acceleration of the main engine the arrays fold, m/s².
pub const THRUST_LIMIT: f64 = 0.05 * G0;
/// What the Kestrel uses, W; every ship has its own [`crate::fleet::Battery`].
pub const LOAD: f64 = 30e3;
/// What reactor or station charge the battery with, W.
pub const CHARGE: f64 = 200e3;
/// A full battery, J (120 kWh).
pub const CAPACITY: f64 = 120.0 * 3.6e6;
/// Below this share of a full battery it counts as low.
pub const LOW: f64 = 0.25;
/// How long the display stays after a change, s of real time.
pub const NOTICE: f64 = 8.0;

/// Why the arrays are folded whatever the player chose.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Forced {
    /// The clamps of a port hold the ship.
    Docked,
    /// Docking mode.
    Docking,
    /// More than [`THRUST_LIMIT`] of the main engine.
    Thrust,
    /// Rocks are around.
    Alarm,
}

impl Forced {
    /// A word or two for the display.
    pub fn reason(self) -> &'static str {
        match self {
            Self::Docked => t!("angedockt", "docked"),
            Self::Docking => t!("Andocken", "docking"),
            Self::Thrust => t!("Schub", "thrust"),
            Self::Alarm => t!("Alarm", "alarm"),
        }
    }
}

/// What the arrays and the battery need to know of the ship at one control step.
#[derive(Clone, Copy, Debug)]
pub struct Env {
    /// Attitude, body to world.
    pub attitude: Quat,
    /// Heliocentric position, m.
    pub pos: Vec3,
    /// Share of the Sun hidden by bodies.
    pub covered: f64,
    /// Acceleration of the main engine, m/s².
    pub main: f64,
    /// Docking mode is on.
    pub docking: bool,
    /// The clamps hold the ship.
    pub docked: bool,
    /// Rocks are around.
    pub alarm: bool,
    /// A program runs the arrays (learning mode): nothing folds or turns by itself.
    pub programmed: bool,
    /// The acceleration an exercise pretends, g.
    pub pretended: Option<f64>,
}

impl Env {
    /// Direction of the Sun in the body frame.
    pub fn sun(&self) -> Vec3 {
        self.attitude.inverse().rotate((-self.pos).normalize())
    }

    /// What the program of the learning mode is told. Burns are given to a thousandth of g.
    pub fn situation(&self) -> Situation {
        let g = self.pretended.unwrap_or((self.main / G0 * 1000.0).round() / 1000.0);
        if self.docking || self.docked {
            Situation::Docking
        } else if self.alarm {
            Situation::Alarm
        } else if g > 0.0 {
            Situation::Thrust(g)
        } else {
            Situation::Cruise
        }
    }
}

/// State of arrays and battery.
#[derive(Clone, Debug, PartialEq)]
pub struct Power {
    /// Whose arrays they are.
    pub(crate) ship: ShipId,
    /// The player wants the arrays open.
    pub(crate) open: bool,
    /// How far they are out, in ticks of the folding.
    pub(crate) out: u32,
    /// Turn of each array about its mast, radians.
    pub(crate) turns: Vec<f64>,
    /// Content of the battery, J.
    pub(crate) energy: f64,
    /// The main engine gave more than [`THRUST_LIMIT`] in the last step.
    pub(crate) thrust: bool,
    /// The main engine was on in the last step: the reactor supplies the ship.
    pub(crate) reactor: bool,
    /// Tick of the ship up to which all of this holds.
    pub(crate) ticks: u64,
    /// Seconds of real time for which the display still shows a change.
    pub(crate) notice: f64,
    /// What the program wants for the next step; not saved, asked again after loading.
    pub(crate) command: Option<Command>,
}

impl Default for Power {
    /// The Kestrel, see [`Power::new`].
    fn default() -> Self {
        Self::new(ShipId::Kestrel)
    }
}

impl Power {
    /// Stowed, to open whenever allowed, with a full battery.
    pub(crate) fn new(ship: ShipId) -> Self {
        Self {
            ship,
            open: true,
            out: 0,
            turns: vec![0.0; ship.spec().arrays.len()],
            energy: design(ship).battery.capacity,
            thrust: false,
            reactor: false,
            ticks: 0,
            notice: 0.0,
            command: None,
        }
    }
}

impl Power {
    /// Why the arrays are folded now, if something forces them.
    pub fn forced(&self, env: &Env) -> Option<Forced> {
        if env.programmed {
            None
        } else if env.docked {
            Some(Forced::Docked)
        } else if env.docking {
            Some(Forced::Docking)
        } else if self.thrust {
            Some(Forced::Thrust)
        } else if env.alarm {
            Some(Forced::Alarm)
        } else {
            None
        }
    }

    /// Whether the player wants the arrays open.
    pub fn wanted_open(&self) -> bool {
        self.open
    }

    /// How far out the arrays are, 0 to 1.
    pub fn share(&self) -> f64 {
        f64::from(self.out) / f64::from(FOLD_TICKS)
    }

    /// Turn of each array about its mast, radians.
    pub fn turns(&self) -> &[f64] {
        &self.turns
    }

    /// Which ship's arrays these are.
    pub fn ship(&self) -> ShipId {
        self.ship
    }

    /// What the program of the learning mode last asked for.
    pub fn command(&self) -> Option<&Command> {
        self.command.as_ref()
    }

    /// Ask the program anew at the next step.
    pub(crate) fn forget_command(&mut self) {
        self.command = None;
    }

    /// What the program says about the arrays as they stand in `env`. Without an answer they
    /// stay in and do not turn.
    fn ask(&self, env: &Env, program: Option<&dyn ArrayProgram>) -> Command {
        let open = program.and_then(|p| p.open(env.situation())).unwrap_or(false);
        let readings = array_control::readings(self.ship, &self.turns, env.sun());
        let motors = program.and_then(|p| p.motors(&readings)).unwrap_or_default();
        Command { open, motors }
    }

    /// Asks the program what it wants as the arrays stand now.
    pub(crate) fn ask_now(&mut self, env: &Env, program: Option<&dyn ArrayProgram>) {
        if env.programmed {
            self.command = Some(self.ask(env, program));
        }
    }

    /// Content of the battery, 0 to 1.
    pub fn charge(&self) -> f64 {
        self.energy / design(self.ship).battery.capacity
    }

    /// Power of the arrays as they stand, W. The area grows with the mast.
    pub fn solar(&self, env: &Env) -> f64 {
        let door = crate::arrays::DOOR_SHARE;
        // All arrays of a ship are alike.
        let (_, share, _) = rise_out(&design(self.ship).arrays[0], self.share(), 0.0);
        let out = ((share - door) / (1.0 - door)).max(0.0);
        let sun = env.sun();
        let distance = env.pos.length();
        self.ship
            .spec()
            .arrays
            .iter()
            .zip(&self.turns)
            .map(|(array, &turn)| {
                let cos = solar::normal(array.azimuth, turn).dot(sun);
                solar::output(array.area * out, cos, distance, env.covered)
            })
            .sum()
    }

    /// Takes one control step of the ship that ended at the tick `ticks` in `env`.
    pub(crate) fn step(&mut self, ticks: u64, env: &Env, program: Option<&dyn ArrayProgram>) {
        if env.programmed && self.command.is_none() {
            self.command = Some(self.ask(env, program));
        }
        if !env.programmed {
            self.command = None;
        }
        let span = ticks.saturating_sub(self.ticks);
        self.ticks = ticks;
        self.thrust = env.main > THRUST_LIMIT;
        self.reactor = env.main > 0.0;
        let span = span.min(u64::from(u32::MAX)) as u32;
        let seconds = f64::from(span) / f64::from(TICKS_PER_SECOND);
        self.fold(span, env);
        self.turn(seconds, env);
        let Battery { load, charge, capacity } = design(self.ship).battery;
        let net = if self.reactor || env.docked { charge } else { self.solar(env) - load };
        let floor = if env.programmed { FLOOR_ENERGY.min(self.energy) } else { 0.0 };
        self.energy = (self.energy + net * seconds).clamp(floor, capacity);
        if env.programmed {
            self.command = Some(self.ask(env, program));
        }
    }

    /// Whether the arrays are on their way out or out.
    fn opening(&self, env: &Env) -> bool {
        if env.programmed {
            self.command.as_ref().is_some_and(|c| c.open)
        } else {
            self.open && self.forced(env).is_none()
        }
    }

    fn fold(&mut self, span: u32, env: &Env) {
        self.out = if self.opening(env) {
            self.out.saturating_add(span).min(FOLD_TICKS)
        } else {
            self.out.saturating_sub(span).max(self.held(span).min(self.out))
        };
    }

    /// A sunk box cannot turn: how far the arrays stay out while they are still on their way
    /// home and `span` ticks are not enough for it, in ticks of the folding.
    fn held(&self, span: u32) -> u32 {
        let share = design(self.ship).arrays[0].lift_share;
        let off = self.turns.iter().fold(0.0_f64, |most, turn| most.max(turn.abs()));
        let home = off / STOW_RATE.to_radians() * f64::from(TICKS_PER_SECOND);
        if share <= 0.0 || f64::from(span) >= home {
            0
        } else {
            (share * f64::from(FOLD_TICKS)).ceil() as u32
        }
    }

    /// After the Sun once fully out, otherwise home. A program turns them itself.
    fn turn(&mut self, seconds: f64, env: &Env) {
        let opening = self.opening(env);
        let tracking = opening && self.out == FOLD_TICKS;
        if env.programmed && opening {
            let motors = self.command.as_ref().map_or(&[][..], |c| &c.motors);
            if tracking {
                for (turn, motor) in self.turns.iter_mut().zip(motors) {
                    let speed = motor.clamp(-MOTOR_MAX, MOTOR_MAX).to_radians();
                    *turn = solar::wrap(*turn + speed * seconds);
                }
            }
            return;
        }
        let sun = env.sun();
        let rate = if tracking { TRACK_RATE } else { STOW_RATE };
        let most = rate.to_radians() * seconds;
        for (array, turn) in self.ship.spec().arrays.iter().zip(&mut self.turns) {
            let best = if tracking { solar::best_turn(array.azimuth, sun) } else { Some(0.0) };
            let target = best.unwrap_or(*turn);
            let off = solar::wrap(target - *turn);
            *turn =
                if off.abs() <= most { target } else { solar::wrap(*turn + most * off.signum()) };
        }
    }

    /// Share and turns `ahead` ticks after the last step, as the next step will have them if
    /// nothing changes: for drawing between the steps.
    pub fn shown(&self, ahead: f64, env: &Env) -> (f64, Vec<f64>) {
        let mut next = self.clone();
        let whole = ahead.clamp(0.0, f64::from(FOLD_TICKS));
        next.fold(whole as u32, env);
        next.turn(whole / f64::from(TICKS_PER_SECOND), env);
        let part = if next.out == 0 || next.out == FOLD_TICKS {
            0.0
        } else if self.opening(env) {
            whole.fract()
        } else {
            -whole.fract()
        };
        (next.share() + part / f64::from(FOLD_TICKS), next.turns)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim::AU;

    /// Sun dead ahead of array 1, which looks to starboard when stowed.
    fn env() -> Env {
        Env {
            attitude: Quat { w: 1.0, x: 0.0, y: 0.0, z: 0.0 },
            pos: Vec3::new(0.0, AU, 0.0),
            covered: 0.0,
            main: 0.0,
            docking: false,
            docked: false,
            alarm: false,
            programmed: false,
            pretended: None,
        }
    }

    fn run(power: &mut Power, seconds: u64, env: &Env) {
        for _ in 0..seconds {
            power.step(power.ticks + 64, env, None);
        }
    }

    #[test]
    fn unfolds_in_twelve_seconds_then_turns_at_a_slow_rate() {
        let mut p = Power::default();
        let env = env();
        run(&mut p, 11, &env);
        assert!(p.share() < 1.0 && p.turns() == [0.0; 3]);
        p.step(p.ticks + 64, &env, None);
        assert_eq!(p.share(), 1.0);
        let start = p.turns().to_vec();
        p.step(p.ticks + 64, &env, None);
        for (after, before) in p.turns().iter().zip(start) {
            assert!(solar::wrap(after - before).abs() <= TRACK_RATE.to_radians() + 1e-12);
        }
        run(&mut p, 60, &env);
        for (k, array) in ShipId::Kestrel.spec().arrays.iter().enumerate() {
            let best = solar::best_turn(array.azimuth, env.sun()).unwrap();
            assert!(solar::wrap(p.turns()[k] - best).abs() < 1e-12);
        }
    }

    #[test]
    fn turned_home_before_the_panels_reach_the_box() {
        let mut p = Power { out: FOLD_TICKS, ..Power::default() };
        p.turns = vec![3.1, -3.0, 1.5];
        let burning = Env { main: 3.0, ..env() };
        while p.share() > crate::arrays::DOOR_SHARE {
            p.step(p.ticks + 8, &burning, None);
        }
        assert_eq!(p.turns(), [0.0; 3]);
        assert_eq!(p.forced(&burning), Some(Forced::Thrust));
        // Twelve seconds in all.
        assert!(f64::from((12 * 64) as u32) >= p.ticks as f64);
        run(&mut p, 3, &burning);
        assert_eq!(p.share(), 0.0);
    }

    #[test]
    fn each_reason_folds_and_the_choice_returns_afterwards() {
        let free = env();
        for (forced, env) in [
            (Forced::Docked, Env { docked: true, docking: true, ..free }),
            (Forced::Docking, Env { docking: true, ..free }),
            (Forced::Thrust, Env { main: THRUST_LIMIT * 1.01, ..free }),
            (Forced::Alarm, Env { alarm: true, ..free }),
        ] {
            let mut p = Power::default();
            run(&mut p, 20, &free);
            run(&mut p, 12, &env);
            assert_eq!((p.share(), p.forced(&env)), (0.0, Some(forced)));
            run(&mut p, 12, &free);
            assert_eq!(p.share(), 1.0, "{forced:?}");
            p.open = false;
            run(&mut p, 12, &env);
            run(&mut p, 12, &free);
            assert_eq!(p.share(), 0.0, "{forced:?}");
        }
        // A gentle burn leaves them open, with the reactor on.
        let mut p = Power::default();
        let gentle = Env { main: 0.3, ..free };
        run(&mut p, 20, &gentle);
        assert!(p.share() == 1.0 && p.reactor && p.forced(&gentle).is_none());
    }

    #[test]
    fn a_sunk_box_waits_until_it_has_turned_home() {
        let burning = Env { main: 3.0, ..env() };
        let layout = &design(ShipId::Swift).arrays[0];
        for step in [8, 64, 2000] {
            let mut p = Power { out: FOLD_TICKS, ..Power::new(ShipId::Swift) };
            p.turns = vec![3.0, -3.0];
            for _ in 0..3000 / step {
                p.step(p.ticks + step, &burning, None);
                let home = p.turns().iter().all(|&t| t == 0.0);
                assert!(
                    home || p.share() >= layout.lift_share,
                    "{step}: {} {:?}",
                    p.share(),
                    p.turns
                );
            }
            assert_eq!((p.share(), p.turns()), (0.0, &[0.0, 0.0][..]), "{step}");
        }
    }

    #[test]
    fn battery_follows_the_balance() {
        let free = env();
        let kwh = |p: &Power| p.energy / 3.6e6;
        let mut p = Power { open: false, ..Power::default() };
        run(&mut p, 3600, &free);
        assert!((kwh(&p) - 90.0).abs() < 1e-6, "{}", kwh(&p));
        // Empty stays at zero.
        run(&mut p, 20_000, &free);
        assert_eq!(p.charge(), 0.0);
        // Under thrust the reactor charges it, 200 kWh in an hour.
        run(&mut p, 900, &Env { main: 3.0, ..free });
        assert!((kwh(&p) - 50.0).abs() < 1e-6);
        // Docked the station does.
        run(&mut p, 900, &Env { docked: true, docking: true, ..free });
        assert!((kwh(&p) - 100.0).abs() < 1e-6);
        // Open in the light they give far more than is used: all of it with the Sun ahead, where
        // every array can face it, less abeam, and nothing in the shadow.
        let ahead = Env { pos: Vec3::new(-AU, 0.0, 0.0), ..free };
        for (env, kw) in [(ahead, 285.4), (free, 190.3)] {
            let mut p = Power::default();
            run(&mut p, 100, &env);
            assert!((p.solar(&env) / 1e3 - kw).abs() < 0.1, "{}", p.solar(&env));
            assert_eq!(p.solar(&Env { covered: 1.0, ..env }), 0.0);
        }
    }

    #[test]
    fn steps_of_any_length_agree() {
        let env = env();
        let mut fine = Power::default();
        let mut coarse = Power::default();
        for _ in 0..8 * 40 {
            fine.step(fine.ticks + 8, &env, None);
        }
        run(&mut coarse, 40, &env);
        // Folding and battery do not care; the turn starts in the step that ends the folding.
        assert_eq!(fine.out, coarse.out);
        assert!((fine.energy - coarse.energy).abs() < 1e-3 * CAPACITY);
        // What is drawn between two steps is what the step then has.
        run(&mut coarse, 100, &env);
        for _ in 0..8 * 100 {
            fine.step(fine.ticks + 8, &env, None);
        }
        assert_eq!(fine.turns, coarse.turns);
        let (share, turns) = fine.shown(64.0, &env);
        fine.step(fine.ticks + 64, &env, None);
        assert_eq!((share, turns), (fine.share(), fine.turns().to_vec()));
    }
}
