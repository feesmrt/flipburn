//! A running journey: ship, clock, station, flight and planning. [`Voyage`] is the state of the
//! game; `game` only passes inputs in and draws.
//!
//! Once per frame [`Voyage::control`] takes the held keys and [`Voyage::advance`] moves planning,
//! time warp, clock and ship. The clock counts whole ticks of 1/64 s, so the result depends neither
//! on frame rate nor on time warp. Positions and velocities are heliocentric ecliptic J2000 in SI
//! units; rotations of [`Controls`] are about the body axes of the ship (nose +X, up +Z, starboard
//! -Y). Besides the normal game it handles the learning mode, where keys are locked ([`Systems`])
//! and programs of the player steer through [`Helm`], [`Pilot`] and [`burn::Program`].

use crate::fleet::design;
use crate::mining::FieldMark;
use crate::{
    Destination, Flight, FlightConfig, Planner, around,
    array_control::{ArrayProgram, Exercise, Report, START_ENERGY},
    burn::{self, Burn, End, Engine},
    control::{step_g, thrust_steps},
    defence::Defence,
    docking::{self, keys},
    flight::orbit_target,
    hud::PlanFailure,
    leg::{self, Checkpoint, Legs, Refusal},
    lens,
    power::{self, Power},
    preview::{self, Preview},
    scene::reference_body,
    station::{self, BESIDE, Site},
    story::{Message, Story},
    thrusters,
    trade::{self, Program, Trade},
    traffic::Traffic,
    trail::Trail,
};
use lang::Text;
use sim::{
    AU, Aim, Anchor, Assist, Beside, Body, Choice, G0, Helm, Impact, ManualInput, Mode, Near,
    Obstacle, Pilot, Quat, ShipId, SimClock, State, Station, Vec3, Vessel,
    attitude::NOSE,
    autopilot::{Target, replan, replan_moving},
    clock::TICKS_PER_SECOND,
    docking::{Docking, Fault, Relative, Touch},
    impact::find_impact,
    ship::Ship,
    solar,
    time::{DAY, from_date},
    vessel::Activity,
};
use std::sync::Arc;

/// Highest time warp while flying by hand.
pub const MANUAL_WARP: u32 = 100;
/// Longer frames (for instance after a stall) count only this long, in s.
const MAX_FRAME: f64 = 0.25;
/// Distance between points of the trail in ticks (64 s).
pub(crate) const TRAIL_TICKS: u64 = 4096;
/// The preview is recomputed at most this often, in s of real time.
const PREDICTION_PERIOD: f64 = 0.25;
/// Longest preview without engine in s.
const HORIZON: f64 = 10.0 * DAY;
/// The throttle goes from zero to full in this many seconds.
const THROTTLE_TIME: f64 = 2.0;
/// How long the hint is shown, in s.
pub(crate) const HINT_TIME: f64 = 3.0;

/// While time warp is being braked, at least this many seconds of real time remain until the
/// impact.
const REACTION_TIME: f64 = 10.0;
/// The last this many seconds before the autopilot arrives at the end of its plan run at 1x; every
/// faster step before them is watched about as long.
const ARRIVAL_TIME: f64 = 5.0;
/// By hand the time warp is down to 1x this many seconds before a previewed burn begins: enough to
/// turn the ship around.
const TURN_LEAD: f64 = 90.0;
/// The same before the burn ends.
const CUT_LEAD: f64 = 15.0;
/// The preview reaches this many seconds of real time ahead, more than one frame and its age
/// together.
const LOOKAHEAD: f64 = 1.0;
/// How far the probe of the orbit autopilot flies ahead at once, in s.
pub(crate) const PROBE_CHUNK: u64 = 40_000;

/// At most this many readings are kept if nobody collects them.
pub(crate) const READINGS: usize = 4096;

/// A second press within this many seconds of real time confirms starting over.
pub const CONFIRM_TIME: f64 = 3.0;
/// Hint: outside a crash, starting over is in the menu.
pub const RESTART_HINT: Text =
    Text::new("Neu beginnen: im Menü (Esc)", "Start over: in the menu (Esc)");
/// Hint: Shift+Enter again starts a fresh journey.
pub const FRESH_HINT: Text = Text::new(
    "Noch einmal Umschalt+Enter: neue Reise von der Erde",
    "Press Shift+Enter again for a fresh journey from Earth",
);
/// Hint: the ship is not flown by hand yet.
pub const HINT: Text = Text::new("Zum Steuern erst N drücken", "Press N to take the controls");
/// Hint: there is no orbit around the Sun.
pub const SUN_HINT: Text =
    Text::new("Um die Sonne ist kein Orbit möglich", "No orbit possible around the Sun");
/// Hint: attitude control is down.
pub const OUTAGE_HINT: Text = Text::new("Lageregelung ausgefallen", "Attitude control is down");
/// Hint: manual control is down.
pub const HAND_HINT: Text = Text::new("Handsteuerung ausgefallen", "Manual control is down");
/// Hint: the autopilot is down.
pub const AUTOPILOT_HINT: Text = Text::new("Autopilot ausgefallen", "Autopilot is down");
/// Hint: the engine is down.
pub const ENGINE_HINT: Text = Text::new("Triebwerk ausgefallen", "Engine is down");
/// Hint: the engine is too hot to be ignited.
pub const HOT_HINT: Text = Text::new(
    "Triebwerk zu heiß: erst unter 600 °C wieder",
    "Engine too hot: wait until it is below 600 °C",
);
/// Hint: too far from the station for the docking mode. Not shown any more, since G then switches
/// fine control; kept because saves name hints by their place.
pub const DOCKING_RANGE_HINT: Text =
    Text::new("Andocken erst unter 5 km", "Docking only within 5 km");
/// Hint: the main engine stays off while docking.
pub const LOCKED_HINT: Text =
    Text::new("Haupttriebwerk im Andockmodus gesperrt", "Main engine locked in docking mode");
/// Hint: fine control has been switched on.
pub const FINE_HINT: Text = Text::new(
    "Feinsteuerung: 1 Blick aus der Luke, N beendet",
    "Fine control: 1 hatch view, N ends it",
);
/// Hint: the main engine stays off in fine control.
pub const FINE_LOCKED_HINT: Text =
    Text::new("Haupttriebwerk in der Feinsteuerung gesperrt", "Main engine locked in fine control");
/// Hint: the field or station is too fast for fine control, which holds its free point instead.
pub const FINE_FAST_HINT: Text = Text::new(
    "Über 50 m/s zum Bezug: die Düsen halten den Haltepunkt",
    "Over 50 m/s off the reference: holding the free point",
);
/// Hint: of the pointing aids only the one to the dock works while docking.
pub const SEVEN_HINT: Text =
    Text::new("Im Andockmodus richtet nur 7 aus", "In docking mode only 7 lines up");
/// Hint: the clamps hold, so nothing flies.
pub const DOCKED_HINT: Text = Text::new("Angedockt: ablegen mit G", "Docked: undock with G");
/// Hint: coasting is not to be had during a docking approach.
pub const COAST_DOCKING_HINT: Text =
    Text::new("Andockmodus: erst mit G beenden", "Docking mode: end it with G first");
/// Hint: the clamps have closed.
pub const CAUGHT_HINT: Text = Text::new("Angedockt", "Docked");
/// Hint after a bump: closing too fast.
pub const FAST_HINT: Text = Text::new("Zu schnell: höchstens 0,3 m/s", "Too fast: at most 0.3 m/s");
/// Hint after a bump: too far off the port axis.
pub const ASIDE_HINT: Text =
    Text::new("Zu weit daneben: Kreuz in die Mitte", "Too far off: cross to the middle");
/// Hint after a bump: moving sideways.
pub const DRIFT_HINT: Text =
    Text::new("Seitlich zu schnell: erst abbremsen", "Sliding sideways: brake first");
/// Hint after a bump: not in the docked attitude.
pub const TILTED_HINT: Text = Text::new("Schief: mit 7 ausrichten", "Tilted: line up with 7");
/// Gain of the thruster flames while docking; only the picture, not the flight.
const FINE_SHOWN: f64 = 4.0;
/// How far the throttle lever reaches beyond 0 and 1 when a program limits it.
pub(crate) const LEVER: (f64, f64) = (-0.5, 1.5);
/// Tilt of the nose out of the orbital plane at the start of a system outage, in radians.
const OUTAGE_TILT: f64 = std::f64::consts::FRAC_PI_3;

/// The ship is destroyed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Crash {
    /// What was hit.
    pub obstacle: Obstacle,
    /// Velocity relative to it in m/s.
    pub velocity: Vec3,
    /// From the centre of the body to the point of impact, unit vector (world); zero at the
    /// station.
    pub normal: Vec3,
    /// Real time since the contact in s; runs although the clock stands.
    pub since: f64,
}

/// Reading of one control step while attitude control is down.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reading {
    /// Flight time since the start of the journey in s.
    pub time: f64,
    /// Angle to the target in degrees; 0 without an aiming aid.
    pub angle: f64,
    /// Rate of turn towards the target in °/s; 0 without an aiming aid.
    pub rate: f64,
    /// The pilot program is being asked.
    pub aid: bool,
    /// Rate of rotation about all axes in °/s.
    pub spin: f64,
    /// Flying by hand with attitude hold switched on.
    pub hold: bool,
    /// A rotation key is turning the ship.
    pub stick: bool,
}

/// Hint: the arrays cannot be opened in the learning mode yet.
pub const ARRAYS_HINT: Text =
    Text::new("Solarzellen bleiben vorerst eingeklappt", "The solar arrays stay folded for now");

/// Comma while docking.
pub const DOCK_REFERENCE_HINT: Text =
    Text::new("Beim Docken gilt immer die Station", "While docking it is always the station");
/// Comma without a station near.
pub const NO_STATION_HINT: Text = Text::new("Keine Station in Reichweite", "No station in range");
/// Retrograde has brought the ship to rest beside Harbor 1.
pub const REST_HARBOR_HINT: Text =
    Text::new("Steht relativ zu Hafen 1", "At rest relative to Harbor 1");
/// The same beside Depot 2.
pub const REST_DEPOT_HINT: Text =
    Text::new("Steht relativ zu Depot 2", "At rest relative to Depot 2");
/// The same beside Ceres Port.
pub const REST_CERES_HINT: Text =
    Text::new("Steht relativ zu Ceres-Hafen", "At rest relative to Ceres Port");
/// The same beside Vesta Post.
pub const REST_VESTA_HINT: Text =
    Text::new("Steht relativ zu Vesta-Kontor", "At rest relative to Vesta Post");

/// What the speed on the left, prograde and retrograde refer to, see
/// [`Voyage::speed_reference`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reference {
    /// The orbit around the body ([`Voyage::reference`]).
    Orbit,
    /// A station.
    Station(Site),
    /// In a field: its middle, or the chosen rock or piece.
    Field(FieldMark),
}

/// How far the story is. Saved with the flight.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Stage {
    /// Free flight: everything works, there are no programs.
    #[default]
    Free,
    /// The system failure, chapters 1 to 4: the learning mode.
    Outage,
    /// Chapter 4 is done: the same ship flies on freely with the player's programs and an
    /// emergency autopilot.
    Open,
}

/// The most the emergency autopilot of [`Stage::Open`] accelerates, in g.
pub const EMERGENCY_G: f64 = 0.1;
/// Hint: more thrust than the emergency autopilot has.
pub const LIMIT_HINT: Text =
    Text::new("Notautopilot: höchstens 0,1 g", "Emergency autopilot: 0.1 g at most");
/// Hint: more thrust than the bought autopilot has.
pub const BOUGHT_HINT: Text = Text::new("Autopilot: höchstens 0,3 g", "Autopilot: 0.3 g at most");

/// What already works by hand again during a system outage. X (engine off) always works, autopilot
/// and orbit never.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Systems {
    /// A and D, through [`Helm::turn`].
    pub yaw: bool,
    /// W S Q E and the control thrusters I J K L U O, built in.
    pub thrusters: bool,
    /// H, through [`Helm::brake`].
    pub hold: bool,
    /// V and C, through [`Helm::lever`].
    pub throttle: bool,
    /// B.
    pub boost: bool,
    /// The aiming aids, through the pilot.
    pub aim: bool,
    /// The engine program, see [`Voyage::ignite`].
    pub engine: bool,
    /// The practice against rocks can be started (the chapter about the guns is reached).
    pub drill: bool,
    /// The guns by hand and automatic defence on or off (that chapter is done).
    pub guns: bool,
    /// The solar arrays run on the player's program (that chapter is reached).
    pub arrays: bool,
    /// The chapter about the engine is solved: the flight preview works again.
    pub repaired: bool,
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

/// Held keys of the manual control.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Controls {
    /// About the body axes: x roll, y pitch, z yaw, each -1 to 1. With +Z towards ecliptic north,
    /// positive z turns counter-clockwise on the map.
    pub rotate: Vec3,
    /// Control thrusters as a push: x forward, y left, z up. For programs and tests; the keys of
    /// the player come in [`Controls::thrusters`].
    pub translate: Vec3,
    /// The held thruster keys. What they push depends on the docking mode ([`docking::keys`]).
    pub thrusters: keys::Held,
    /// -1 less, 1 more thrust.
    pub throttle: f64,
    /// The yaw keys (A, D) separately; only needed during a system outage, where a program
    /// interprets them.
    pub left: bool,
    /// The key D.
    pub right: bool,
    /// Full thruster force (Shift); only acts in docking mode and is no input by itself.
    pub full: bool,
}

/// The share of the planned Δv that a new journey should have in the tank, see
/// [`Voyage::new_journey`].
const JOURNEY_RESERVE: f64 = 1.25;

/// The journey being played: ship, clock, flight plan and everything shown about them.
pub struct Voyage {
    /// Selection for the next flight.
    pub pending: FlightConfig,
    pub(crate) error: Option<PlanFailure>,
    /// The flight shown; after replanning, the new one.
    pub(crate) flight: Flight,
    /// The flight the journey began with; [`Voyage::restart`] leads back there.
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
    /// What flying by hand would lead to, computed with the preview of the path.
    pub(crate) preview: Option<Preview>,
    /// What that was computed for.
    pub(crate) preview_key: Option<preview::Key>,
    /// Age of the preview in s of real time; `None` means recompute.
    pub(crate) prediction_age: Option<f64>,
    /// End of the preview and its first impact.
    pub(crate) prediction_end: f64,
    pub(crate) coast_hit: Option<Impact>,
    /// First impact on the planned path.
    pub(crate) plan_hit: Option<Impact>,
    /// Flies ahead of the orbit autopilot: it depends on no input, so the probe is the future.
    pub(crate) probe: Option<Vessel>,
    /// The ship has left the plan for an orbit.
    pub(crate) left_plan: bool,
    pub(crate) crash: Option<Crash>,
    pub(crate) activity: Activity,
    pub(crate) hint: f64,
    pub(crate) hint_text: Text,
    /// Flown by hand before the plan began: the plan no longer fits, even if the ship could only
    /// notice after its start.
    pub(crate) disturbed: bool,
    pub(crate) readings: Vec<Reading>,
    /// How far the story is, see [`Voyage::stage`].
    pub(crate) stage: Stage,
    /// Locked and free keys; `None`: everything built in as usual.
    pub(crate) systems: Option<Systems>,
    /// Position of the throttle lever, `None`: engine off.
    pub(crate) lever: Option<f64>,
    /// Direction of V and C pressed last.
    pub(crate) lever_dir: f64,
    /// Counts restarts, new flights and returns to a checkpoint.
    pub(crate) journey: u64,
    /// The last contact that has been reported.
    pub(crate) seen_touch: Option<(u64, Touch)>,
    /// Temperature and run of the engine program.
    pub(crate) engine: Engine,
    pub(crate) program: Option<Arc<dyn burn::Program>>,
    /// The next ignition gets the far target.
    pub(crate) long_burn: bool,
    /// The next leg, the guard against starting over and the state to return to.
    pub(crate) legs: Legs,
    /// Retrograde holds the ship at rest beside a station; only for the
    /// message at the time.
    pub(crate) rested: bool,
    /// Fine control holds its free point because the field or station is too fast: said once.
    pub(crate) fine_far: bool,
    /// Guns, hull and swarm.
    pub(crate) defence: Defence,
    /// Solar arrays and battery.
    pub(crate) power: Power,
    /// The program behind the arrays of the learning mode.
    pub(crate) array_program: Option<Arc<dyn ArrayProgram>>,
    /// The exercise for the arrays that is running.
    pub(crate) exercise: Option<Exercise>,
    pub(crate) exercise_report: Option<Report>,
    /// Money, cargo and bought programs; counts in [`Stage::Open`].
    pub(crate) trade: Trade,
    /// What the story has told.
    pub(crate) story: Story,
    /// Which of the player's scanner, defence and array programs are solved, as the game says
    /// every frame. Not saved.
    pub(crate) own: [bool; 5],
    /// The trade page is asked for.
    pub(crate) trade_wanted: bool,
    /// The player's docking program.
    pub(crate) autodock: docking::program::Autodock,
    /// The player's trade captain.
    pub(crate) captain: crate::captain::Captaincy,
    /// The player's own autopilot.
    pub(crate) own_pilot: crate::autopilot::OwnPilot,
    /// Rocks, pieces and beam of a field.
    pub(crate) mining: crate::mining::Mining,
    /// The player's beam program, if solved.
    pub(crate) beam: Option<Arc<dyn crate::mining::BeamProgram>>,
    /// The other ships: the ports held against them and their radio.
    pub(crate) traffic: Traffic,
}

impl Voyage {
    /// The Kestrel is at the start of the plan, the autopilot flies.
    pub fn new(flight: Flight) -> Self {
        Self::with_ship(flight, ShipId::Kestrel)
    }

    /// Which ship is flown.
    pub fn ship_id(&self) -> ShipId {
        self.vessel.ship().id
    }

    /// Like [`Voyage::new`] with another ship.
    pub fn with_ship(flight: Flight, ship: ShipId) -> Self {
        let start = flight.plan.start;
        let flight_date = flight.config.date;
        let mut vessel = Vessel::new(start, Ship::new(ship), flight.config.g * G0);
        engage(&mut vessel, &flight, &flight);
        let mut clock = SimClock::new(start.t);
        clock.set_limit(Some(from_date(2050, 1, 1) - start.t));
        let mut voyage = Self {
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
            preview: None,
            preview_key: None,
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
            stage: Stage::Free,
            systems: None,
            lever: None,
            lever_dir: 0.0,
            journey: 0,
            seen_touch: None,
            engine: Engine::default(),
            program: None,
            long_burn: false,
            legs: Legs { date: flight_date, ..Legs::default() },
            rested: false,
            fine_far: false,
            defence: Defence::new(ship),
            power: Power::new(ship),
            array_program: None,
            exercise: None,
            exercise_report: None,
            trade: Trade::default(),
            story: Story::default(),
            own: Default::default(),
            trade_wanted: false,
            autodock: Default::default(),
            captain: Default::default(),
            own_pilot: Default::default(),
            mining: Default::default(),
            beam: None,
            traffic: Traffic::default(),
        };
        voyage.sync_reference();
        voyage
    }

    /// The stations that can be the reference, with their ranges: a station
    /// counts by itself within [`docking::RANGE`], at the destination of the
    /// flight or the chosen next one within [`station::ARROW_RANGE`]. The one
    /// at the destination can be chosen up to [`station::MARK_RANGE`]. None in
    /// the learning mode.
    fn anchor(&self) -> Anchor {
        let choice = self.vessel.anchor().choice;
        if self.learning() {
            return Anchor::default();
        }
        let destination = self.flight.config.destination;
        let goals = [destination, self.pending.destination];
        let near = Site::ALL.map(|site| {
            let chosen = Destination::Station(site);
            let auto = if goals.contains(&chosen) { station::ARROW_RANGE } else { docking::RANGE };
            let choose = if chosen == destination { station::MARK_RANGE } else { auto };
            Some(Near { station: self.station(site), auto, choose })
        });
        Anchor { choice, near }
    }

    /// Hands the ranges to the ship, which decides by its own state what
    /// counts.
    pub(crate) fn sync_reference(&mut self) {
        let anchor = self.anchor();
        if anchor != self.vessel.anchor() {
            self.vessel.set_anchor(anchor);
        }
        let local = self.field_spots().map(|s| s.local);
        if local != self.vessel.local() {
            self.vessel.set_local(local);
        }
    }

    /// What prograde and retrograde refer to instead of the orbit.
    fn beside(&self, ship: State, attitude: Quat) -> Option<Beside> {
        match self.vessel.docking() {
            Some(docking) => Some(Beside::Station(docking.station)),
            None => {
                let local = self.field_spots().map(|s| s.local);
                self.anchor().beside(self.ship_id(), ship, attitude, local)
            }
        }
    }

    /// What the speed on the left, the marks of prograde and retrograde and the
    /// aids 5 and 6 refer to. While docking it is always the station.
    pub fn speed_reference(&self) -> Reference {
        if self.crash.is_some() {
            return Reference::Orbit;
        }
        let (ship, attitude) = self.render_state();
        match self.beside(ship, attitude) {
            Some(Beside::Station(station)) => Reference::Station(Site::of(&station)),
            // Only a field gives a spot.
            Some(Beside::Spot(_)) => {
                self.field_spots().map_or(Reference::Orbit, |s| Reference::Field(s.speed))
            }
            None => Reference::Orbit,
        }
    }

    /// Whether Comma switches between orbit and station here.
    pub fn switchable(&self) -> bool {
        let (ship, attitude) = self.render_state();
        self.crash.is_none()
            && self.vessel.docking().is_none()
            && (self.field_spots().is_some()
                || self.anchor().switchable(self.ship_id(), ship, attitude))
    }

    /// The state of what the speed on the left refers to, if it is not the orbit.
    pub fn speed_state(&self) -> Option<State> {
        if self.crash.is_some() {
            return None;
        }
        let (ship, attitude) = self.render_state();
        Some(self.beside(ship, attitude)?.state(ship.t))
    }

    /// Switches between orbit and station; the choice holds until no station is
    /// in range. Nothing in the learning mode.
    pub fn toggle_reference(&mut self) {
        if self.crash.is_some() || self.learning() {
            return;
        }
        if self.vessel.docking().is_some() {
            return self.show_hint(DOCK_REFERENCE_HINT);
        }
        if !self.switchable() {
            return self.show_hint(NO_STATION_HINT);
        }
        let choice = match self.speed_reference() {
            Reference::Orbit => Choice::Station,
            Reference::Station(_) | Reference::Field(_) => Choice::Orbit,
        };
        self.vessel.set_anchor(Anchor { choice, ..self.anchor() });
    }

    /// The name that the marks of prograde and retrograde carry: the station,
    /// or the body while a station could be chosen instead; otherwise `None`.
    pub fn mark_reference(&self) -> Option<&'static str> {
        match self.speed_reference() {
            Reference::Station(site) => Some(site.name()),
            Reference::Field(mark) => Some(mark.short()),
            Reference::Orbit => self.switchable().then(|| crate::hud::body_name(self.reference())),
        }
    }

    /// The direction of the aiming aid that is on, as the ship flies it.
    pub fn assist_direction(&self) -> Option<Vec3> {
        let (ship, attitude) = self.render_state();
        let marked = self.field_spots().map(|s| s.local.target);
        self.assist()?.direction_in(ship, self.beside(ship, attitude), marked)
    }

    /// Start of the mode "Systemausfall" (system outage): coasting on the initial orbit with
    /// attitude control down. Seen from the nose, prograde is at +90°, radial out at +60° and
    /// radial in at -120°. Restart and new flight restore this start.
    pub fn start_outage(&mut self) {
        self.stage = Stage::Outage;
        self.legs.checkpoint = None;
        self.set_attitude_failure(true);
        self.sync_reference();
        let ship = self.vessel.state();
        let toward = |aim: Aim| aim.direction(ship, Body::Earth);
        if let (Some(out), Some(forward), Some(normal)) =
            (toward(Aim::RadialOut), toward(Aim::Prograde), toward(Aim::Normal))
        {
            let nose = out * OUTAGE_TILT.cos() + normal * OUTAGE_TILT.sin();
            self.vessel.set_attitude(Quat::look_along(nose, nose.cross(forward)));
        }
    }

    /// How far the story is.
    pub fn stage(&self) -> Stage {
        self.stage
    }

    /// Whether the ship runs on the player's programs: during the system outage and after it.
    pub fn story(&self) -> bool {
        self.stage == Stage::Open || self.learning()
    }

    /// The most the autopilot may accelerate, in g; `None`: nothing limits it. In the free game
    /// that of the emergency autopilot, or of the bought one.
    pub fn autopilot_limit(&self) -> Option<f64> {
        let bought = self.trade.owns(Program::Autopilot);
        (self.stage == Stage::Open).then_some(if bought { trade::BOUGHT_G } else { EMERGENCY_G })
    }

    /// `g` within the [`Voyage::autopilot_limit`].
    pub(crate) fn capped(&self, g: f64) -> f64 {
        self.autopilot_limit().map_or(g, |most| g.min(most))
    }

    /// Chooses a thrust `steps` of the [`thrust_steps`] above or below for the autopilot: the
    /// keys Shift+V and Shift+C. At the limit of the autopilot a hint says why it stops.
    pub fn step_thrust(&mut self, steps: i32) {
        let wanted = step_g(self.pending.g, steps, self.ship_id());
        self.pending.g = self.capped(wanted);
        if steps > 0 && self.autopilot_limit().is_some_and(|most| wanted > most) {
            let bought = self.trade.owns(Program::Autopilot);
            self.show_hint(if bought { BOUGHT_HINT } else { LIMIT_HINT });
        }
    }

    /// No attitude control and no emergency autopilot: the autopilot is not there.
    pub(crate) fn autopilot_down(&self) -> bool {
        self.stage != Stage::Open && self.attitude_failed()
    }

    /// Goes over from the system outage to the free game without a break: position, time,
    /// propellant and attitude stay. The engine goes off, since the full thrust of the ship
    /// comes back with this, and the plan of before counts no more. The programs go on flying the
    /// ship, so the built-in attitude control stays down. A state to return to after a crash is
    /// kept. Nothing outside of [`Stage::Outage`] or after a crash.
    pub fn open_up(&mut self) {
        if self.stage != Stage::Outage || self.crash.is_some() {
            return;
        }
        self.stage = Stage::Open;
        self.story.tell(Message::Harbor);
        self.end_burn();
        (self.lever, self.lever_dir) = (None, 0.0);
        self.input.throttle = 0.0;
        self.vessel.set_input(self.input);
        self.pending.g = self.capped(self.pending.g);
        self.left_plan = true;
        self.prediction_age = None;
        self.fit_thrust(self.mode());
        self.sync_reference();
        self.legs.checkpoint =
            self.to_json().map(|save| Checkpoint { dock: false, since: None, save });
    }

    /// Locks and unlocks the keys; attitude hold starts switched off. Stays across restart and new
    /// flight.
    pub fn set_systems(&mut self, systems: Option<Systems>) {
        if self.systems.is_none() && systems.is_some() {
            self.input.hold = false;
            self.vessel.set_input(self.input);
        }
        // The ship battery takes over from the emergency battery.
        let arrays = |s: Option<Systems>| s.is_some_and(|s| s.arrays);
        if arrays(systems)
            && !arrays(self.systems)
            && self.power.energy >= design(self.ship_id()).battery.capacity
        {
            self.power.energy = START_ENERGY;
        }
        self.systems = systems;
        self.sync_reference();
    }

    /// The locked and free keys; `None` in the normal game.
    pub fn systems(&self) -> Option<Systems> {
        self.systems
    }

    /// The programs behind the keys.
    pub fn set_helm(&mut self, helm: Option<Arc<dyn Helm>>) {
        self.vessel.set_helm(helm);
    }

    /// The program behind the engine, and whether the next ignition gets the far target
    /// ([`burn::LONG`]).
    pub fn set_engine_program(&mut self, program: Option<Arc<dyn burn::Program>>, long: bool) {
        (self.program, self.long_burn) = (program, long);
    }

    /// Temperature and run, for the display.
    pub fn engine(&self) -> &Engine {
        &self.engine
    }

    /// The runs ended since the last call.
    pub fn take_burns(&mut self) -> Vec<Burn> {
        self.engine.take_finished()
    }

    /// Ignites the engine program or aborts it. Without a system outage nothing happens.
    pub fn ignite(&mut self) {
        self.interrupt_by_steering();
        let Some(systems) = self.systems else { return };
        if self.crash.is_some() || self.held() {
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
        if self.vessel.docking().is_some() {
            return self.show_hint(LOCKED_HINT);
        }
        if self.fine() {
            return self.show_hint(FINE_LOCKED_HINT);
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

    /// The comma key, with or without Shift. In the free game it switches the reference of the
    /// speed and Shift+comma runs the engine program; during the system outage both run the
    /// program.
    pub fn comma(&mut self, shift: bool) {
        match self.stage {
            Stage::Open if shift => self.ignite(),
            Stage::Open => self.toggle_reference(),
            // One of the two does nothing.
            Stage::Free | Stage::Outage => {
                self.ignite();
                self.toggle_reference();
            }
        }
    }

    /// A running program has been aborted.
    pub(crate) fn end_burn(&mut self) {
        self.engine.stop(End::Abort);
    }

    /// Changes with every restart and new flight.
    pub fn journey(&self) -> u64 {
        self.journey
    }

    /// The flight shown, with its plan and track.
    pub fn flight(&self) -> &Flight {
        &self.flight
    }
    /// The orbit of a station. It is tied to the flight the journey began with: replanning and
    /// saves change nothing about it.
    pub fn station(&self, site: Site) -> Station {
        station_of(&self.origin, site)
    }

    /// The station whose ports the ship flies to, while docking.
    pub fn dock_site(&self) -> Option<Site> {
        let docking = self.vessel.docking().filter(|_| self.crash.is_none())?;
        Some(Site::of(&docking.station))
    }

    /// The chosen port (index into [`Site::ports`] of [`Voyage::dock_site`]) and the ship relative to it, while docking.
    pub fn docking(&self) -> Option<(usize, Relative)> {
        let docking = self.vessel.docking().filter(|_| self.crash.is_none())?;
        let (ship, attitude) = self.render_state();
        let relative = docking.relative(ship, attitude, self.vessel.rates());
        Some((port_index(docking), relative))
    }

    /// Like [`Voyage::docking`], but only on the way in: `None` once docked. This is when
    /// everything the pilot sees refers to the chosen dock.
    pub fn approach(&self) -> Option<(usize, Relative)> {
        self.docking().filter(|_| !self.docked())
    }

    /// Heliocentric position of the chosen port in the displayed instant, while docking.
    pub fn dock_position(&self) -> Option<Vec3> {
        let docking = self.vessel.docking().filter(|_| self.crash.is_none())?;
        let t = self.render_state().0.t;
        let station = docking.station;
        Some(station.state(t).pos + station.attitude(t).rotate(docking.port.position))
    }

    /// Whether the ship is lining itself up with the port.
    pub fn dock_aligned(&self) -> bool {
        self.vessel.docking().is_some_and(|d| d.align)
    }

    /// Whether the clamps of a port hold the ship.
    pub fn docked(&self) -> bool {
        self.crash.is_none() && self.vessel.docked().is_some()
    }

    /// Starts or stops the service with this index in [`docking::Service::ALL`]; nothing unless
    /// docked and pulled in.
    pub fn serve(&mut self, index: usize) {
        if !self.vessel.secured() || self.crash.is_some() {
            return;
        }
        if let Some(&service) = docking::Service::ALL.get(index) {
            self.toggle_service(service);
        } else if index == docking::Service::ALL.len() {
            // The key after the services (8) is the trade.
            self.ask_trade();
        }
    }

    /// The key G: switches docking mode on, from every mode near enough to a station, or off
    /// again; then the ship stays in manual control. Docked it undocks instead, and the mode stays
    /// on. Away from every station it switches fine control on or off; near one it leads from fine
    /// control straight to docking. Nothing but a hint in the prologue.
    pub fn toggle_docking(&mut self) {
        if self.crash.is_some() {
            return;
        }
        self.interrupt_by_steering();
        // A departure ends where it is; docking mode stays on.
        let leaving = self.legs.pending.is_some() && self.vessel.docking().is_some();
        if leaving {
            return self.drop_leg();
        }
        if self.docked() {
            return self.undock();
        }
        if self.vessel.docking().is_some() {
            self.vessel.set_docking(None);
            return self.hold_port();
        }
        if self.learning() {
            return self.show_hint(OUTAGE_HINT);
        }
        let (ship, attitude) = self.render_state();
        // The nearest station, if one is near enough.
        let near = Site::ALL
            .map(|site| {
                let station = self.station(site);
                (docking::distance(self.ship_id(), &station, ship, attitude), site, station)
            })
            .into_iter()
            .filter(|n| n.0 <= docking::RANGE)
            .min_by(|a, b| a.0.total_cmp(&b.0));
        let Some((_, site, station)) = near else {
            return if self.fine() { self.end_fine() } else { self.start_fine() };
        };
        // The engine program stops with the main engine.
        self.end_burn();
        let id = self.ship_id();
        let nearest = docking::nearest(id, site, &station, ship, attitude);
        let free = self.free_port(site, nearest, 1);
        let port = site.ports()[free];
        self.enter_manual();
        while self.clock.warp() > docking::WARP {
            self.clock.slower();
        }
        self.stop_exercise();
        self.stop_drill();
        self.vessel.set_docking(Some(Docking { station, port, align: false, ship: id }));
        self.fit_thrust(self.mode());
        self.hold_port();
        if free != nearest {
            self.show_hint(crate::traffic::TAKEN_HINT);
        }
    }

    /// Whether fine control is on: flying with the thrusters alone, away from a dock
    /// ([`sim::Vessel::set_fine`]).
    pub fn fine(&self) -> bool {
        self.crash.is_none() && self.vessel.fine()
    }

    /// Docking mode or fine control: the thruster keys act as seen out of the hatch, the main
    /// engine is locked, and arrows and the camera hang on the ship.
    pub fn hatch_controls(&self) -> bool {
        self.crash.is_none() && (self.vessel.docking().is_some() || self.vessel.fine())
    }

    /// Whether the view out of the hatch is to be had: on the way into a dock and in fine control.
    pub fn hatch_view(&self) -> bool {
        self.approach().is_some() || self.fine()
    }

    /// The free point of fine control in the displayed instant, while the ship holds to it and not
    /// to a field or station.
    pub fn hold_point(&self) -> Option<State> {
        self.vessel.fine_reference().filter(|r| r.is_none() && self.crash.is_none())?;
        self.vessel.render_point(self.clock.ticks())
    }

    fn start_fine(&mut self) {
        self.stop_program();
        self.end_burn();
        self.enter_manual();
        while self.clock.warp() > docking::WARP {
            self.clock.slower();
        }
        self.sync_reference();
        self.vessel.set_fine(true);
        self.show_hint(FINE_HINT);
        self.fine_far = false;
        self.note_fine();
    }

    /// Ends fine control; the ship stays in manual control. Nothing if it is off.
    pub(crate) fn end_fine(&mut self) {
        if !self.vessel.fine() {
            return;
        }
        self.vessel.set_fine(false);
        self.input.full = false;
        self.vessel.set_input(self.input);
    }

    /// Says once that fine control has turned from a field or station to its free point.
    fn note_fine(&mut self) {
        let far = self.vessel.fine_too_fast();
        if far && !self.fine_far {
            self.show_hint(FINE_FAST_HINT);
        }
        self.fine_far = far;
    }

    fn undock(&mut self) {
        // Still being pulled in.
        if !self.vessel.secured() {
            return;
        }
        while self.clock.warp() > docking::WARP {
            self.clock.slower();
        }
        self.vessel.undock();
        // The plan knows nothing of this place.
        self.left_plan = true;
        self.prediction_age = None;
    }

    /// While docked nothing flies: says so and returns `true`.
    fn held(&mut self) -> bool {
        let held = self.docked();
        if held {
            self.show_hint(DOCKED_HINT);
        }
        held
    }

    /// Reports a new contact with a port. A catch also lets go of the keys, so that none of them
    /// still counts after undocking.
    pub(crate) fn note_touch(&mut self) {
        let touch = self.vessel.touch();
        if touch == self.seen_touch {
            return;
        }
        self.seen_touch = touch;
        match touch.map(|t| t.1) {
            Some(Touch::Docked) => {
                if let Some(docking) = self.vessel.docking() {
                    self.note_docked(Site::of(&docking.station));
                }
                self.legs.flown = true;
                self.input.rotate = Vec3::ZERO;
                self.input.translate = Vec3::ZERO;
                self.input.full = false;
                self.vessel.set_input(self.input);
                self.show_hint(CAUGHT_HINT);
            }
            Some(Touch::Bump(fault)) => self.show_hint(match fault {
                Fault::Fast => FAST_HINT,
                Fault::Aside => ASIDE_HINT,
                Fault::Drift => DRIFT_HINT,
                Fault::Tilted => TILTED_HINT,
            }),
            // The crash has its own report.
            Some(Touch::Crash) | None => {}
        }
    }

    /// Chooses the next port, or the one before; nothing outside of docking mode or while docked.
    pub fn next_dock(&mut self, back: bool) {
        let Some(docking) = self.vessel.docking() else { return };
        let count = Site::of(&docking.station).ports().len();
        let step = if back { count - 1 } else { 1 };
        let next = (port_index(docking) + step) % count;
        let free = self.free_port(Site::of(&docking.station), next, step);
        self.choose_dock(free);
        if free != next {
            self.show_hint(crate::traffic::TAKEN_HINT);
        }
    }

    /// Chooses the port with this index in [`Site::ports`] of the station; nothing outside of
    /// docking mode, while docked or for an index without a port.
    pub fn choose_dock(&mut self, index: usize) {
        let free = self.crash.is_none() && self.vessel.docked().is_none() && !self.departing();
        let Some(docking) = self.vessel.docking().filter(|_| free) else {
            return;
        };
        let site = Site::of(&docking.station);
        if index >= site.ports().len() {
            return;
        }
        // A port with a ship on it is not to be had: the next free one is taken.
        let free = self.free_port(site, index, 1);
        self.vessel.set_docking(Some(Docking { port: site.ports()[free], ..docking }));
        self.hold_port();
        if free != index {
            self.show_hint(crate::traffic::TAKEN_HINT);
        }
    }

    /// Solar arrays and battery.
    pub fn power(&self) -> &Power {
        &self.power
    }

    /// What arrays and battery meet at `state`.
    pub(crate) fn power_env(&self, state: State, attitude: Quat) -> power::Env {
        let pretend = self.exercise.as_ref().map(|e| e.pretend(self.vessel.ticks()));
        let (shade, pretended) = pretend.unwrap_or_default();
        // The bought arrays follow the Sun by themselves; an exercise is the player's own.
        let bought = self.bought(Program::Arrays) && self.exercise.is_none();
        power::Env {
            programmed: self.story() && !bought,
            pretended,
            attitude,
            pos: state.pos,
            covered: solar::covered(state.pos, self.vessel.bodies()).max(shade),
            main: self.vessel.main_engine(),
            docking: self.vessel.docking().is_some(),
            docked: self.vessel.docked().is_some(),
            alarm: self.defence.running(),
        }
    }

    /// How far the arrays are out (0 to 1) and their turns in radians, at the shown instant.
    /// Stowed in the learning mode until its chapter about them.
    pub fn arrays_shown(&self) -> (f64, Vec<f64>) {
        if !self.arrays_running() {
            return (0.0, vec![0.0; self.ship_id().spec().arrays.len()]);
        }
        let (state, attitude) = self.render_state();
        let clock = self.clock.snapshot();
        let ahead = clock.ticks.saturating_sub(self.power.ticks) as f64 + clock.remainder;
        // Nothing moves on after an impact.
        let ahead = if self.crash.is_some() { 0.0 } else { ahead };
        self.power.shown(ahead, &self.power_env(state, attitude))
    }

    /// Why the arrays are folded whatever the player chose, if something forces them.
    pub fn arrays_forced(&self) -> Option<power::Forced> {
        let (state, attitude) = self.render_state();
        self.power.forced(&self.power_env(state, attitude))
    }

    /// The key T: the player wants the arrays open, or folded.
    pub fn toggle_arrays(&mut self) {
        if self.crash.is_some() {
            return;
        }
        if self.story() && !self.bought(Program::Arrays) {
            // From the chapter about them on the key belongs to the exercise.
            if !self.arrays_running() {
                self.show_hint(ARRAYS_HINT);
            }
            return;
        }
        self.power.open = !self.power.open;
        self.power.notice = power::NOTICE;
    }

    /// Takes the arrays and the battery over the control step the ship has just made.
    pub(crate) fn tend_power(&mut self) {
        let ticks = self.vessel.ticks();
        if !self.arrays_running() {
            self.power.ticks = ticks;
        } else if ticks > self.power.ticks {
            let env = self.power_env(self.vessel.state(), self.vessel.attitude());
            let before = self.power.forced(&env);
            self.power.step(ticks, &env, self.array_program.as_deref());
            if self.power.forced(&env) != before {
                self.power.notice = power::NOTICE;
            }
            self.watch_exercise();
        }
    }

    /// The ship.
    pub fn vessel(&self) -> &Vessel {
        &self.vessel
    }
    /// The simulation clock.
    pub fn clock(&self) -> &SimClock {
        &self.clock
    }
    /// Who flies the ship: autopilot, coasting, by hand or orbit.
    pub fn mode(&self) -> Mode {
        self.vessel.mode()
    }
    /// Throttle, 0 to 1.
    pub fn throttle(&self) -> f64 {
        self.input.throttle
    }
    /// Whether attitude hold is switched on.
    pub fn hold(&self) -> bool {
        self.input.hold
    }
    /// The last planning error or refused leg in the current language.
    pub fn error(&self) -> Option<String> {
        let refused = self.legs.refusal.map(crate::leg::Refusal::text);
        refused.or_else(|| self.error.map(PlanFailure::text))
    }
    /// The hint to show at the moment, if any.
    pub fn hint(&self) -> Option<Text> {
        let own = (self.hint > 0.0).then_some(self.hint_text);
        own.or_else(|| self.captain_notice().map(crate::captain::Notice::text))
            .or_else(|| self.program_notice().map(docking::program::Notice::text))
            .or_else(|| self.own_notice().map(crate::autopilot::Notice::text))
    }
    /// The impact that destroyed the ship, if it has happened.
    pub fn crash(&self) -> Option<Crash> {
        self.crash
    }
    /// The aiming aid that is switched on.
    pub fn assist(&self) -> Option<Assist> {
        self.vessel.assist().filter(|_| self.crash.is_none())
    }
    /// Reference body for speed and marks: the one remembered by the aiming aid, otherwise the one
    /// in whose sphere of influence the ship is.
    pub fn reference(&self) -> Body {
        let ship = self.render_state().0;
        let kept = self.assist().filter(|a| !a.aim.is_target()).map(|a| a.body);
        kept.unwrap_or_else(|| self.course_body(ship))
    }
    /// The station that stands for the destination: the one at the flight's destination within
    /// [`station::MARK_RANGE`]. Target readout, target marks and target aids mean it then. None
    /// in the learning mode.
    pub fn target_station(&self) -> Option<Site> {
        let site = self.flight.config.destination.site()?;
        self.station_within(site, station::MARK_RANGE)
    }

    /// The station whose speed the display shows, see [`Voyage::speed_reference`].
    pub fn speed_station(&self) -> Option<Site> {
        match self.speed_reference() {
            Reference::Station(site) => Some(site),
            Reference::Orbit | Reference::Field(_) => None,
        }
    }

    /// `site` if the hatch is at most `range` m from its centre, in free flight.
    fn station_within(&self, site: Site, range: f64) -> Option<Site> {
        if self.learning() || self.crash.is_some() {
            return None;
        }
        let (ship, attitude) = self.render_state();
        let away = docking::distance(self.ship_id(), &self.station(site), ship, attitude);
        (away <= range).then_some(site)
    }

    /// The marks of the course lens in drawing order.
    pub fn marks(&self) -> [lens::Marker; 8] {
        let (ship, attitude) = self.render_state();
        let target = self.flight.config.destination.body();
        // An aid that is on keeps what it was switched on for.
        let kept = self.assist().filter(|a| a.aim.is_target());
        let station = match kept {
            Some(a) => a.station,
            None => self.target_station().map(|s| self.station(s)),
        };
        // In a field the target is the field's, whatever the aid was switched on for.
        let beacon = self
            .field_spots()
            .map(|s| Beside::Spot(s.local.target))
            .or_else(|| station.map(Beside::Station));
        let aim = self.assist().map(|a| a.aim);
        let beside = self.beside(ship, attitude);
        lens::marks(ship, attitude, self.reference(), beside, target, aim, beacon)
    }
    /// Body and time left in s if the ship, flown as it is now, hits something.
    pub fn collision(&self) -> Option<(Body, f64)> {
        let hit = self.expected_hit()?;
        Some((hit.obstacle.body()?, (hit.t - self.clock.time()).max(0.0)))
    }
    /// The orbit autopilot will not prevent the impact.
    pub fn orbit_doomed(&self) -> bool {
        self.mode() == Mode::Orbit && self.expected_hit().is_some()
    }
    /// A new flight is being planned; the current one goes on.
    pub fn is_planning(&self) -> bool {
        self.new_flight.is_planning()
    }
    /// Replanning of the running flight or planning of a leg; time stands still.
    pub fn is_replanning(&self) -> bool {
        self.replanning.is_planning() || self.planning_leg()
    }
    /// Whether the clock has reached the end of the orbital data (2050).
    pub fn at_end_of_data(&self) -> bool {
        self.crash.is_none() && self.clock.at_limit()
    }

    /// State and attitude for display.
    pub fn render_state(&self) -> (State, Quat) {
        self.vessel.render_state(self.clock.ticks())
    }

    /// Direction of the nose in the world.
    pub fn nose(&self) -> Vec3 {
        self.render_state().1.rotate(NOSE)
    }

    /// Strength of the main engine, 0 to 1; 0 means off.
    pub fn exhaust(&self) -> f64 {
        self.activity.main
    }

    /// Acceleration by the main engine in g.
    pub fn thrust_g(&self) -> f64 {
        self.activity.main * self.vessel.max_accel() / G0
    }

    /// How strong the jet of the engine looks, 0 to 1: by the root of the share of what the ship
    /// can do, so that a gentle flight still shows one.
    pub fn jet(&self) -> f64 {
        (self.thrust_g() / self.ship_id().spec().thrust_g.1).clamp(0.0, 1.0).sqrt()
    }

    /// Engines and rotation in the next control step, as of the last frame.
    pub fn activity(&self) -> Activity {
        self.activity
    }

    /// Unsmoothed strength of each nozzle of the ship ([`crate::fleet::Design::thrusters`]). Without propellant all stay
    /// dark, even if the ship is still turning. The fine thrust of docking mode is drawn stronger
    /// than it is ([`FINE_SHOWN`]), otherwise it could hardly be seen.
    pub fn thruster_levels(&self) -> Vec<f64> {
        let ship = self.ship_id();
        if self.vessel.ship().propellant <= 0.0 {
            return vec![0.0; design(ship).thrusters.len()];
        }
        let gain = if self.hatch_controls() { FINE_SHOWN } else { 1.0 };
        thrusters::levels(ship, self.activity.rcs * gain, self.activity.turn, self.vessel.limits())
    }

    /// Rate of turn of the heading on the map in rad/s, counter-clockwise positive.
    pub fn heading_rate(&self) -> f64 {
        let attitude = self.vessel.attitude();
        let nose = attitude.rotate(NOSE);
        let turn = attitude.rotate(self.vessel.rates()).cross(nose);
        let flat = nose.x * nose.x + nose.y * nose.y;
        if flat < 1e-6 { 0.0 } else { (nose.x * turn.y - nose.y * turn.x) / flat }
    }

    /// Δv the plan still needs. 0 after arrival.
    pub fn delta_v_needed(&self) -> f64 {
        let plan = &self.flight.plan;
        (plan.delta_v() - plan.delta_v_used(self.vessel.state().t)).max(0.0)
    }

    /// The attitude program that aligns the ship after an outage.
    pub fn set_pilot(&mut self, pilot: Option<Arc<dyn Pilot>>) {
        self.vessel.set_pilot(pilot);
    }

    /// The built-in attitude control fails, the ship drifts without engine. Stays across restart
    /// and new flight.
    pub fn set_attitude_failure(&mut self, failed: bool) {
        self.vessel.set_attitude_failure(failed);
        self.readings.clear();
        if failed {
            // A failure does not ask: the clamps open.
            self.vessel.set_docking(None);
            self.coast();
        }
    }

    /// Whether the built-in attitude control is down.
    pub fn attitude_failed(&self) -> bool {
        self.vessel.attitude_failed()
    }

    /// Angle to the target in degrees and rate of turn in °/s while the pilot is being asked.
    pub fn steering(&self) -> Option<(f64, f64)> {
        self.vessel.steering().filter(|_| self.crash.is_none())
    }

    /// The readings since the last call, one per control step.
    pub fn take_readings(&mut self) -> Vec<Reading> {
        std::mem::take(&mut self.readings)
    }

    /// One frame: collect planning, preview and time warp, set the clock, move the ship.
    pub fn advance(&mut self, real_dt: f64) {
        let dt = if real_dt.is_finite() { real_dt.clamp(0.0, MAX_FRAME) } else { 0.0 };
        self.hint = (self.hint - dt).max(0.0);
        self.power.notice = (self.power.notice - dt).max(0.0);
        self.autodock.tick(dt);
        self.captain.tick(dt);
        self.own_pilot.tick(dt);
        self.poll();
        self.tend_legs(dt);
        self.tend_program();
        self.sync_reference();
        if let Some(crash) = &mut self.crash {
            crash.since += dt;
            return;
        }
        // Before the clock: even a large jump brakes before the impact.
        self.update_prediction(dt);
        self.update_probe();
        self.restore_warp();
        self.restore_own_warp();
        self.brake_warp();
        // While planning or while a saved program is still being built the clock stands.
        if !self.is_replanning()
            && !self.autodock.waiting()
            && !self.captain.waiting()
            && !self.own_waiting()
        {
            self.clock.advance(dt);
            let arrived = self.vessel.arrived();
            self.fly_defended();
            self.settle();
            // Prices of the dock as soon as the ship is pulled in.
            if self.vessel.secured() {
                self.look_at_prices();
            }
            self.legs.flown |= !arrived && self.vessel.arrived();
            self.finish_departure();
            self.note_touch();
            self.hold_port();
            self.tend_greeting(dt);
            self.check_crash(dt);
            self.keep_checkpoint();
        }
        self.activity = self.vessel.activity();
    }

    /// Flies the ship to the tick `target`.
    pub(crate) fn fly_to(&mut self, target: u64) {
        // Stop at fixed intervals so that the trail does not depend on the frames. The ship itself
        // does not depend on them anyway.
        while self.next_trail <= target {
            self.advance_vessel(self.next_trail);
            if self.vessel.impact().is_some() || self.vessel.departed() {
                break;
            }
            self.trail.push(self.vessel.state().pos);
            self.next_trail += TRAIL_TICKS;
        }
        self.advance_vessel(target);
    }

    /// With attitude control down, step by step with one reading each; the splitting changes
    /// nothing about the flight.
    fn advance_vessel(&mut self, ticks: u64) {
        self.fly_program(ticks);
        self.fly_own(ticks);
        while self.vessel.attitude_failed()
            && self.vessel.impact().is_none()
            && !self.vessel.departed()
            && self.vessel.ticks() + self.vessel.step_ticks() <= ticks
        {
            let step = self.vessel.step_ticks();
            if self.engine.burning().is_some() {
                self.input.throttle = self.engine.ask(self.program.as_deref());
                self.vessel.set_input(self.input);
            }
            let fuel = self.vessel.ship().propellant > 0.0;
            self.drive_exercise();
            self.vessel.advance_to(self.vessel.ticks() + step);
            self.tend_power();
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
        // Retrograde can bring the ship to rest; step by step, so that the lever goes back at
        // that control step whatever the frames are.
        while self.vessel.assist().is_some_and(|a| a.aim == Aim::Retrograde)
            && self.mode() == Mode::Manual
            && self.vessel.impact().is_none()
            && !self.vessel.departed()
            && self.vessel.ticks() + self.vessel.step_ticks() <= ticks
        {
            self.vessel.advance_to(self.vessel.ticks() + self.vessel.step_ticks());
            self.tend_power();
            self.note_rest();
        }
        // Step by step for the arrays and the battery, again without changing the flight.
        while self.arrays_running()
            && self.vessel.impact().is_none()
            && !self.vessel.departed()
            && self.vessel.ticks() + self.vessel.step_ticks() <= ticks
        {
            self.drive_exercise();
            self.vessel.advance_to(self.vessel.ticks() + self.vessel.step_ticks());
            self.tend_power();
        }
        self.drive_exercise();
        self.vessel.advance_to(ticks);
        self.tend_power();
        self.note_rest();
        self.note_fine();
    }

    /// Newly at rest beside a station: the throttle lever goes to 0 and a message says so.
    fn note_rest(&mut self) {
        let rest = self.vessel.at_rest();
        if let Some(beside) = rest.filter(|_| !self.rested) {
            (self.lever, self.lever_dir) = (None, 0.0);
            self.input.throttle = 0.0;
            self.vessel.set_input(self.input);
            let hint = match beside {
                Beside::Station(station) => Some(match Site::of(&station) {
                    Site::Harbor1 => REST_HARBOR_HINT,
                    Site::Depot2 => REST_DEPOT_HINT,
                    Site::CeresPort => REST_CERES_HINT,
                    Site::VestaPost => REST_VESTA_HINT,
                }),
                Beside::Spot(_) => self.field_spots().map(|s| s.speed.rest_hint()),
            };
            if let Some(hint) = hint {
                self.show_hint(hint);
            }
        }
        // In a field the beam tugs at the ship: that is no new arrival.
        let tugged = self.vessel.local().is_some() && self.vessel.stopping();
        self.rested = rest.is_some() || (self.rested && tugged);
    }

    /// Sets clock and ship to the tick of the contact.
    pub(crate) fn check_crash(&mut self, dt: f64) {
        let Some(hit) = self.vessel.impact() else { return };
        let epoch = self.clock.time() - self.clock.elapsed();
        let contact = ((hit.t - epoch) * f64::from(TICKS_PER_SECOND)).ceil() as u64;
        let over = self.clock.ticks().saturating_sub(contact) as f64;
        let since = over / f64::from(TICKS_PER_SECOND * self.clock.warp());
        self.clock.stop_at(contact);
        self.vessel.advance_to(contact);
        let crash = Crash {
            obstacle: hit.obstacle,
            velocity: hit.velocity,
            normal: hit.normal,
            since: since.min(dt),
        };
        self.wreck(crash, contact);
    }

    /// The ship is destroyed at tick `tick`: everything stops there.
    pub(crate) fn wreck(&mut self, crash: Crash, tick: u64) {
        self.clock.stop_at(tick);
        self.cancel_planning();
        self.probe = None;
        self.end_burn();
        self.leave_field();
        self.captain = self.captain.carried();
        self.own_pilot = self.own_pilot.carried();
        self.crash = Some(crash);
    }

    /// With the autopilot on the plan, the path of the plan counts, not the coasting one.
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
            // Coasting before the plan begins, the plan afterwards.
            Mode::Autopilot if now < self.flight.plan.start.t => {
                self.coast_hit.filter(|h| h.t < self.flight.plan.start.t).or(planned)
            }
            // With engines the program may well steer clear: only a coast it has ordered is
            // certain, and only until it is asked again.
            Mode::Program => {
                let next = self.own_status().filter(|_| self.activity.main == 0.0);
                self.coast_hit.filter(|h| next.is_some_and(|(.., next)| h.t <= now + next))
            }
            _ => self.coast_hit,
        }
    }

    /// Highest time warp step that leaves [`REACTION_TIME`] until the impact, otherwise 1x.
    /// Before the autopilot arrives, and by hand before the previewed burn begins or ends, a step falls as soon as less than [`ARRIVAL_TIME`] would be
    /// left at the next lower one; once there the player may speed up again.
    fn brake_warp(&mut self) {
        self.hold_for_swarm();
        let impact = self.collision().map(|(_, left)| (left, REACTION_TIME));
        // A step is a tenth of the next, hence the tenth.
        let planned = [self.arrival_in(), self.burn_in()];
        let planned = planned.into_iter().flatten().map(|left| (left, ARRIVAL_TIME / 10.0));
        for (left, spare) in impact.into_iter().chain(planned) {
            while self.clock.warp() > 1 && left / f64::from(self.clock.warp()) < spare {
                self.clock.slower();
            }
        }
    }

    /// Time until the end of the plan the autopilot flies, in s.
    fn arrival_in(&self) -> Option<f64> {
        let flying = self.mode() == Mode::Autopilot
            && self.crash.is_none()
            && !self.is_replanning()
            && self.vessel.ship().propellant > 0.0;
        let end = self.vessel.plan().filter(|_| flying)?.phases()[2].0;
        Some(end - self.clock.time()).filter(|&left| left > 0.0)
    }

    /// Time in s until the pilot has to act on the flight preview: turn the ship before the burn,
    /// or cut the engine at its end.
    fn burn_in(&self) -> Option<f64> {
        let preview = self.preview()?;
        let burn = preview.plan.as_ref().ok()?.burns.first()?;
        let act = if preview.burning { burn.end - CUT_LEAD } else { burn.start - TURN_LEAD };
        Some(act - self.clock.time()).filter(|&left| left > 0.0)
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

    pub(crate) fn poll(&mut self) {
        match self.new_flight.poll() {
            Some(Ok(flight)) => match self.beyond_tank(&flight) {
                Some(refusal) => self.legs.refusal = Some(refusal),
                None => self.begin(flight),
            },
            Some(Err(error)) => {
                self.legs.refusal = None;
                self.error = Some(error);
            }
            None => {}
        }
        match self.replanning.poll() {
            Some(Ok(flight)) => self.engage(flight),
            // The ship stays without engine, the clock keeps running.
            Some(Err(error)) => self.error = Some(PlanFailure { replanning: true, ..error }),
            None => {}
        }
        self.poll_leg();
    }

    /// Why the ship cannot fly `flight` with a full tank, if it cannot. The highest thrust step
    /// named follows from the plan: the propellant of a flip and burn grows as the root of the
    /// thrust.
    fn beyond_tank(&self, flight: &Flight) -> Option<Refusal> {
        let ship = Ship::new(self.ship_id());
        let needed = flight.plan.delta_v() * leg::RESERVE;
        if self.learning() || needed <= ship.delta_v() {
            return None;
        }
        // A little below, as the plan at another thrust meets the planet elsewhere.
        let most = 0.97 * flight.config.g * (ship.delta_v() / needed).powi(2);
        let step = thrust_steps(ship.id).rev().find(|&s| s <= most);
        Some(step.map_or(Refusal::Range(ship.id), |step| Refusal::Fuel(Some(step))))
    }

    /// A new journey with `ship`: the flight of `config` with its thrust, or with the highest
    /// step below it that the ship has and that leaves a quarter of the propellant over
    /// (`JOURNEY_RESERVE`), so that the player can still change their mind on the way. If no
    /// step does, the highest one that a full tank flies at all.
    ///
    /// # Errors
    ///
    /// If there is no plan, or the destination is beyond the ship at every thrust.
    pub fn new_journey(ship: ShipId, mut config: FlightConfig) -> Result<Self, Refusal> {
        config.g = step_g(config.g, 0, ship);
        let full = Ship::new(ship).delta_v();
        let mut tight = None;
        loop {
            let flight = Flight::new(config).map_err(|_| Refusal::NoWay)?;
            let needed = flight.plan.delta_v();
            if needed * JOURNEY_RESERVE <= full {
                return Ok(Self::setting_out(flight, ship));
            }
            if needed * leg::RESERVE <= full {
                tight = tight.or(Some(flight));
            }
            let lower = step_g(config.g, -1, ship);
            if lower >= config.g {
                return tight.map(|f| Self::setting_out(f, ship)).ok_or(Refusal::Range(ship));
            }
            config.g = lower;
        }
    }

    /// The voyage of `new_journey` on `flight`.
    fn setting_out(flight: Flight, ship: ShipId) -> Self {
        let config = flight.config;
        let mut voyage = Self::with_ship(flight, ship);
        voyage.pending = config;
        voyage
    }

    /// Puts the ship on the plan of `flight`.
    pub(crate) fn engage(&mut self, flight: Flight) {
        self.drop_own(None);
        engage(&mut self.vessel, &flight, &self.origin);
        self.plan_path = plan_path(&flight);
        self.plan_hit = hit_on(&flight);
        self.flight = flight;
        self.disturbed = false;
        self.left_plan = false;
        self.prediction_age = None;
        self.probe = None;
        // The port is let go at this tick, not at that of the next frame.
        self.hold_port();
    }

    /// Replaces the journey by a fresh one with `flight`; the choice of the next stays. In the
    /// free game the propellant that fills the tank for it is written down as debt, so that a
    /// fresh journey is no way round paying.
    fn begin(&mut self, flight: Flight) {
        let pending = self.pending;
        let filled = (self.ship_id().spec().tank - self.vessel.ship().propellant) / 1e3;
        let mut next = self.take_over(flight);
        if next.stage == Stage::Open {
            next.trade.debt += filled.max(0.0).ceil() as u64 * trade::FUEL_PRICE;
        }
        next.pending = pending;
        next.legs.date = pending.date;
        *self = next;
    }

    /// A fresh journey with `flight`; time warp and pause stay.
    fn take_over(&mut self, flight: Flight) -> Self {
        let mut next = Self::with_ship(flight, self.ship_id());
        while next.clock.warp() < self.clock.warp() {
            next.clock.faster();
        }
        if self.clock.is_paused() {
            next.clock.toggle_pause();
        }
        next.systems = self.systems;
        next.stage = self.stage;
        // Money, programs and story stay with the player; the goods are lost with the old ship.
        next.trade = self.trade.clone();
        next.trade.cargo = Default::default();
        next.trade.bills = Default::default();
        next.story = self.story.clone();
        next.own = self.own;
        next.beam = self.beam.clone();
        next.autodock = self.autodock.carried();
        next.captain = self.captain.carried();
        next.own_pilot = self.own_pilot.carried();
        next.mining = self.mining.carried();
        next.array_program = self.array_program.clone();
        next.input.hold = self.input.hold;
        next.set_pilot(self.vessel.pilot());
        next.set_helm(self.vessel.helm());
        next.journey = self.journey + 1;
        next.set_engine_program(self.program.clone(), self.long_burn);
        next.defence.keep_choices(&self.defence);
        next.power.open = self.power.open;
        // The ship battery of the learning mode stays as it is.
        if self.learning() {
            next.power.energy = self.power.energy;
        }
        match self.stage {
            Stage::Outage => next.start_outage(),
            // The programs go on flying the ship; the autopilot flies on as well, unless the
            // plan asks for more than it has.
            Stage::Open => {
                next.vessel.set_attitude_failure(true);
                next.pending.g = next.capped(next.pending.g);
                if next.autopilot_limit().is_some_and(|most| next.flight.config.g > most) {
                    next.coast();
                    next.left_plan = true;
                } else {
                    next.fit_thrust(next.mode());
                }
                next.sync_reference();
            }
            Stage::Free if self.attitude_failed() => next.set_attitude_failure(true),
            Stage::Free => {}
        }
        next
    }

    /// Plans a fresh journey from [`Voyage::pending`], which starts at the Earth with a full tank.
    pub fn plan_new(&mut self) {
        self.error = None;
        self.legs.refusal = None;
        if self.pending.destination.body() == Body::Earth {
            self.legs.refusal = Some(Refusal::FromEarth);
            return;
        }
        let g = self.capped(self.pending.g);
        self.new_flight.request(FlightConfig { g, ..self.pending });
    }

    /// The journey from its start again, with a full tank.
    pub fn restart(&mut self) {
        let new_flight = std::mem::take(&mut self.new_flight);
        let mut next = self.started_over();
        next.new_flight = new_flight;
        *self = next;
    }

    /// What [`Voyage::restart`] makes of this voyage.
    pub(crate) fn started_over(&mut self) -> Self {
        let origin = self.origin.clone();
        let mut next = self.take_over(origin);
        next.pending = self.pending;
        next.legs.date = self.pending.date;
        next
    }

    /// Pauses or resumes; nothing after an impact.
    pub fn toggle_pause(&mut self) {
        if self.crash.is_none() {
            self.clock.toggle_pause();
        }
    }
    /// One time warp step up, limited to [`MANUAL_WARP`] when flying by hand or docked and to
    /// [`docking::WARP`] while docking.
    pub fn faster(&mut self) {
        if self.crash.is_none() && self.clock.warp() < self.warp_limit() {
            self.clock.faster();
            // The preview now has to reach further.
            self.prediction_age = None;
            self.note_warp();
            self.note_own_warp();
        }
    }

    /// The highest time warp that may be chosen now.
    pub(crate) fn warp_limit(&self) -> u32 {
        match self.mode() {
            _ if self.defence.running() => 1,
            _ if self.fine() => self.field_warp().map_or(docking::WARP, |w| w.min(docking::WARP)),
            _ if self.field_warp().is_some() => self.field_warp().unwrap_or(1),
            _ if self.docked() || self.departing() => MANUAL_WARP,
            _ if self.vessel.docking().is_some() => docking::WARP,
            Mode::Manual => MANUAL_WARP,
            Mode::Program => self.own_warp_cap().unwrap_or(u32::MAX),
            _ => u32::MAX,
        }
    }
    /// One time warp step down.
    pub fn slower(&mut self) {
        if self.crash.is_none() {
            self.clock.slower();
            self.note_warp();
            self.note_own_warp();
        }
    }

    /// The key N. Whatever flies the ship by itself (the autopilot, also the one for orbits, the
    /// player's own autopilot or docking program, the trade captain, a departure or a running
    /// replanning) gives way to manual control, and so does coasting. Flying by hand, N lets the
    /// ship coast ([`Voyage::choose_coast`]).
    pub fn toggle_manual(&mut self) {
        // Out of fine control the ship stays in the pilot's hand.
        if self.fine() {
            return self.end_fine();
        }
        if self.mode() == Mode::Manual && !self.flown_by_itself() {
            self.choose_coast();
        } else {
            self.choose_manual();
        }
    }

    /// Whether something else than the pilot decides what the ship does next, in whatever
    /// [`Mode`] it is at the moment.
    pub(crate) fn flown_by_itself(&self) -> bool {
        self.departing()
            || self.is_replanning()
            || self.program_flying()
            || self.captain_flying()
            || matches!(self.mode(), Mode::Autopilot | Mode::Orbit | Mode::Program)
    }

    /// Takes the controls (the switch "manual"); it never lets go of them again. Docking mode
    /// stays, except during a departure, which ends with the ship in the player's hand.
    pub fn choose_manual(&mut self) {
        if self.crash.is_some() || self.held() {
            return;
        }
        if self.mode() == Mode::Manual && !self.flown_by_itself() {
            return;
        }
        if self.manual_down() {
            return self.show_hint(HAND_HINT);
        }
        self.interrupt_by_steering();
        self.stop_program();
        if self.departing() {
            self.drop_leg();
            self.vessel.set_docking(None);
        }
        self.enter_manual();
    }

    /// All engines off (the switch "coasting"). Unlike [`Voyage::coast`] it keeps a docking
    /// approach: coasting would end docking mode, so it only says how to leave that.
    pub fn choose_coast(&mut self) {
        if self.crash.is_some() || self.held() {
            return;
        }
        if self.approach_held() {
            return self.show_hint(COAST_DOCKING_HINT);
        }
        if self.mode() != Mode::Coast || self.flown_by_itself() {
            self.coast();
        }
    }

    /// Whether the ship is in docking mode on the way in, which coasting would throw away.
    pub(crate) fn approach_held(&self) -> bool {
        self.vessel.docking().is_some() && !self.departing()
    }

    /// Whether nothing at all works by hand, as at the start of the prologue.
    pub(crate) fn manual_down(&self) -> bool {
        self.systems.is_some_and(|s| !s.manual())
    }

    /// The key P and the switch "autopilot": [`Voyage::autopilot`], but nothing at all while the
    /// autopilot flies or plans already, a departure included.
    pub fn choose_autopilot(&mut self) {
        if self.mode() == Mode::Autopilot || self.departing() || self.is_replanning() {
            return;
        }
        self.autopilot();
    }

    fn enter_manual(&mut self) {
        self.cancel_planning();
        if self.vessel.state().t < self.flight.plan.start.t {
            self.disturbed = true;
        }
        while self.clock.warp() > MANUAL_WARP {
            self.clock.slower();
        }
        self.input.throttle = 0.0;
        self.input.rotate = Vec3::ZERO;
        self.input.translate = Vec3::ZERO;
        self.input.full = false;
        (self.lever, self.lever_dir) = (None, 0.0);
        self.set_mode(Mode::Manual);
    }

    /// From coasting one key is enough to fly by hand: there is nothing to leave.
    fn take_over_by_hand(&mut self) -> bool {
        if self.mode() == Mode::Coast && !self.is_replanning() {
            self.enter_manual();
        }
        self.mode() == Mode::Manual
    }

    /// Switches an aiming aid on or, with the same direction, off. From coasting this changes to
    /// manual control with throttle 0; autopilot and orbit are never left on the side. While
    /// docking, the target aids line the ship up with the port instead and the others only give a
    /// hint.
    pub fn aim(&mut self, aim: Aim) {
        if self.crash.is_some() || self.docked() || self.departing() {
            return;
        }
        self.interrupt_by_steering();
        if self.vessel.docking().is_some() && aim.is_target() {
            // The pilot takes over from a docking program.
            self.stop_program();
        }
        if let Some(docking) = self.vessel.docking() {
            if !aim.is_target() {
                return self.show_hint(SEVEN_HINT);
            }
            let align = !docking.align;
            return self.vessel.set_docking(Some(Docking { align, ..docking }));
        }
        if self.systems.is_some_and(|s| !s.aim) {
            return self.show_hint(OUTAGE_HINT);
        }
        match self.mode() {
            Mode::Manual => {}
            Mode::Coast if !self.is_replanning() => self.toggle_manual(),
            _ => return self.show_hint(HINT),
        }
        self.sync_reference();
        let ship = self.vessel.state();
        let body = if aim.is_target() {
            self.flight.config.destination.body()
        } else {
            self.course_body(ship)
        };
        let off = self.vessel.assist().is_some_and(|a| a.aim == aim);
        // Near the destination's station the target aids mean the station, as the marks do.
        let station = self.target_station().filter(|_| aim.is_target()).map(|s| self.station(s));
        self.vessel.set_assist((!off).then_some(Assist { aim, body, station }));
    }

    /// All engines off.
    pub fn coast(&mut self) {
        if self.crash.is_some() || self.held() {
            return;
        }
        self.interrupt_by_steering();
        self.cancel_planning();
        self.set_mode(Mode::Coast);
    }

    /// Drops a replanning and a leg that does not fly yet.
    fn cancel_planning(&mut self) {
        self.replanning.cancel();
        self.drop_leg();
    }

    /// Flies on with the plan if it still fits, otherwise replans.
    pub fn autopilot(&mut self) {
        if self.held() {
            return;
        }
        self.interrupt_by_steering();
        if self.crash.is_some() || self.mode() == Mode::Autopilot || self.is_replanning() {
            return;
        }
        if self.autopilot_down() {
            return self.show_hint(self.autopilot_hint());
        }
        self.error = None;
        self.legs.refusal = None;
        self.fit_thrust(Mode::Autopilot);
        let early = self.disturbed && self.vessel.state().t < self.flight.plan.start.t;
        let stale = early || self.left_plan;
        if self.vessel.plan().is_some() && !self.vessel.needs_replan() && !stale {
            self.set_mode(Mode::Autopilot);
            return;
        }
        self.set_mode(Mode::Coast);
        self.start_replan();
    }

    /// Replans from the current motion; time stands still meanwhile.
    pub(crate) fn start_replan(&mut self) {
        let (vessel, mut config) = (self.vessel.clone(), self.flight.config);
        config.g = self.capped(config.g);
        // At a station the autopilot aims beside it, where it will be at the arrival.
        let station = anchor_of(&self.origin, config.destination);
        let Some(station) = station else {
            let target: Target = self.flight.target();
            return self.replanning.spawn(config, move || {
                // After a leg the target is not the one of the configuration.
                replan(&vessel, &target).and_then(|plan| {
                    let flight = Flight::from_plan(config, plan)?.aimed(target);
                    Ok(around::clear(flight, |t| target.state(t)))
                })
            });
        };
        self.replanning.spawn(config, move || {
            replan_moving(&vessel, |t| station.alongside(t, -BESIDE)).and_then(|(plan, goal)| {
                let flight = Flight::from_plan(config, plan)?.aimed(goal);
                Ok(around::clear(flight, |t| station.alongside(t, -BESIDE).state(t)))
            })
        });
    }

    /// Swings into a circular orbit around the body in whose sphere of influence the ship is, and
    /// holds it.
    pub fn orbit(&mut self) {
        if self.held() {
            return;
        }
        self.interrupt_by_steering();
        if self.crash.is_some() || self.mode() == Mode::Orbit {
            return;
        }
        if self.autopilot_down() {
            return self.show_hint(self.autopilot_hint());
        }
        let ship = self.vessel.state();
        let body = reference_body(ship.pos, ship.t);
        if !self.vessel.enter_orbit(body) {
            self.show_hint(SUN_HINT);
            return;
        }
        self.drop_own(Some(crate::autopilot::Notice::TakenOver));
        self.fit_thrust(Mode::Orbit);
        self.cancel_planning();
        self.error = None;
        self.legs.refusal = None;
        self.left_plan = true;
        self.prediction_age = None;
        // Check on a copy beforehand: is the thrust enough?
        let mut probe = self.vessel.clone();
        probe.advance_to(probe.ticks() + PROBE_CHUNK * u64::from(TICKS_PER_SECOND));
        self.probe = Some(probe);
    }

    fn autopilot_hint(&self) -> Text {
        if self.systems.is_some() { AUTOPILOT_HINT } else { OUTAGE_HINT }
    }

    pub(crate) fn show_hint(&mut self, text: Text) {
        self.hint = HINT_TIME;
        self.hint_text = text;
    }

    pub(crate) fn set_mode(&mut self, mode: Mode) {
        self.drop_own(Some(crate::autopilot::Notice::TakenOver));
        self.drop_leg();
        // An autopilot turns the ship itself.
        if matches!(mode, Mode::Autopilot | Mode::Orbit | Mode::Program) {
            self.stop_exercise();
        }
        if mode != Mode::Manual && self.engine.burning().is_some() {
            self.end_burn();
            self.input.throttle = 0.0;
        }
        self.vessel.set_input(self.input);
        self.vessel.set_mode(mode);
        self.fit_thrust(mode);
        self.prediction_age = None;
    }

    /// By hand the throttle reaches the full thrust of the ship; plans, the orbit autopilot and
    /// the learning mode keep the thrust chosen for the flight, within the limit of the
    /// autopilot.
    pub(crate) fn fit_thrust(&mut self, mode: Mode) {
        let full = matches!(mode, Mode::Manual | Mode::Program);
        let g = if full && !self.learning() {
            self.ship_id().spec().thrust_g.1
        } else {
            self.capped(self.flight.config.g)
        };
        self.vessel.set_max_accel(g * G0);
    }

    /// Switches attitude hold on or off.
    pub fn toggle_hold(&mut self) {
        self.interrupt_by_steering();
        self.stop_program();
        if self.crash.is_some() {
            return;
        }
        if let Some(systems) = self.systems {
            if !systems.hold {
                return self.show_hint(HAND_HINT);
            }
            // As in the free flight: the autopilot is not left for this.
            let flown = matches!(self.mode(), Mode::Autopilot | Mode::Orbit | Mode::Program);
            if self.stage == Stage::Open && flown {
                self.input.hold = !self.input.hold;
                return self.vessel.set_input(self.input);
            }
            let manual = self.mode() == Mode::Manual;
            if !self.take_over_by_hand() {
                return;
            }
            // Whoever takes the controls only now wants to stop.
            self.input.hold = !manual || !self.input.hold;
        } else {
            self.input.hold = !self.input.hold;
        }
        self.vessel.set_input(self.input);
    }

    /// Sets the throttle directly; only acts when flying by hand. During a system outage 0 always
    /// works, more only with B free and through the [`Helm`].
    pub fn set_throttle(&mut self, throttle: f64) {
        if self.crash.is_some() {
            return;
        }
        self.interrupt_by_steering();
        if throttle > 0.0 && self.held() {
            return;
        }
        if throttle > 0.0 && self.own_flying() {
            self.enter_manual();
        }
        if self.vessel.docking().is_some() && throttle > 0.0 {
            return self.show_hint(LOCKED_HINT);
        }
        if self.fine() && throttle > 0.0 {
            return self.show_hint(FINE_LOCKED_HINT);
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
        } else if self.mode() == Mode::Manual || throttle > 0.0 && self.take_over_by_hand() {
            self.input.throttle = throttle.clamp(0.0, 1.0);
            self.vessel.set_input(self.input);
        } else {
            self.show_hint(HINT);
        }
    }

    /// Sets the throttle to what the flight preview asks for; nothing without a burn to fly.
    pub fn set_preview_throttle(&mut self) {
        let wanted = self.preview().filter(|p| p.plan.is_ok()).map(|p| p.throttle);
        if let Some(throttle) = wanted {
            self.set_throttle(throttle);
        }
    }

    /// The throttle for the lever according to the player's program.
    fn levered(&self) -> f64 {
        let helm = self.vessel.helm();
        let throttle = self.lever.and_then(|x| helm?.lever(x)).filter(|t| t.is_finite());
        throttle.map_or(0.0, |t| t.clamp(0.0, 1.0))
    }

    /// Once per frame with the held keys, before [`Voyage::advance`].
    pub fn control(&mut self, controls: Controls, real_dt: f64) {
        if self.crash.is_some() {
            return;
        }
        let dt = if real_dt.is_finite() { real_dt.clamp(0.0, MAX_FRAME) } else { 0.0 };
        let mapped = keys::translate(controls.thrusters, self.hatch_controls());
        let controls = Controls {
            translate: controls.translate + mapped,
            thrusters: keys::Held::default(),
            ..controls
        };
        if self.docked() {
            let flying = controls.rotate != Vec3::ZERO
                || controls.translate != Vec3::ZERO
                || controls.throttle > 0.0
                || controls.left
                || controls.right;
            if flying {
                self.show_hint(DOCKED_HINT);
            }
            return;
        }
        // Any steering key stops the captain, unless it waits for the pilot to dock.
        if controls.rotate != Vec3::ZERO
            || controls.translate != Vec3::ZERO
            || controls.throttle != 0.0
            || controls.left
            || controls.right
        {
            self.interrupt_by_steering();
        }
        // Any steering key takes the ship from the docking program; without one it flies on.
        if self.autodock.flying() {
            let steering = controls.rotate != Vec3::ZERO
                || controls.translate != Vec3::ZERO
                || controls.throttle != 0.0
                || controls.left
                || controls.right;
            if !steering {
                return;
            }
            self.stop_program();
        }
        // Any steering key takes the ship from the own autopilot at once.
        if self.own_flying()
            && (controls.rotate != Vec3::ZERO
                || controls.translate != Vec3::ZERO
                || controls.throttle != 0.0
                || controls.left
                || controls.right)
        {
            self.enter_manual();
        }
        if let Some(systems) = self.systems {
            return self.control_by_program(systems, controls, dt);
        }
        // Turning or pushing takes a departing ship over.
        if self.departing() && (controls.rotate != Vec3::ZERO || controls.translate != Vec3::ZERO) {
            self.drop_leg();
        }
        if self.mode() != Mode::Manual {
            let touched = (Controls { full: false, ..controls }) != Controls::default();
            if !touched {
                return;
            }
            // The autopilot is never left on the side.
            if !self.take_over_by_hand() {
                return self.show_hint(HINT);
            }
        }
        self.input.rotate = controls.rotate;
        self.input.translate = controls.translate;
        let fine_only = self.hatch_controls();
        self.input.full = controls.full && fine_only;
        let lever = if fine_only { 0.0 } else { controls.throttle };
        if fine_only && controls.throttle > 0.0 {
            self.show_locked();
        }
        self.input.throttle = (self.input.throttle + lever * dt / THROTTLE_TIME).clamp(0.0, 1.0);
        self.vessel.set_input(self.input);
    }

    /// Says why the lever does nothing in docking mode and fine control.
    fn show_locked(&mut self) {
        self.show_hint(if self.fine() { FINE_LOCKED_HINT } else { LOCKED_HINT });
    }

    /// Like [`Voyage::control`] during a system outage: locked keys do nothing but report it, A, D,
    /// V and C go through the programs.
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
        // Turning or pushing takes a departing ship over.
        if self.departing() && allowed && (turning || pushing) {
            self.drop_leg();
        }
        if self.mode() != Mode::Manual {
            if !allowed {
                return;
            }
            // The autopilot is never left on the side.
            if !self.take_over_by_hand() {
                return self.show_hint(HINT);
            }
        }
        let fine_only = self.hatch_controls();
        if fine_only && controls.throttle > 0.0 {
            self.show_locked();
        }
        let helm = self.vessel.helm();
        // Without a key pressed the program is not asked: the ship never turns on its own.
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
        self.input.full = controls.full && fine_only;
        let dir = if systems.throttle && !fine_only { controls.throttle } else { 0.0 };
        if dir != 0.0 {
            // V and C take over; the lever starts at the thrust of the program.
            if self.engine.burning().is_some() {
                self.end_burn();
                (self.lever, self.lever_dir) = (Some(self.input.throttle), dir);
            }
            let mut lever = self.lever.unwrap_or(0.0);
            // Newly pressed, the lever starts at the stop, so that the key acts at once.
            if dir != self.lever_dir {
                lever = lever.clamp(0.0, 1.0);
            }
            self.lever = Some((lever + dir * dt / THROTTLE_TIME).clamp(LEVER.0, LEVER.1));
        }
        self.lever_dir = dir;
        // While the program runs, the throttle belongs to it.
        if self.engine.burning().is_none() {
            self.input.throttle = self.levered();
        }
        self.vessel.set_input(self.input);
    }

    fn update_prediction(&mut self, dt: f64) {
        if self.on_plan() {
            self.prediction_age = None;
            self.coast_hit = None;
            self.preview = None;
            return;
        }
        let key = self.preview_key();
        if key != self.preview_key {
            self.preview_key = key;
            self.prediction_age = None;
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
            self.preview = key.and_then(|key| self.look_ahead(key));
            self.prediction_age = Some(0.0);
        } else {
            self.prediction_age = age;
        }
    }

    /// The planned flight as a line.
    pub fn plan_path(&self) -> &[Vec3] {
        &self.plan_path
    }

    /// The path without engine from the ship, up to the impact, with velocity.
    pub fn prediction_states(&self) -> Vec<State> {
        let (ship, _) = self.render_state();
        if self.crash.is_some() {
            return Vec::new();
        }
        // Only up to the impact; the further-reaching preview of high time warp is not drawn.
        let end = ship.t + horizon(ship);
        let end = self.coast_hit.map_or(end, |h| h.t.min(end));
        let ahead = self.prediction.iter().filter(|s| s.t > ship.t && s.t <= end);
        std::iter::once(ship).chain(ahead.copied()).collect()
    }

    /// The impact the ship is heading for.
    pub fn expected_impact(&self) -> Option<Impact> {
        self.expected_hit()
    }

    /// Where it goes, from the ship on: with the autopilot the rest of the plan, otherwise the path
    /// without engine.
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
                points.extend(
                    hit.obstacle.body().map(|b| b.position(hit.t) + hit.normal * b.radius()),
                );
            }
        }
        points
    }

    /// The trail flown, from the start to the ship.
    pub fn trail(&self) -> Vec<Vec3> {
        let mut points = self.trail.points().to_vec();
        points.push(self.render_state().0.pos);
        points
    }
}

/// Puts the autopilot on the plan of `flight`. A flight to a station ends beside it
/// ([`BESIDE`] behind), and there the autopilot stays.
fn engage(vessel: &mut Vessel, flight: &Flight, origin: &Flight) {
    vessel.engage(flight.plan, flight.target());
    if let Some(station) = anchor_of(origin, flight.config.destination) {
        vessel.keep_beside(station, -BESIDE);
    }
}

/// What the autopilot holds the ship beside at this destination: a station, or the virtual one of
/// a field; `None` for a planet's orbit.
pub(crate) fn anchor_of(origin: &Flight, destination: Destination) -> Option<Station> {
    match destination {
        Destination::Planet(_) => None,
        Destination::Station(site) => Some(station_of(origin, site)),
        Destination::Field(field) => Some(crate::mining::anchor(origin, field)),
    }
}

/// The station of a journey that began with `origin`.
///
/// Harbor 1 is beside the start of that flight. A station at its destination is [`BESIDE`] ahead of
/// the place where it arrives at the planned time; otherwise it stands in a fixed direction at the
/// start.
pub(crate) fn station_of(origin: &Flight, site: Site) -> Station {
    let plan = &origin.plan;
    if site == Site::Harbor1 {
        let offset = station::start_offset(plan.start.pos, plan.phases()[0].1);
        return Station::new(plan.start, offset);
    }
    let body = site.body();
    let radius = site.orbit_radius();
    if origin.config.destination != Destination::Station(site) {
        return Station::circular(
            body,
            plan.start.t,
            radius,
            Vec3::new(1.0, 0.0, 0.0),
            Vec3::new(0.0, 1.0, 0.0),
        );
    }
    let arrival = plan.phases()[2].0;
    let aim = orbit_target(origin.config);
    let there = Station::circular(body, arrival, radius, aim.offset, aim.velocity);
    let ahead = there.alongside(arrival, BESIDE);
    Station::circular(body, arrival, radius, ahead.offset, ahead.velocity)
}

/// Which of the ports of its station the ship flies to.
pub(crate) fn port_index(docking: Docking) -> usize {
    let ports = Site::of(&docking.station).ports();
    ports.iter().position(|p| *p == docking.port).unwrap_or(0)
}

pub(crate) fn hit_on(flight: &Flight) -> Option<Impact> {
    find_impact(flight.track.states(), |t| flight.plan.thrust(t))
}

pub(crate) fn plan_path(flight: &Flight) -> Vec<Vec3> {
    flight.path(flight.plan.start.t, 8).1
}

/// Close to a body two local orbital periods, otherwise ten days.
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
    use crate::{docking::Display, hud};
    use sim::autopilot::PlanError;
    use std::{sync::mpsc, thread, time::Duration, time::Instant};

    fn config() -> FlightConfig {
        FlightConfig {
            date: from_date(2035, 9, 10),
            g: 0.3,
            destination: Destination::Station(Site::Depot2),
        }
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

    /// Frames of irregular duration exactly up to the tick `tick`.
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
        panic!("planning does not end");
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

    /// Tick 1000 s after the end of the plan.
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
        // Force a replanning: its plan begins only after a waiting time.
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
        // A job that ends only on request.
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
        v.autopilot(); // changes nothing
        assert!(v.is_replanning());

        // Failure: no engine, message, the clock keeps running.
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
        v.pending.destination = Destination::Planet(Body::Venus);
        v.plan_new();
        let ticks = v.clock.ticks();
        v.advance(0.1);
        // Either the result is there already or time went on.
        assert!(!v.is_planning() || v.clock.ticks() > ticks);
        wait(&mut v);
        assert_eq!(v.flight.config.destination, Destination::Planet(Body::Venus));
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
        let on = Some(Assist { aim: Aim::Prograde, body: Body::Earth, station: None });
        assert_eq!((v.mode(), v.assist(), v.throttle()), (Mode::Manual, on, 0.0));
        v.set_throttle(0.5);
        v.control(Controls { translate: Vec3::Z, ..Default::default() }, 0.0);
        assert_eq!(v.assist(), on);
        v.aim(Aim::Target);
        assert_eq!(v.assist().map(|a| a.body), Some(Body::Mars));
        assert!(v.marks()[7].active && v.marks()[7].aim == Aim::Target);
        v.aim(Aim::Target);
        assert_eq!((v.mode(), v.assist()), (Mode::Manual, None));
        // Turning by hand, every change of mode and the restart switch off.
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
        // 17 days, that is about 23,000 trail points before thinning.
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
        let arrival = v.flight().track.end().t;
        for _ in 0..1000 {
            // The arrival slows the time; the player speeds up again.
            if v.clock.time() >= arrival {
                warp(&mut v, 100_000);
            }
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

    /// The full thrust of the ship only by hand; the autopilot and the orbit keep what was chosen.
    #[test]
    fn full_thrust_only_by_hand() {
        for (ship, full) in [(ShipId::Kestrel, 5.0), (ShipId::Swift, 9.0), (ShipId::Heron, 0.6)] {
            let mut v = Voyage::with_ship(voyage().flight, ship);
            let chosen = v.flight.config.g;
            let limit = |v: &Voyage| v.vessel.max_accel() / G0;
            assert!((limit(&v) - chosen).abs() < 1e-12);
            v.toggle_manual();
            v.set_throttle(1.0);
            let before = v.vessel.state();
            v.advance(1.0);
            assert!((v.thrust_g() - full).abs() < 1e-9 && v.jet() == 1.0, "{}", v.thrust_g());
            let after = v.vessel.state();
            let gained = (after.vel - before.vel).length() / (after.t - before.t) / G0;
            assert!((gained - full).abs() < 0.03, "{ship:?}: {gained}");
            v.orbit();
            assert!((limit(&v) - chosen).abs() < 1e-12);
            v.toggle_manual();
            assert!((limit(&v) - full).abs() < 1e-12);
            v.coast();
            assert!((limit(&v) - chosen).abs() < 1e-12);
            v.toggle_manual();
            v.autopilot();
            assert!((limit(&v) - chosen).abs() < 1e-12);
        }
        // Docking leads to manual control too.
        let mut v = voyage();
        v.coast();
        v.toggle_docking();
        v.toggle_docking();
        assert_eq!(v.mode(), Mode::Manual);
        assert!((v.vessel.max_accel() / G0 - 5.0).abs() < 1e-12);
        // The learning mode heats and measures its engine with the thrust of the flight.
        let mut v = voyage();
        v.set_systems(Some(Systems::default()));
        v.set_mode(Mode::Manual);
        assert!((v.vessel.max_accel() / G0 - v.flight.config.g).abs() < 1e-12);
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
        // Control thrusters only: no exhaust plume.
        v.control(Controls { translate: Vec3::new(1.0, 1.0, 1.0), ..Default::default() }, 0.1);
        v.advance(0.1);
        assert_eq!(v.exhaust(), 0.0);
        assert!(v.thruster_levels().iter().any(|&x| x > 0.9));
        // The autopilot first flips at the beginning, later it burns.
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
        // At 0.3 g, 9 km/s last for around 50 minutes.
        for _ in 0..200 {
            v.advance(0.25);
        }
        assert!(crate::hud::text(&v).contains("Tank leer"));
        assert_eq!(v.exhaust(), 0.0);
        // Without propellant no nozzle fires while turning either.
        v.control(Controls { rotate: Vec3::new(0.0, 0.0, 1.0), ..Default::default() }, 0.0);
        // Without spending time, otherwise the maximum rate is already reached.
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

    /// Puts the ship, coasting, at a place relative to `body`, with velocities in multiples of the
    /// circular orbit speed.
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

    /// Frames of equal duration until the impact. Returns the real time since the first warning.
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
            // One frame at 100,000x would otherwise jump past the impact.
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
            // At 1x it takes hours, large frames are enough there.
            assert_eq!(run(level.max(100), frame), reference, "{level}x");
        }
    }

    #[test]
    fn crash_ends_the_flight_until_restart() {
        let mut v = voyage();
        stage(&mut v, Body::Earth, Body::Earth.radius() + 20e3, -0.1, 0.0);
        until_crash(&mut v, 0.1);
        let crash = v.crash().unwrap();
        assert_eq!(crash.obstacle, Obstacle::Body(Body::Earth));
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

    /// Flies from the current place with a push of thrust `boost` and counts as the plan.
    fn fly_plan(v: &mut Voyage, boost: Vec3) {
        let plan = sim::autopilot::Plan {
            tilt: Vec3::ZERO,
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

    /// Coasting a circular orbit, the plan leads into Mars: the warning follows the plan, and there
    /// is time even at 100,000x.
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
        assert_eq!(v.crash().unwrap().obstacle, Obstacle::Body(Body::Mars));
    }

    /// Coasting a fall, the plan catches it: no warning.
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
        // Only the arrival has slowed the time.
        assert!(v.vessel.arrived() && v.clock.warp() == 1);
        warp(&mut v, 100_000);
        stage(&mut v, Body::Earth, Body::Earth.radius() + 400e3, 0.0, 1.0);
        for _ in 0..10 {
            v.advance(MAX_FRAME);
            assert_eq!((v.collision(), v.clock.warp()), (None, 100_000));
        }
        // Only the usual section is drawn.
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

    /// A measurement only: `cargo test --release -p mission frame_cost -- --ignored --nocapture`.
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
            println!(
                "{label}: {each:?} per frame, {} s of flight",
                (v.clock.ticks() - before) / 64
            );
        };
        let mut v = voyage();
        warp(&mut v, 100_000);
        time("Autopilot", &mut v, 300);
        time("after arrival", &mut v, 600);
        v.coast();
        time("coasting", &mut v, 300);
        let clock = Instant::now();
        v.prediction_age = None;
        v.update_prediction(0.0);
        println!("preview: {:?}", clock.elapsed());
        let mut low = voyage();
        stage(&mut low, Body::Earth, Body::Earth.radius() + 400e3, 0.0, 1.0);
        warp(&mut low, 100_000);
        time("low Earth orbit", &mut low, 120);
        low.prediction_age = None;
        let clock = Instant::now();
        low.update_prediction(0.0);
        println!("preview low Earth orbit: {:?}", clock.elapsed());
        let clock = Instant::now();
        low.orbit();
        println!("orbit probe: {:?}", clock.elapsed());
        time("in orbit", &mut low, 120);
        let clock = Instant::now();
        let _ = (v.trail(), v.prediction(), v.render_state());
        println!("drawing data: {:?}", clock.elapsed());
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
        // Return 0.3 and key 5: straight for the target.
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

    /// A program that answers everything correctly, with half thrust at the lever.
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
        drill: false,
        guns: false,
        arrays: false,
        repaired: false,
    };

    /// Every key and every button that could change something on the ship.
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
        // X and N always work and report nothing.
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
                    ..LOCKED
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
                    ..LOCKED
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
            drill: true,
            guns: true,
            arrays: true,
            repaired: true,
        };
        let mut v = outage(all);
        let up = Controls { throttle: 1.0, ..Controls::default() };
        let down = Controls { throttle: -1.0, ..Controls::default() };
        for _ in 0..50 {
            v.control(up, 0.1);
        }
        assert_eq!(v.throttle(), 1.0);
        // Released it stays, C acts at once.
        v.control(Controls::default(), 0.1);
        v.control(down, 0.2);
        assert!((v.throttle() - 0.9).abs() < 1e-12, "{}", v.throttle());
        v.set_throttle(1.0);
        assert_eq!(v.throttle(), 1.0);

        /// Always delivers thrust.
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
        assert_eq!((v.throttle(), v.vessel().rates()), (1.0, Vec3::ZERO), "limits and NaN");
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

    /// Full thrust while cool, otherwise throttled, off at the target.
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
            // On from the thrust of the program.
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
            // The program stays.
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

    /// Docking mode on, with the ship changed by `change` first.
    fn docking_with(change: impl FnOnce(&mut sim::VesselSnapshot, &Station)) -> Voyage {
        let mut v = Voyage::new(Flight::new(config()).unwrap());
        v.toggle_docking();
        let mut s = v.vessel.snapshot();
        change(&mut s, &v.station(Site::Harbor1));
        v.vessel = Vessel::restore(s, u64::MAX).unwrap();
        v
    }

    fn finite(v: &Voyage) -> Display {
        let (_, r) = v.docking().unwrap();
        for x in [r.along, r.closing, r.drift, r.offset.length(), r.aside.length(), r.turn.length()]
        {
            assert!(x.is_finite());
        }
        let d = hud::instruments(v).docking.unwrap();
        assert!(d.cross.iter().chain(&d.ring).chain(&d.notch).all(|x| x.abs() <= 1.0));
        assert!(!format!("{d:?}").contains("NaN"), "{d:?}");
        d
    }

    #[test]
    fn switching_on_stops_the_engine_in_the_next_step() {
        let mut v = Voyage::new(Flight::new(config()).unwrap());
        // The autopilot first flips, later it burns.
        warp(&mut v, 10);
        while v.exhaust() < 0.9 {
            assert!(v.clock().elapsed() < 120.0);
            v.advance(0.1);
        }
        assert!(v.exhaust() > 0.9 && v.mode() == Mode::Autopilot, "{} {:?}", v.exhaust(), v.mode());
        let fuel = v.vessel.ship().propellant;
        v.toggle_docking();
        assert!(v.docking().is_some());
        // One control step at 10x.
        v.advance(1.0 / 640.0);
        assert_eq!((v.exhaust(), v.throttle()), (0.0, 0.0));
        // Only the thrusters may still have used something.
        assert!(fuel - v.vessel.ship().propellant < 1.0);
    }

    #[test]
    fn an_empty_tank_stays_finite() {
        let mut v = docking_with(|s, _| s.ship.propellant = 0.0);
        v.aim(Aim::Target);
        let keys = Controls { translate: Vec3::new(1.0, 1.0, 1.0), ..Controls::default() };
        for _ in 0..40 {
            v.control(keys, 0.25);
            v.advance(0.25);
        }
        assert_eq!(v.vessel.ship().propellant, 0.0);
        assert!(finite(&v).propellant.ends_with(" 0 t"));
        assert_eq!(v.thruster_levels(), [0.0; thrusters::COUNT]);
    }

    #[test]
    fn behind_the_port_stays_finite_and_warns() {
        for behind in [3.0, 4000.0] {
            let v = docking_with(|s, station| {
                let port = Site::Harbor1.ports()[port_index(s.docking.unwrap())];
                let t = s.epoch + s.ticks as f64 / TICKS_PER_SECOND as f64;
                let place = port.position - port.axis * behind;
                let hatch = s.attitude.rotate(sim::docking::HATCH.position);
                s.pos = station.state(t).pos + station.attitude(t).rotate(place) - hatch;
            });
            let d = finite(&v);
            assert_eq!(d.approach, "");
            let alerts = hud::instruments(&v).alerts;
            assert!(alerts.iter().any(|a| a.text.starts_with("Hinter dem Dock")), "{alerts:?}");
        }
        let v = docking_with(|_, _| {});
        assert!(hud::instruments(&v).orbit.is_none());
        assert_eq!(hud::instruments(&v).mode, "Andocken");
    }

    #[test]
    fn a_pause_changes_nothing() {
        let mut v = docking_with(|_, _| {});
        v.aim(Aim::Target);
        v.advance(2.0);
        v.toggle_pause();
        let now = |v: &Voyage| {
            let s = v.vessel.snapshot();
            let state = format!("{:?}", (s.ticks, s.pos, s.vel, s.attitude, s.rates, s.ship));
            (finite(v), state)
        };
        let before = now(&v);
        let keys = Controls { translate: Vec3::Z, full: true, ..Controls::default() };
        for _ in 0..20 {
            v.control(keys, 0.25);
            v.advance(0.25);
        }
        assert_eq!(now(&v), before);
        // Releasing the keys during the pause leaves nothing behind.
        v.control(Controls::default(), 0.25);
        assert_eq!(v.vessel.snapshot().input.translate, Vec3::ZERO);
    }
}
