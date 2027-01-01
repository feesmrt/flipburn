//! The player's own docking program: what it is told ([`View`]), what it may order ([`Order`]),
//! and the run in which it flies the ship at the chosen port.
//!
//! The program keeps a state of its own between calls. It is asked once per control step of the
//! docking mode (eight times per second of flight time), never per frame, and its order goes the
//! same way as the keys of the pilot: turn sticks and the fine thrusters. So the flight depends
//! neither on the frame rate nor on the time warp, and a save holds the state of the program
//! ([`Instance::snapshot`]) so that it goes on exactly as it was.
//!
//! The compiled program comes from `bord` through [`DockingProgram`]; [`crate::docking::trial`]
//! checks it in a simulation that costs nothing.

use super::pilot::{self, Part};
use crate::{Stage, Voyage, trade::Program};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use lang::{Text, t};
use serde_json::{Value, json};
use sim::{
    ManualInput, Mode, Quat, Vec3, Vessel,
    clock::TICKS_PER_SECOND,
    docking::{Docking, Fault, Touch},
};
use std::sync::Arc;

/// Longest saved state of a program, in bytes of its base64 text.
const MAX_STATE: usize = 4 << 20;
/// How long a message about the program stays, in s.
const NOTICE: f64 = 5.0;

/// What the program is told. Translation is in the port axes, turning in the ship axes; once the
/// ship is lined up the two are the same.
///
/// Port axes: `x` to where the nose points when docked, `y` out of the port (so `pos.y` is the
/// distance in front of it), `z` up. Ship axes: `x` nose, `y` away from the hatch, `z` up.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    /// The hatch relative to the port, m, port axes.
    pub pos: Vec3,
    /// Velocity of the hatch relative to the port, m/s, port axes.
    pub velocity: Vec3,
    /// Rotation still needed to the docked attitude, degrees about the ship axes.
    pub turn: Vec3,
    /// Rotation rates of the ship, degrees per second about the ship axes.
    pub rates: Vec3,
    /// Acceleration of a push of length 1, m/s².
    pub push_accel: f64,
    /// Change of a rotation rate with a stick of 1, degrees per second².
    pub turn_accel: f64,
    /// Why the clamps did not catch the last time the hatch touched the port.
    pub bumped: Option<Fault>,
    /// Flight time since the program started, s.
    pub time: f64,
}

/// What the program orders for the next control step.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Order {
    /// Nothing is fired.
    #[default]
    Nothing,
    /// The sticks and the thrusters, as the keys of the pilot.
    Steer {
        /// Turn sticks about the ship axes, each -1 to 1.
        turn: [f64; 3],
        /// Fine thrusters in the port axes, length at most 1.
        push: [f64; 3],
        /// Main engine; ignored at a port, where it is locked.
        thrust: f64,
    },
}

/// A compiled docking program.
pub trait DockingProgram: Send + Sync {
    /// Identifies the compiled code: a saved state only fits the same one.
    fn fingerprint(&self) -> u64;
    /// A fresh instance, its state just made by `new()`; `None` if it fails already there.
    fn start(&self) -> Option<Box<dyn Instance>>;
}

/// One running program with its state.
pub trait Instance: Send {
    /// One control step; `None` once the program has failed.
    fn step(&mut self, view: &View) -> Option<Order>;
    /// The state, compressed.
    fn snapshot(&self) -> Vec<u8>;
    /// Instructions its calls have taken so far; only trials look at it.
    fn spent(&self) -> u64 {
        0
    }
    /// Puts a saved state back; `false` if it does not fit, which leaves the instance unusable.
    fn restore(&mut self, state: &[u8]) -> bool;
}

/// What the game has to offer, said every frame ([`Voyage::set_docking_program`]).
#[derive(Clone)]
pub enum Offer {
    /// Still being built and tried: a saved run waits for it, and the clock with it.
    Pending,
    /// There is none that passes its trial.
    Unavailable,
    /// The program that passed its trial.
    Ready(Arc<dyn DockingProgram>),
}

/// What the ship says about the program.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Notice {
    /// It has taken over.
    Flying,
    /// The pilot has taken over.
    TakenOver,
    /// It has docked.
    Docked,
    /// It has failed while running.
    Failed,
    /// It was changed and starts anew.
    Changed,
    /// The saved state could not be read: it starts anew.
    Lost,
    /// There is none that passes its trial.
    NotReady,
    /// The bought program has taken over.
    Bought,
}

impl Notice {
    /// The message.
    pub fn text(self) -> Text {
        match self {
            Self::Flying => Text::new(
                "Dein Andockprogramm steuert. Jede Steuertaste übernimmt.",
                "Your docking program flies. Any steering key takes over.",
            ),
            Self::TakenOver => Text::new("Du steuerst wieder", "You have the controls"),
            Self::Docked => {
                Text::new("Dein Programm hat angedockt", "Your program has docked the ship")
            }
            Self::Failed => Text::new(
                "Dein Andockprogramm ist abgestürzt: Du steuerst.",
                "Your docking program has crashed: you have the controls.",
            ),
            Self::Changed => Text::new(
                "Dein Programm wurde geändert: Es beginnt von vorn.",
                "Your program was changed: it starts anew.",
            ),
            Self::Lost => Text::new(
                "Der gespeicherte Stand des Programms passt nicht: Es beginnt von vorn.",
                "The saved state of the program does not fit: it starts anew.",
            ),
            Self::Bought => Text::new(
                "Das gekaufte Andockprogramm steuert. Jede Steuertaste übernimmt.",
                "The bought docking program flies. Any steering key takes over.",
            ),
            Self::NotReady => Text::new(
                "Kein Andockprogramm, das seine Probe besteht (Terminal: Projekte)",
                "No docking program that passes its trial (terminal: Projects)",
            ),
        }
    }
}

/// The label of the button beside aid 7.
pub fn button_label() -> &'static str {
    t!("PROGRAMM", "PROGRAM")
}

/// A run from a save that waits for its program.
struct Saved {
    fingerprint: u64,
    state: Vec<u8>,
}

enum Flying {
    Waiting(Saved),
    Running {
        fingerprint: u64,
        instance: Box<dyn Instance>,
    },
    /// The bought program: it has no state.
    Bought,
}

struct Run {
    flying: Flying,
    /// The way round the station comes first; `None`: the program steers.
    approach: Option<Part>,
    /// Tick at which the program took over.
    since: u64,
    bumped: Option<Fault>,
    /// The inputs of its last order, given again after loading.
    input: ManualInput,
}

/// The docking program of a voyage.
#[derive(Default)]
pub struct Autodock {
    run: Option<Run>,
    offer: Option<Arc<dyn DockingProgram>>,
    notice: Option<(Notice, f64)>,
}

impl Autodock {
    /// Whether a program has the controls (or is about to get them back after loading).
    pub(crate) fn flying(&self) -> bool {
        self.run.is_some()
    }

    /// Whether the clock has to stand until the program of a save is there.
    pub(crate) fn waiting(&self) -> bool {
        matches!(&self.run, Some(Run { flying: Flying::Waiting(_), .. }))
    }

    /// Whether the player's own program passes its trial.
    pub(crate) fn has_own(&self) -> bool {
        self.offer.is_some()
    }

    /// Takes over what does not belong to the journey: the program that is there.
    pub(crate) fn carried(&self) -> Self {
        Self { offer: self.offer.clone(), ..Self::default() }
    }

    pub(crate) fn tick(&mut self, dt: f64) {
        self.notice = self.notice.map(|(n, left)| (n, left - dt)).filter(|n| n.1 > 0.0);
    }

    fn say(&mut self, notice: Notice) {
        self.notice = Some((notice, NOTICE));
    }

    /// For the save: only while a program flies.
    pub(crate) fn write(&self) -> Option<Value> {
        let run = self.run.as_ref()?;
        let own = match &run.flying {
            Flying::Waiting(saved) => Some((saved.fingerprint, saved.state.clone())),
            Flying::Running { fingerprint, instance } => Some((*fingerprint, instance.snapshot())),
            Flying::Bought => None,
        };
        let mut out = json!({
            "since": run.since,
            "turn": crate::save::vec3(run.input.rotate),
            "push": crate::save::vec3(run.input.translate),
        });
        match own {
            Some((fingerprint, state)) => {
                out["fingerprint"] = json!(format!("{fingerprint:016x}"));
                out["state"] = json!(STANDARD.encode(state));
            }
            None => out["bought"] = json!(true),
        }
        if let Some(fault) = run.bumped {
            out["bumped"] = json!(fault_code(fault));
        }
        if let Some(part) = run.approach {
            out["approach"] = json!(if part == Part::Round { "round" } else { "in" });
        }
        Some(out)
    }

    /// Reads what [`Autodock::write`] wrote for a ship in docking mode with `vessel`.
    pub(crate) fn read(v: &Value, vessel: &Vessel, ticks: u64) -> Option<Autodock> {
        vessel.docking().filter(|_| vessel.docked().is_none())?;
        let flying = if v.get("bought").is_some() {
            Flying::Bought
        } else {
            let fingerprint = u64::from_str_radix(v.get("fingerprint")?.as_str()?, 16).ok()?;
            let text = v.get("state")?.as_str().filter(|s| s.len() <= MAX_STATE)?;
            let state = STANDARD.decode(text).ok()?;
            Flying::Waiting(Saved { fingerprint, state })
        };
        let approach = match v.get("approach").map(Value::as_str) {
            None => None,
            Some(Some("round")) => Some(Part::Round),
            Some(Some("in")) => Some(Part::In),
            Some(_) => return None,
        };
        let since = v.get("since")?.as_u64().filter(|&s| s <= ticks)?;
        let bumped = match v.get("bumped") {
            Some(code) => Some(fault_of(code.as_u64()?)?),
            None => None,
        };
        let vector = |name: &str| crate::save::read_vec3(v.get(name)?, name, 1.01).ok();
        let input = ManualInput {
            rotate: vector("turn")?,
            translate: vector("push")?,
            ..ManualInput::default()
        };
        let run = Run { flying, approach, since, bumped, input };
        Some(Autodock { run: Some(run), ..Autodock::default() })
    }
}

/// Number of a fault in saves and in the buffer of the program, from 1.
pub fn fault_code(fault: Fault) -> u64 {
    match fault {
        Fault::Fast => 1,
        Fault::Aside => 2,
        Fault::Drift => 3,
        Fault::Tilted => 4,
    }
}

fn fault_of(code: u64) -> Option<Fault> {
    [Fault::Fast, Fault::Aside, Fault::Drift, Fault::Tilted]
        .into_iter()
        .find(|&f| fault_code(f) == code)
}

/// The attitude of the ship relative to the docked one: turns ship axes into port axes.
fn to_port(docking: &Docking, vessel: &Vessel) -> Quat {
    docking.attitude(vessel.state().t).inverse() * vessel.attitude()
}

/// What the program sees of `vessel` at the port of `docking`.
pub fn view(docking: &Docking, vessel: &Vessel, bumped: Option<Fault>, time: f64) -> View {
    let (state, attitude, rates) = (vessel.state(), vessel.attitude(), vessel.rates());
    let relative = docking.relative(state, attitude, rates);
    let port = to_port(docking, vessel);
    let hatch = docking.hatch_of_ship().position;
    // The hatch moves with the ship and swings with its turning.
    let velocity = port.rotate(relative.velocity + rates.cross(hatch));
    View {
        pos: port.rotate(-relative.offset),
        velocity,
        turn: relative.turn * (180.0 / std::f64::consts::PI),
        rates: rates * (180.0 / std::f64::consts::PI),
        push_accel: vessel.ship().id.spec().dock_accel,
        turn_accel: vessel.limits().accel.to_degrees(),
        bumped,
        time,
    }
}

/// The inputs of the ship for `order`: the same path as the keys of the pilot, with the fine
/// thrusters and without braking by itself (H).
pub fn inputs(order: Order, docking: &Docking, vessel: &Vessel) -> ManualInput {
    let Order::Steer { turn, push, thrust: _ } = order else {
        return ManualInput::default();
    };
    let clamp = |x: f64| x.clamp(-1.0, 1.0);
    let [x, y, z] = turn.map(clamp);
    let push = Vec3::new(push[0], push[1], push[2]);
    let push = if push.length() > 1.0 { push.normalize() } else { push };
    ManualInput {
        rotate: Vec3::new(x, y, z),
        translate: to_port(docking, vessel).inverse().rotate(push),
        ..ManualInput::default()
    }
}

impl Voyage {
    /// The game says what it has: a new program for a running flight, one to start, or none.
    pub fn set_docking_program(&mut self, offer: Offer) {
        let program = match offer {
            Offer::Pending => return,
            Offer::Unavailable => None,
            Offer::Ready(program) => Some(program),
        };
        self.autodock.offer.clone_from(&program);
        let Some(run) = &mut self.autodock.run else { return };
        if matches!(run.flying, Flying::Bought) {
            return;
        }
        let Some(program) = program else {
            self.autodock.say(Notice::NotReady);
            return self.end_program();
        };
        let fingerprint = program.fingerprint();
        let (saved, notice) = match &run.flying {
            Flying::Bought => return,
            Flying::Running { fingerprint: old, .. } if *old == fingerprint => return,
            Flying::Running { .. } => (None, Some(Notice::Changed)),
            Flying::Waiting(s) if s.fingerprint == fingerprint => (Some(s.state.clone()), None),
            Flying::Waiting(_) => (None, Some(Notice::Changed)),
        };
        let mut instance = program.start();
        let mut lost = false;
        if let (Some(state), Some(running)) = (&saved, &mut instance)
            && !running.restore(state)
        {
            lost = true;
            instance = program.start();
        }
        let Some(instance) = instance else {
            self.autodock.say(Notice::Failed);
            return self.end_program();
        };
        run.flying = Flying::Running { fingerprint, instance };
        self.vessel.set_input(run.input);
        // A restored run goes on with the order it had already given; a new one is asked now.
        if saved.is_none() || lost {
            run.since = self.vessel.ticks();
            run.bumped = None;
            if let Some(notice) = if lost { Some(Notice::Lost) } else { notice } {
                self.autodock.say(notice);
            }
            self.ask_program();
        }
    }

    /// Whether a docking program has the controls.
    pub fn program_flying(&self) -> bool {
        self.autodock.flying()
    }

    /// The message about the program, if one is up.
    pub fn program_notice(&self) -> Option<Notice> {
        self.autodock.notice.map(|n| n.0)
    }

    /// Whether the key and the button of the program apply: on the way in to a port in the free
    /// game of the story.
    pub fn program_possible(&self) -> bool {
        self.stage == Stage::Open && self.approach().is_some() && !self.departing()
    }

    /// The key 8 while docking: gives the controls to the bought program or the one of the player
    /// that passed its trial, or takes them back. From beside or behind the port the ship goes
    /// round the station to the front first ([`super::pilot`]).
    pub fn toggle_program(&mut self) {
        self.interrupt_by_steering();
        if self.autodock.flying() {
            self.autodock.say(Notice::TakenOver);
            return self.end_program();
        }
        if !self.program_possible() {
            return;
        }
        let Some(docking) = self.vessel.docking() else { return };
        let (flying, notice) = if self.bought(Program::Docking) {
            (Flying::Bought, Notice::Bought)
        } else {
            let Some(program) = self.autodock.offer.clone() else {
                return self.autodock.say(Notice::NotReady);
            };
            let Some(instance) = program.start() else {
                return self.autodock.say(Notice::Failed);
            };
            let fingerprint = program.fingerprint();
            (Flying::Running { fingerprint, instance }, Notice::Flying)
        };
        let seen = view(&docking, &self.vessel, None, 0.0);
        let approach = (!pilot::in_front(seen.pos)).then_some(Part::Round);
        let align = approach.is_some() || matches!(flying, Flying::Bought);
        self.vessel.set_assist(None);
        self.vessel.set_docking(Some(Docking { align, ..docking }));
        self.autodock.run = Some(Run {
            flying,
            approach,
            since: self.vessel.ticks(),
            bumped: None,
            input: ManualInput::default(),
        });
        self.autodock.say(notice);
        self.ask_program();
    }

    /// Whether there is a docking helper for the captain: the bought program, or the own one
    /// after its trial.
    pub fn docking_helper(&self) -> bool {
        self.bought(Program::Docking) || self.autodock.offer.is_some()
    }

    /// Takes the controls back from the program.
    pub(crate) fn stop_program(&mut self) {
        if self.autodock.flying() {
            self.autodock.say(Notice::TakenOver);
            self.end_program();
        }
    }

    /// Ends the run; the ship has the inputs of the pilot again.
    fn end_program(&mut self) {
        let Some(run) = self.autodock.run.take() else { return };
        // The helper turned the ship itself; that ends with it.
        if (run.approach.is_some() || matches!(run.flying, Flying::Bought))
            && let Some(docking) = self.vessel.docking()
        {
            self.vessel.set_docking(Some(Docking { align: false, ..docking }));
        }
        self.input.rotate = Vec3::ZERO;
        self.input.translate = Vec3::ZERO;
        self.input.full = false;
        self.vessel.set_input(self.input);
    }

    /// Once per frame before the flight: whatever the pilot has changed otherwise (docking mode
    /// off, aid 7, another mode) is taking over. Another port is not: the program heads for the
    /// one that is chosen.
    pub(crate) fn tend_program(&mut self) {
        if self.autodock.run.is_none() {
            return;
        }
        let docking = self.vessel.docking().is_some();
        if self.crash.is_some() || self.vessel.docked().is_some() {
            self.end_program();
        } else if !docking || self.vessel.mode() != Mode::Manual || self.vessel.assist().is_some() {
            self.stop_program();
        }
    }

    /// Asks the program for the control step that begins now and gives its order to the ship.
    fn ask_program(&mut self) {
        let Some(run) = &mut self.autodock.run else { return };
        if matches!(run.flying, Flying::Waiting(_)) {
            return;
        }
        // Read anew at every step: the port may change under a running program.
        let Some(docking) = self.vessel.docking() else { return };
        let ticks = self.vessel.ticks();
        if let Some(part) = run.approach {
            if let Some((input, part)) = pilot::approach(&docking, &self.vessel, part) {
                run.approach = Some(part);
                run.input = input;
                self.vessel.set_input(input);
                return;
            }
            // At the holding point: the program takes over.
            run.approach = None;
            run.since = ticks;
            let align = matches!(run.flying, Flying::Bought);
            self.vessel.set_docking(Some(Docking { align, ..docking }));
        }
        let time = ticks.saturating_sub(run.since) as f64 / f64::from(TICKS_PER_SECOND);
        let view = view(&docking, &self.vessel, run.bumped, time);
        let order = match &mut run.flying {
            Flying::Running { instance, .. } => instance.step(&view),
            Flying::Bought => Some(pilot::last_metres(&view)),
            Flying::Waiting(_) => return,
        };
        match order {
            Some(order) => {
                run.input = inputs(order, &docking, &self.vessel);
                self.vessel.set_input(run.input);
                if let Order::Steer { thrust, .. } = order
                    && thrust != 0.0
                {
                    self.show_hint(crate::voyage::LOCKED_HINT);
                }
            }
            None => {
                self.autodock.say(Notice::Failed);
                self.end_program();
            }
        }
    }

    /// Flies full control steps up to `ticks` with the program, asking it before each. Every
    /// decision is made at the boundary of a step, so the frames do not matter.
    pub(crate) fn fly_program(&mut self, ticks: u64) {
        while self.autodock.flying()
            && !self.autodock.waiting()
            && self.vessel.impact().is_none()
            && self.vessel.ticks() + self.vessel.step_ticks() <= ticks
        {
            let touched = self.vessel.touch();
            self.vessel.advance_to(self.vessel.ticks() + self.vessel.step_ticks());
            self.tend_power();
            let touch = self.vessel.touch().filter(|&t| Some(t) != touched);
            if self.vessel.impact().is_some() || self.vessel.docked().is_some() {
                if self.vessel.docked().is_some() {
                    self.autodock.say(Notice::Docked);
                }
                return self.end_program();
            }
            if let (Some((_, Touch::Bump(fault))), Some(run)) = (touch, &mut self.autodock.run) {
                run.bumped = Some(fault);
            }
            self.ask_program();
        }
    }
}
