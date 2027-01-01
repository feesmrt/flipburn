//! The free game after the prologue: the way into it, saves, the limit of the emergency
//! autopilot, practices and the player's guns.

use mission::{
    Controls, Destination, Flight, FlightConfig, Stage, Systems, Voyage,
    defence::{Frequency, Gunner, RockView},
    station::Site,
    voyage::{EMERGENCY_G, LIMIT_HINT},
};
use serde_json::Value;
use sim::{Aim, Mode, Pilot, Vec3, time::from_date};
use std::{sync::Arc, thread, time::Duration};

const HARBOR: Destination = Destination::Station(Site::Harbor1);
const DEPOT: Destination = Destination::Station(Site::Depot2);
const DAY: f64 = 86_400.0;

/// An attitude controller that turns gently.
#[derive(Debug)]
struct Steady;

impl Pilot for Steady {
    fn steer(&self, angle: f64, rate: f64) -> Option<f64> {
        Some((0.5 * angle - 1.5 * rate).clamp(-1.0, 1.0))
    }
}

/// A fire control that takes the rock first to hit, leads it and always fires.
#[derive(Debug)]
struct Player;

impl Gunner for Player {
    fn choose(&self, rocks: &[RockView]) -> Option<usize> {
        let mut coming = rocks.iter().enumerate().filter(|(_, r)| r.miss.is_some_and(|m| m < 50.0));
        let first = coming.by_ref().min_by(|a, b| a.1.time.total_cmp(&b.1.time));
        first.map(|(i, _)| i)
    }
    fn aim(&self, rock: &RockView) -> Option<Vec3> {
        Some(rock.position + rock.velocity * (rock.position.length() / 1500.0))
    }
    fn fire(&self, _: &RockView, error: f64) -> bool {
        error < 0.01
    }
}

fn systems(solved: bool) -> Systems {
    Systems {
        yaw: true,
        thrusters: true,
        hold: true,
        throttle: true,
        boost: true,
        aim: true,
        engine: true,
        drill: true,
        guns: solved,
        arrays: true,
        repaired: true,
    }
}

/// The prologue as it stands when chapter 4 has just been solved.
fn prologue() -> Voyage {
    let config = FlightConfig { date: from_date(2035, 9, 10), g: 0.3, destination: DEPOT };
    let mut v = Voyage::new(Flight::new(config).unwrap());
    v.start_outage();
    v.set_systems(Some(systems(false)));
    v.set_pilot(Some(Arc::new(Steady)));
    v
}

fn open() -> Voyage {
    let mut v = prologue();
    v.open_up();
    v
}

fn warp(v: &mut Voyage, level: u32) {
    for _ in 0..12 {
        if v.clock().warp() < level {
            v.faster();
        } else if v.clock().warp() > level {
            v.slower();
        }
    }
}

fn wait(v: &mut Voyage) {
    for _ in 0..24_000 {
        if !v.is_replanning() && !v.is_planning() {
            return;
        }
        thread::sleep(Duration::from_millis(5));
        v.advance(0.0);
    }
    panic!("planning does not end");
}

fn fly_to(v: &mut Voyage, t: f64) {
    for level in [100_000_u32, 10_000, 1_000, 100, 10, 1] {
        warp(v, level);
        while t - v.clock().time() > f64::from(level) * 0.25 {
            v.advance(0.25);
            assert!(v.crash().is_none() && !v.clock().at_limit(), "{:?}", v.crash());
        }
    }
    while v.clock().time() < t {
        v.advance(1.0 / 64.0);
    }
}

/// Everything that decides how the flight goes on.
fn bits(v: &Voyage) -> (u64, [u64; 7], Vec3, Vec3) {
    let s = v.vessel().state();
    let q = v.vessel().attitude();
    let numbers = [v.clock().time(), v.vessel().ship().propellant, s.pos.x, q.w, q.x, q.y, q.z];
    (v.vessel().ticks(), numbers.map(f64::to_bits), s.pos, s.vel)
}

fn reload(v: &Voyage) -> Voyage {
    let text = v.to_json().expect("a save").to_string();
    let save: Value = serde_json::from_str(&text).unwrap();
    let mut back = Voyage::from_json(&save).unwrap();
    // As the game does after loading.
    back.set_systems(v.systems());
    back.set_pilot(Some(Arc::new(Steady)));
    back
}

#[test]
fn opening_up_keeps_ship_clock_and_propellant() {
    let mut v = prologue();
    v.pending.g = 0.3;
    warp(&mut v, 100);
    for _ in 0..200 {
        v.advance(0.1);
    }
    let before = bits(&v);
    assert!(v.learning() && v.story() && v.autopilot_limit().is_none());
    v.open_up();
    assert_eq!(bits(&v), before);
    assert_eq!(v.stage(), Stage::Open);
    assert!(!v.learning() && v.story());
    assert_eq!((v.autopilot_limit(), v.pending.g), (Some(EMERGENCY_G), EMERGENCY_G));
    // The programs still fly the ship.
    assert!(v.attitude_failed());
    // The state to return to after a crash is the one of this moment.
    v.press_restart();
    v.press_restart();
    assert_eq!((v.stage(), bits(&v).1[1]), (Stage::Open, before.1[1]));
}

#[test]
fn a_save_goes_on_identically_at_another_frame_rate() {
    let mut v = open();
    v.autopilot();
    wait(&mut v);
    warp(&mut v, 1_000);
    for _ in 0..100 {
        v.advance(0.1);
    }
    let mut back = reload(&v);
    assert_eq!(back.stage(), Stage::Open);
    assert_eq!(bits(&back), bits(&v));
    let end = v.clock().time() + 0.5 * DAY;
    fly_to(&mut v, end);
    warp(&mut back, 1_000);
    while end - back.clock().time() > 40.0 {
        back.advance(1.0 / 30.0);
    }
    fly_to(&mut back, end);
    assert_eq!(bits(&back), bits(&v));
}

#[test]
fn saves_from_before_say_only_outage() {
    for (v, stage) in [(prologue(), Stage::Outage), (open(), Stage::Open)] {
        let mut save = v.to_json().unwrap();
        assert_eq!(Voyage::from_json(&save).unwrap().stage(), stage);
        // A save from before knows nothing of the free game.
        save.as_object_mut().unwrap().remove("open");
        let before = if stage == Stage::Open { Stage::Free } else { stage };
        assert_eq!(Voyage::from_json(&save).unwrap().stage(), before);
    }
}

#[test]
fn the_emergency_autopilot_keeps_to_its_limit() {
    // A plan of the prologue has 0.3 g: P plans anew within the limit.
    let mut v = prologue();
    assert_eq!(v.flight().config.g, 0.3);
    v.open_up();
    v.autopilot();
    wait(&mut v);
    assert_eq!(v.mode(), Mode::Autopilot);
    assert!(v.flight().config.g <= EMERGENCY_G, "{}", v.flight().config.g);
    fly_to(&mut v, from_date(2035, 9, 10) + 0.2 * DAY);
    assert!(v.thrust_g() <= EMERGENCY_G * 1.000_001, "{}", v.thrust_g());

    // The keys for the thrust stop there and say so.
    v.step_thrust(50);
    assert_eq!(v.pending.g, EMERGENCY_G);
    assert_eq!(v.hint(), Some(LIMIT_HINT));
    v.step_thrust(-1);
    assert!(v.pending.g < EMERGENCY_G);

    // Nor does a setting made some other way get through, on a new leg or a new journey.
    v.pending.g = 0.5;
    v.pending.destination = HARBOR;
    let mut again = reload(&v);
    assert!(again.pending.g <= EMERGENCY_G);
    again.press_fresh();
    again.press_fresh();
    wait(&mut again);
    assert!(again.flight().config.g <= EMERGENCY_G);
    assert_eq!(again.stage(), Stage::Open);
}

/// A test pilot with the thruster keys only: the nose is lined up, then the hatch flies 60 m in
/// front of the port, up to 1 m and gently into it.
fn dock(v: &mut Voyage) {
    let dt = 0.125;
    let mut time = 0.0;
    while v.docking().unwrap().1.turn.length() > 0.5_f64.to_radians() {
        v.control(Controls::default(), dt);
        v.advance(dt);
        time += dt;
        assert!(time < 300.0, "does not line up");
    }
    let mut last: Option<Vec3> = None;
    let mut ahead = 60.0;
    while !v.docked() {
        assert!(time < 3000.0, "no contact: {:?}", v.docking());
        let r = v.docking().unwrap().1;
        // Lined up, the port axis is +Y of the ship.
        let error = r.offset + Vec3::new(0.0, ahead, 0.0);
        let speed = last.map_or(Vec3::ZERO, |l| (l - r.offset) * (1.0 / dt));
        last = Some(r.offset);
        if error.length() < 1.0 && speed.length() < 0.1 {
            ahead = if ahead > 1.0 { 1.0 } else { -0.5 };
        }
        // Gently towards the port, and straight.
        let most = if ahead > 1.0 { 3.0 } else { 0.08 };
        let key = |e: f64, u: f64| {
            let wanted = (0.05 * e.abs()).sqrt().min(most);
            if e.abs() > 0.05 && u * e.signum() < wanted - 0.01 {
                e.signum()
            } else if u * e.signum() > wanted + 0.03 {
                -e.signum()
            } else {
                0.0
            }
        };
        let translate =
            Vec3::new(key(error.x, speed.x), key(error.y, speed.y), key(error.z, speed.z));
        v.control(Controls { translate, ..Controls::default() }, dt);
        v.advance(dt);
        time += dt;
    }
}

#[test]
fn flights_of_the_emergency_autopilot_arrive_and_one_can_dock() {
    for date in [from_date(2035, 9, 10), from_date(2036, 3, 1), from_date(2037, 1, 15)] {
        let config = FlightConfig { date, g: 0.3, destination: DEPOT };
        let mut v = Voyage::new(Flight::new(config).unwrap());
        v.start_outage();
        v.set_systems(Some(systems(false)));
        v.set_pilot(Some(Arc::new(Steady)));
        v.open_up();
        v.set_swarms(Frequency::Off);
        v.pending.destination = DEPOT;
        v.press_restart();
        v.press_fresh();
        v.press_fresh();
        wait(&mut v);
        v.autopilot();
        wait(&mut v);
        assert!(v.flight().config.g <= EMERGENCY_G);
        let arrival = v.flight().config.date + v.flight().plan.duration();
        fly_to(&mut v, arrival + 600.0);
        assert!(v.vessel().arrived());
        v.toggle_docking();
        assert!(v.vessel().docking().is_some(), "{:?}", v.hint().map(|h| h.get()));
        v.aim(Aim::Target);
        dock(&mut v);
        assert!(v.docked(), "{date}");
    }
}

#[test]
fn a_practice_leaves_hull_and_rounds_as_before() {
    let mut v = open();
    v.set_systems(Some(systems(true)));
    v.set_swarms(Frequency::Rare);
    let before = |v: &Voyage| {
        let d = v.defence();
        (d.hull(), d.ammunition(), d.automatic())
    };
    let start = before(&v);
    let held = |v: &Voyage| {
        let save = v.to_json().unwrap();
        ["hull", "ammunition", "automatic"].map(|key| save["defence"][key].clone())
    };
    let saved = held(&v);
    assert!(v.start_drill(3, Some(Arc::new(Player))));
    for _ in 0..80 {
        v.advance(0.25);
    }
    assert!(v.defence().drilling());
    // A save during the practice holds what was there before.
    assert_eq!(held(&v), saved);
    for _ in 0..2_000 {
        v.advance(0.25);
    }
    assert!(!v.defence().drilling());
    assert!(v.take_drill_report().is_some());
    assert_eq!(before(&v), start);
}

#[test]
fn the_players_program_fires_at_a_real_swarm() {
    let mut v = open();
    v.set_systems(Some(systems(true)));
    v.set_gunner(Some(Arc::new(Player)));
    v.set_swarms(Frequency::Often);
    v.autopilot();
    wait(&mut v);
    let rounds = v.defence().ammunition();
    warp(&mut v, 1_000);
    for _ in 0..40_000 {
        v.advance(0.25);
        if v.defence().ammunition() < rounds {
            break;
        }
    }
    assert!(v.defence().running() && !v.defence().drilling());
    assert!(v.defence().ammunition() < rounds, "no shot");
    // A save in the middle of it goes on identically.
    let mut back = reload(&v);
    back.set_gunner(Some(Arc::new(Player)));
    warp(&mut v, 1);
    warp(&mut back, 1);
    for _ in 0..640 {
        v.advance(1.0 / 64.0);
        back.advance(1.0 / 64.0);
    }
    assert_eq!(v.to_json(), back.to_json());
}

#[test]
fn without_the_defence_no_swarms_come() {
    let mut v = open();
    v.set_swarms(Frequency::Often);
    // The guns are there, but only by hand.
    assert!(v.armed() && !v.defended() && !v.practice_alarm());
    let before = v.defence().automatic();
    v.toggle_automatic();
    assert_eq!(v.defence().automatic(), before);
    v.autopilot();
    wait(&mut v);
    warp(&mut v, 1_000);
    for _ in 0..4_000 {
        v.advance(0.25);
        assert!(!v.defence().running());
    }
}

#[test]
fn free_flight_is_as_it_was() {
    let config = FlightConfig { date: from_date(2035, 9, 10), g: 0.3, destination: DEPOT };
    let mut v = Voyage::new(Flight::new(config).unwrap());
    assert_eq!(v.stage(), Stage::Free);
    assert!(!v.story() && !v.learning() && v.autopilot_limit().is_none());
    v.open_up();
    assert_eq!(v.stage(), Stage::Free);
    v.step_thrust(50);
    assert!(v.pending.g > EMERGENCY_G && v.hint().is_none());
    assert!(!v.start_drill(1, None));
}
