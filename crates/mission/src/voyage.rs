//! Eine laufende Reise: Schiff, Uhr, Flug und Planung. `game` reicht nur
//! Eingaben herein und zeichnet.

use crate::{
    Flight, FlightConfig, Planner,
    burn::{self, Burn, End, Engine},
    hud::PlanFailure,
    lens,
    scene::reference_body,
    station, thrusters,
    trail::Trail,
};
use lang::Text;
use sim::{
    AU, Aim, Assist, Body, G0, Helm, Impact, ManualInput, Mode, Pilot, Quat, SimClock, State,
    Station, Vec3, Vessel,
    attitude::NOSE,
    autopilot::{Target, replan},
    clock::TICKS_PER_SECOND,
    impact::find_impact,
    ship::Ship,
    time::{DAY, from_date},
    vessel::Activity,
};
use std::sync::Arc;

/// Höchster Zeitraffer bei Handsteuerung.
pub const MANUAL_WARP: u32 = 100;
/// Längere Bilder (z. B. nach einem Hänger) zählen nur so lang, in s.
const MAX_FRAME: f64 = 0.25;
/// Abstand der Spurpunkte in Takten (64 s).
pub(crate) const TRAIL_TICKS: u64 = 4096;
/// Die Vorschau wird höchstens so oft neu gerechnet, in s Echtzeit.
const PREDICTION_PERIOD: f64 = 0.25;
/// Längste Vorschau ohne Antrieb in s.
const HORIZON: f64 = 10.0 * DAY;
/// Voller Schubregler in so vielen Sekunden.
const THROTTLE_TIME: f64 = 2.0;
/// Anzeigedauer des Hinweises in s.
pub(crate) const HINT_TIME: f64 = 3.0;

/// Zum Aufschlag bleiben bei gebremstem Zeitraffer mindestens so viele
/// Sekunden Echtzeit.
const REACTION_TIME: f64 = 10.0;
/// Die Vorschau reicht so viele Sekunden Echtzeit voraus, mehr als ein Bild
/// und ihr Alter zusammen.
const LOOKAHEAD: f64 = 1.0;
/// So weit fliegt die Probe des Orbit-Autopiloten auf einmal voraus, in s.
pub(crate) const PROBE_CHUNK: u64 = 40_000;

/// So viele Messwerte bleiben höchstens liegen, wenn niemand sie abholt.
pub(crate) const READINGS: usize = 4096;

pub const HINT: Text = Text::new("Zum Steuern erst M drücken", "Press M to take the controls");
pub const SUN_HINT: Text =
    Text::new("Um die Sonne ist kein Orbit möglich", "No orbit possible around the Sun");
pub const OUTAGE_HINT: Text = Text::new("Lageregelung ausgefallen", "Attitude control is down");
pub const HAND_HINT: Text = Text::new("Handsteuerung ausgefallen", "Manual control is down");
pub const AUTOPILOT_HINT: Text = Text::new("Autopilot ausgefallen", "Autopilot is down");
pub const ENGINE_HINT: Text = Text::new("Triebwerk ausgefallen", "Engine is down");
pub const HOT_HINT: Text = Text::new(
    "Triebwerk zu heiß: erst unter 600 °C wieder",
    "Engine too hot: wait until it is below 600 °C",
);
/// So weit reicht der Schubhebel über 0 und 1 hinaus, wenn ein Programm ihn
/// begrenzt.
pub(crate) const LEVER: (f64, f64) = (-0.5, 1.5);
/// Neigung der Nase aus der Bahnebene am Anfang eines Systemausfalls.
const OUTAGE_TILT: f64 = std::f64::consts::FRAC_PI_3;

/// Das Schiff ist zerstört.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Crash {
    pub body: Body,
    /// Geschwindigkeit relativ zum Körper in m/s.
    pub velocity: Vec3,
    /// Vom Körpermittelpunkt zum Aufschlagpunkt, Einheitsvektor (Welt).
    pub normal: Vec3,
    /// Echtzeit seit der Berührung in s; läuft, obwohl die Uhr steht.
    pub since: f64,
}

/// Messwert eines Regelschritts bei ausgefallener Lageregelung.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reading {
    /// Flugzeit seit dem Start der Reise in s.
    pub time: f64,
    /// Winkel zum Ziel in Grad und Drehrate in °/s, ohne Ausrichthilfe 0.
    pub angle: f64,
    pub rate: f64,
    /// Der Pilot ist gefragt.
    pub aid: bool,
    /// Drehrate um alle Achsen in °/s.
    pub spin: f64,
    /// Von Hand mit eingeschaltetem Halten.
    pub hold: bool,
    /// Eine Drehtaste dreht das Schiff.
    pub stick: bool,
}

/// Was bei einem Systemausfall von Hand schon wieder geht. X (Schub aus) geht
/// immer, Autopilot und Orbit nie.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Systems {
    /// A und D, über [`Helm::turn`].
    pub yaw: bool,
    /// W S Q E und die Steuerdüsen I J K L U O, eingebaut.
    pub thrusters: bool,
    /// H, über [`Helm::brake`].
    pub hold: bool,
    /// V und C, über [`Helm::lever`].
    pub throttle: bool,
    /// B.
    pub boost: bool,
    /// Die Ausrichthilfen, über den Piloten.
    pub aim: bool,
    /// Das Triebwerksprogramm, siehe [`Voyage::ignite`].
    pub engine: bool,
}

impl Systems {
    pub(crate) fn manual(self) -> bool {
        self.yaw
            || self.thrusters
            || self.hold
            || self.throttle
            || self.boost
            || self.aim
            || self.engine
    }
}

/// Gehaltene Tasten der Handsteuerung.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Controls {
    /// Um die Körperachsen: x Rollen, y Nicken, z Gieren, je -1 bis 1.
    /// Positives z dreht bei +Z nach Norden auf der Karte gegen den Uhrzeiger.
    pub rotate: Vec3,
    /// Steuerdüsen: x vor, y links, z hoch.
    pub translate: Vec3,
    /// -1 weniger, 1 mehr Schub.
    pub throttle: f64,
    /// Die Tasten zum Gieren (A, D) einzeln; gebraucht nur bei einem
    /// Systemausfall, wo ein Programm sie deutet.
    pub left: bool,
    pub right: bool,
}

pub struct Voyage {
    /// Auswahl für den nächsten Flug.
    pub pending: FlightConfig,
    pub(crate) error: Option<PlanFailure>,
    /// Der gezeigte Flug, nach einer Neuplanung der neue.
    pub(crate) flight: Flight,
    /// Der Flug, mit dem die Reise begann; dorthin führt [`Voyage::restart`].
    pub(crate) origin: Flight,
    pub(crate) plan_path: Vec<Vec3>,
    pub(crate) vessel: Vessel,
    pub(crate) clock: SimClock,
    pub(crate) input: ManualInput,
    pub(crate) new_flight: Planner,
    pub(crate) replanning: Planner,
    pub(crate) trail: Trail,
    pub(crate) next_trail: u64,
    pub(crate) prediction: Vec<State>,
    /// Alter der Vorschau in s Echtzeit; `None` heißt neu rechnen.
    pub(crate) prediction_age: Option<f64>,
    /// Ende der Vorschau und ihr erster Aufschlag.
    pub(crate) prediction_end: f64,
    pub(crate) coast_hit: Option<Impact>,
    /// Erster Aufschlag auf der geplanten Bahn.
    pub(crate) plan_hit: Option<Impact>,
    /// Fliegt den Orbit-Autopiloten voraus: Er hängt von keiner Eingabe ab,
    /// die Probe ist also die Zukunft.
    pub(crate) probe: Option<Vessel>,
    /// Das Schiff hat den Plan für einen Orbit verlassen.
    pub(crate) left_plan: bool,
    pub(crate) crash: Option<Crash>,
    pub(crate) activity: Activity,
    pub(crate) hint: f64,
    pub(crate) hint_text: Text,
    /// Vor Planbeginn von Hand geflogen: der Plan passt nicht mehr, auch wenn
    /// das Schiff das erst nach dessen Beginn merken könnte.
    pub(crate) disturbed: bool,
    pub(crate) readings: Vec<Reading>,
    /// Die Reise hat mit [`Voyage::start_outage`] begonnen.
    pub(crate) outage: bool,
    /// Gesperrte und freie Tasten; `None`: alles eingebaut wie immer.
    pub(crate) systems: Option<Systems>,
    /// Stellung des Schubhebels, `None`: Schub aus.
    pub(crate) lever: Option<f64>,
    /// Zuletzt gedrückte Richtung von V und C.
    pub(crate) lever_dir: f64,
    /// Zählt Neustarts und neue Flüge.
    pub(crate) journey: u64,
    /// Temperatur und Lauf des Triebwerksprogramms.
    pub(crate) engine: Engine,
    pub(crate) program: Option<Arc<dyn burn::Program>>,
    /// Die nächste Zündung bekommt das weite Ziel.
    pub(crate) long_burn: bool,
}

impl Voyage {
    /// Das Schiff steht am Start des Plans, der Autopilot fliegt.
    pub fn new(flight: Flight) -> Self {
        let start = flight.plan.start;
        let mut vessel = Vessel::new(start, Ship::default(), flight.config.g * G0);
        vessel.engage(flight.plan, flight.target());
        let mut clock = SimClock::new(start.t);
        clock.set_limit(Some(from_date(2050, 1, 1) - start.t));
        Self {
            pending: flight.config,
            error: None,
            plan_path: plan_path(&flight),
            origin: flight.clone(),
            plan_hit: hit_on(&flight),
            flight,
            vessel,
            clock,
            input: ManualInput { hold: true, ..ManualInput::default() },
            new_flight: Planner::default(),
            replanning: Planner::default(),
            trail: Trail::new(start.pos),
            next_trail: TRAIL_TICKS,
            prediction: Vec::new(),
            prediction_age: None,
            prediction_end: start.t,
            coast_hit: None,
            probe: None,
            left_plan: false,
            crash: None,
            activity: Activity::default(),
            hint: 0.0,
            hint_text: HINT,
            disturbed: false,
            readings: Vec::new(),
            outage: false,
            systems: None,
            lever: None,
            lever_dir: 0.0,
            journey: 0,
            engine: Engine::default(),
            program: None,
            long_burn: false,
        }
    }

    /// Anfang des Modus „Systemausfall“: antriebslos in der Startbahn, die
    /// Lageregelung ausgefallen. Prograd liegt +90°, radial außen +60° und
    /// radial innen -120° neben der Nase. Neustart und neuer Flug stellen
    /// diesen Anfang wieder her.
    pub fn start_outage(&mut self) {
        self.outage = true;
        self.set_attitude_failure(true);
        let ship = self.vessel.state();
        let toward = |aim: Aim| aim.direction(ship, Body::Earth);
        if let (Some(out), Some(forward), Some(normal)) =
            (toward(Aim::RadialOut), toward(Aim::Prograde), toward(Aim::Normal))
        {
            let nose = out * OUTAGE_TILT.cos() + normal * OUTAGE_TILT.sin();
            self.vessel.set_attitude(Quat::look_along(nose, nose.cross(forward)));
        }
    }

    /// Sperrt und öffnet die Tasten; das Halten beginnt dabei ausgeschaltet.
    /// Bleibt über Neustart und neuen Flug bestehen.
    pub fn set_systems(&mut self, systems: Option<Systems>) {
        if self.systems.is_none() && systems.is_some() {
            self.input.hold = false;
            self.vessel.set_input(self.input);
        }
        self.systems = systems;
    }

    pub fn systems(&self) -> Option<Systems> {
        self.systems
    }

    /// Die Programme hinter den Tasten.
    pub fn set_helm(&mut self, helm: Option<Arc<dyn Helm>>) {
        self.vessel.set_helm(helm);
    }

    /// Das Programm hinter dem Triebwerk und ob die nächste Zündung das weite
    /// Ziel ([`burn::LONG`]) bekommt.
    pub fn set_engine_program(&mut self, program: Option<Arc<dyn burn::Program>>, long: bool) {
        (self.program, self.long_burn) = (program, long);
    }

    /// Temperatur und Lauf, für die Anzeige.
    pub fn engine(&self) -> &Engine {
        &self.engine
    }

    /// Die seit dem letzten Aufruf beendeten Läufe.
    pub fn take_burns(&mut self) -> Vec<Burn> {
        self.engine.take_finished()
    }

    /// Zündet das Triebwerksprogramm bzw. bricht es ab. Ohne Systemausfall
    /// passiert nichts.
    pub fn ignite(&mut self) {
        let Some(systems) = self.systems else { return };
        if self.crash.is_some() {
            return;
        }
        if !systems.engine {
            return self.show_hint(ENGINE_HINT);
        }
        if self.engine.burning().is_some() {
            self.end_burn();
            self.input.throttle = 0.0;
            self.vessel.set_input(self.input);
            return;
        }
        if self.engine.locked() {
            return self.show_hint(HOT_HINT);
        }
        if !self.take_over_by_hand() {
            return;
        }
        (self.lever, self.lever_dir) = (None, 0.0);
        self.input.throttle = 0.0;
        self.vessel.set_input(self.input);
        let seconds = if self.long_burn { burn::LONG } else { burn::SHORT };
        self.engine.start((seconds * self.vessel.max_accel()).round(), self.long_burn);
    }

    /// Ein laufendes Programm ist abgebrochen.
    fn end_burn(&mut self) {
        self.engine.stop(End::Abort);
    }

    /// Ändert sich mit jedem Neustart und neuen Flug.
    pub fn journey(&self) -> u64 {
        self.journey
    }

    pub fn flight(&self) -> &Flight {
        &self.flight
    }
    /// Hafen 1 hängt am Flugstart, mit dem die Reise begann: Neuplanung und
    /// Spielstand ändern an ihm nichts.
    pub fn station(&self) -> Station {
        let plan = &self.origin.plan;
        Station::new(plan.start, station::start_offset(plan.start.pos, plan.phases()[0].1))
    }

    pub fn vessel(&self) -> &Vessel {
        &self.vessel
    }
    pub fn clock(&self) -> &SimClock {
        &self.clock
    }
    pub fn mode(&self) -> Mode {
        self.vessel.mode()
    }
    /// Schubregler, 0 bis 1.
    pub fn throttle(&self) -> f64 {
        self.input.throttle
    }
    pub fn hold(&self) -> bool {
        self.input.hold
    }
    /// Der letzte Planungsfehler in der aktuellen Sprache.
    pub fn error(&self) -> Option<String> {
        self.error.map(PlanFailure::text)
    }
    pub fn hint(&self) -> Option<Text> {
        (self.hint > 0.0).then_some(self.hint_text)
    }
    pub fn crash(&self) -> Option<Crash> {
        self.crash
    }
    /// Die eingeschaltete Ausrichthilfe.
    pub fn assist(&self) -> Option<Assist> {
        self.vessel.assist().filter(|_| self.crash.is_none())
    }
    /// Bezugskörper für Tempo und Marken: der von der Ausrichthilfe gemerkte,
    /// sonst der, in dessen Einflusssphäre das Schiff ist.
    pub fn reference(&self) -> Body {
        let ship = self.render_state().0;
        let kept = self.assist().filter(|a| !a.aim.is_target()).map(|a| a.body);
        kept.unwrap_or_else(|| reference_body(ship.pos, ship.t))
    }
    /// Die Marken der Kurslinse in Zeichenreihenfolge.
    pub fn marks(&self) -> [lens::Marker; 8] {
        let (ship, attitude) = self.render_state();
        let target = self.flight.config.destination;
        lens::marks(ship, attitude, self.reference(), target, self.assist().map(|a| a.aim))
    }
    /// Körper und Restzeit in s, wenn das Schiff so wie jetzt geflogen
    /// aufschlägt.
    pub fn collision(&self) -> Option<(Body, f64)> {
        let hit = self.expected_hit()?;
        Some((hit.body, (hit.t - self.clock.time()).max(0.0)))
    }
    /// Der Orbit-Autopilot wird den Aufschlag nicht verhindern.
    pub fn orbit_doomed(&self) -> bool {
        self.mode() == Mode::Orbit && self.expected_hit().is_some()
    }
    /// Ein neuer Flug wird geplant; der laufende geht weiter.
    pub fn is_planning(&self) -> bool {
        self.new_flight.is_planning()
    }
    /// Neuplanung des laufenden Flugs; die Zeit steht.
    pub fn is_replanning(&self) -> bool {
        self.replanning.is_planning()
    }
    pub fn at_end_of_data(&self) -> bool {
        self.crash.is_none() && self.clock.at_limit()
    }

    /// Zustand und Lage zur Anzeige.
    pub fn render_state(&self) -> (State, Quat) {
        self.vessel.render_state(self.clock.ticks())
    }

    /// Richtung der Nase in der Welt.
    pub fn nose(&self) -> Vec3 {
        self.render_state().1.rotate(NOSE)
    }

    /// Stärke des Haupttriebwerks, 0 bis 1; 0 heißt aus.
    pub fn exhaust(&self) -> f64 {
        self.activity.main
    }

    /// Triebwerke und Drehung im nächsten Regelschritt, Stand des letzten Bilds.
    pub fn activity(&self) -> Activity {
        self.activity
    }

    /// Ungeglättete Stärke jeder Düse aus [`thrusters::THRUSTERS`]. Ohne
    /// Treibstoff bleiben alle dunkel, auch wenn das Schiff noch dreht.
    pub fn thruster_levels(&self) -> [f64; thrusters::COUNT] {
        if self.vessel.ship().propellant <= 0.0 {
            return [0.0; thrusters::COUNT];
        }
        thrusters::levels(self.activity.rcs, self.activity.turn, self.vessel.limits())
    }

    /// Drehung des Kurses auf der Karte in rad/s, gegen den Uhrzeiger positiv.
    pub fn heading_rate(&self) -> f64 {
        let attitude = self.vessel.attitude();
        let nose = attitude.rotate(NOSE);
        let turn = attitude.rotate(self.vessel.rates()).cross(nose);
        let flat = nose.x * nose.x + nose.y * nose.y;
        if flat < 1e-6 { 0.0 } else { (nose.x * turn.y - nose.y * turn.x) / flat }
    }

    /// Δv, das der Plan noch braucht. 0 nach der Ankunft.
    pub fn delta_v_needed(&self) -> f64 {
        let plan = &self.flight.plan;
        (plan.delta_v() - plan.delta_v_used(self.vessel.state().t)).max(0.0)
    }

    /// Das Lageprogramm, das nach einem Ausfall ausrichtet.
    pub fn set_pilot(&mut self, pilot: Option<Arc<dyn Pilot>>) {
        self.vessel.set_pilot(pilot);
    }

    /// Die eingebaute Lageregelung fällt aus, das Schiff treibt antriebslos.
    /// Bleibt über Neustart und neuen Flug bestehen.
    pub fn set_attitude_failure(&mut self, failed: bool) {
        self.vessel.set_attitude_failure(failed);
        self.readings.clear();
        if failed {
            self.coast();
        }
    }

    pub fn attitude_failed(&self) -> bool {
        self.vessel.attitude_failed()
    }

    /// Winkel zum Ziel in Grad und Drehrate in °/s, solange der Pilot gefragt
    /// ist.
    pub fn steering(&self) -> Option<(f64, f64)> {
        self.vessel.steering().filter(|_| self.crash.is_none())
    }

    /// Die Messwerte seit dem letzten Aufruf, einer je Regelschritt.
    pub fn take_readings(&mut self) -> Vec<Reading> {
        std::mem::take(&mut self.readings)
    }

    /// Ein Bild: Planung abholen, Vorschau und Zeitraffer, Uhr stellen,
    /// Schiff nachführen.
    pub fn advance(&mut self, real_dt: f64) {
        let dt = if real_dt.is_finite() { real_dt.clamp(0.0, MAX_FRAME) } else { 0.0 };
        self.hint = (self.hint - dt).max(0.0);
        self.poll();
        if let Some(crash) = &mut self.crash {
            crash.since += dt;
            return;
        }
        // Vor der Uhr: Auch ein großer Sprung bremst vor dem Aufschlag.
        self.update_prediction(dt);
        self.update_probe();
        self.brake_warp();
        if !self.is_replanning() {
            self.clock.advance(dt);
            self.fly();
            self.check_crash(dt);
        }
        self.activity = self.vessel.activity();
    }

    fn fly(&mut self) {
        let target = self.clock.ticks();
        // In festen Abständen anhalten, damit die Spur nicht von den Bildern
        // abhängt. Das Schiff selbst hängt ohnehin nicht davon ab.
        while self.next_trail <= target {
            self.advance_vessel(self.next_trail);
            if self.vessel.impact().is_some() {
                break;
            }
            self.trail.push(self.vessel.state().pos);
            self.next_trail += TRAIL_TICKS;
        }
        self.advance_vessel(target);
    }

    /// Bei ausgefallener Lageregelung Schritt für Schritt, mit je einem
    /// Messwert; am Flug ändert die Aufteilung nichts.
    fn advance_vessel(&mut self, ticks: u64) {
        while self.vessel.attitude_failed()
            && self.vessel.impact().is_none()
            && self.vessel.ticks() + self.vessel.step_ticks() <= ticks
        {
            let step = self.vessel.step_ticks();
            if self.engine.burning().is_some() {
                self.input.throttle = self.engine.ask(self.program.as_deref());
                self.vessel.set_input(self.input);
            }
            let fuel = self.vessel.ship().propellant > 0.0;
            self.vessel.advance_to(self.vessel.ticks() + step);
            if self.engine.step(self.vessel.max_accel(), step, fuel) {
                self.input.throttle = 0.0;
                self.vessel.set_input(self.input);
            }
            let steering = self.vessel.steering();
            let (angle, rate) = steering.unwrap_or_default();
            if self.readings.len() >= READINGS {
                self.readings.drain(..READINGS / 2);
            }
            let input = self.vessel.input();
            let manual = self.vessel.mode() == Mode::Manual;
            self.readings.push(Reading {
                time: self.vessel.ticks() as f64 / f64::from(TICKS_PER_SECOND),
                angle,
                rate,
                aid: steering.is_some(),
                spin: self.vessel.rates().length().to_degrees(),
                hold: manual && input.hold,
                stick: input.rotate != Vec3::ZERO,
            });
        }
        self.vessel.advance_to(ticks);
    }

    /// Stellt Uhr und Schiff auf den Takt der Berührung.
    fn check_crash(&mut self, dt: f64) {
        let Some(hit) = self.vessel.impact() else { return };
        let epoch = self.clock.time() - self.clock.elapsed();
        let contact = ((hit.t - epoch) * f64::from(TICKS_PER_SECOND)).ceil() as u64;
        let over = self.clock.ticks().saturating_sub(contact) as f64;
        let since = over / f64::from(TICKS_PER_SECOND * self.clock.warp());
        self.clock.stop_at(contact);
        self.vessel.advance_to(contact);
        self.replanning.cancel();
        self.probe = None;
        self.end_burn();
        self.crash = Some(Crash {
            body: hit.body,
            velocity: hit.velocity,
            normal: hit.normal,
            since: since.min(dt),
        });
    }

    /// Im Autopiloten auf dem Plan zählt dessen Bahn, nicht die antriebslose.
    fn on_plan(&self) -> bool {
        let now = self.vessel.state().t;
        self.mode() == Mode::Autopilot
            && self.vessel.ship().propellant > 0.0
            && (self.flight.plan.start.t..self.flight.track.end().t).contains(&now)
    }

    fn expected_hit(&self) -> Option<Impact> {
        if self.crash.is_some() {
            return None;
        }
        let now = self.vessel.state().t;
        let planned = self.plan_hit.filter(|h| h.t >= now);
        match self.mode() {
            Mode::Orbit => self.probe.as_ref().and_then(Vessel::impact),
            Mode::Autopilot if self.on_plan() => planned,
            // Vor dem Planbeginn antriebslos, danach der Plan.
            Mode::Autopilot if now < self.flight.plan.start.t => {
                self.coast_hit.filter(|h| h.t < self.flight.plan.start.t).or(planned)
            }
            _ => self.coast_hit,
        }
    }

    /// Höchste Zeitrafferstufe, bei der bis zum Aufschlag
    /// [`REACTION_TIME`] bleibt, sonst 1x.
    fn brake_warp(&mut self) {
        let Some((_, left)) = self.collision() else { return };
        while self.clock.warp() > 1 && left / f64::from(self.clock.warp()) < REACTION_TIME {
            self.clock.slower();
        }
    }

    fn update_probe(&mut self) {
        if self.mode() != Mode::Orbit {
            self.probe = None;
            return;
        }
        let ahead = f64::from(self.clock.warp()) * LOOKAHEAD;
        let need = self.clock.ticks() + (ahead * f64::from(TICKS_PER_SECOND)) as u64;
        if let Some(probe) = &mut self.probe
            && probe.impact().is_none()
            && probe.orbit_radius().is_none()
            && probe.ticks() < need
        {
            probe.advance_to(probe.ticks() + PROBE_CHUNK * u64::from(TICKS_PER_SECOND));
        }
    }

    fn poll(&mut self) {
        match self.new_flight.poll() {
            Some(Ok(flight)) => *self = Self { pending: self.pending, ..self.take_over(flight) },
            Some(Err(error)) => self.error = Some(error),
            None => {}
        }
        match self.replanning.poll() {
            Some(Ok(flight)) => {
                self.vessel.engage(flight.plan, flight.target());
                self.plan_path = plan_path(&flight);
                self.plan_hit = hit_on(&flight);
                self.flight = flight;
                self.disturbed = false;
                self.left_plan = false;
                self.prediction_age = None;
            }
            // Das Schiff bleibt antriebslos, die Uhr läuft weiter.
            Some(Err(error)) => self.error = Some(PlanFailure { replanning: true, ..error }),
            None => {}
        }
    }

    /// Frische Reise mit `flight`; Zeitraffer und Pause bleiben.
    fn take_over(&mut self, flight: Flight) -> Self {
        let mut next = Self::new(flight);
        while next.clock.warp() < self.clock.warp() {
            next.clock.faster();
        }
        if self.clock.is_paused() {
            next.clock.toggle_pause();
        }
        next.systems = self.systems;
        next.input.hold = self.input.hold;
        next.set_pilot(self.vessel.pilot());
        next.set_helm(self.vessel.helm());
        next.journey = self.journey + 1;
        next.set_engine_program(self.program.clone(), self.long_burn);
        if self.outage {
            next.start_outage();
        } else if self.attitude_failed() {
            next.set_attitude_failure(true);
        }
        next
    }

    /// Plant den Flug aus [`Voyage::pending`].
    pub fn plan_new(&mut self) {
        self.error = None;
        self.new_flight.request(self.pending);
    }

    /// Derselbe Flug von vorn, mit vollem Tank.
    pub fn restart(&mut self) {
        let new_flight = std::mem::take(&mut self.new_flight);
        let origin = self.origin.clone();
        *self = Self { pending: self.pending, new_flight, ..self.take_over(origin) };
    }

    pub fn toggle_pause(&mut self) {
        if self.crash.is_none() {
            self.clock.toggle_pause();
        }
    }
    pub fn faster(&mut self) {
        if self.crash.is_none() && (self.mode() != Mode::Manual || self.clock.warp() < MANUAL_WARP)
        {
            self.clock.faster();
            // Die Vorschau muss nun weiter reichen.
            self.prediction_age = None;
        }
    }
    pub fn slower(&mut self) {
        if self.crash.is_none() {
            self.clock.slower();
        }
    }

    /// Von Hand steuern bzw. zurück zum antriebslosen Flug.
    pub fn toggle_manual(&mut self) {
        if self.crash.is_some() {
            return;
        }
        if self.mode() == Mode::Manual {
            self.coast();
        } else if self.systems.is_some_and(|s| !s.manual()) {
            self.show_hint(HAND_HINT);
        } else {
            self.enter_manual();
        }
    }

    fn enter_manual(&mut self) {
        self.replanning.cancel();
        if self.vessel.state().t < self.flight.plan.start.t {
            self.disturbed = true;
        }
        while self.clock.warp() > MANUAL_WARP {
            self.clock.slower();
        }
        self.input.throttle = 0.0;
        self.input.rotate = Vec3::ZERO;
        self.input.translate = Vec3::ZERO;
        (self.lever, self.lever_dir) = (None, 0.0);
        self.set_mode(Mode::Manual);
    }

    /// Bei einem Systemausfall genügt eine freie Taste, um von Hand zu
    /// steuern: Aus dem antriebslosen Flug gibt es dort nichts zu verlassen.
    fn take_over_by_hand(&mut self) -> bool {
        if self.mode() == Mode::Coast && !self.is_replanning() {
            self.enter_manual();
        }
        self.mode() == Mode::Manual
    }

    /// Ausrichthilfe ein- oder, mit derselben Richtung, ausschalten. Aus dem
    /// antriebslosen Flug geht es dazu auf Handsteuerung mit Schub 0;
    /// Autopilot und Orbit werden nie nebenbei verlassen.
    pub fn aim(&mut self, aim: Aim) {
        if self.crash.is_some() {
            return;
        }
        if self.systems.is_some_and(|s| !s.aim) {
            return self.show_hint(OUTAGE_HINT);
        }
        match self.mode() {
            Mode::Manual => {}
            Mode::Coast if !self.is_replanning() => self.toggle_manual(),
            _ => return self.show_hint(HINT),
        }
        let ship = self.vessel.state();
        let body = if aim.is_target() {
            self.flight.config.destination
        } else {
            reference_body(ship.pos, ship.t)
        };
        let off = self.vessel.assist().is_some_and(|a| a.aim == aim);
        self.vessel.set_assist((!off).then_some(Assist { aim, body }));
    }

    /// Alle Triebwerke aus.
    pub fn coast(&mut self) {
        if self.crash.is_some() {
            return;
        }
        self.replanning.cancel();
        self.set_mode(Mode::Coast);
    }

    /// Fliegt den Plan weiter, wenn er noch passt, sonst wird neu geplant.
    pub fn autopilot(&mut self) {
        if self.crash.is_some() || self.mode() == Mode::Autopilot || self.is_replanning() {
            return;
        }
        if self.attitude_failed() {
            return self.show_hint(self.autopilot_hint());
        }
        self.error = None;
        let early = self.disturbed && self.vessel.state().t < self.flight.plan.start.t;
        let stale = early || self.left_plan;
        if self.vessel.plan().is_some() && !self.vessel.needs_replan() && !stale {
            self.set_mode(Mode::Autopilot);
            return;
        }
        self.set_mode(Mode::Coast);
        self.start_replan();
    }

    /// Plant aus der laufenden Bewegung neu; die Zeit steht solange.
    pub(crate) fn start_replan(&mut self) {
        let (vessel, config) = (self.vessel.clone(), self.flight.config);
        let target: Target = self.flight.target();
        self.replanning.spawn(config, move || {
            replan(&vessel, &target).and_then(|plan| Flight::from_plan(config, plan))
        });
    }

    /// In eine Kreisbahn um den Körper einschwenken, in dessen Einflusssphäre
    /// das Schiff ist, und sie halten.
    pub fn orbit(&mut self) {
        if self.crash.is_some() || self.mode() == Mode::Orbit {
            return;
        }
        if self.attitude_failed() {
            return self.show_hint(self.autopilot_hint());
        }
        let ship = self.vessel.state();
        let body = reference_body(ship.pos, ship.t);
        if !self.vessel.enter_orbit(body) {
            self.show_hint(SUN_HINT);
            return;
        }
        self.replanning.cancel();
        self.error = None;
        self.left_plan = true;
        self.prediction_age = None;
        // Vorab an einer Kopie: Reicht der Schub?
        let mut probe = self.vessel.clone();
        probe.advance_to(probe.ticks() + PROBE_CHUNK * u64::from(TICKS_PER_SECOND));
        self.probe = Some(probe);
    }

    fn autopilot_hint(&self) -> Text {
        if self.systems.is_some() { AUTOPILOT_HINT } else { OUTAGE_HINT }
    }

    fn show_hint(&mut self, text: Text) {
        self.hint = HINT_TIME;
        self.hint_text = text;
    }

    fn set_mode(&mut self, mode: Mode) {
        if mode != Mode::Manual && self.engine.burning().is_some() {
            self.end_burn();
            self.input.throttle = 0.0;
        }
        self.vessel.set_input(self.input);
        self.vessel.set_mode(mode);
        self.prediction_age = None;
    }

    pub fn toggle_hold(&mut self) {
        if self.crash.is_some() {
            return;
        }
        if let Some(systems) = self.systems {
            if !systems.hold {
                return self.show_hint(HAND_HINT);
            }
            let manual = self.mode() == Mode::Manual;
            if !self.take_over_by_hand() {
                return;
            }
            // Wer erst jetzt von Hand steuert, will anhalten.
            self.input.hold = !manual || !self.input.hold;
        } else {
            self.input.hold = !self.input.hold;
        }
        self.vessel.set_input(self.input);
    }

    /// Schubregler direkt setzen; wirkt nur von Hand. Bei einem Systemausfall
    /// geht 0 immer, mehr erst mit freiem B und über den [`Helm`].
    pub fn set_throttle(&mut self, throttle: f64) {
        if self.crash.is_some() {
            return;
        }
        if let Some(systems) = self.systems {
            if throttle <= 0.0 {
                self.end_burn();
                (self.lever, self.lever_dir) = (None, 0.0);
                self.input.throttle = 0.0;
                if self.mode() == Mode::Manual {
                    self.vessel.set_input(self.input);
                }
            } else if !systems.boost {
                self.show_hint(HAND_HINT);
            } else if self.take_over_by_hand() {
                self.end_burn();
                self.lever = Some(throttle);
                self.input.throttle = self.levered();
                self.vessel.set_input(self.input);
            }
        } else if self.mode() == Mode::Manual {
            self.input.throttle = throttle.clamp(0.0, 1.0);
            self.vessel.set_input(self.input);
        } else {
            self.show_hint(HINT);
        }
    }

    /// Der Schub zum Hebel nach dem Programm des Spielers.
    fn levered(&self) -> f64 {
        let helm = self.vessel.helm();
        let throttle = self.lever.and_then(|x| helm?.lever(x)).filter(|t| t.is_finite());
        throttle.map_or(0.0, |t| t.clamp(0.0, 1.0))
    }

    /// Einmal je Bild mit den gehaltenen Tasten, vor [`Voyage::advance`].
    pub fn control(&mut self, controls: Controls, real_dt: f64) {
        if self.crash.is_some() {
            return;
        }
        let dt = if real_dt.is_finite() { real_dt.clamp(0.0, MAX_FRAME) } else { 0.0 };
        if let Some(systems) = self.systems {
            return self.control_by_program(systems, controls, dt);
        }
        if self.mode() != Mode::Manual {
            // Der Autopilot wird nie nebenbei verlassen.
            if controls != Controls::default() {
                self.show_hint(HINT);
            }
            return;
        }
        self.input.rotate = controls.rotate;
        self.input.translate = controls.translate;
        self.input.throttle =
            (self.input.throttle + controls.throttle * dt / THROTTLE_TIME).clamp(0.0, 1.0);
        self.vessel.set_input(self.input);
    }

    /// Wie [`Voyage::control`] bei einem Systemausfall: Gesperrte Tasten tun
    /// nichts außer zu melden, A, D, V und C gehen durch die Programme.
    fn control_by_program(&mut self, systems: Systems, controls: Controls, dt: f64) {
        let turning = controls.left || controls.right;
        let built_in = Vec3::new(controls.rotate.x, controls.rotate.y, 0.0);
        let pushing = built_in != Vec3::ZERO || controls.translate != Vec3::ZERO;
        let levering = controls.throttle != 0.0;
        if turning && !systems.yaw || pushing && !systems.thrusters || levering && !systems.throttle
        {
            self.show_hint(HAND_HINT);
        }
        let allowed =
            turning && systems.yaw || pushing && systems.thrusters || levering && systems.throttle;
        if self.mode() != Mode::Manual && !(allowed && self.take_over_by_hand()) {
            return;
        }
        let helm = self.vessel.helm();
        // Ohne gedrückte Taste wird nicht gefragt: Das Schiff dreht nie von
        // selbst.
        let stick = (turning && systems.yaw)
            .then(|| helm.and_then(|h| h.turn(controls.left, controls.right)))
            .flatten()
            .filter(|s| s.is_finite())
            .map_or(0.0, |s| s.clamp(-1.0, 1.0));
        let (rotate, translate) = if systems.thrusters {
            (built_in, controls.translate)
        } else {
            (Vec3::ZERO, Vec3::ZERO)
        };
        self.input.rotate = Vec3::new(rotate.x, rotate.y, stick);
        self.input.translate = translate;
        let dir = if systems.throttle { controls.throttle } else { 0.0 };
        if dir != 0.0 {
            // V und C übernehmen, der Hebel beginnt beim Schub des Programms.
            if self.engine.burning().is_some() {
                self.end_burn();
                (self.lever, self.lever_dir) = (Some(self.input.throttle), dir);
            }
            let mut lever = self.lever.unwrap_or(0.0);
            // Neu gedrückt beginnt der Hebel am Anschlag, so wirkt die Taste
            // sofort.
            if dir != self.lever_dir {
                lever = lever.clamp(0.0, 1.0);
            }
            self.lever = Some((lever + dir * dt / THROTTLE_TIME).clamp(LEVER.0, LEVER.1));
        }
        self.lever_dir = dir;
        // Solange das Programm läuft, gehört ihm der Schub.
        if self.engine.burning().is_none() {
            self.input.throttle = self.levered();
        }
        self.vessel.set_input(self.input);
    }

    fn update_prediction(&mut self, dt: f64) {
        if self.on_plan() {
            self.prediction_age = None;
            self.coast_hit = None;
            return;
        }
        let age = self.prediction_age.map(|a| a + dt);
        let ahead = f64::from(self.clock.warp()) * LOOKAHEAD;
        let short = self.prediction_end < self.clock.time() + 0.5 * ahead;
        if short || age.is_none_or(|a| a >= PREDICTION_PERIOD) {
            let state = self.vessel.state();
            let duration = horizon(state).max(ahead);
            self.prediction = self.vessel.predict_coast(duration);
            self.prediction_end = state.t + duration;
            self.coast_hit = find_impact(&self.prediction, |_| Vec3::ZERO);
            self.prediction_age = Some(0.0);
        } else {
            self.prediction_age = age;
        }
    }

    /// Der geplante Flug als Linie.
    pub fn plan_path(&self) -> &[Vec3] {
        &self.plan_path
    }

    /// Die Bahn ohne Antrieb ab dem Schiff, bis zum Aufschlag, mit Tempo.
    pub fn prediction_states(&self) -> Vec<State> {
        let (ship, _) = self.render_state();
        if self.crash.is_some() {
            return Vec::new();
        }
        // Nur bis zum Aufschlag; die weiter reichende Vorschau des hohen
        // Zeitraffers wird nicht gezeichnet.
        let end = ship.t + horizon(ship);
        let end = self.coast_hit.map_or(end, |h| h.t.min(end));
        let ahead = self.prediction.iter().filter(|s| s.t > ship.t && s.t <= end);
        std::iter::once(ship).chain(ahead.copied()).collect()
    }

    /// Der Aufschlag, auf den das Schiff zufliegt.
    pub fn expected_impact(&self) -> Option<Impact> {
        self.expected_hit()
    }

    /// Wohin es geht, ab dem Schiff: im Autopilot der Rest des Plans, sonst
    /// die Bahn ohne Antrieb.
    pub fn prediction(&self) -> Vec<Vec3> {
        let (ship, _) = self.render_state();
        let mut points = vec![ship.pos];
        if self.crash.is_some() {
            return points;
        }
        if self.mode() == Mode::Autopilot {
            if ship.t < self.flight.track.end().t {
                points.extend(self.flight.path(ship.t, 8).1.into_iter().skip(1));
            }
        } else {
            points.extend(self.prediction_states().into_iter().skip(1).map(|s| s.pos));
            let end = ship.t + horizon(ship);
            if let Some(hit) = self.coast_hit.filter(|h| h.t <= end && h.t >= ship.t) {
                points.push(hit.body.position(hit.t) + hit.normal * hit.body.radius());
            }
        }
        points
    }

    /// Die geflogene Spur vom Start bis zum Schiff.
    pub fn trail(&self) -> Vec<Vec3> {
        let mut points = self.trail.points().to_vec();
        points.push(self.render_state().0.pos);
        points
    }
}

pub(crate) fn hit_on(flight: &Flight) -> Option<Impact> {
    find_impact(flight.track.states(), |t| flight.plan.thrust(t))
}

pub(crate) fn plan_path(flight: &Flight) -> Vec<Vec3> {
    flight.path(flight.plan.start.t, 8).1
}

/// Nahe an einem Körper zwei örtliche Umlaufzeiten, sonst zehn Tage.
fn horizon(s: State) -> f64 {
    Body::ALL
        .into_iter()
        .filter(|&b| b != Body::Sun)
        .map(|b| (b, (s.pos - b.position(s.t)).length()))
        .filter(|&(b, d)| d < (200.0 * b.radius()).min(0.1 * AU))
        .map(|(b, d)| 2.0 * std::f64::consts::TAU * (d.powi(3) / b.mu()).sqrt())
        .fold(HORIZON, f64::min)
        .max(3600.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::trail::TRAIL_POINTS;
    use sim::autopilot::PlanError;
    use std::{sync::mpsc, thread, time::Duration, time::Instant};

    fn config() -> FlightConfig {
        FlightConfig { date: from_date(2035, 9, 10), g: 0.3, destination: Body::Mars }
    }

    fn voyage() -> Voyage {
        Voyage::new(Flight::new(config()).unwrap())
    }

    fn warp(v: &mut Voyage, level: u32) {
        while v.clock.warp() < level {
            v.faster();
        }
        while v.clock.warp() > level {
            v.slower();
        }
    }

    /// Bilder mit unregelmäßiger Dauer genau bis zum Takt `tick`.
    fn run_to(v: &mut Voyage, tick: u64, frame: f64, seed: &mut u64) {
        v.clock.set_limit(Some(tick as f64 / 64.0));
        while !v.clock.at_limit() {
            *seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            v.advance(frame * (0.25 + 1.5 * (*seed >> 11) as f64 / (1u64 << 53) as f64));
        }
        assert_eq!(v.clock.ticks(), tick);
        v.clock.set_limit(Some(from_date(2050, 1, 1) - v.origin.plan.start.t));
    }

    fn wait(v: &mut Voyage) {
        for _ in 0..6000 {
            if !v.is_replanning() && !v.is_planning() {
                return;
            }
            thread::sleep(Duration::from_millis(5));
            v.advance(0.0);
        }
        panic!("Planung endet nicht");
    }

    fn bits(v: &Voyage) -> Vec<u64> {
        let (s, q) = v.render_state();
        let p = v.vessel.ship().propellant;
        let mut out: Vec<u64> =
            [s.t, s.pos.x, s.pos.y, s.pos.z, s.vel.x, s.vel.y, s.vel.z, q.w, q.x, q.y, q.z, p]
                .map(f64::to_bits)
                .to_vec();
        out.extend(v.trail().iter().flat_map(|p| [p.x, p.y, p.z].map(f64::to_bits)));
        out
    }

    /// Takt 1000 s nach dem Ende des Plans.
    fn after_arrival(v: &Voyage) -> u64 {
        ((v.flight.track.end().t - v.origin.plan.start.t + 1000.0) * 64.0) as u64
    }

    #[test]
    fn autopilot_flight_is_independent_of_frames_and_warp() {
        let run = |level, frame: f64| {
            let mut v = voyage();
            assert_eq!(v.mode(), Mode::Autopilot);
            assert_eq!(v.flight.plan.accel, v.vessel.plan_accel());
            warp(&mut v, level);
            let end = after_arrival(&v);
            let mut seed = u64::from(level);
            run_to(&mut v, end / 3, frame, &mut seed);
            let middle = bits(&v);
            run_to(&mut v, end, frame, &mut seed);
            assert!(v.vessel.arrived() && !v.vessel.needs_replan());
            assert_eq!(v.delta_v_needed(), 0.0);
            assert!(v.prediction().len() == 1 && v.exhaust() == 0.0);
            (middle, bits(&v))
        };
        let reference = run(100_000, 1.0 / 60.0);
        for (level, frame) in [(10_000, 1.0 / 30.0), (1_000, 0.05), (100_000, 0.2)] {
            assert_eq!(run(level, frame), reference, "{level}x");
        }
    }

    #[test]
    fn manual_interference_then_autopilot_arrives() {
        let script = |frame: f64| {
            let mut v = voyage();
            let mut seed = 7;
            warp(&mut v, 10_000);
            run_to(&mut v, 64 * 200_000 + 3, frame, &mut seed);
            v.toggle_manual();
            assert_eq!((v.mode(), v.clock.warp(), v.throttle()), (Mode::Manual, 100, 0.0));
            v.control(Controls { rotate: Vec3::new(0.0, 0.0, 1.0), ..Default::default() }, 0.0);
            v.set_throttle(0.5);
            run_to(&mut v, 64 * 200_040 + 5, frame, &mut seed);
            v.control(Controls::default(), 0.0);
            run_to(&mut v, 64 * 203_600, frame, &mut seed);
            assert!(v.vessel.needs_replan());
            v.coast();
            let old = v.flight.plan.start.t;
            v.autopilot();
            assert!(v.is_replanning());
            wait(&mut v);
            assert_eq!((v.mode(), v.error()), (Mode::Autopilot, None));
            assert!(v.flight.plan.start.t > old);
            assert_eq!(v.plan_path()[0], v.flight.plan.start.pos);
            assert_eq!(*v.plan_path().last().unwrap(), v.flight.track.end().pos);
            warp(&mut v, 100_000);
            let end = after_arrival(&v);
            run_to(&mut v, end, frame, &mut seed);
            assert!(v.vessel.arrived(), "{}", crate::hud::text(&v));
            bits(&v)
        };
        assert_eq!(script(1.0 / 60.0), script(0.043));
    }

    #[test]
    fn unchanged_plan_is_resumed_without_planning() {
        let mut v = voyage();
        warp(&mut v, 100);
        run_to(&mut v, 64 * 5000, 0.1, &mut 1);
        v.coast();
        run_to(&mut v, 64 * 5001, 0.1, &mut 1);
        let start = v.flight.plan.start.t;
        v.autopilot();
        assert!(!v.is_replanning());
        assert_eq!((v.mode(), v.flight.plan.start.t), (Mode::Autopilot, start));
    }

    #[test]
    fn manual_flight_before_plan_start_forces_a_replan() {
        let mut v = voyage();
        // Neuplanung erzwingen: deren Plan beginnt erst nach einer Wartezeit.
        v.toggle_manual();
        v.set_throttle(1.0);
        warp(&mut v, 100);
        run_to(&mut v, 64 * 600, 0.1, &mut 1);
        v.autopilot();
        wait(&mut v);
        assert!(v.vessel.state().t < v.flight.plan.start.t);
        v.toggle_manual();
        v.set_throttle(1.0);
        let tick = v.clock.ticks() + 64 * 5;
        run_to(&mut v, tick, 0.1, &mut 1);
        v.autopilot();
        assert!(v.is_replanning());
    }

    #[test]
    fn clock_stands_still_while_replanning() {
        let mut v = voyage();
        warp(&mut v, 100_000);
        v.advance(0.1);
        v.coast();
        // Auftrag, der erst auf Zuruf endet.
        let (go, gate) = mpsc::channel::<()>();
        v.replanning.spawn(config(), move || {
            gate.recv().ok();
            Err(PlanError::NoConvergence)
        });
        let (ticks, state) = (v.clock.ticks(), bits(&v));
        for _ in 0..10 {
            v.advance(0.1);
        }
        assert_eq!((v.clock.ticks(), bits(&v)), (ticks, state));
        v.autopilot(); // ändert nichts
        assert!(v.is_replanning());

        // Fehlschlag: antriebslos, Meldung, die Uhr läuft weiter.
        go.send(()).unwrap();
        wait(&mut v);
        assert_eq!(v.mode(), Mode::Coast);
        assert_eq!(v.error().as_deref(), Some("Neuplanung: keine Flugbahn gefunden"));
        v.advance(0.1);
        assert!(v.clock.ticks() > ticks && v.exhaust() == 0.0);
    }

    #[test]
    fn manual_or_coast_cancels_replanning() {
        for manual in [true, false] {
            let mut v = voyage();
            v.coast();
            let (_go, gate) = mpsc::channel::<()>();
            v.replanning.spawn(config(), move || {
                gate.recv().ok();
                Err(PlanError::NoConvergence)
            });
            if manual {
                v.toggle_manual()
            } else {
                v.coast()
            }
            assert!(!v.is_replanning());
        }
    }

    #[test]
    fn new_flight_is_planned_while_the_old_one_runs() {
        let mut v = voyage();
        warp(&mut v, 1000);
        v.advance(0.1);
        v.pending.destination = Body::Venus;
        v.plan_new();
        let ticks = v.clock.ticks();
        v.advance(0.1);
        // Entweder ist das Ergebnis schon da oder die Zeit lief weiter.
        assert!(!v.is_planning() || v.clock.ticks() > ticks);
        wait(&mut v);
        assert_eq!(v.flight.config.destination, Body::Venus);
        assert_eq!((v.clock.warp(), v.mode()), (1000, Mode::Autopilot));
    }

    #[test]
    fn aim_keys_toggle_and_never_leave_the_autopilot() {
        let mut v = voyage();
        v.aim(Aim::Prograde);
        assert_eq!((v.mode(), v.assist(), v.hint()), (Mode::Autopilot, None, Some(HINT)));
        v.orbit();
        v.aim(Aim::Prograde);
        assert_eq!((v.mode(), v.assist()), (Mode::Orbit, None));
        v.coast();
        v.aim(Aim::Prograde);
        let on = Some(Assist { aim: Aim::Prograde, body: Body::Earth });
        assert_eq!((v.mode(), v.assist(), v.throttle()), (Mode::Manual, on, 0.0));
        v.set_throttle(0.5);
        v.control(Controls { translate: Vec3::Z, ..Default::default() }, 0.0);
        assert_eq!(v.assist(), on);
        v.aim(Aim::Target);
        assert_eq!(v.assist().map(|a| a.body), Some(Body::Mars));
        assert!(v.marks()[7].active && v.marks()[7].aim == Aim::Target);
        v.aim(Aim::Target);
        assert_eq!((v.mode(), v.assist()), (Mode::Manual, None));
        // Drehen von Hand, jeder Moduswechsel und der Neustart schalten ab.
        let yaw = Controls { rotate: Vec3::Z, ..Default::default() };
        let ends: [&dyn Fn(&mut Voyage); 6] = [
            &|v| v.control(yaw, 0.0),
            &Voyage::toggle_manual,
            &Voyage::coast,
            &Voyage::autopilot,
            &Voyage::orbit,
            &Voyage::restart,
        ];
        for end in ends {
            let mut v = voyage();
            v.coast();
            v.aim(Aim::Normal);
            assert!(v.assist().is_some());
            end(&mut v);
            assert_eq!(v.assist(), None);
        }
        v.coast();
        let (_go, gate) = mpsc::channel::<()>();
        v.replanning.spawn(config(), move || {
            gate.recv().ok();
            Err(PlanError::NoConvergence)
        });
        v.aim(Aim::Prograde);
        assert!(v.is_replanning() && v.assist().is_none());
    }

    #[test]
    fn aimed_flight_is_independent_of_frames_and_warp() {
        let run = |level, frame: f64| {
            let mut v = voyage();
            let mut seed = u64::from(level);
            v.coast();
            v.aim(Aim::Prograde);
            v.set_throttle(1.0);
            warp(&mut v, level);
            run_to(&mut v, 64 * 300 + 3, frame, &mut seed);
            v.aim(Aim::RadialOut);
            run_to(&mut v, 64 * 600 + 5, frame, &mut seed);
            bits(&v)
        };
        let reference = run(100, 1.0 / 60.0);
        assert_eq!(run(100, 0.043), reference);
        assert_eq!(run(10, 0.2), reference);
    }

    #[test]
    fn warp_is_limited_while_manual() {
        let mut v = voyage();
        warp(&mut v, 10);
        v.toggle_manual();
        assert_eq!(v.clock.warp(), 10);
        for _ in 0..8 {
            v.faster();
        }
        assert_eq!(v.clock.warp(), MANUAL_WARP);
        v.toggle_manual();
        assert_eq!(v.mode(), Mode::Coast);
        v.faster();
        assert_eq!(v.clock.warp(), 1000);
    }

    #[test]
    fn trail_stays_bounded() {
        let mut v = voyage();
        warp(&mut v, 100_000);
        v.coast();
        // 17 Tage, das sind rund 23.000 Spurpunkte vor dem Ausdünnen.
        for i in 0..60 {
            v.advance(0.25);
            if i % 20 == 0 {
                assert!(v.trail().len() <= TRAIL_POINTS);
            }
        }
        let trail = v.trail();
        assert!(v.clock.elapsed() > 15.0 * DAY);
        assert!((1000..=TRAIL_POINTS).contains(&trail.len()), "{}", trail.len());
        assert_eq!(trail[0], v.origin.plan.start.pos);
        assert_eq!(*trail.last().unwrap(), v.render_state().0.pos);
    }

    #[test]
    fn clock_stops_at_the_end_of_the_data() {
        let late = FlightConfig { date: from_date(2049, 12, 20), ..config() };
        let mut v = Voyage::new(Flight::new(late).unwrap());
        warp(&mut v, 100_000);
        for _ in 0..50 {
            v.advance(0.25);
        }
        assert!(v.at_end_of_data());
        assert_eq!(v.clock.time(), from_date(2050, 1, 1));
        assert!(crate::hud::text(&v).contains("Ende der Bahndaten"));
    }

    #[test]
    fn restart_resets_everything() {
        let mut v = voyage();
        let fresh = bits(&v);
        warp(&mut v, 100);
        v.toggle_manual();
        v.set_throttle(1.0);
        v.toggle_hold();
        v.control(Controls { rotate: Vec3::new(1.0, 1.0, 1.0), ..Default::default() }, 0.1);
        for _ in 0..100 {
            v.advance(0.1);
        }
        v.autopilot();
        wait(&mut v);
        v.restart();
        assert_eq!(bits(&v), fresh);
        assert_eq!((v.mode(), v.clock.ticks(), v.clock.warp()), (Mode::Autopilot, 0, 100));
        assert_eq!(v.vessel.ship().propellant, Ship::default().propellant);
        assert_eq!(v.flight.plan.start.t, v.origin.plan.start.t);
        assert!(!v.hold() && v.throttle() == 0.0);
    }

    #[test]
    fn yaw_left_turns_counterclockwise_on_the_map() {
        for (stick, sign) in [(1.0, 1.0), (-1.0, -1.0)] {
            let mut v = voyage();
            v.toggle_manual();
            v.vessel.set_attitude(Quat::look_along(Vec3::new(1.0, 1.0, 0.0), Vec3::Z));
            let heading = |v: &Voyage| v.nose().y.atan2(v.nose().x);
            let before = heading(&v);
            v.control(Controls { rotate: Vec3::new(0.0, 0.0, stick), ..Default::default() }, 0.1);
            for _ in 0..20 {
                v.advance(0.1);
            }
            assert!(sign * (heading(&v) - before) > 0.0);
            assert!(sign * v.heading_rate() > 0.0);
        }
    }

    #[test]
    fn orientation_of_a_new_vessel_is_close_to_north() {
        let v = voyage();
        assert!(v.render_state().1.rotate(Vec3::Z).z > 0.9);
    }

    #[test]
    fn steering_keys_only_hint_outside_manual() {
        let mut v = voyage();
        let yaw = Controls { rotate: Vec3::new(0.0, 0.0, 1.0), ..Default::default() };
        v.control(Controls::default(), 0.1);
        assert_eq!(v.hint(), None);
        for controls in [
            yaw,
            Controls { translate: Vec3::new(1.0, 0.0, 0.0), ..Default::default() },
            Controls { throttle: 1.0, ..Default::default() },
        ] {
            v.control(controls, 0.1);
            assert_eq!((v.mode(), v.hint(), v.throttle()), (Mode::Autopilot, Some(HINT), 0.0));
            for _ in 0..13 {
                v.advance(0.25);
            }
            assert_eq!(v.hint(), None);
        }
        v.toggle_manual();
        v.control(yaw, 0.1);
        assert_eq!(v.hint(), None);
    }

    #[test]
    fn throttle_and_exhaust() {
        let mut v = voyage();
        v.toggle_manual();
        v.advance(0.1);
        assert_eq!(v.exhaust(), 0.0);
        let up = Controls { throttle: 1.0, ..Default::default() };
        for _ in 0..10 {
            v.control(up, 0.1);
        }
        assert!((v.throttle() - 0.5).abs() < 1e-9);
        v.advance(0.1);
        assert!((v.exhaust() - 0.5).abs() < 1e-6, "{}", v.exhaust());
        v.set_throttle(0.0);
        // Nur Steuerdüsen: kein Strahl.
        v.control(Controls { translate: Vec3::new(1.0, 1.0, 1.0), ..Default::default() }, 0.1);
        v.advance(0.1);
        assert_eq!(v.exhaust(), 0.0);
        assert!(v.thruster_levels().iter().any(|&x| x > 0.9));
        // Der Autopilot wendet zu Beginn erst, später brennt er.
        let mut auto = voyage();
        warp(&mut auto, 1000);
        for _ in 0..20 {
            auto.advance(0.25);
        }
        assert!(auto.exhaust() > 0.9, "{}", auto.exhaust());
    }

    #[test]
    fn empty_tank_and_missing_propellant_are_reported() {
        let mut v = voyage();
        let ship = Ship { propellant: 1e3, ..Ship::default() };
        v.vessel = Vessel::new(v.flight.plan.start, ship, v.vessel.max_accel());
        let text = crate::hud::text(&v);
        assert!(text.contains("Treibstoff reicht nicht") && !text.contains("Tank leer"), "{text}");
        v.toggle_manual();
        v.set_throttle(1.0);
        v.control(Controls { translate: Vec3::new(0.0, 1.0, 0.0), ..Default::default() }, 0.0);
        v.advance(0.1);
        assert!(v.thruster_levels().iter().any(|&x| x > 0.9));
        warp(&mut v, 100);
        // 9 km/s reichen bei 0,3 g für rund 50 Minuten.
        for _ in 0..200 {
            v.advance(0.25);
        }
        assert!(crate::hud::text(&v).contains("Tank leer"));
        assert_eq!(v.exhaust(), 0.0);
        // Auch beim Drehen zündet ohne Treibstoff keine Düse.
        v.control(Controls { rotate: Vec3::new(0.0, 0.0, 1.0), ..Default::default() }, 0.0);
        // Ohne Zeit zu verbrauchen, sonst ist die Höchstrate schon erreicht.
        v.advance(0.0);
        assert!(v.activity().turn.z > 0.0);
        assert_eq!(v.thruster_levels(), [0.0; thrusters::COUNT]);
    }

    #[test]
    fn prediction_is_refreshed_at_most_four_times_a_second() {
        let mut v = voyage();
        warp(&mut v, 100);
        v.coast();
        v.advance(0.1);
        let first = v.prediction[0].t;
        v.advance(0.1);
        v.advance(0.1);
        assert_eq!(v.prediction[0].t, first);
        v.advance(0.1);
        assert!(v.prediction[0].t > first);
        let points = v.prediction();
        assert_eq!(points[0], v.render_state().0.pos);
        assert!(points.len() > 2);
    }

    /// Setzt das Schiff antriebslos an eine Stelle relativ zu `body`, mit
    /// Geschwindigkeiten in Vielfachen der Kreisbahngeschwindigkeit.
    fn stage(v: &mut Voyage, body: Body, radius: f64, radial: f64, across: f64) {
        let b = body.state(v.flight.plan.start.t);
        let speed = (body.mu() / radius).sqrt();
        let state = State {
            t: b.t,
            pos: b.pos + Vec3::new(radius, 0.0, 0.0),
            vel: b.vel + Vec3::new(radial, across, 0.0) * speed,
        };
        v.vessel = Vessel::new(state, Ship::default(), v.vessel.max_accel());
        v.vessel.engage(v.flight.plan, v.flight.target());
        v.vessel.set_mode(Mode::Coast);
        v.prediction_age = None;
    }

    /// Bilder gleicher Dauer bis zum Aufschlag. Liefert die Echtzeit seit
    /// der ersten Warnung.
    fn until_crash(v: &mut Voyage, frame: f64) -> f64 {
        let mut warned = 0.0;
        for _ in 0..2_000_000 {
            v.advance(frame);
            if v.crash().is_some() {
                return warned;
            }
            if v.collision().is_some() {
                warned += frame;
                let (_, left) = v.collision().unwrap();
                let warp = f64::from(v.clock.warp());
                assert!(warp == 1.0 || left / warp >= REACTION_TIME - frame, "{left} {warp}");
            }
        }
        panic!("kein Aufschlag");
    }

    fn crash_bits(v: &Voyage) -> Vec<u64> {
        let c = v.crash().unwrap();
        let mut out = bits(v);
        out.extend([c.normal.x, c.normal.y, c.velocity.x, c.velocity.z].map(f64::to_bits));
        out.push(v.clock.ticks());
        out
    }

    #[test]
    fn warp_brakes_before_a_crash_and_the_result_does_not_depend_on_it() {
        let run = |level, frame| {
            let mut v = voyage();
            stage(&mut v, Body::Earth, 42_164e3, 0.0, 0.3);
            warp(&mut v, level);
            // Ein Bild bei 100.000x spränge sonst über den Aufschlag hinweg.
            v.advance(MAX_FRAME);
            assert!(v.crash().is_none() && v.clock.warp() <= 1000, "{}", v.clock.warp());
            assert_eq!(v.collision().unwrap().0, Body::Earth);
            let warned = until_crash(&mut v, frame);
            assert!(warned > 60.0, "{warned}");
            assert_eq!(v.clock.warp(), 1);
            crash_bits(&v)
        };
        let reference = run(100_000, 1.0 / 60.0);
        for (level, frame) in [(1, 0.25), (1_000, 0.05), (100_000, 0.25)] {
            // Bei 1x dauert es Stunden, dort genügen große Bilder.
            assert_eq!(run(level.max(100), frame), reference, "{level}x");
        }
    }

    #[test]
    fn crash_ends_the_flight_until_restart() {
        let mut v = voyage();
        stage(&mut v, Body::Earth, Body::Earth.radius() + 20e3, -0.1, 0.0);
        until_crash(&mut v, 0.1);
        let crash = v.crash().unwrap();
        assert_eq!(crash.body, Body::Earth);
        assert!(crash.velocity.length() > 500.0 && crash.since <= 0.1);
        assert_eq!((v.collision(), v.exhaust(), v.at_end_of_data()), (None, 0.0, false));
        assert_eq!(v.prediction(), [v.render_state().0.pos]);
        let frozen = (v.clock.ticks(), bits(&v));
        v.faster();
        v.toggle_pause();
        v.toggle_manual();
        v.set_throttle(1.0);
        v.toggle_hold();
        v.autopilot();
        v.orbit();
        v.coast();
        v.aim(Aim::Prograde);
        assert_eq!(v.assist(), None);
        v.control(Controls { throttle: 1.0, ..Default::default() }, 0.1);
        for _ in 0..20 {
            v.advance(0.1);
        }
        assert_eq!((v.clock.ticks(), bits(&v)), frozen);
        assert_eq!((v.mode(), v.clock.warp(), v.clock.is_paused()), (Mode::Coast, 1, false));
        assert!(!v.is_replanning() && v.hold() && v.hint().is_none());
        assert!((v.crash().unwrap().since - crash.since - 2.0).abs() < 1e-9);
        let hud = crate::hud::instruments(&v);
        let [what, keys] = hud.destroyed.clone().unwrap();
        assert!(what.contains("Zerstört: Aufschlag auf der Erde mit 1,"), "{what}");
        assert!(keys.contains("R: Neustart") && hud.orbit.is_none(), "{hud:?}");
        assert_eq!(hud.mode, "zerstört");
        v.plan_new();
        wait(&mut v);
        assert!(v.crash().is_none() && v.mode() == Mode::Autopilot);
        stage(&mut v, Body::Earth, Body::Earth.radius() + 1e3, 0.0, 0.0);
        until_crash(&mut v, 0.1);
        v.restart();
        assert!(v.crash().is_none() && v.clock.ticks() == 0);
        v.advance(0.1);
        assert!(v.clock.ticks() > 0);
    }

    /// Fliegt ab der jetzigen Stelle mit einem Schubstoß `boost` und gilt
    /// als Plan.
    fn fly_plan(v: &mut Voyage, boost: Vec3) {
        let plan = sim::autopilot::Plan {
            start: v.vessel.state(),
            accel: v.vessel.plan_accel(),
            flip_time: 1e7,
            boost,
            brake: Vec3::new(1.0, 0.0, 0.0),
        };
        v.vessel.engage(plan, v.flight.target());
        v.flight = Flight::from_plan(config(), plan).unwrap();
        v.plan_hit = hit_on(&v.flight);
    }

    /// Antriebslos eine Kreisbahn, der Plan führt in den Mars: gewarnt wird
    /// nach dem Plan, auch bei 100.000x bleibt Zeit.
    #[test]
    fn autopilot_plan_into_a_planet_is_braked() {
        let mut v = voyage();
        let radius = 3e8;
        stage(&mut v, Body::Mars, radius, 0.0, 1.0);
        v.advance(0.0);
        assert_eq!(v.collision(), None);
        let speed = (Body::Mars.mu() / radius).sqrt();
        fly_plan(&mut v, Vec3::new(-800.0, -speed, 0.0));
        assert_eq!(v.collision().unwrap().0, Body::Mars);
        warp(&mut v, 100_000);
        let warned = until_crash(&mut v, MAX_FRAME);
        assert!(warned > 30.0 && v.clock.warp() == 1, "{warned}");
        assert_eq!(v.crash().unwrap().body, Body::Mars);
    }

    /// Antriebslos ein Sturz, der Plan fängt ihn ab: keine Warnung.
    #[test]
    fn autopilot_plan_that_saves_is_not_warned() {
        let mut v = voyage();
        let radius = 3e7;
        stage(&mut v, Body::Mars, radius, 0.0, 0.0);
        v.advance(0.0);
        assert_eq!(v.collision().unwrap().0, Body::Mars);
        let speed = (Body::Mars.mu() / radius).sqrt();
        fly_plan(&mut v, Vec3::new(0.0, speed, 0.0));
        warp(&mut v, 10_000);
        for _ in 0..40 {
            v.advance(MAX_FRAME);
            assert_eq!((v.collision(), v.clock.warp()), (None, 10_000));
        }
    }

    #[test]
    fn no_false_alarm_on_a_planned_flight_or_a_stable_orbit() {
        let mut v = voyage();
        warp(&mut v, 100_000);
        for _ in 0..200 {
            v.advance(MAX_FRAME);
            assert_eq!(v.collision(), None);
        }
        assert_eq!(v.clock.warp(), 100_000);
        stage(&mut v, Body::Earth, Body::Earth.radius() + 400e3, 0.0, 1.0);
        for _ in 0..10 {
            v.advance(MAX_FRAME);
            assert_eq!((v.collision(), v.clock.warp()), (None, 100_000));
        }
        // Gezeichnet wird nur der übliche Ausschnitt.
        assert!(v.prediction().len() < v.prediction.len() / 4);
    }

    #[test]
    fn orbit_autopilot_inserts_and_keeps_the_plan() {
        let run = |level, frame| {
            let mut v = voyage();
            stage(&mut v, Body::Earth, 20_000e3, 0.1, 1.2);
            v.orbit();
            assert_eq!((v.mode(), v.orbit_doomed(), v.collision()), (Mode::Orbit, false, None));
            let hud = crate::hud::instruments(&v);
            assert_eq!(hud.mode, "Orbit einschwenken");
            let orbit = hud.orbit.unwrap();
            assert_eq!((orbit.body, orbit.altitude.as_str()), ("Erde", "13.629 km"));
            assert!(orbit.apoapsis.is_some() && orbit.period != "Fluchtbahn", "{orbit:?}");
            warp(&mut v, level);
            let mut seed = 3;
            run_to(&mut v, 64 * 20_000, frame, &mut seed);
            assert!(v.vessel.orbit_radius().is_some() && v.crash().is_none());
            let text = crate::hud::text(&v);
            assert!(text.contains("Modus: im Orbit\n"), "{text}");
            let out = bits(&v);
            assert!(v.flight.plan.start == v.origin.plan.start && v.vessel.plan().is_some());
            v.autopilot();
            assert!(v.is_replanning());
            out
        };
        assert_eq!(run(100, 0.2), run(10_000, 0.03));
    }

    #[test]
    fn orbit_too_late_is_warned_and_braked() {
        let mut v = voyage();
        stage(&mut v, Body::Earth, 1.15 * Body::Earth.radius(), -0.5, 0.2);
        warp(&mut v, 100_000);
        v.orbit();
        assert!(v.orbit_doomed());
        v.advance(MAX_FRAME);
        assert!(v.clock.warp() <= 100 && v.crash().is_none());
        let alerts = crate::hud::instruments(&v).alerts;
        let says = |part: &str| alerts.iter().any(|a| a.text.contains(part));
        assert!(says("Schub reicht nicht, Aufschlag droht"), "{alerts:?}");
        assert!(says("Kollisionskurs Erde, Aufschlag in "), "{alerts:?}");
        let expected = v.probe.as_ref().unwrap().impact().unwrap();
        until_crash(&mut v, 0.1);
        assert_eq!(v.vessel.impact(), Some(expected));
    }

    #[test]
    fn no_orbit_around_the_sun() {
        let mut v = voyage();
        stage(&mut v, Body::Sun, AU, 0.0, 1.0);
        v.orbit();
        assert_eq!((v.mode(), v.hint()), (Mode::Coast, Some(SUN_HINT)));
        assert_eq!(crate::hud::instruments(&v).orbit, None);
    }

    /// Nur eine Messung: `cargo test --release -p mission frame_cost -- --ignored --nocapture`.
    #[test]
    #[ignore = "Zeitmessung"]
    fn frame_cost() {
        let time = |label: &str, v: &mut Voyage, frames: u32| {
            let before = v.clock.ticks();
            let clock = Instant::now();
            for _ in 0..frames {
                v.advance(1.0 / 60.0);
            }
            let each = clock.elapsed() / frames;
            println!("{label}: {each:?} je Bild, {} s Flug", (v.clock.ticks() - before) / 64);
        };
        let mut v = voyage();
        warp(&mut v, 100_000);
        time("Autopilot", &mut v, 300);
        time("nach der Ankunft", &mut v, 600);
        v.coast();
        time("antriebslos", &mut v, 300);
        let clock = Instant::now();
        v.prediction_age = None;
        v.update_prediction(0.0);
        println!("Vorschau: {:?}", clock.elapsed());
        let mut low = voyage();
        stage(&mut low, Body::Earth, Body::Earth.radius() + 400e3, 0.0, 1.0);
        warp(&mut low, 100_000);
        time("niedrige Erdbahn", &mut low, 120);
        low.prediction_age = None;
        let clock = Instant::now();
        low.update_prediction(0.0);
        println!("Vorschau niedrige Erdbahn: {:?}", clock.elapsed());
        let clock = Instant::now();
        low.orbit();
        println!("Orbit-Probe: {:?}", clock.elapsed());
        time("im Orbit", &mut low, 120);
        let clock = Instant::now();
        let _ = (v.trail(), v.prediction(), v.render_state());
        println!("Zeichendaten: {:?}", clock.elapsed());
    }

    #[derive(Debug)]
    struct Constant(f64);
    impl Pilot for Constant {
        fn steer(&self, _: f64, _: f64) -> Option<f64> {
            Some(self.0)
        }
    }

    #[test]
    fn outage_starts_sideways_and_returns_on_restart() {
        let mut v = voyage();
        v.set_pilot(Some(Arc::new(Constant(0.3))));
        v.start_outage();
        let start = bits(&v);
        assert_eq!((v.mode(), v.exhaust()), (Mode::Coast, 0.0));
        for (aim, degrees) in
            [(Aim::Prograde, 90.0), (Aim::RadialOut, 60.0), (Aim::RadialIn, -120.0)]
        {
            v.restart();
            v.aim(aim);
            let (angle, rate) = v.steering().unwrap();
            assert!((angle - degrees).abs() < 1e-6 && rate == 0.0, "{aim:?} {angle} {rate}");
        }
        // Rückgabe 0.3 und Taste 5: sofort auf das Ziel zu.
        v.restart();
        v.aim(Aim::Prograde);
        for _ in 0..16 {
            v.advance(0.25);
        }
        let (angle, rate) = v.steering().unwrap();
        assert!(angle < 90.0 && angle > 0.0 && rate > 1.0, "{angle} {rate}");

        let journey = v.journey();
        v.restart();
        assert_eq!((v.journey(), bits(&v)), (journey + 1, start));
        v.plan_new();
        wait(&mut v);
        assert!(v.journey() > journey + 1 && v.attitude_failed() && v.mode() == Mode::Coast);
        v.aim(Aim::Prograde);
        assert!((v.steering().unwrap().0 - 90.0).abs() < 1e-6);
    }

    #[test]
    fn outage_locks_autopilot_and_orbit() {
        let mut v = voyage();
        v.start_outage();
        for press in [Voyage::autopilot, Voyage::orbit] {
            press(&mut v);
            assert_eq!((v.mode(), v.hint()), (Mode::Coast, Some(OUTAGE_HINT)));
        }
        assert!(!v.is_replanning());
        v.toggle_manual();
        v.set_throttle(1.0);
        assert_eq!((v.mode(), v.throttle()), (Mode::Manual, 1.0));
    }

    /// Ein Programm, das alles richtig beantwortet, mit halbem Schub am Hebel.
    #[derive(Debug)]
    struct Steady;

    impl Helm for Steady {
        fn turn(&self, left: bool, right: bool) -> Option<f64> {
            Some(f64::from(i8::from(left) - i8::from(right)))
        }
        fn brake(&self, rate_deg: f64) -> Option<f64> {
            Some(-rate_deg)
        }
        fn lever(&self, lever: f64) -> Option<f64> {
            Some(lever.clamp(0.0, 1.0))
        }
    }

    fn outage(systems: Systems) -> Voyage {
        let mut v = voyage();
        v.start_outage();
        v.set_systems(Some(systems));
        v.set_helm(Some(Arc::new(Steady)));
        v
    }

    const LOCKED: Systems = Systems {
        yaw: false,
        thrusters: false,
        hold: false,
        throttle: false,
        boost: false,
        aim: false,
        engine: false,
    };

    /// Jede Taste und jeder Knopf, der etwas am Schiff ändern könnte.
    type Press = Box<dyn Fn(&mut Voyage)>;

    fn inputs() -> Vec<(&'static str, Press)> {
        fn keys(c: Controls) -> Press {
            Box::new(move |v| v.control(c, 0.1))
        }
        let none = Controls::default();
        let mut all: Vec<(&'static str, Press)> = vec![
            ("A", keys(Controls { left: true, rotate: Vec3::Z, ..none })),
            ("D", keys(Controls { right: true, rotate: -Vec3::Z, ..none })),
            ("W", keys(Controls { rotate: Vec3::new(0.0, 1.0, 0.0), ..none })),
            ("Q", keys(Controls { rotate: Vec3::new(-1.0, 0.0, 0.0), ..none })),
            ("I", keys(Controls { translate: Vec3::new(1.0, 0.0, 0.0), ..none })),
            ("O", keys(Controls { translate: Vec3::new(0.0, 0.0, -1.0), ..none })),
            ("V", keys(Controls { throttle: 1.0, ..none })),
            ("C", keys(Controls { throttle: -1.0, ..none })),
            ("H", Box::new(Voyage::toggle_hold)),
            ("B", Box::new(|v| v.set_throttle(1.0))),
            ("M", Box::new(Voyage::toggle_manual)),
            ("P", Box::new(Voyage::autopilot)),
            ("4", Box::new(Voyage::orbit)),
        ];
        for aim in Aim::ALL {
            all.push(("5-9", Box::new(move |v| v.aim(aim))));
        }
        all
    }

    #[test]
    fn with_everything_locked_no_input_reaches_the_ship() {
        for (name, press) in inputs() {
            let mut v = outage(LOCKED);
            press(&mut v);
            let hint = match name {
                "5-9" => OUTAGE_HINT,
                "P" | "4" => AUTOPILOT_HINT,
                _ => HAND_HINT,
            };
            assert_eq!((v.mode(), v.hint()), (Mode::Coast, Some(hint)), "{name}");
            v.advance(0.25);
            let ship = v.vessel();
            assert_eq!((ship.rates(), v.throttle(), v.exhaust()), (Vec3::ZERO, 0.0, 0.0), "{name}");
            assert!(v.assist().is_none(), "{name}");
        }
        // X und N gehen immer und melden nichts.
        let mut v = outage(LOCKED);
        v.set_throttle(0.0);
        v.coast();
        assert_eq!((v.mode(), v.hint()), (Mode::Coast, None));
    }

    #[test]
    fn each_release_opens_exactly_its_keys() {
        let stages: [(Systems, &[&str]); 5] = [
            (Systems { yaw: true, ..LOCKED }, &["A", "D", "M"]),
            (
                Systems { yaw: true, thrusters: true, hold: true, ..LOCKED },
                &["A", "D", "W", "Q", "I", "O", "H", "M"],
            ),
            (
                Systems { yaw: true, thrusters: true, hold: true, throttle: true, ..LOCKED },
                &["A", "D", "W", "Q", "I", "O", "H", "M", "V", "C"],
            ),
            (
                Systems {
                    yaw: true,
                    thrusters: true,
                    hold: true,
                    throttle: true,
                    boost: true,
                    aim: false,
                    engine: false,
                },
                &["A", "D", "W", "Q", "I", "O", "H", "M", "V", "C", "B"],
            ),
            (
                Systems {
                    yaw: true,
                    thrusters: true,
                    hold: true,
                    throttle: true,
                    boost: true,
                    aim: true,
                    engine: false,
                },
                &["A", "D", "W", "Q", "I", "O", "H", "M", "V", "C", "B", "5-9"],
            ),
        ];
        for (systems, open) in stages {
            for (name, press) in inputs() {
                let mut v = outage(systems);
                press(&mut v);
                assert_eq!(v.mode() == Mode::Manual, open.contains(&name), "{systems:?} {name}");
                assert_eq!(v.hint().is_none(), open.contains(&name), "{systems:?} {name}");
            }
        }
    }

    #[test]
    fn locked_axes_stay_still_while_the_free_one_turns() {
        let mut v = outage(Systems { yaw: true, ..LOCKED });
        let all = Controls {
            left: true,
            rotate: Vec3::new(1.0, 1.0, 1.0),
            translate: Vec3::new(1.0, 0.0, 0.0),
            throttle: 1.0,
            ..Controls::default()
        };
        for _ in 0..10 {
            v.control(all, 0.1);
            v.advance(0.1);
        }
        let w = v.vessel().rates();
        assert!(w.z > 0.0 && w.x == 0.0 && w.y == 0.0, "{w:?}");
        assert_eq!((v.throttle(), v.vessel().input().translate), (0.0, Vec3::ZERO));
        assert_eq!(v.hint(), Some(HAND_HINT));
    }

    #[test]
    fn the_lever_answers_at_once_after_hitting_the_stop_and_x_always_cuts() {
        let all = Systems {
            yaw: true,
            thrusters: true,
            hold: true,
            throttle: true,
            boost: true,
            aim: false,
            engine: false,
        };
        let mut v = outage(all);
        let up = Controls { throttle: 1.0, ..Controls::default() };
        let down = Controls { throttle: -1.0, ..Controls::default() };
        for _ in 0..50 {
            v.control(up, 0.1);
        }
        assert_eq!(v.throttle(), 1.0);
        // Losgelassen bleibt er stehen, C wirkt sofort.
        v.control(Controls::default(), 0.1);
        v.control(down, 0.2);
        assert!((v.throttle() - 0.9).abs() < 1e-12, "{}", v.throttle());
        v.set_throttle(1.0);
        assert_eq!(v.throttle(), 1.0);

        /// Liefert immer Schub.
        #[derive(Debug)]
        struct Stuck;
        impl Helm for Stuck {
            fn turn(&self, _: bool, _: bool) -> Option<f64> {
                Some(f64::NAN)
            }
            fn brake(&self, _: f64) -> Option<f64> {
                None
            }
            fn lever(&self, _: f64) -> Option<f64> {
                Some(7.0)
            }
        }
        v.set_helm(Some(Arc::new(Stuck)));
        v.control(Controls { left: true, ..Controls::default() }, 0.1);
        v.advance(0.1);
        assert_eq!((v.throttle(), v.vessel().rates()), (1.0, Vec3::ZERO), "Grenzen und NaN");
        v.set_throttle(0.0);
        v.control(Controls::default(), 0.1);
        assert_eq!(v.throttle(), 0.0);
    }

    #[test]
    fn a_restart_keeps_the_locks_and_the_program() {
        let mut v = outage(Systems { yaw: true, ..LOCKED });
        v.restart();
        assert_eq!(v.systems(), Some(Systems { yaw: true, ..LOCKED }));
        v.control(Controls { left: true, ..Controls::default() }, 0.0);
        v.advance(0.25);
        assert!(v.vessel().rates().z > 0.0);
        v.toggle_hold();
        assert_eq!(v.hint(), Some(HAND_HINT));
    }

    #[test]
    fn without_locks_the_separate_yaw_keys_change_nothing() {
        let flight = |split: bool| {
            let mut v = voyage();
            v.toggle_manual();
            let c = Controls {
                rotate: Vec3::new(0.0, 1.0, 1.0),
                throttle: 1.0,
                left: split,
                right: split,
                ..Controls::default()
            };
            for _ in 0..40 {
                v.control(c, 0.1);
                v.advance(0.1);
            }
            let (state, q) = v.render_state();
            let values = [state.pos.x, state.pos.y, state.vel.x, q.w, q.z, v.throttle()];
            values.map(f64::to_bits)
        };
        assert_eq!(flight(false), flight(true));
    }

    /// Vollschub, solange kühl, sonst gedrosselt, am Ziel aus.
    #[derive(Debug)]
    struct Careful;
    impl burn::Program for Careful {
        fn thrust(&self, gained: f64, goal: f64, temperature: f64) -> Option<f64> {
            let drosseln = if temperature < 900.0 { 1.0 } else { 0.6 };
            Some(if gained < goal { drosseln } else { 0.0 })
        }
    }

    fn burning() -> Voyage {
        let mut v = outage(Systems { engine: true, throttle: true, boost: true, ..LOCKED });
        v.set_engine_program(Some(Arc::new(Careful)), true);
        v.ignite();
        assert!(v.engine().burning().is_some());
        v
    }

    fn engine_bits(v: &Voyage) -> Vec<u64> {
        let (ship, attitude) = v.render_state();
        [ship.pos.x, ship.pos.y, ship.pos.z, ship.vel.x, ship.vel.y, attitude.w]
            .into_iter()
            .chain([v.engine().temperature(), v.vessel().ship().propellant])
            .map(f64::to_bits)
            .collect()
    }

    #[test]
    fn a_burn_does_not_depend_on_frames_or_warp() {
        let flight = |level: u32, frame: f64| {
            let mut v = burning();
            warp(&mut v, level);
            while v.clock().elapsed() < 100.0 {
                v.advance(frame);
            }
            assert_eq!(v.clock().elapsed(), 100.0);
            (engine_bits(&v), v.take_burns())
        };
        let first = flight(1, 1.0 / 64.0);
        assert_eq!(first.1.len(), 1);
        assert_eq!(first.1[0].end, Some(End::Done));
        for (level, frame) in [(1, 0.125), (10, 1.0 / 64.0), (10, 0.25), (100, 1.0 / 64.0)] {
            assert_eq!(flight(level, frame), first, "{level}x {frame}");
        }
    }

    #[test]
    fn the_gained_speed_is_what_the_engine_really_gave() {
        let mut v = burning();
        let ship = *v.vessel().ship();
        while v.engine().burning().is_some() {
            v.advance(0.25);
        }
        let run = v.take_burns()[0];
        let spent = ship.delta_v() - v.vessel().ship().delta_v();
        assert!((spent - run.gained).abs() < 1e-6, "{spent} {}", run.gained);
        assert!(run.over() < 0.4 && run.seconds() < 90.0, "{run:?}");
        assert_eq!((v.mode(), v.throttle(), v.exhaust()), (Mode::Manual, 0.0, 0.0));
    }

    #[test]
    fn the_hand_ends_a_burn_and_takes_over() {
        let keys = |c: Controls| move |v: &mut Voyage| v.control(c, 0.2);
        let up = Controls { throttle: 1.0, ..Controls::default() };
        let down = Controls { throttle: -1.0, ..Controls::default() };
        let presses: [(&str, Press, f64); 6] = [
            ("X", Box::new(|v| v.set_throttle(0.0)), 0.0),
            ("B", Box::new(|v| v.set_throttle(1.0)), 1.0),
            // Vom Schub des Programms aus weiter.
            ("V", Box::new(keys(up)), 1.0),
            ("C", Box::new(keys(down)), 0.9),
            ("N", Box::new(Voyage::coast), 0.0),
            ("M", Box::new(Voyage::toggle_manual), 0.0),
        ];
        for (name, press, throttle) in presses {
            let mut v = burning();
            v.advance(0.25);
            assert_eq!(v.throttle(), 1.0);
            press(&mut v);
            assert!(v.engine().burning().is_none(), "{name}");
            assert_eq!(v.take_burns()[0].end, Some(End::Abort), "{name}");
            v.control(Controls::default(), 0.1);
            v.advance(0.25);
            if v.mode() == Mode::Manual {
                assert!((v.throttle() - throttle).abs() < 1e-12, "{name} {}", v.throttle());
            } else {
                assert_eq!(v.exhaust(), 0.0, "{name}");
            }
        }
    }

    #[test]
    fn restart_and_a_new_flight_mid_burn_start_cold() {
        for plan in [false, true] {
            let mut v = burning();
            for _ in 0..40 {
                v.advance(0.25);
            }
            assert!(v.engine().temperature() > 400.0);
            if plan {
                v.plan_new();
                wait(&mut v);
            } else {
                v.restart();
            }
            assert!(v.engine().shown().is_none() && v.take_burns().is_empty());
            assert_eq!((v.engine().temperature(), v.throttle()), (burn::COLD, 0.0));
            // Das Programm bleibt.
            v.ignite();
            v.advance(0.25);
            assert_eq!(v.throttle(), 1.0);
        }
    }

    #[test]
    fn without_an_outage_the_ignition_does_nothing() {
        let flight = |press: bool| {
            let mut v = voyage();
            v.set_engine_program(Some(Arc::new(Careful)), true);
            if press {
                v.ignite();
            }
            for _ in 0..40 {
                v.advance(0.25);
            }
            assert!(v.hint().is_none() && v.engine().shown().is_none());
            bits(&v)
        };
        assert_eq!(flight(false), flight(true));
        let mut v = voyage();
        v.toggle_manual();
        v.ignite();
        assert!(v.engine().shown().is_none() && v.hint().is_none());
    }

    #[test]
    fn a_locked_engine_only_says_so() {
        let mut v = outage(LOCKED);
        v.ignite();
        assert_eq!((v.mode(), v.hint()), (Mode::Coast, Some(ENGINE_HINT)));
        assert!(v.engine().shown().is_none());
    }
}
