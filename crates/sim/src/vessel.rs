//! Steuerbares Schiff: Lage, Antrieb und Autopilot in festen Regelschritten.
//!
//! Die Zeit zählt in ganzen Takten von 1/64 s ab der Epoche. Gerechnet werden
//! nur volle Schritte, daher hängt der Zustand nicht davon ab, wie die Aufrufe
//! von [`Vessel::advance_to`] die Zeit aufteilen.

use crate::{
    Assist, Body, State, Track, Vec3,
    attitude::{self, Limits, NOSE, Quat, angle_between},
    autopilot::{PLAN_MARGIN, Plan, Target},
    clock::TICKS_PER_SECOND,
    ephemeris::{gravity, gravity_from, positions},
    impact::{self, Impact},
    integrator::{Tolerance, dopri5_bounded, leapfrog},
    ship::Ship,
};
use std::{f64::consts::PI, fmt::Debug, sync::Arc};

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
/// Zeitkonstante, mit der beim Einschwenken der Geschwindigkeitsfehler
/// abgebaut wird, in s.
const ORBIT_TAU: f64 = 10.0;
/// Rückführung beim Halten der Kreisbahn, 1/s.
const ORBIT_KD: f64 = 0.05;
const ORBIT_KR: f64 = 0.005;
/// Ab so kleinem Fehler (m/s) gilt die Kreisbahn als erreicht.
const ORBIT_DONE: f64 = 1.0;
/// Höchster Anteil des Schubs für die Höhe, der Rest gewinnt Bahntempo.
const ORBIT_RADIAL_SHARE: f64 = 0.9;

/// Höchstens so viel (Sinus, 60°) darf das Ziel neben der Drehebene des
/// Piloten liegen, sonst wird die Achse neu gewählt.
const OFF_PLANE: f64 = 0.866;
/// Darunter (Sinus) taugt `Nase × Ziel` nicht als Drehachse.
const MIN_AXIS: f64 = 1e-3;
/// Rückführung in die Drehebene, 1/s.
const PLANE_KP: f64 = 0.5;
/// Anteil der Beschleunigung, den das Halten der Ebene höchstens bekommt.
const PLANE_SHARE: f64 = 0.3;

/// Ein fremdes Lageprogramm, das die ausgefallene Regelung ersetzt.
///
/// Es wird auch für verworfene Probeschritte gerufen: Die Antwort darf nur von
/// den beiden Werten abhängen.
pub trait Pilot: Send + Sync + Debug {
    /// `angle_deg`: Winkel zum Ziel um die Drehachse, positiv, wenn das Ziel
    /// in positiver Drehrichtung liegt. `rate_deg`: Drehrate um die Achse in
    /// °/s. Liefert -1 bis 1 der Drehbeschleunigung; `None`: keine Drehkräfte.
    fn steer(&self, angle_deg: f64, rate_deg: f64) -> Option<f64>;
}

/// Fremde Programme hinter den Tasten der Handsteuerung. Jede Antwort darf nur
/// von den Werten des Aufrufs abhängen, wie beim [`Pilot`]; `None`: keine.
pub trait Helm: Send + Sync + Debug {
    /// Die Knüppelstellung -1 bis 1 aus den beiden Tasten einer Achse.
    fn turn(&self, left: bool, right: bool) -> Option<f64>;
    /// -1 bis 1 der Drehbeschleunigung beim Halten, bei dieser Drehrate um eine
    /// Achse in °/s.
    fn brake(&self, rate_deg: f64) -> Option<f64>;
    /// Der Schub 0 bis 1 aus der Stellung des Hebels, die darüber hinaus gehen
    /// kann.
    fn lever(&self, lever: f64) -> Option<f64>;
}

/// Kleinster Radius, auf dem [`Mode::Orbit`] eine Bahn anlegt: 2 % des
/// Körperradius, mindestens 30 km über der Oberfläche.
pub fn orbit_floor(body: Body) -> f64 {
    body.radius() + (0.02 * body.radius()).max(30e3)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    /// Triebwerke aus, das Schiff dreht sich frei weiter.
    #[default]
    Coast,
    Manual,
    Autopilot,
    /// In eine Kreisbahn einschwenken und sie halten, siehe
    /// [`Vessel::enter_orbit`].
    Orbit,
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

/// Ziel von [`Mode::Orbit`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Insertion {
    pub body: Body,
    /// Normale der Bahnebene, in Flugrichtung.
    pub normal: Vec3,
    /// Radius der erreichten Kreisbahn.
    pub radius: Option<f64>,
}

/// Was sich von einem [`Vessel`] nicht neu berechnen lässt, zum Speichern.
/// Programme ([`Pilot`], [`Helm`]) und ein Aufschlag gehören nicht dazu.
#[derive(Clone, Copy, Debug)]
pub struct VesselSnapshot {
    /// Zeit des Takts 0.
    pub epoch: f64,
    pub max_accel: f64,
    pub ticks: u64,
    pub pos: Vec3,
    pub vel: Vec3,
    pub attitude: Quat,
    pub rates: Vec3,
    pub ship: Ship,
    pub hold: Option<State>,
    pub orbit: Option<Insertion>,
    pub axis: Option<Vec3>,
    pub mode: Mode,
    pub input: ManualInput,
    pub assist: Option<Assist>,
    pub route: Option<(Plan, Target)>,
    pub failed: bool,
}

/// Lage zum Körper beim Einschwenken.
struct Around {
    up: Vec3,
    distance: f64,
    vel: Vec3,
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
    /// Orte der Körper zu `state.t`, für die Berührung im nächsten Schritt.
    bodies: [Vec3; Body::ALL.len()],
    orbit: Option<Insertion>,
    /// Gesetzt, sobald das Schiff einen Körper berührt hat.
    impact: Option<Impact>,
    /// Drehachse des Piloten im Körpersystem, quer zur Nase.
    axis: Option<Vec3>,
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
    /// Neue Drehachse des Piloten; `None` lässt die alte.
    axis: Option<Vec3>,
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
    assist: Option<Assist>,
    route: Option<Route>,
    pilot: Option<Arc<dyn Pilot>>,
    helm: Option<Arc<dyn Helm>>,
    /// Die eingebaute Lageregelung ist ausgefallen.
    failed: bool,
}

impl Vessel {
    /// `state.t` wird zur Epoche, `max_accel` in m/s². Die Nase zeigt anfangs
    /// in Flugrichtung.
    pub fn new(state: State, ship: Ship, max_accel: f64) -> Self {
        let bodies = positions(state.t);
        let core = Core {
            ticks: 0,
            state,
            gravity: gravity_from(&bodies, state.pos),
            attitude: Quat::look_along(state.vel, Vec3::Z),
            rates: Vec3::ZERO,
            ship,
            hold: None,
            bodies,
            orbit: None,
            impact: None,
            axis: None,
        };
        Self {
            core,
            epoch: state.t,
            max_accel,
            limits: Limits::default(),
            mode: Mode::Coast,
            input: ManualInput::default(),
            assist: None,
            route: None,
            pilot: None,
            helm: None,
            failed: false,
        }
    }

    pub fn snapshot(&self) -> VesselSnapshot {
        let Self {
            core,
            epoch,
            max_accel,
            limits: _, // immer die Vorgabe
            mode,
            input,
            assist,
            route,
            pilot: _,
            helm: _,
            failed,
        } = self;
        let Core {
            ticks,
            state,      // `t` folgt aus den Takten
            gravity: _, // folgt aus Ort und Zeit, wie `bodies`
            attitude,
            rates,
            ship,
            hold,
            bodies: _,
            orbit,
            impact: _,
            axis,
        } = *core;
        VesselSnapshot {
            epoch: *epoch,
            max_accel: *max_accel,
            ticks,
            pos: state.pos,
            vel: state.vel,
            attitude,
            rates,
            ship,
            hold,
            orbit,
            axis,
            mode: *mode,
            input: *input,
            assist: *assist,
            route: route.as_ref().map(|r| {
                let Route { plan, target, track: _, end: _ } = r;
                (*plan, *target)
            }),
            failed: *failed,
        }
    }

    /// Das Schiff zum Schnappschuss, ohne Programme. Die Bahn wird aus dem
    /// Plan neu gerechnet; `None`, wenn sie dabei mehr als `attempts`
    /// Schrittversuche je Phase braucht.
    pub fn restore(s: VesselSnapshot, attempts: u64) -> Option<Self> {
        let route = match s.route {
            Some((plan, target)) => {
                let track = Track::from_plan_bounded(&plan, attempts)?;
                Some(Route { plan, target, track, end: plan.phases()[2].0 })
            }
            None => None,
        };
        let t = s.epoch + s.ticks as f64 / f64::from(TICKS_PER_SECOND);
        let bodies = positions(t);
        let core = Core {
            ticks: s.ticks,
            state: State { t, pos: s.pos, vel: s.vel },
            gravity: gravity_from(&bodies, s.pos),
            attitude: s.attitude,
            rates: s.rates,
            ship: s.ship,
            hold: s.hold,
            bodies,
            orbit: s.orbit,
            impact: None,
            axis: s.axis,
        };
        Some(Self {
            core,
            epoch: s.epoch,
            max_accel: s.max_accel,
            limits: Limits::default(),
            mode: s.mode,
            input: s.input,
            assist: s.assist,
            route,
            pilot: None,
            helm: None,
            failed: s.failed,
        })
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
    /// Die eingeschaltete Ausrichthilfe; sie wirkt nur von Hand.
    pub fn assist(&self) -> Option<Assist> {
        self.assist
    }
    pub fn plan(&self) -> Option<&Plan> {
        self.route.as_ref().map(|r| &r.plan)
    }
    pub fn target(&self) -> Option<&Target> {
        self.route.as_ref().map(|r| &r.target)
    }

    /// Länge des nächsten Regelschritts in Takten.
    pub fn step_ticks(&self) -> u64 {
        if self.mode == Mode::Manual { STEP_MANUAL } else { STEP_AUTO }
    }
    pub fn pilot(&self) -> Option<Arc<dyn Pilot>> {
        self.pilot.clone()
    }
    pub fn attitude_failed(&self) -> bool {
        self.failed
    }
    /// Gilt ab dem nächsten Regelschritt.
    pub fn set_pilot(&mut self, pilot: Option<Arc<dyn Pilot>>) {
        self.pilot = pilot;
    }
    pub fn helm(&self) -> Option<Arc<dyn Helm>> {
        self.helm.clone()
    }
    /// Gilt ab dem nächsten Regelschritt.
    pub fn set_helm(&mut self, helm: Option<Arc<dyn Helm>>) {
        self.helm = helm;
    }
    /// Mit ausgefallener Lageregelung richtet von Hand nur der [`Pilot`] aus,
    /// und beim Halten bremst nur der [`Helm`].
    pub fn set_attitude_failure(&mut self, failed: bool) {
        self.failed = failed;
    }
    /// Winkel in Grad und Drehrate in °/s, wie sie der [`Pilot`] am letzten
    /// Regelschritt bekommt. `None`, wenn er gerade nicht gefragt ist.
    pub fn steering(&self) -> Option<(f64, f64)> {
        let core = &self.core;
        let active = self.failed
            && self.mode == Mode::Manual
            && self.input.rotate == Vec3::ZERO
            && core.impact.is_none();
        let assist = self.assist.filter(|_| active)?;
        let dir = assist.aim.direction(core.state, assist.body)?;
        let d = core.attitude.inverse().rotate(dir);
        let (_, angle, rate) = sensors(core, d);
        Some((angle, rate))
    }

    /// Die Berührung, die das Schiff zerstört hat. Danach ruht es relativ
    /// zum Körper und alle Triebwerke sind aus.
    pub fn impact(&self) -> Option<Impact> {
        self.core.impact
    }
    /// Körper, um den [`Mode::Orbit`] einschwenkt.
    pub fn orbit_body(&self) -> Option<Body> {
        self.core.orbit.map(|o| o.body)
    }
    /// Radius der erreichten Kreisbahn, die jetzt gehalten wird.
    pub fn orbit_radius(&self) -> Option<f64> {
        self.core.orbit.and_then(|o| o.radius)
    }

    /// Schwenkt ab dem nächsten Regelschritt in eine Kreisbahn um `body` ein,
    /// in der jetzigen Bahnebene. `false` um die Sonne und nach dem Aufschlag.
    pub fn enter_orbit(&mut self, body: Body) -> bool {
        if body == Body::Sun || self.core.impact.is_some() {
            return false;
        }
        let now = self.core.state;
        let center = body.state(now.t);
        let (r, v) = (now.pos - center.pos, now.vel - center.vel);
        let up = r.normalize();
        let momentum = up.cross(v);
        let circular = (body.mu() / r.length()).sqrt();
        let normal = if momentum.length() > 0.02 * circular {
            momentum.normalize()
        } else {
            // Fast senkrechter Fall: ohne Bahnebene rechtläufig zur Ekliptik.
            let north = if up.z.abs() < 0.99 { Vec3::Z } else { NOSE };
            (north - up * north.dot(up)).normalize()
        };
        self.core.orbit = Some(Insertion { body, normal, radius: None });
        self.mode = Mode::Orbit;
        self.assist = None;
        true
    }

    /// Setzt die Lage direkt und ohne Drehung, z. B. beim Aufbau einer Szene.
    pub fn set_attitude(&mut self, attitude: Quat) {
        self.core.attitude = attitude.normalize();
        self.core.rates = Vec3::ZERO;
    }
    /// Gilt ab dem nächsten Regelschritt. Außer der Handsteuerung schaltet
    /// jeder Modus die Ausrichthilfe ab.
    pub fn set_mode(&mut self, mode: Mode) {
        self.mode = mode;
        if mode != Mode::Manual {
            self.assist = None;
        }
    }
    /// Gilt ab dem nächsten Regelschritt. Drehen von Hand schaltet die
    /// Ausrichthilfe ab.
    pub fn set_input(&mut self, input: ManualInput) {
        self.input = input;
        if input.rotate != Vec3::ZERO {
            self.assist = None;
        }
    }
    /// Gilt ab dem nächsten Regelschritt: Die Nase folgt in der Handsteuerung
    /// der Richtung, Schub und Düsen bleiben beim Spieler.
    pub fn set_assist(&mut self, assist: Option<Assist>) {
        // Neu eingeschaltet wählt der Pilot seine Drehachse neu.
        if assist != self.assist {
            self.core.axis = None;
        }
        self.assist = assist;
    }

    /// Folgt ab jetzt dem Plan und schaltet den Autopiloten ein.
    pub fn engage(&mut self, plan: Plan, target: Target) {
        let track = Track::from_plan(&plan);
        let end = plan.phases()[2].0;
        self.route = Some(Route { plan, target, track, end });
        self.core.hold = None;
        self.mode = Mode::Autopilot;
        self.assist = None;
    }

    fn time(&self, ticks: u64) -> f64 {
        self.epoch + ticks as f64 / f64::from(TICKS_PER_SECOND)
    }

    /// Rechnet alle vollen Schritte, die bis `ticks` enden, und eine
    /// Berührung bis `ticks`.
    pub fn advance_to(&mut self, ticks: u64) {
        let mut core = self.core;
        self.run(&mut core, ticks);
        self.core = core;
    }

    /// Zustand und Lage zur Anzeige bei `ticks`, mit angebrochenem Schritt und
    /// ohne das Schiff zu verändern.
    pub fn render_state(&self, ticks: u64) -> (State, Quat) {
        let mut core = self.core;
        self.run(&mut core, ticks);
        if core.impact.is_none() && core.ticks < ticks {
            let part = ticks - core.ticks;
            self.step(&mut core, self.step_ticks(), part);
        }
        (core.state, core.attitude)
    }

    /// Volle Schritte bis `ticks`. Liegt die erste Berührung im angebrochenen
    /// Schritt, aber vor `ticks`, zählt sie schon jetzt: So hängt ihr
    /// Zeitpunkt nicht von der Aufteilung der Zeit ab.
    fn run(&self, core: &mut Core, ticks: u64) {
        let step = self.step_ticks();
        while core.impact.is_none() && core.ticks.saturating_add(step) <= ticks {
            self.step(core, step, step);
        }
        if core.impact.is_none() && core.ticks < ticks {
            let mut next = *core;
            self.step(&mut next, step, step);
            if next.impact.is_some_and(|i| i.t <= self.time(ticks)) {
                *core = next;
            }
        }
        if let Some(hit) = core.impact {
            // Ruht relativ zum Körper, frühestens ab dem Takt der Berührung.
            let contact = ((hit.t - self.epoch) * f64::from(TICKS_PER_SECOND)).ceil() as u64;
            core.ticks = ticks.max(contact);
            let body = hit.body.state(self.time(core.ticks));
            core.state = State { pos: body.pos + hit.normal * hit.body.radius(), ..body };
        }
    }

    /// Antriebslose Bahn ab dem letzten Regelschritt, `duration` in s.
    pub fn predict_coast(&self, duration: f64) -> Vec<State> {
        let start = self.core.state;
        // So viele Versuche braucht keine Vorschau.
        coast_path(start, start.t + duration, u64::MAX).unwrap_or_default()
    }

    /// Regelschritt der Länge `control`, davon werden `part` Takte geflogen.
    /// Eine Berührung wird nur in vollen Schritten gesucht.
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
        let bodies = positions(t);
        let g = gravity_from(&bodies, pos);
        let state = State { t, pos, vel: half + (g + thrust) * (0.5 * dt) };

        core.axis = command.axis.or(core.axis);
        core.attitude = attitude::integrate(core.attitude, core.rates, rates, dt);
        core.rates = rates;
        core.ticks = ticks;
        core.state = state;
        core.gravity = g;
        if part == control {
            core.impact = impact::contact((s, &core.bodies), (state, &bodies));
            if core.impact.is_some() {
                core.rates = Vec3::ZERO;
            }
        }
        core.bodies = bodies;
        self.check_orbit(core);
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
            axis: None,
        };
        if core.impact.is_some() {
            return coast;
        }
        match self.mode {
            Mode::Coast => coast,
            Mode::Manual => self.manual(core, h),
            Mode::Autopilot => self.route.as_ref().map_or(coast, |r| self.guide(r, core, h)),
            Mode::Orbit => core.orbit.map_or(coast, |o| self.insert(o, core, h)),
        }
    }

    fn manual(&self, core: &Core, h: f64) -> Command {
        let input = &self.input;
        let main = input.throttle.clamp(0.0, 1.0) * self.max_accel;
        let rcs_body = clamp_length(input.translate, 1.0) * RCS_MANUAL;
        let action = Action::Direct { main, rcs_body };
        if let Some(assist) = self.assist.filter(|_| input.rotate == Vec3::ZERO) {
            let thrust = core.attitude.rotate(NOSE * main + rcs_body);
            if self.failed {
                return self.piloted(assist, core, thrust, action, h);
            }
            return Command { rates: self.follow(assist, core, thrust, h), action, axis: None };
        }
        let max = self.limits.accel * h;
        let axis = |rate: f64, stick: f64| {
            if stick != 0.0 {
                rate + stick.clamp(-1.0, 1.0) * max
            } else if input.hold && self.failed {
                self.braked(rate, max)
            } else if input.hold {
                rate - rate.clamp(-max, max)
            } else {
                rate
            }
        };
        let (w, r) = (core.rates, input.rotate);
        let rates = Vec3::new(axis(w.x, r.x), axis(w.y, r.y), axis(w.z, r.z));
        Command { rates: clamp_length(rates, self.limits.rate), action, axis: None }
    }

    /// Eine Drehrate nach einem Schritt Halten mit dem [`Helm`], höchstens um
    /// `max` anders. Über den Stillstand hinaus bremsen die Düsen nie.
    fn braked(&self, rate: f64, max: f64) -> f64 {
        let force = self.helm.as_ref().and_then(|h| h.brake(rate.to_degrees()));
        let change = force.filter(|f| f.is_finite()).map_or(0.0, |f| f.clamp(-1.0, 1.0) * max);
        if change * rate < 0.0 && change.abs() > rate.abs() { 0.0 } else { rate + change }
    }

    /// Drehraten der Ausrichthilfe. Die Richtung wandert mit Bahn und Schub,
    /// deshalb wird ein Schritt vorausgerechnet und ihre Drehung vorgesteuert:
    /// [`attitude::steer`] regelt im mitdrehenden System.
    fn follow(&self, assist: Assist, core: &Core, thrust: Vec3, h: f64) -> Vec3 {
        let now = core.state;
        let Some(dir) = assist.aim.direction(now, assist.body) else {
            return attitude::steer(core.attitude, core.rates, Vec3::ZERO, self.limits, h);
        };
        let drift = self.drift(assist, core, thrust, dir, h);
        let drift = core.attitude.inverse().rotate(drift);
        // Um die Nase gibt es nichts nachzuführen.
        let drift = Vec3::new(0.0, drift.y, drift.z);
        let rates = attitude::steer(core.attitude, core.rates - drift, dir, self.limits, h);
        clamp_length(rates + drift, self.limits.rate)
    }

    /// Drehung der Zielrichtung `dir` in rad/s (Welt), einen Schritt
    /// vorausgerechnet.
    fn drift(&self, assist: Assist, core: &Core, thrust: Vec3, dir: Vec3, h: f64) -> Vec3 {
        let now = core.state;
        let accel = core.gravity + thrust;
        let next = State {
            t: now.t + h,
            pos: now.pos + now.vel * h + accel * (0.5 * h * h),
            vel: now.vel + accel * h,
        };
        assist.aim.direction(next, assist.body).map_or(Vec3::ZERO, |to| {
            let angle = angle_between(dir, to);
            // Ein Sprung, z. B. beim Durchgang durch Tempo null, ist keine Drehung.
            if angle > self.limits.rate * h {
                Vec3::ZERO
            } else {
                dir.cross(to).normalize() * (angle / h)
            }
        })
    }

    /// Ausgefallene Lageregelung: Der [`Pilot`] beschleunigt um seine Achse.
    /// Quer dazu hält das Schiff die Drehung ruhig und das Ziel in der Ebene,
    /// ohne den Winkel und die Rate des Piloten zu ändern.
    fn piloted(
        &self,
        assist: Assist,
        core: &Core,
        thrust: Vec3,
        action: Action,
        h: f64,
    ) -> Command {
        let idle = |action, axis| Command { rates: core.rates, action, axis };
        let Some(dir) = assist.aim.direction(core.state, assist.body) else {
            return idle(action, None);
        };
        let d = core.attitude.inverse().rotate(dir).normalize();
        let (axis, angle, rate) = sensors(core, d);
        let answer = self.pilot.as_ref().and_then(|p| p.steer(angle, rate));
        let Some(force) = answer.filter(|f| f.is_finite()) else {
            return idle(action, Some(axis));
        };
        let max = self.limits.accel * h;

        // Senkrecht zur Achse: Nur die Drehung um `level` holt das Ziel in die
        // Ebene zurück, alles andere wird gebremst.
        let along = core.rates.dot(axis);
        let across = core.rates - axis * along;
        let level = d.cross(axis).normalize();
        let off = d.dot(axis).clamp(-1.0, 1.0).asin();
        let drift = core.attitude.inverse().rotate(self.drift(assist, core, thrust, dir, h));
        let back = (PLANE_KP * off.abs())
            .min((self.limits.accel * PLANE_SHARE * off.abs()).sqrt())
            .copysign(off);
        let goal = level * (drift.dot(level) + back);
        let across = across + clamp_length(goal - across, PLANE_SHARE * max);
        let change = across - (core.rates - axis * along);

        // Der Rest der Beschleunigung und der Höchstrate gehört dem Piloten.
        let left = (max * max - change.dot(change)).max(0.0).sqrt();
        let top = (self.limits.rate.powi(2) - across.dot(across)).max(0.0).sqrt();
        let want = (along + force.clamp(-1.0, 1.0) * max).clamp(-top, top);
        let next = along + (want - along).clamp(-left, left);
        Command { rates: across + axis * next, action, axis: Some(axis) }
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
            axis: None,
        }
    }

    fn around(&self, body: Body, core: &Core) -> Around {
        let center = body.state(core.state.t);
        let r = core.state.pos - center.pos;
        Around { up: r.normalize(), distance: r.length(), vel: core.state.vel - center.vel }
    }

    /// Fehler zur Kreisbahn: Kreisbahngeschwindigkeit beim jetzigen Radius
    /// quer zu `up`. Unter [`orbit_floor`] dazu Steigen, beim Halten die
    /// Rückkehr zum gemerkten Radius.
    fn orbit_error(&self, goal: Insertion, at: &Around) -> Vec3 {
        let climb = match goal.radius {
            Some(radius) => (ORBIT_KR * (radius - at.distance)).clamp(-20.0, 20.0),
            None => (0.01 * (orbit_floor(goal.body) - at.distance)).clamp(0.0, 50.0),
        };
        let speed = (goal.body.mu() / goal.radius.unwrap_or(at.distance)).sqrt();
        goal.normal.cross(at.up).normalize() * speed + at.up * climb - at.vel
    }

    /// Regelgesetz von [`Mode::Orbit`]: Geschwindigkeitsfehler über
    /// [`ORBIT_TAU`] abbauen und dabei tragen, was die Fliehkraft von der
    /// Schwere nicht aufhebt.
    fn insert(&self, goal: Insertion, core: &Core, h: f64) -> Command {
        let at = self.around(goal.body, core);
        let (up, d, mu) = (at.up, at.distance, goal.body.mu());
        let error = self.orbit_error(goal, &at);
        let sink = at.vel.dot(up);
        let across = at.vel - up * sink;
        let weight = mu / (d * d) - across.dot(across) / d;

        if goal.radius.is_some() {
            let accel = clamp_length(error * ORBIT_KD + up * weight, RCS_ACCEL);
            return Command {
                rates: attitude::steer(core.attitude, core.rates, Vec3::ZERO, self.limits, h),
                action: Action::Track { accel, main: false },
                axis: None,
            };
        }

        let mut radial = error.dot(up) / ORBIT_TAU + weight;
        // Beim Sinken: rechtzeitig vor der Oberfläche abfangen.
        if sink < 0.0 {
            let room = (d - goal.body.radius() - 5e3).max(1e3);
            radial = radial.max(weight + sink * sink / (2.0 * room));
        }
        // Droht der Aufschlag, nie nach unten schieben. Nur das Steigen über
        // dem Mindestradius darf gebremst werden, sonst schießt es weit hinaus.
        let floor = orbit_floor(goal.body);
        if (sink <= 0.0 || d < floor)
            && d < 3.0 * goal.body.radius()
            && periapsis(up * d, at.vel, mu) < floor
        {
            radial = radial.max(0.0);
        }
        let limit = self.max_accel;
        let mut tangential = (error - up * error.dot(up)) * (1.0 / ORBIT_TAU);
        if (up * radial + tangential).length() > limit {
            radial = radial.clamp(-ORBIT_RADIAL_SHARE * limit, ORBIT_RADIAL_SHARE * limit);
            tangential = clamp_length(tangential, (limit * limit - radial * radial).sqrt());
        }
        let accel = up * radial + tangential;
        let main = accel.length() > RCS_ACCEL;
        let aim = if main { accel } else { Vec3::ZERO };
        Command {
            rates: attitude::steer(core.attitude, core.rates, aim, self.limits, h),
            action: Action::Track { accel, main },
            axis: None,
        }
    }

    /// Merkt den Radius, sobald die Kreisbahn erreicht ist.
    fn check_orbit(&self, core: &mut Core) {
        let (Mode::Orbit, Some(goal @ Insertion { radius: None, .. })) = (self.mode, core.orbit)
        else {
            return;
        };
        let at = self.around(goal.body, core);
        if at.distance > orbit_floor(goal.body) - 1e3
            && self.orbit_error(goal, &at).length() < ORBIT_DONE
        {
            core.orbit = Some(Insertion { radius: Some(at.distance), ..goal });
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

/// Antriebslose Bahn ab `start` bis `t_end`, wie [`Vessel::predict_coast`].
/// `None` nach `attempts` Schrittversuchen.
pub fn coast_path(start: State, t_end: f64, attempts: u64) -> Option<Vec<State>> {
    let mut states = vec![start];
    let tol = Tolerance::default();
    dopri5_bounded(start, t_end, tol, attempts, impact::coast_gravity, |s| states.push(*s))?;
    Some(states)
}

/// Drehachse, Winkel in Grad und Rate in °/s zur Zielrichtung `d` im
/// Körpersystem. Die gemerkte Achse bleibt, solange das Ziel nahe ihrer Ebene
/// liegt.
///
/// Eine neue Achse ist `±Nase × Ziel`. Das Vorzeichen folgt nicht dem Ziel,
/// sondern dem Schiff (positiv um die Hochachse +Z), damit der Winkel je nach
/// Seite des Ziels positiv oder negativ ist.
fn sensors(core: &Core, d: Vec3) -> (Vec3, f64, f64) {
    let d = d.normalize();
    let axis = match core.axis {
        Some(axis) if d.dot(axis).abs() < OFF_PLANE => axis,
        kept => {
            let cross = NOSE.cross(d);
            // Bei 0° und 180° taugt jede Querachse, am besten die der
            // laufenden Drehung.
            let turning = Vec3::new(0.0, core.rates.y, core.rates.z);
            let axis = if cross.length() > MIN_AXIS {
                cross.normalize()
            } else if turning.length() > MIN_AXIS {
                turning.normalize()
            } else {
                Vec3::Z
            };
            let flip = match kept {
                Some(old) => axis.dot(old) < 0.0,
                None if axis.z.abs() > 1e-6 => axis.z < 0.0,
                None => axis.y < 0.0,
            };
            if flip { -axis } else { axis }
        }
    };
    let angle = d.dot(axis.cross(NOSE)).atan2(d.dot(NOSE));
    (axis, angle * (180.0 / PI), core.rates.dot(axis) * (180.0 / PI))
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

/// Tiefster Abstand zum Mittelpunkt auf der jetzigen Keplerbahn.
fn periapsis(r: Vec3, v: Vec3, mu: f64) -> f64 {
    let e = (r * (v.dot(v) - mu / r.length()) - v * r.dot(v)) * (1.0 / mu);
    let h = r.cross(v);
    h.dot(h) / mu / (1.0 + e.length())
}

fn clamp_length(v: Vec3, max: f64) -> Vec3 {
    let l = v.length();
    if l > max { v * (max / l) } else { v }
}
