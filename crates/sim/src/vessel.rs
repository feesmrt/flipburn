//! Steuerbares Schiff: Lage, Antrieb und Autopilot in festen Regelschritten.
//!
//! Die Zeit zählt in ganzen Takten von 1/64 s ab der Epoche. Gerechnet werden
//! nur volle Schritte, daher hängt der Zustand nicht davon ab, wie die Aufrufe
//! von [`Vessel::advance_to`] die Zeit aufteilen.

use crate::{
    State, Track, Vec3,
    attitude::{self, Limits, NOSE, Quat, angle_between},
    autopilot::{PLAN_MARGIN, Plan, Target},
    clock::TICKS_PER_SECOND,
    ephemeris::gravity,
    integrator::{Tolerance, dopri5, leapfrog},
    ship::Ship,
};

/// Schrittweite in Takten im Autopilot und antriebslos (1 s).
pub const STEP_AUTO: u64 = 64;
/// Schrittweite in Takten bei Handsteuerung (1/8 s).
pub const STEP_MANUAL: u64 = 8;
/// Beschleunigung der Steuerdüsen in m/s². Genug, um Reste von einigen m/s in
/// Minuten auszugleichen, ohne das Schiff zu drehen.
pub const RCS_ACCEL: f64 = 0.05;
/// Die Düsen von Hand: voller Schub, damit man die Bewegung spürt. Der
/// Autopilot bleibt bei [`RCS_ACCEL`].
pub const RCS_MANUAL: f64 = 0.5;

/// Positions- und Geschwindigkeitsrückführung: Eigenfrequenz
/// 0,02 rad/s, kritisch gedämpft. Deutlich langsamer als die Lageregelung.
const KP: f64 = 4e-4;
const KD: f64 = 4e-2;
/// Weiter darf die Nase für Haupttriebwerkschub nicht daneben zeigen.
const THRUST_CONE: f64 = 5.0 * std::f64::consts::PI / 180.0;
/// Grenzen für [`Vessel::arrived`] in m und m/s.
const ARRIVED_POS: f64 = 1e3;
const ARRIVED_VEL: f64 = 1.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    /// Triebwerke aus, das Schiff dreht sich frei weiter.
    #[default]
    Coast,
    Manual,
    Autopilot,
}

/// Eingaben der Handsteuerung.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ManualInput {
    /// Haupttriebwerk, 0 bis 1.
    pub throttle: f64,
    /// Drehmoment um die Körperachsen, je -1 bis 1.
    pub rotate: Vec3,
    /// Steuerdüsen im Körpersystem, Länge höchstens 1.
    pub translate: Vec3,
    /// Bremst die Drehung um alle Achsen ohne Eingabe.
    pub hold: bool,
}

#[derive(Clone, Debug)]
struct Route {
    plan: Plan,
    target: Target,
    track: Track,
    end: f64,
}

/// Alles, was sich von Schritt zu Schritt ändert.
#[derive(Clone, Copy, Debug)]
struct Core {
    ticks: u64,
    state: State,
    /// Schwerebeschleunigung am Zustand, für den nächsten Schritt.
    gravity: Vec3,
    attitude: Quat,
    rates: Vec3,
    ship: Ship,
    /// Zielbahn ab dem Ende des Plans.
    hold: Option<State>,
}

/// Was die Triebwerke im nächsten Regelschritt tun.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Activity {
    /// Haupttriebwerk, 0 bis 1 von `max_accel`.
    pub main: f64,
    /// Beschleunigung durch die Steuerdüsen im Körpersystem in m/s².
    pub rcs: Vec3,
    /// Winkelbeschleunigung im Körpersystem in rad/s².
    pub turn: Vec3,
}

/// Stellgrößen eines Schritts.
struct Command {
    /// Drehraten am Ende des vollen Schritts.
    rates: Vec3,
    action: Action,
}

enum Action {
    /// Haupttriebwerk mit fester Stärke, Düsen im Körpersystem.
    Direct { main: f64, rcs_body: Vec3 },
    /// Beschleunigung, die Triebwerk und Düsen möglichst gut erzeugen sollen.
    Track { accel: Vec3, main: bool },
}

#[derive(Clone, Debug)]
pub struct Vessel {
    core: Core,
    epoch: f64,
    max_accel: f64,
    limits: Limits,
    mode: Mode,
    input: ManualInput,
    route: Option<Route>,
}

impl Vessel {
    /// `state.t` wird zur Epoche, `max_accel` in m/s². Die Nase zeigt anfangs
    /// in Flugrichtung.
    pub fn new(state: State, ship: Ship, max_accel: f64) -> Self {
        let core = Core {
            ticks: 0,
            state,
            gravity: gravity(state.t, state.pos),
            attitude: Quat::look_along(state.vel, Vec3::Z),
            rates: Vec3::ZERO,
            ship,
            hold: None,
        };
        Self {
            core,
            epoch: state.t,
            max_accel,
            limits: Limits::default(),
            mode: Mode::Coast,
            input: ManualInput::default(),
            route: None,
        }
    }

    /// Zustand am letzten vollen Regelschritt.
    pub fn state(&self) -> State {
        self.core.state
    }
    /// Takt des letzten vollen Regelschritts.
    pub fn ticks(&self) -> u64 {
        self.core.ticks
    }
    pub fn attitude(&self) -> Quat {
        self.core.attitude
    }
    /// Drehraten im Körpersystem in rad/s.
    pub fn rates(&self) -> Vec3 {
        self.core.rates
    }
    pub fn ship(&self) -> &Ship {
        &self.core.ship
    }
    pub fn max_accel(&self) -> f64 {
        self.max_accel
    }
    /// Beschleunigung, mit der Pläne für dieses Schiff rechnen sollen.
    pub fn plan_accel(&self) -> f64 {
        PLAN_MARGIN * self.max_accel
    }
    pub fn limits(&self) -> Limits {
        self.limits
    }
    pub fn mode(&self) -> Mode {
        self.mode
    }
    pub fn input(&self) -> ManualInput {
        self.input
    }
    pub fn plan(&self) -> Option<&Plan> {
        self.route.as_ref().map(|r| &r.plan)
    }
    pub fn target(&self) -> Option<&Target> {
        self.route.as_ref().map(|r| &r.target)
    }

    /// Setzt die Lage direkt und ohne Drehung, z. B. beim Aufbau einer Szene.
    pub fn set_attitude(&mut self, attitude: Quat) {
        self.core.attitude = attitude.normalize();
        self.core.rates = Vec3::ZERO;
    }
    /// Gilt ab dem nächsten Regelschritt.
    pub fn set_mode(&mut self, mode: Mode) {
        self.mode = mode;
    }
    /// Gilt ab dem nächsten Regelschritt.
    pub fn set_input(&mut self, input: ManualInput) {
        self.input = input;
    }

    /// Folgt ab jetzt dem Plan und schaltet den Autopiloten ein.
    pub fn engage(&mut self, plan: Plan, target: Target) {
        let track = Track::from_plan(&plan);
        let end = plan.phases()[2].0;
        self.route = Some(Route { plan, target, track, end });
        self.core.hold = None;
        self.mode = Mode::Autopilot;
    }

    fn step_ticks(&self) -> u64 {
        if self.mode == Mode::Manual { STEP_MANUAL } else { STEP_AUTO }
    }

    fn time(&self, ticks: u64) -> f64 {
        self.epoch + ticks as f64 / f64::from(TICKS_PER_SECOND)
    }

    /// Rechnet alle vollen Schritte, die bis `ticks` enden.
    pub fn advance_to(&mut self, ticks: u64) {
        let step = self.step_ticks();
        let mut core = self.core;
        while core.ticks.saturating_add(step) <= ticks {
            self.step(&mut core, step, step);
        }
        self.core = core;
    }

    /// Zustand und Lage zur Anzeige bei `ticks`, mit angebrochenem Schritt und
    /// ohne das Schiff zu verändern.
    pub fn render_state(&self, ticks: u64) -> (State, Quat) {
        let step = self.step_ticks();
        let mut core = self.core;
        while core.ticks < ticks {
            let part = step.min(ticks - core.ticks);
            self.step(&mut core, step, part);
        }
        (core.state, core.attitude)
    }

    /// Antriebslose Bahn ab dem letzten Regelschritt, `duration` in s.
    pub fn predict_coast(&self, duration: f64) -> Vec<State> {
        let start = self.core.state;
        let mut states = vec![start];
        dopri5(start, start.t + duration, Tolerance::default(), gravity, |s| states.push(*s));
        states
    }

    /// Regelschritt der Länge `control`, davon werden `part` Takte geflogen.
    fn step(&self, core: &mut Core, control: u64, part: u64) {
        let seconds = |n: u64| n as f64 / f64::from(TICKS_PER_SECOND);
        let (h, dt) = (seconds(control), seconds(part));
        let command = self.command(core, h);

        let rates = core.rates + (command.rates - core.rates) * (dt / h);
        let (middle, main, rcs) = self.engines(core, &command.action, rates, dt);
        let nose = middle.rotate(NOSE);
        let thrust = burn(&mut core.ship, nose * main + rcs, (main + rcs.length()) * dt);

        // Leapfrog wie in `integrator`, mit gemerkter Schwerebeschleunigung.
        let ticks = core.ticks + part;
        let (s, t) = (core.state, self.time(ticks));
        let half = s.vel + (core.gravity + thrust) * (0.5 * dt);
        let pos = s.pos + half * dt;
        let g = gravity(t, pos);
        let state = State { t, pos, vel: half + (g + thrust) * (0.5 * dt) };

        core.attitude = attitude::integrate(core.attitude, core.rates, rates, dt);
        core.rates = rates;
        core.ticks = ticks;
        core.state = state;
        core.gravity = g;
        if let Some(route) = self.route.as_ref().filter(|r| t >= r.end) {
            let (from, span) = match core.hold {
                Some(hold) => (hold, t - hold.t),
                None => (route.target.state(route.end), t - route.end),
            };
            let mut hold = leapfrog(from, span, gravity);
            hold.t = t;
            core.hold = Some(hold);
        }
    }

    /// Lage in der Mitte eines Stücks `dt`, an dessen Ende die Drehraten
    /// `rates` gelten, dazu Haupttriebwerk in m/s² und Düsen (Welt).
    fn engines(&self, core: &Core, action: &Action, rates: Vec3, dt: f64) -> (Quat, f64, Vec3) {
        let middle = attitude::integrate(
            core.attitude,
            core.rates,
            core.rates + (rates - core.rates) * 0.5,
            0.5 * dt,
        );
        let (main, rcs) = match *action {
            Action::Direct { main, rcs_body } => (main, middle.rotate(rcs_body)),
            Action::Track { accel, main } => {
                let nose = middle.rotate(NOSE);
                let aligned = main && angle_between(nose, accel) < THRUST_CONE;
                let main = if aligned { accel.dot(nose).clamp(0.0, self.max_accel) } else { 0.0 };
                (main, clamp_length(accel - nose * main, RCS_ACCEL))
            }
        };
        (middle, main, rcs)
    }

    /// Triebwerke und Drehung im nächsten vollen Regelschritt, ohne das Schiff
    /// zu verändern. Drehen kostet keinen Treibstoff, Schub bei leerem Tank
    /// gibt es nicht.
    pub fn activity(&self) -> Activity {
        let core = &self.core;
        let h = self.step_ticks() as f64 / f64::from(TICKS_PER_SECOND);
        let command = self.command(core, h);
        let (middle, main, rcs) = self.engines(core, &command.action, command.rates, h);
        // Anteil, für den der Treibstoff noch reicht.
        let mut ship = core.ship;
        let share = burn(&mut ship, NOSE, (main + rcs.length()) * h).x;
        Activity {
            main: main / self.max_accel * share,
            rcs: middle.inverse().rotate(rcs) * share,
            turn: (command.rates - core.rates) * (1.0 / h),
        }
    }

    fn command(&self, core: &Core, h: f64) -> Command {
        let coast = Command {
            rates: core.rates,
            action: Action::Direct { main: 0.0, rcs_body: Vec3::ZERO },
        };
        match self.mode {
            Mode::Coast => coast,
            Mode::Manual => self.manual(core, h),
            Mode::Autopilot => self.route.as_ref().map_or(coast, |r| self.guide(r, core, h)),
        }
    }

    fn manual(&self, core: &Core, h: f64) -> Command {
        let input = &self.input;
        let max = self.limits.accel * h;
        let axis = |rate: f64, stick: f64| {
            if stick != 0.0 {
                rate + stick.clamp(-1.0, 1.0) * max
            } else if input.hold {
                rate - rate.clamp(-max, max)
            } else {
                rate
            }
        };
        let (w, r) = (core.rates, input.rotate);
        let rates = Vec3::new(axis(w.x, r.x), axis(w.y, r.y), axis(w.z, r.z));
        Command {
            rates: clamp_length(rates, self.limits.rate),
            action: Action::Direct {
                main: input.throttle.clamp(0.0, 1.0) * self.max_accel,
                rcs_body: clamp_length(input.translate, 1.0) * RCS_MANUAL,
            },
        }
    }

    /// Vorsteuerung aus dem Plan plus PD-Rückführung auf die Referenzbahn.
    fn guide(&self, route: &Route, core: &Core, h: f64) -> Command {
        let t = core.state.t;
        let plan = &route.plan;
        // Mittlerer Planschub im Schritt, damit Phasenwechsel stimmen.
        let mut feed = Vec3::ZERO;
        let mut from = plan.start.t;
        for (end, thrust) in plan.phases() {
            let overlap = (end.min(t + h) - from.max(t)).max(0.0);
            feed += thrust * (overlap / h);
            from = end;
        }

        let mut accel = feed;
        if let Some((pos, vel)) = self.deviation(route, core) {
            // Bei großer Abweichung nur so schnell annähern, dass die Düsen
            // noch rechtzeitig bremsen können.
            let speed = (2.0 * RCS_ACCEL * pos.length()).sqrt();
            accel += (vel + clamp_length(pos * (KP / KD), speed)) * KD;
        }

        let arrived = t >= route.end;
        let burning = feed != Vec3::ZERO;
        let correcting = arrived && accel.length() > RCS_ACCEL;
        let aim = if burning || correcting {
            accel
        } else if t < plan.phases()[0].0 {
            plan.boost
        } else if !arrived {
            plan.brake
        } else {
            Vec3::ZERO
        };
        Command {
            rates: attitude::steer(core.attitude, core.rates, aim, self.limits, h),
            action: Action::Track { accel, main: burning || correcting },
        }
    }

    /// Abweichung (Soll minus Ist) von der Referenz; vor Planbeginn keine.
    fn deviation(&self, route: &Route, core: &Core) -> Option<(Vec3, Vec3)> {
        let s = core.state;
        let goal = match core.hold {
            Some(hold) => hold,
            None if s.t >= route.plan.start.t => route.track.sample(s.t),
            None => return None,
        };
        Some((goal.pos - s.pos, goal.vel - s.vel))
    }

    /// Plan beendet und höchstens 1 km und 1 m/s neben der Zielbahn.
    pub fn arrived(&self) -> bool {
        let Some(route) = self.route.as_ref().filter(|r| self.core.state.t >= r.end) else {
            return false;
        };
        self.deviation(route, &self.core)
            .is_some_and(|(p, v)| p.length() < ARRIVED_POS && v.length() < ARRIVED_VEL)
    }

    /// Die Abweichung ist für die Regelung in der Restzeit zu groß.
    pub fn needs_replan(&self) -> bool {
        let Some(route) = &self.route else { return false };
        let Some((pos, vel)) = self.deviation(route, &self.core) else { return false };
        let left = (route.end - self.core.state.t).max(0.0);
        let spare = (self.max_accel - route.plan.accel).max(0.0) + RCS_ACCEL;
        pos.length() > (spare * left * left / 16.0).clamp(5e3, 1e6)
            || vel.length() > (spare * left / 4.0).clamp(5.0, 200.0)
    }
}

/// Zieht den Treibstoff für `dv` ab und liefert die erreichte Beschleunigung.
/// Reicht er nicht, wird nur der Rest verbrannt.
fn burn(ship: &mut Ship, accel: Vec3, dv: f64) -> Vec3 {
    if dv <= 0.0 {
        return Vec3::ZERO;
    }
    if ship.burn(dv) {
        return accel;
    }
    let rest = ship.delta_v();
    ship.propellant = 0.0;
    accel * (rest / dv)
}

fn clamp_length(v: Vec3, max: f64) -> Vec3 {
    let l = v.length();
    if l > max { v * (max / l) } else { v }
}
