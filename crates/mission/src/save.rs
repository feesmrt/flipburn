//! Saving and loading a voyage without loss, as JSON.
//!
//! Once loaded it flies on bit for bit the same. What cannot be computed again is saved. Not
//! included: the programs (pilot, helm, engine; the game sets them anew), a new flight being
//! planned, the probe of the orbit autopilot and [`Voyage::journey`]. A running replanning starts
//! again when loading. Quantities are stored in the SI units and ecliptic frame they have in
//! memory; `f64` values round-trip exactly (`serde_json` with `float_roundtrip`).
//!
//! Writing takes the structures apart without `..`, so the compiler reports new fields. The file is
//! foreign input: every value is checked. Error messages are game texts in the current language.

use crate::{
    DESTINATIONS, Destination, Flight, FlightConfig, Planner, Stage, Systems, Voyage,
    burn::{Burn, End, Engine},
    defence::{self, ALARM_HINT, EMPTY_HINT, HIT_HINT, NO_PRACTICE_HINT, OVER_HINT},
    fleet::design,
    flight::{date_in_range, orbit_target},
    hud::{Cause, PlanFailure},
    leg::{Checkpoint, Legs, Refusal, STAGES},
    look,
    power::{FOLD_TICKS, Power},
    station::Site,
    story::{Message, Story},
    trade::{self, MONEY_HINT},
    trail::{TRAIL_POINTS, Trail},
    voyage::{
        ARRAYS_HINT, ASIDE_HINT, AUTOPILOT_HINT, BOUGHT_HINT, CAUGHT_HINT, COAST_DOCKING_HINT,
        DOCK_REFERENCE_HINT, DOCKED_HINT, DOCKING_RANGE_HINT, DRIFT_HINT, ENGINE_HINT, FAST_HINT,
        FRESH_HINT, HAND_HINT, HINT, HINT_TIME, HOT_HINT, LEVER, LIMIT_HINT, LOCKED_HINT,
        NO_STATION_HINT, OUTAGE_HINT, PROBE_CHUNK, READINGS, REST_CERES_HINT, REST_DEPOT_HINT,
        REST_HARBOR_HINT, REST_VESTA_HINT, RESTART_HINT, Reading, SEVEN_HINT, SUN_HINT,
        TILTED_HINT, TRAIL_TICKS, hit_on, plan_path, port_index, station_of,
    },
};
use lang::{Text, t};
use serde_json::{Value, json};
use sim::{
    Aim, Anchor, Assist, Body, Choice, ClockSnapshot, Insertion, Keeping, ManualInput, Mode, Quat,
    ShipId, SimClock, State, Track, Vec3, Vessel, VesselSnapshot,
    autopilot::{Plan, Target},
    clock::TICKS_PER_SECOND,
    docking::{DOCK_ANGLE, Docked, Docking},
    impact::find_impact,
    ship::Ship,
    time::from_date,
    vessel::{Activity, STEP_AUTO, coast_path},
};
use std::f64::consts::PI;

/// Step attempts per computation from the file; a real flight needs a few thousand.
const ATTEMPTS: u64 = 100_000;
/// Longest duration of a plan in s (10 years).
const MAX_PLAN: f64 = 3.2e8;
/// No prediction reaches further, in s.
const MAX_PREDICTION: f64 = 1.1e6;
/// The clamps catch no further from the port than this, in m.
const MAX_CAUGHT: f64 = 1.0;
/// A docked ship is this close to the place that follows from the capture, in m, m/s and rad.
const SAME_PLACE: f64 = 1e-3;
/// Ticks that `f64` still counts exactly.
const MAX_TICKS: u64 = 1 << 53;
/// Limits far beyond anything a ship reaches.
const MAX_POS: f64 = 1e17;
const MAX_VEL: f64 = 1e8;
const MAX_ACCEL: f64 = 1e3;

// Saved as index: new hints go to the end.
const HINTS: [Text; 51] = [
    HINT,
    SUN_HINT,
    OUTAGE_HINT,
    HAND_HINT,
    AUTOPILOT_HINT,
    ENGINE_HINT,
    HOT_HINT,
    DOCKING_RANGE_HINT,
    LOCKED_HINT,
    DOCKED_HINT,
    CAUGHT_HINT,
    FAST_HINT,
    ASIDE_HINT,
    DRIFT_HINT,
    TILTED_HINT,
    RESTART_HINT,
    FRESH_HINT,
    DOCK_REFERENCE_HINT,
    NO_STATION_HINT,
    REST_HARBOR_HINT,
    REST_DEPOT_HINT,
    SEVEN_HINT,
    ALARM_HINT,
    HIT_HINT,
    OVER_HINT,
    EMPTY_HINT,
    NO_PRACTICE_HINT,
    ARRAYS_HINT,
    LIMIT_HINT,
    BOUGHT_HINT,
    MONEY_HINT,
    REST_CERES_HINT,
    REST_VESTA_HINT,
    crate::mining::FIELD_HINT,
    crate::mining::FULL_HINT,
    crate::mining::HULL_HINT,
    crate::mining::BEAM_HINT,
    defence::NO_AUTOMATIC_HINT,
    crate::traffic::TAKEN_HINT,
    crate::mining::BEAM_ON_HINT,
    crate::mining::BEAM_OFF_HINT,
    crate::mining::NO_FIELD_HINT,
    COAST_DOCKING_HINT,
    crate::mining::LOST_HINT,
    crate::mining::LOST_AID_HINT,
    crate::mining::REST_FIELD_HINT,
    crate::mining::REST_ROCK_HINT,
    crate::mining::REST_PIECE_HINT,
    crate::voyage::FINE_HINT,
    crate::voyage::FINE_LOCKED_HINT,
    crate::voyage::FINE_FAST_HINT,
];
const MODES: [Mode; 5] = [Mode::Coast, Mode::Manual, Mode::Autopilot, Mode::Orbit, Mode::Program];
const ENDS: [End; 3] = [End::Done, End::Abort, End::Overheat];
const CAUSES: [Cause; 5] =
    [Cause::StartDate, Cause::ArrivalDate, Cause::Invalid, Cause::NoConvergence, Cause::Aborted];

impl Voyage {
    /// What a save game holds. After a crash in the free game that is what the key R would lead
    /// to, the last dock or else a new start, so that money, programs and story are not lost;
    /// otherwise after a crash there is nothing.
    pub fn to_save(&mut self) -> Option<Value> {
        if self.crash.is_none() || self.stage != Stage::Open {
            return self.to_json();
        }
        match self.at_checkpoint() {
            Some(back) => back.to_json(),
            None => self.started_over().to_json(),
        }
    }

    /// Everything needed to fly on; `None` after a crash.
    pub fn to_json(&self) -> Option<Value> {
        let Voyage {
            pending,
            error,
            flight,
            origin,
            plan_path: _, // from the plan
            vessel,
            clock,
            input,
            new_flight: _,
            replanning,
            trail,
            next_trail,
            prediction,
            preview: _,     // from the prediction
            preview_key: _, // as the preview
            prediction_age,
            prediction_end,
            coast_hit: _, // from the prediction
            plan_hit: _,  // from the plan
            probe: _,     // flies ahead anew
            left_plan,
            crash,
            activity,
            hint,
            hint_text,
            disturbed,
            readings,
            stage,
            systems,
            lever,
            lever_dir,
            journey: _,
            seen_touch: _, // only for the message at the time
            engine,
            program: _,
            long_burn,
            legs,
            rested: _,   // follows from the ship
            fine_far: _, // likewise
            defence,
            power,
            array_program: _,
            // Loading ends an exercise.
            exercise: _,
            exercise_report: _,
            mining,
            beam: _, // set by the game
            trade,
            story,
            own: _,          // said by the game every frame
            trade_wanted: _, // a request of this frame
            traffic: _,      // written below
            autodock,
            captain,
            own_pilot,
        } = self;
        if crash.is_some() || vessel.impact().is_some() {
            return None;
        }
        // Preview, guard and checkpoint are not saved; the date only shows its line.
        let Legs { pending: leg, refusal: refused, flown: progress, .. } = legs;
        // Of the prediction the start is enough, the rest computes the same.
        let coast = prediction_age.and_then(|age| {
            let start = prediction.first()?;
            Some(json!({ "age": age, "start": state(*start), "end": prediction_end }))
        });
        let mut out = json!({
            "pending": config(*pending),
            "error": error.map(failure),
            "flight": flown(flight),
            "origin": flown(origin),
            "vessel": ship_state(vessel.snapshot()),
            "clock": clock_state(clock.snapshot()),
            "input": controls(*input),
            "replanning": replanning.is_planning(),
            "trail": trail.points.iter().map(|p| vec3(*p)).collect::<Vec<_>>(),
            "next_trail": next_trail,
            "prediction": coast,
            "left_plan": left_plan,
            "activity": burning_jets(*activity),
            "hint": hint,
            "hint_text": HINTS.iter().position(|h| h == hint_text).unwrap_or(0),
            "disturbed": disturbed,
            "readings": readings.iter().map(|r| reading(*r)).collect::<Vec<_>>(),
            "outage": *stage == Stage::Outage,
            "systems": systems.map(free_keys),
            "lever": lever,
            "lever_dir": lever_dir,
            "engine": engine_state(engine),
            "long_burn": long_burn,
        });
        // Written only when set, so that other saves stay as they were.
        if let Some(leg) = leg {
            out["leg"] = json!({ "config": config(leg.config), "stage": name(leg.stage) });
            if leg.own {
                out["leg"]["own"] = json!(true);
            }
        }
        if let Some(refused) = refused {
            out["refusal"] = refusal(*refused);
        }
        if *stage == Stage::Open {
            out["open"] = json!(true);
        }
        if *progress {
            out["flown"] = json!(true);
        }
        // A practice of the learning mode leaves nothing to save.
        let practising = self.learning() && self.defence.drilling();
        if let Some(defence) = defence::write(defence).filter(|_| !practising) {
            out["defence"] = defence;
        }
        if let Some(power) = power_state(power) {
            out["power"] = power;
        }
        if let Some(mining) = crate::mining::write(mining, defence) {
            out["mining"] = mining;
        }
        if let Some(program) = autodock.write() {
            out["program"] = program;
        }
        if let Some(captain) = crate::captain::write(captain) {
            out["captain"] = captain;
        }
        if let Some(own) = crate::autopilot::write(own_pilot) {
            out["autopilot"] = own;
        }
        if let Some(trade) = trade::write(trade) {
            out["trade"] = trade;
        }
        if let Some(traffic) = self.write_traffic() {
            out["traffic"] = traffic;
        }
        if let Some(story) = write_story(story) {
            out["story"] = story;
        }
        Some(out)
    }

    /// The saved voyage, without programs.
    pub fn from_json(v: &Value) -> Result<Voyage, String> {
        let pending = read_config(field(v, "pending")?)?;
        let flight = read_flight(field(v, "flight")?)?;
        let origin = read_flight(field(v, "origin")?)?;
        let mut ship = read_vessel(field(v, "vessel")?, &origin)?;
        // The goods are part of the ship's mass.
        let hold = (ship.ship.id.spec().hold / 1e3) as u32;
        let trade = v.get("trade").map(|x| trade::read(x, hold)).transpose()?.unwrap_or_default();
        let loose = v.get("mining").map(crate::mining::loose).transpose()?.unwrap_or(0.0);
        ship.ship.cargo = f64::from(trade.load()) * 1e3 + loose;
        let clock = read_clock(field(v, "clock")?)?;

        // Clock and ship belong together: otherwise the next step would catch up endlessly.
        let epoch = origin.plan.start.t;
        if ship.epoch.to_bits() != epoch.to_bits() || clock.epoch.to_bits() != epoch.to_bits() {
            return Err(t!(
                "Spielstand: Uhr und Schiff passen nicht zum Flug",
                "Save: clock and ship do not match the flight"
            )
            .into());
        }
        if clock.ticks < ship.ticks || clock.ticks - ship.ticks > STEP_AUTO {
            return Err(t!(
                "Spielstand: Uhr und Schiff laufen auseinander",
                "Save: clock and ship have drifted apart"
            )
            .into());
        }
        let vessel = Vessel::restore(ship, ATTEMPTS)
            .ok_or(t!("Spielstand: Plan nicht berechenbar", "Save: the plan cannot be computed"))?;

        let next_trail = int(v, "next_trail", MAX_TICKS)?;
        if next_trail <= clock.ticks || next_trail - clock.ticks > TRAIL_TICKS {
            return Err(t!(
                "Spielstand: next_trail passt nicht zur Uhr",
                "Save: next_trail does not match the clock"
            )
            .into());
        }
        let points = list(v, "trail", TRAIL_POINTS - 1)?;
        if points.is_empty() {
            return Err(t!("Spielstand: trail ist leer", "Save: trail is empty").into());
        }
        let points =
            points.iter().map(|p| read_vec3(p, "trail", MAX_POS)).collect::<Result<_, _>>()?;

        let (mut prediction, mut prediction_age, mut prediction_end) =
            (Vec::new(), None, clock.epoch);
        if let Some(p) = optional(v, "prediction")? {
            let start = read_state(field(p, "start")?)?;
            let end = num(p, "end", start.t, start.t + MAX_PREDICTION)?;
            let age = num(p, "age", 0.0, 1e9)?;
            // Too expensive: anew at the next frame.
            if let Some(path) = coast_path(start, end, ATTEMPTS) {
                (prediction, prediction_age, prediction_end) = (path, Some(age), end);
            }
        }
        let coast_hit = find_impact(&prediction, |_| Vec3::ZERO);

        // The probe depends on no input.
        let probe = (vessel.mode() == Mode::Orbit).then(|| {
            let mut probe = vessel.clone();
            probe.advance_to(probe.ticks() + PROBE_CHUNK * u64::from(TICKS_PER_SECOND));
            probe
        });

        let error = optional(v, "error")?.map(read_failure).transpose()?;
        let readings = list(v, "readings", READINGS)?.iter().map(read_reading);
        let lever = match optional(v, "lever")? {
            Some(_) => Some(num(v, "lever", LEVER.0, LEVER.1)?),
            None => None,
        };

        let defence = match v.get("defence") {
            Some(d) => defence::read(d, clock.ticks, vessel.ship().id)?,
            None => defence::Defence::at(vessel.ship().id, clock.ticks),
        };

        let mut defence = defence;
        let mining = match v.get("mining") {
            Some(m) => {
                let seed = defence::swarm::seed(&[origin.plan.start.t.to_bits()]);
                let t = epoch + clock.ticks as f64 / f64::from(TICKS_PER_SECOND);
                let room = vessel.ship().id.spec().hold - f64::from(trade.load()) * 1e3;
                crate::mining::read(m, seed, t, &mut defence, room)?
            }
            None => Default::default(),
        };

        let mut power = match v.get("power") {
            Some(p) => read_power(p, vessel.ship().id)?,
            None => Power::new(vessel.ship().id),
        };
        power.ticks = vessel.ticks();

        let stage = read_stage(v)?;
        let story = match v.get("story") {
            Some(x) => read_story(x)?,
            // A free game saved before there was a story has had Harbor 1's word.
            None if stage == Stage::Open => {
                Story { told: vec![Message::Harbor], read: 1, ..Story::default() }
            }
            None => Story::default(),
        };
        let autodock = match v.get("program") {
            Some(p) if stage == Stage::Open => {
                crate::docking::program::Autodock::read(p, &vessel, clock.ticks)
                    .ok_or_else(|| bad("program"))?
            }
            Some(_) => return Err(bad("program")),
            None => Default::default(),
        };
        let captain = match v.get("captain") {
            Some(c) if stage == Stage::Open => crate::captain::read(c, clock.ticks)?,
            Some(_) => return Err(bad("captain")),
            None => Default::default(),
        };
        let own_pilot = match v.get("autopilot") {
            Some(a) if stage == Stage::Open => crate::autopilot::read(a, clock.ticks)?,
            Some(_) => return Err(bad("autopilot")),
            None => Default::default(),
        };
        let mut voyage = Voyage {
            autodock,
            captain,
            own_pilot,
            trade,
            story,
            own: Default::default(),
            trade_wanted: false,
            mining,
            beam: None,
            traffic: Default::default(),
            power,
            array_program: None,
            exercise: None,
            exercise_report: None,
            defence,
            pending,
            error,
            plan_path: plan_path(&flight),
            plan_hit: hit_on(&flight),
            flight,
            origin,
            vessel,
            clock: SimClock::restore(clock).ok_or_else(|| bad("clock"))?,
            input: read_controls(field(v, "input")?)?,
            new_flight: Planner::default(),
            replanning: Planner::default(),
            trail: Trail { points },
            next_trail,
            prediction,
            preview: None,
            preview_key: None,
            prediction_age,
            prediction_end,
            coast_hit,
            probe,
            left_plan: boolean(v, "left_plan")?,
            crash: None,
            activity: read_jets(field(v, "activity")?)?,
            hint: num(v, "hint", 0.0, HINT_TIME)?,
            hint_text: HINTS[int(v, "hint_text", HINTS.len() as u64 - 1)? as usize],
            disturbed: boolean(v, "disturbed")?,
            readings: readings.collect::<Result<_, _>>()?,
            stage,
            systems: optional(v, "systems")?.map(read_keys).transpose()?,
            lever,
            lever_dir: num(v, "lever_dir", -1e6, 1e6)?,
            journey: 0,
            seen_touch: None,
            engine: read_engine(field(v, "engine")?)?,
            program: None,
            long_burn: boolean(v, "long_burn")?,
            legs: Legs {
                refusal: v.get("refusal").map(read_refusal).transpose()?,
                flown: v.get("flown").map(|x| flag(x, "flown")).transpose()?.unwrap_or(false),
                date: pending.date,
                ..Legs::default()
            },
            rested: false,
            fine_far: false,
        };
        voyage.pending.g = voyage.capped(voyage.pending.g);
        voyage.apply_limits();
        // The ship's command is that of the program's order; without a flight there is none.
        match voyage.own_pilot.order() {
            Some(order) if voyage.vessel.mode() == Mode::Program => {
                let order = order.unwrap_or(crate::autopilot::Order::Coast { seconds: 1.0 });
                crate::autopilot::apply(order, &mut voyage.vessel);
            }
            Some(_) => return Err(bad("autopilot")),
            None if voyage.vessel.mode() == Mode::Program => voyage.vessel.set_mode(Mode::Coast),
            None => {}
        }
        voyage.sync_reference();
        voyage.read_traffic(v.get("traffic"))?;
        // Without a saved path both are computed with the next one.
        if !voyage.prediction.is_empty() {
            voyage.preview_key = voyage.preview_key();
            voyage.preview = voyage.preview_key.and_then(|key| voyage.look_ahead(key));
        }
        voyage.rested = voyage.vessel.at_rest().is_some();
        voyage.fine_far = voyage.vessel.fine_too_fast();
        if boolean(v, "replanning")? {
            voyage.start_replan();
        }
        let departing = voyage.vessel.departing();
        match v.get("leg") {
            Some(leg) => {
                let config = read_config(field(leg, "config")?)?;
                let stage = named(leg, "stage", &STAGES)?;
                let fits = match stage {
                    crate::leg::LegStage::Check => voyage.vessel.secured(),
                    crate::leg::LegStage::Departing => departing,
                    crate::leg::LegStage::Planning => !departing,
                };
                if !fits {
                    return Err(bad("leg"));
                }
                let own = match leg.get("own") {
                    Some(x) => flag(x, "own")?,
                    None => false,
                };
                voyage.ask(config, stage, own);
            }
            None if departing => return Err(bad("leg")),
            None => {}
        }
        // A loaded state is one to return to, by hand: a program that has just wrecked the ship
        // must not fly it again by itself.
        if !voyage.learning() {
            let mut v = v.clone();
            if let Some(object) = v.as_object_mut() {
                object.remove("program");
                if let Some(own) = object.get_mut("autopilot").and_then(Value::as_object_mut) {
                    own.remove("run");
                }
                if let Some(captain) = object.get_mut("captain").and_then(Value::as_object_mut) {
                    captain.remove("run");
                }
            }
            let docked = voyage.vessel.docked();
            voyage.legs.checkpoint = Some(Checkpoint {
                dock: docked.is_some(),
                since: docked.map(|d| d.since),
                save: v,
            });
        }
        Ok(voyage)
    }
}

// Writing

fn write_story(s: &Story) -> Option<Value> {
    if *s == Story::default() {
        return None;
    }
    let Story { told, read, tabs } = s;
    let told: Vec<&str> = told.iter().map(|m| m.code()).collect();
    Some(json!({ "told": told, "read": read, "tabs": tabs }))
}

fn read_story(v: &Value) -> Result<Story, String> {
    let mut story = Story::default();
    for x in list(v, "told", Message::ALL.len())? {
        let message = x.as_str().and_then(Message::from_code).ok_or_else(|| bad("told"))?;
        story.tell(message);
    }
    story.read = int(v, "read", story.told.len() as u64)? as usize;
    let tabs = list(v, "tabs", story.tabs.len())?;
    for (seen, x) in story.tabs.iter_mut().zip(tabs) {
        *seen = flag(x, "tabs")?;
    }
    Ok(story)
}

/// The stage: `outage` as saves have always had it, `open` only in the free game.
fn read_stage(v: &Value) -> Result<Stage, String> {
    let outage = boolean(v, "outage")?;
    let open = v.get("open").is_some() && boolean(v, "open")?;
    Ok(match (open, outage) {
        (true, false) => Stage::Open,
        (true, true) => return Err(bad("open")),
        (false, true) => Stage::Outage,
        (false, false) => Stage::Free,
    })
}
/// Arrays and battery; written only when something differs from a fresh ship, so that other saves
/// stay as they were.
fn power_state(p: &Power) -> Option<Value> {
    let Power {
        ship,
        open,
        out,
        ref turns,
        energy,
        thrust,
        reactor,
        ticks: _,
        notice: _,
        command: _,
    } = *p;
    let fresh =
        Power { ticks: p.ticks, notice: p.notice, command: p.command.clone(), ..Power::new(ship) };
    (*p != fresh).then(|| {
        json!({
            "open": open,
            "out": out,
            "turns": turns,
            "energy": energy,
            "thrust": thrust,
            "reactor": reactor,
        })
    })
}

fn read_power(v: &Value, ship: ShipId) -> Result<Power, String> {
    let arrays = ship.spec().arrays.len();
    let turns = list(v, "turns", arrays)?;
    if turns.len() != arrays {
        return Err(bad("turns"));
    }
    Ok(Power {
        open: boolean(v, "open")?,
        out: int(v, "out", u64::from(FOLD_TICKS))? as u32,
        turns: turns.iter().map(|t| within(t, "turns", -PI, PI)).collect::<Result<_, _>>()?,
        energy: num(v, "energy", 0.0, design(ship).battery.capacity)?,
        thrust: boolean(v, "thrust")?,
        reactor: boolean(v, "reactor")?,
        ..Power::new(ship)
    })
}

pub(crate) fn vec3(v: Vec3) -> Value {
    let Vec3 { x, y, z } = v;
    json!([x, y, z])
}

fn state(s: State) -> Value {
    let State { t, pos, vel } = s;
    json!({ "t": t, "pos": vec3(pos), "vel": vec3(vel) })
}

fn config(c: FlightConfig) -> Value {
    let FlightConfig { date, g, destination } = c;
    let mut out = json!({ "date": date, "g": g });
    look::write_destination(&mut out, destination);
    out
}

fn plan(p: Plan) -> Value {
    let Plan { start, accel, flip_time, boost, brake, tilt } = p;
    let mut out = json!({
        "start": state(start),
        "accel": accel,
        "flip_time": flip_time,
        "boost": vec3(boost),
        "brake": vec3(brake),
    });
    // Only a way round a body leans; the others are saved as ever.
    if tilt != Vec3::ZERO {
        out["tilt"] = json!(vec3(tilt));
    }
    out
}

/// Trajectory and warnings are computed from the plan.
fn flown(f: &Flight) -> Value {
    let Flight { config: c, plan: p, track: _, target: goal, warnings: _ } = f;
    let mut out = json!({ "config": config(*c), "plan": plan(*p) });
    // Written only when it is not the one of the configuration.
    let usual = orbit_target(*c);
    if (goal.body, goal.offset, goal.velocity) != (usual.body, usual.offset, usual.velocity) {
        out["target"] = target(*goal);
    }
    out
}

fn target(t: Target) -> Value {
    let Target { body, offset, velocity } = t;
    json!({ "body": name(body), "offset": vec3(offset), "velocity": vec3(velocity) })
}

fn name(x: impl std::fmt::Debug) -> String {
    format!("{x:?}")
}

fn controls(i: ManualInput) -> Value {
    let ManualInput { throttle, rotate, translate, hold, full } = i;
    let mut out = json!({ "throttle": throttle, "rotate": vec3(rotate), "translate": vec3(translate), "hold": hold });
    // Written only when on, so that other saves stay as they were.
    if full {
        out["full"] = json!(true);
    }
    out
}

fn ship_state(s: VesselSnapshot) -> Value {
    let VesselSnapshot {
        epoch,
        max_accel,
        ticks,
        pos,
        vel,
        attitude,
        rates,
        ship,
        hold,
        orbit,
        axis,
        mode,
        input,
        assist,
        anchor,
        route,
        keeping,
        docking,
        fine,
        docked,
        leaving,
        refuelling,
        departing,
        failed,
    } = s;
    let Quat { w, x, y, z } = attitude;
    // The cargo follows from the trade.
    let Ship { id, dry_mass, propellant, exhaust_velocity, cargo: _ } = ship;
    let orbit = orbit.map(|o| {
        let Insertion { body, normal, radius } = o;
        json!({ "body": name(body), "normal": vec3(normal), "radius": radius })
    });
    let assist = assist.map(|a| {
        let Assist { aim, body, station } = a;
        let mut assist = json!({ "aim": name(aim), "body": name(body) });
        // Which station follows from the body. Written only when set, so that other saves stay as
        // they were.
        if station.is_some() {
            assist["station"] = json!(true);
        }
        assist
    });
    let route = route.map(|(p, goal)| {
        let mut route = json!({ "plan": plan(p), "target": target(goal) });
        // The station follows from the flight the journey began with. Written only when set, so
        // that other saves stay as they were.
        if let Some(Keeping { station, ahead }) = keeping {
            route["beside"] = json!(ahead);
            // No station orbits that high around an asteroid: this is a field.
            if station.radius() == crate::mining::ORBIT {
                route["field"] = json!(true);
            }
        }
        route
    });
    let mut out = json!({
        "epoch": epoch,
        "max_accel": max_accel,
        "ticks": ticks,
        "pos": vec3(pos),
        "vel": vec3(vel),
        "attitude": [w, x, y, z],
        "rates": vec3(rates),
        "dry_mass": dry_mass,
        "propellant": propellant,
        "exhaust_velocity": exhaust_velocity,
        "hold": hold.map(state),
        "orbit": orbit,
        "axis": axis.map(vec3),
        "mode": name(mode),
        "input": controls(input),
        "assist": assist,
        "route": route,
        "failed": failed,
    });
    // Written only for another ship, so that other saves stay as they were: without it the ship
    // is the Kestrel.
    if id != ShipId::Kestrel {
        out["ship"] = json!(id.code());
    }
    // Written only while on, so that other saves stay as they were. Its time is that of the ship.
    if let Some(point) = fine {
        out["fine"] = json!({ "pos": vec3(point.pos), "vel": vec3(point.vel) });
    }
    // The stations follow from the flight; the choice is written only if made, so that other saves
    // stay as they were.
    if anchor.choice != Choice::Auto {
        out["reference"] = json!(name(anchor.choice));
    }
    // The station follows from the flight the journey began with.
    if let Some(d) = docking {
        out["docking"] = json!({ "port": port_index(d), "align": d.align });
        let site = Site::of(&d.station);
        if site != Site::Harbor1 {
            out["docking"]["site"] = json!(name(site));
        }
        // Written only when set, so that other saves stay as they were.
        if let Some(Docked { since, offset, turn }) = docked {
            out["docking"]["docked"] =
                json!({ "since": since, "offset": vec3(offset), "turn": vec3(turn) });
        }
        if leaving {
            out["docking"]["leaving"] = json!(true);
        }
        if refuelling {
            out["docking"]["refuelling"] = json!(true);
        }
        if departing {
            out["docking"]["departing"] = json!(true);
        }
    }
    out
}

fn clock_state(c: ClockSnapshot) -> Value {
    let ClockSnapshot { epoch, ticks, remainder, level, paused, limit } = c;
    json!({
        "epoch": epoch,
        "ticks": ticks,
        "remainder": remainder,
        "level": level,
        "paused": paused,
        "limit": limit,
    })
}

fn burning_jets(a: Activity) -> Value {
    let Activity { main, rcs, turn } = a;
    json!({ "main": main, "rcs": vec3(rcs), "turn": vec3(turn) })
}

fn reading(r: Reading) -> Value {
    let Reading { time, angle, rate, aid, spin, hold, stick } = r;
    json!([time, angle, rate, aid, spin, hold, stick])
}

fn free_keys(s: Systems) -> Value {
    let Systems {
        yaw,
        thrusters,
        hold,
        throttle,
        boost,
        aim,
        engine,
        drill,
        guns,
        arrays,
        repaired,
    } = s;
    let mut keys = json!({
        "yaw": yaw,
        "thrusters": thrusters,
        "hold": hold,
        "throttle": throttle,
        "boost": boost,
        "aim": aim,
        "engine": engine,
    });
    // Only when set, so that saves from before stay as they were.
    for (key, on) in [("drill", drill), ("guns", guns), ("arrays", arrays), ("repaired", repaired)]
    {
        if on {
            keys[key] = true.into();
        }
    }
    keys
}

fn run(b: Burn) -> Value {
    let Burn { gained, goal, long, thrust, ticks, peak, end, rest } = b;
    json!({
        "gained": gained,
        "goal": goal,
        "long": long,
        "thrust": thrust,
        "ticks": ticks,
        "peak": peak,
        "end": end.map(name),
        "rest": rest,
    })
}

fn engine_state(e: &Engine) -> Value {
    let Engine { temperature, burn, quiet, idle, locked, finished } = e;
    json!({
        "temperature": temperature,
        "burn": burn.map(run),
        "quiet": quiet,
        "idle": idle,
        "locked": locked,
        "finished": finished.iter().map(|b| run(*b)).collect::<Vec<_>>(),
    })
}

fn failure(f: PlanFailure) -> Value {
    let PlanFailure { cause, replanning } = f;
    json!({ "cause": name(cause), "replanning": replanning })
}

fn refusal(r: Refusal) -> Value {
    let kind = |kind: &str| json!({ "kind": kind });
    match r {
        Refusal::Fuel(g) => json!({ "kind": "fuel", "g": g }),
        Refusal::Range(ship) => json!({ "kind": "range", "ship": ship.code() }),
        Refusal::Through(body) => json!({ "kind": "through", "body": name(body) }),
        Refusal::Here(destination) => {
            let mut out = kind("here");
            match destination {
                // As saves had it before planets and stations were told apart.
                Destination::Station(site) => out["site"] = json!(name(site)),
                Destination::Planet(body) => out["body"] = json!(name(body)),
                Destination::Field(field) => {
                    out["body"] = json!(name(field.body()));
                    out["field"] = json!(true);
                }
            }
            out
        }
        Refusal::ArrivalDate => kind("arrival"),
        Refusal::FromEarth => kind("from_earth"),
        Refusal::NoWay => kind("no_way"),
        Refusal::Aborted => kind("aborted"),
        Refusal::Laden => kind("laden"),
    }
}

// Reading

fn read_refusal(v: &Value) -> Result<Refusal, String> {
    Ok(match field(v, "kind")?.as_str() {
        Some("fuel") => Refusal::Fuel(match optional(v, "g")? {
            // The strongest of the ships.
            Some(_) => Some(num(v, "g", 0.05, 1.5)?),
            None => None,
        }),
        Some("range") => Refusal::Range(
            field(v, "ship")?.as_str().and_then(ShipId::from_code).ok_or_else(|| bad("refusal"))?,
        ),
        Some("through") => Refusal::Through(named(v, "body", &Body::ALL)?),
        Some("here") => Refusal::Here(match v.get("site") {
            Some(_) => Destination::Station(named(v, "site", &Site::ALL)?),
            None if v.get("field").is_some() => Destination::Field(
                crate::mining::FieldSite::at(named(v, "body", &Body::ALL)?)
                    .ok_or_else(|| bad("refusal"))?,
            ),
            None => Destination::Planet(named(v, "body", &Body::ALL)?),
        }),
        Some("arrival") => Refusal::ArrivalDate,
        Some("from_earth") => Refusal::FromEarth,
        Some("no_way") => Refusal::NoWay,
        Some("aborted") => Refusal::Aborted,
        Some("laden") => Refusal::Laden,
        _ => return Err(bad("refusal")),
    })
}

pub(crate) fn bad(key: &str) -> String {
    t!(format!("Spielstand: {key} ungültig"), format!("Save: {key} is invalid"))
}

pub(crate) fn field<'a>(v: &'a Value, key: &str) -> Result<&'a Value, String> {
    v.get(key)
        .ok_or_else(|| t!(format!("Spielstand: {key} fehlt"), format!("Save: {key} is missing")))
}

/// The field must be there, but may be `null`.
pub(crate) fn optional<'a>(v: &'a Value, key: &str) -> Result<Option<&'a Value>, String> {
    field(v, key).map(|x| (!x.is_null()).then_some(x))
}

fn within(x: &Value, key: &str, min: f64, max: f64) -> Result<f64, String> {
    x.as_f64().filter(|n| (min..=max).contains(n)).ok_or_else(|| bad(key))
}

pub(crate) fn num(v: &Value, key: &str, min: f64, max: f64) -> Result<f64, String> {
    within(field(v, key)?, key, min, max)
}

pub(crate) fn int(v: &Value, key: &str, max: u64) -> Result<u64, String> {
    field(v, key)?.as_u64().filter(|n| *n <= max).ok_or_else(|| bad(key))
}

fn flag(x: &Value, key: &str) -> Result<bool, String> {
    x.as_bool().ok_or_else(|| bad(key))
}

pub(crate) fn boolean(v: &Value, key: &str) -> Result<bool, String> {
    flag(field(v, key)?, key)
}

pub(crate) fn list<'a>(v: &'a Value, key: &str, max: usize) -> Result<&'a [Value], String> {
    let items = field(v, key)?.as_array().filter(|a| a.len() <= max);
    items.map(Vec::as_slice).ok_or_else(|| bad(key))
}

/// The value from `all` that has this name.
fn named<T: Copy + std::fmt::Debug>(v: &Value, key: &str, all: &[T]) -> Result<T, String> {
    let text = field(v, key)?.as_str();
    all.iter().copied().find(|x| Some(name(x).as_str()) == text).ok_or_else(|| bad(key))
}

pub(crate) fn read_vec3(x: &Value, key: &str, max: f64) -> Result<Vec3, String> {
    match x.as_array().map(Vec::as_slice) {
        Some([a, b, c]) => Ok(Vec3::new(
            within(a, key, -max, max)?,
            within(b, key, -max, max)?,
            within(c, key, -max, max)?,
        )),
        _ => Err(bad(key)),
    }
}

fn vector(v: &Value, key: &str, max: f64) -> Result<Vec3, String> {
    read_vec3(field(v, key)?, key, max)
}

fn date(v: &Value, key: &str) -> Result<f64, String> {
    // The clock rounds its limit up to a whole tick.
    num(v, key, from_date(1800, 1, 1), from_date(2050, 1, 1) + 1.0)
}

fn read_state(v: &Value) -> Result<State, String> {
    Ok(State { t: date(v, "t")?, pos: vector(v, "pos", MAX_POS)?, vel: vector(v, "vel", MAX_VEL)? })
}

fn read_config(v: &Value) -> Result<FlightConfig, String> {
    let destination = look::read_destination(v)
        .filter(|d| DESTINATIONS.contains(d))
        .ok_or_else(|| bad("destination"))?;
    Ok(FlightConfig {
        date: num(v, "date", -1e13, 1e13)?,
        g: num(v, "g", 1e-3, 10.0)?,
        destination,
    })
}

fn read_plan(v: &Value) -> Result<Plan, String> {
    let plan = Plan {
        start: read_state(field(v, "start")?)?,
        accel: num(v, "accel", 1e-3, MAX_ACCEL)?,
        flip_time: num(v, "flip_time", 0.0, 1e6)?,
        boost: vector(v, "boost", MAX_VEL)?,
        brake: vector(v, "brake", MAX_VEL)?,
        tilt: match v.get("tilt") {
            Some(_) => vector(v, "tilt", 1.0)?,
            None => Vec3::ZERO,
        },
    };
    let duration = plan.delta_v() / plan.accel + plan.flip_time;
    if duration > MAX_PLAN {
        return Err(bad("plan"));
    }
    Ok(plan)
}

fn read_flight(v: &Value) -> Result<Flight, String> {
    let config = read_config(field(v, "config")?)?;
    if !date_in_range(config.date) {
        return Err(bad("date"));
    }
    let plan = read_plan(field(v, "plan")?)?;
    let track = Track::from_plan_bounded(&plan, ATTEMPTS).ok_or_else(|| bad("plan"))?;
    let flight = Flight::from_track(config, plan, track).map_err(|_| bad("plan"))?;
    let Some(goal) = v.get("target") else {
        return Ok(flight);
    };
    let goal = read_target(goal)?;
    if goal.body != config.destination.body() {
        return Err(bad("target"));
    }
    Ok(flight.aimed(goal))
}

fn read_target(v: &Value) -> Result<Target, String> {
    Ok(Target {
        body: named(v, "body", &Body::ALL)?,
        offset: vector(v, "offset", 1e13)?,
        velocity: vector(v, "velocity", MAX_VEL)?,
    })
}

fn read_controls(v: &Value) -> Result<ManualInput, String> {
    Ok(ManualInput {
        throttle: num(v, "throttle", 0.0, 1.0)?,
        rotate: vector(v, "rotate", 10.0)?,
        translate: vector(v, "translate", 10.0)?,
        hold: boolean(v, "hold")?,
        full: v.get("full").map(|x| flag(x, "full")).transpose()?.unwrap_or(false),
    })
}

fn read_vessel(v: &Value, origin: &Flight) -> Result<VesselSnapshot, String> {
    let epoch = date(v, "epoch")?;
    let ticks = int(v, "ticks", MAX_TICKS)?;
    let t = epoch + ticks as f64 / f64::from(TICKS_PER_SECOND);
    if t > from_date(2050, 1, 1) + 1.0 {
        return Err(bad("ticks"));
    }
    let pos = vector(v, "pos", MAX_POS)?;
    // Inside a body there is no ship, and at its centre no gravity.
    if Body::ALL.into_iter().any(|b| (pos - b.position(t)).length() < 0.99 * b.min_radius()) {
        return Err(bad("pos"));
    }
    let attitude = match list(v, "attitude", 4)? {
        [w, x, y, z] => Quat {
            w: within(w, "attitude", -1.1, 1.1)?,
            x: within(x, "attitude", -1.1, 1.1)?,
            y: within(y, "attitude", -1.1, 1.1)?,
            z: within(z, "attitude", -1.1, 1.1)?,
        },
        _ => return Err(bad("attitude")),
    };
    let Quat { w, x, y, z } = attitude;
    if ((w * w + x * x + y * y + z * z) - 1.0).abs() > 1e-6 {
        return Err(bad("attitude"));
    }
    let orbit = |o: &Value| -> Result<Insertion, String> {
        let body = named(o, "body", &Body::ALL)?;
        let normal = vector(o, "normal", 1.1)?;
        if body == Body::Sun || (normal.length() - 1.0).abs() > 1e-6 {
            return Err(bad("orbit"));
        }
        let radius = match optional(o, "radius")? {
            Some(_) => Some(num(o, "radius", 1.0, 1e13)?),
            None => None,
        };
        Ok(Insertion { body, normal, radius })
    };
    let assist = |a: &Value| -> Result<Assist, String> {
        let body = named(a, "body", &Body::ALL)?;
        let station = match a.get("station") {
            Some(x) if flag(x, "station")? => {
                Some(station_of(origin, Site::at(body).ok_or_else(|| bad("station"))?))
            }
            _ => None,
        };
        Ok(Assist { aim: named(a, "aim", &Aim::ALL)?, body, station })
    };
    let route = |r: &Value| -> Result<(Plan, Target), String> {
        let target = read_target(field(r, "target")?)?;
        Ok((read_plan(field(r, "plan")?)?, target))
    };
    let mode = named(v, "mode", &MODES)?;
    let fine = |f: &Value| -> Result<State, String> {
        // Fine control is part of manual control outside docking mode.
        if mode != Mode::Manual || v.get("docking").is_some_and(|d| !d.is_null()) {
            return Err(bad("fine"));
        }
        Ok(State { t, pos: vector(f, "pos", MAX_POS)?, vel: vector(f, "vel", MAX_VEL)? })
    };
    let docking = |d: &Value| -> Result<Docking, String> {
        // Docking is part of manual control.
        if mode != Mode::Manual {
            return Err(bad("docking"));
        }
        let site = match d.get("site") {
            Some(_) => named(d, "site", &Site::ALL)?,
            None => Site::Harbor1,
        };
        let ports = site.ports();
        let port = ports[int(d, "port", ports.len() as u64 - 1)? as usize];
        let station = station_of(origin, site);
        Ok(Docking { station, port, align: boolean(d, "align")?, ship: read_ship(v)? })
    };
    let id = read_ship(v)?;
    let mut snapshot = VesselSnapshot {
        epoch,
        max_accel: num(v, "max_accel", 1e-3, MAX_ACCEL)?,
        ticks,
        pos,
        vel: vector(v, "vel", MAX_VEL)?,
        attitude,
        rates: vector(v, "rates", 100.0)?,
        ship: Ship {
            id,
            dry_mass: num(v, "dry_mass", 1.0, 1e12)?,
            propellant: num(v, "propellant", 0.0, 1e12)?,
            exhaust_velocity: num(v, "exhaust_velocity", 1.0, sim::C)?,
            cargo: 0.0,
        },
        hold: optional(v, "hold")?
            .map(|h| {
                let h = read_state(h)?;
                if h.t <= t { Ok(h) } else { Err(bad("hold")) }
            })
            .transpose()?,
        orbit: optional(v, "orbit")?.map(orbit).transpose()?,
        axis: optional(v, "axis")?.map(|a| read_vec3(a, "axis", 1.1)).transpose()?,
        mode,
        input: read_controls(field(v, "input")?)?,
        assist: optional(v, "assist")?.map(assist).transpose()?,
        anchor: Anchor {
            choice: match v.get("reference") {
                Some(_) => named(v, "reference", &[Choice::Auto, Choice::Orbit, Choice::Station])?,
                None => Choice::Auto,
            },
            ..Anchor::default()
        },
        route: optional(v, "route")?.map(route).transpose()?,
        keeping: None,
        docking: v.get("docking").filter(|x| !x.is_null()).map(docking).transpose()?,
        fine: v.get("fine").filter(|x| !x.is_null()).map(fine).transpose()?,
        docked: None,
        leaving: false,
        refuelling: false,
        departing: false,
        failed: boolean(v, "failed")?,
    };
    if let (Some((_, goal)), Some(r)) = (snapshot.route, v.get("route"))
        && r.get("beside").is_some()
    {
        // A field is marked, as it shares its body with a station.
        let station = match r.get("field") {
            Some(x) if flag(x, "field")? => {
                let field = crate::mining::FieldSite::at(goal.body).ok_or_else(|| bad("field"))?;
                crate::mining::anchor(origin, field)
            }
            _ => station_of(origin, Site::at(goal.body).ok_or_else(|| bad("beside"))?),
        };
        let ahead = num(r, "beside", -1e6, 1e6)?;
        snapshot.keeping = Some(Keeping { station, ahead });
    }
    if let (Some(docking), Some(d)) = (snapshot.docking, v.get("docking")) {
        read_clamps(d, docking, &mut snapshot)?;
    }
    Ok(snapshot)
}

/// What the clamps of `docking` add to a ship.
fn read_clamps(d: &Value, docking: Docking, s: &mut VesselSnapshot) -> Result<(), String> {
    let set = |key| d.get(key).map(|x| flag(x, key)).transpose().map(|x| x.unwrap_or(false));
    s.leaving = set("leaving")?;
    s.refuelling = set("refuelling")?;
    s.departing = set("departing")?;
    if s.departing && d.get("docked").is_some() {
        return Err(bad("departing"));
    }
    if let Some(x) = d.get("docked") {
        let docked = Docked {
            since: int(x, "since", s.ticks)?,
            offset: vector(x, "offset", MAX_CAUGHT)?,
            turn: vector(x, "turn", DOCK_ANGLE + SAME_PLACE)?,
        };
        if docked.turn.length() > DOCK_ANGLE + SAME_PLACE || s.leaving {
            return Err(bad("docked"));
        }
        // Only a ship that really is where the clamps hold it.
        let t = s.epoch + s.ticks as f64 / f64::from(TICKS_PER_SECOND);
        let held = |docking: &Docking| {
            let (at, attitude) = docked.pose(docking, s.ticks, t);
            (s.pos - at.pos).length() <= SAME_PLACE
                && (s.vel - at.vel).length() <= SAME_PLACE
                && s.attitude.angle_to(attitude) <= SAME_PLACE
                && s.rates == Vec3::ZERO
        };
        if !held(&docking) {
            if !former(docking).is_some_and(|old| held(&old)) {
                return Err(bad("docked"));
            }
            // The port has moved since: the ship moves with it.
            let (at, attitude) = docked.pose(&docking, s.ticks, t);
            (s.pos, s.vel, s.attitude) = (at.pos, at.vel, attitude);
        }
        s.docked = Some(docked);
    }
    // Only a secured ship takes on propellant, and only while there is room.
    let secured = s.docked.is_some_and(|d| s.ticks - d.since >= sim::docking::PULL_IN);
    if s.refuelling && !(secured && s.ship.propellant < s.ship.id.spec().tank) {
        return Err(bad("refuelling"));
    }
    Ok(())
}

/// `docking` with its port where it was before the station got its present model.
fn former(docking: Docking) -> Option<Docking> {
    let site = Site::of(&docking.station);
    let index = site.ports().iter().position(|p| *p == docking.port)?;
    Some(Docking { port: *site.former_ports().get(index)?, ..docking })
}

/// The ship of the save: the Kestrel where nothing is said.
fn read_ship(v: &Value) -> Result<ShipId, String> {
    let Some(x) = v.get("ship") else { return Ok(ShipId::Kestrel) };
    let code = x.as_str().ok_or_else(|| bad("ship"))?;
    ShipId::from_code(code).ok_or_else(|| {
        // Foreign input: not more than a few characters of it are shown.
        let name: String = code.chars().filter(|c| !c.is_control()).take(24).collect();
        t!(
            format!("Spielstand: unbekanntes Schiff „{name}“"),
            format!("Save: unknown ship \"{name}\"")
        )
    })
}

fn read_clock(v: &Value) -> Result<ClockSnapshot, String> {
    let epoch = date(v, "epoch")?;
    // In a voyage the clock always has a limit: the end of the orbit data.
    let limit = int(v, "limit", MAX_TICKS)?;
    if epoch + limit as f64 / f64::from(TICKS_PER_SECOND) > from_date(2050, 1, 1) + 1.0 {
        return Err(bad("limit"));
    }
    let remainder = num(v, "remainder", 0.0, 1.0)?;
    if remainder >= 1.0 {
        return Err(bad("remainder"));
    }
    Ok(ClockSnapshot {
        epoch,
        ticks: int(v, "ticks", limit)?,
        remainder,
        level: int(v, "level", sim::clock::WARP_LEVELS.len() as u64 - 1)? as usize,
        paused: boolean(v, "paused")?,
        limit: Some(limit),
    })
}

fn read_jets(v: &Value) -> Result<Activity, String> {
    Ok(Activity {
        main: num(v, "main", 0.0, 1.0)?,
        rcs: vector(v, "rcs", 1e6)?,
        turn: vector(v, "turn", 1e6)?,
    })
}

fn read_reading(v: &Value) -> Result<Reading, String> {
    let n = |x| within(x, "readings", -1e12, 1e12);
    let b = |x| flag(x, "readings");
    match v.as_array().map(Vec::as_slice) {
        Some([time, angle, rate, aid, spin, hold, stick]) => Ok(Reading {
            time: n(time)?,
            angle: n(angle)?,
            rate: n(rate)?,
            aid: b(aid)?,
            spin: n(spin)?,
            hold: b(hold)?,
            stick: b(stick)?,
        }),
        _ => Err(bad("readings")),
    }
}

fn read_keys(v: &Value) -> Result<Systems, String> {
    Ok(Systems {
        yaw: boolean(v, "yaw")?,
        thrusters: boolean(v, "thrusters")?,
        hold: boolean(v, "hold")?,
        throttle: boolean(v, "throttle")?,
        boost: boolean(v, "boost")?,
        aim: boolean(v, "aim")?,
        engine: boolean(v, "engine")?,
        // Saves from before the chapter about the guns have neither.
        drill: v.get("drill").is_some() && boolean(v, "drill")?,
        guns: v.get("guns").is_some() && boolean(v, "guns")?,
        arrays: v.get("arrays").is_some() && boolean(v, "arrays")?,
        repaired: v.get("repaired").is_some() && boolean(v, "repaired")?,
    })
}

fn read_run(v: &Value) -> Result<Burn, String> {
    Ok(Burn {
        gained: num(v, "gained", 0.0, MAX_VEL)?,
        goal: num(v, "goal", 0.0, MAX_VEL)?,
        long: boolean(v, "long")?,
        thrust: num(v, "thrust", 0.0, 1.0)?,
        ticks: int(v, "ticks", MAX_TICKS)?,
        peak: num(v, "peak", -300.0, 1e5)?,
        end: optional(v, "end")?.map(|_| named(v, "end", &ENDS)).transpose()?,
        rest: boolean(v, "rest")?,
    })
}

fn read_failure(v: &Value) -> Result<PlanFailure, String> {
    Ok(PlanFailure { cause: named(v, "cause", &CAUSES)?, replanning: boolean(v, "replanning")? })
}

fn read_engine(v: &Value) -> Result<Engine, String> {
    Ok(Engine {
        temperature: num(v, "temperature", -300.0, 1e5)?,
        burn: optional(v, "burn")?.map(read_run).transpose()?,
        quiet: int(v, "quiet", MAX_TICKS)?,
        idle: int(v, "idle", MAX_TICKS)?,
        locked: boolean(v, "locked")?,
        finished: list(v, "finished", READINGS)?.iter().map(read_run).collect::<Result<_, _>>()?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The lean of a plan that goes round something is saved; a plan without one writes none, as
    /// saves had it before.
    #[test]
    fn the_lean_of_a_plan_is_saved() {
        let start = State { t: 1e9, pos: Vec3::new(1e11, 2e10, 0.0), vel: Vec3::Z };
        let straight = Plan {
            start,
            accel: 3.0,
            flip_time: 120.0,
            boost: Vec3::new(1e4, 0.0, 0.0),
            brake: Vec3::new(-1e4, 0.0, 0.0),
            tilt: Vec3::ZERO,
        };
        assert!(plan(straight).get("tilt").is_none());
        for tilt in [Vec3::ZERO, Vec3::new(0.0, -0.05, 0.12)] {
            let leaning = Plan { tilt, ..straight };
            let read = read_plan(&plan(leaning)).unwrap();
            assert_eq!((read.tilt, read.boost, read.brake), (tilt, leaning.boost, leaning.brake));
        }
    }
}
