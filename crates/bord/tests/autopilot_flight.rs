//! The model solution of the autopilot: it passes its trial and flies the real voyage.

use bord::autopilot::{MAIN, build_program};
use mission::{
    Controls, Destination, Voyage,
    autopilot::{self, AutopilotProgram, Offer, trial},
    captain,
    station::Site,
};
use serde_json::Value;
use sim::{Mode, ShipId};
use std::{
    sync::{Arc, OnceLock},
    time::Duration,
};

const MODEL: &str = include_str!("../models/autopilot.rs");

fn build(source: &str, ship: ShipId) -> (Arc<dyn AutopilotProgram>, trial::Report) {
    build_program(&[(MAIN, source)], ship).unwrap_or_else(|(e, _)| panic!("{e:?}"))
}

#[test]
fn the_model_passes_its_trial_with_every_ship() {
    for ship in ShipId::ALL {
        let start = std::time::Instant::now();
        let (_, report) = build(MODEL, *ship);
        println!("{ship:?}: {:.1} s {report:?}", start.elapsed().as_secs_f64());
        assert!(report.passed(), "{ship:?}: {report:?}");
    }
}

#[test]
fn the_simple_law_passes_without_looking_for_obstacles_and_with_less_thrust() {
    // Without the two places that look at obstacles.
    let find = |text: &str| MODEL.find(text).unwrap_or_else(|| panic!("{text}"));
    let (escape, aim) = (find("        // Flying towards"), find("        // Where to"));
    let (dodge, end) = (find("        if let Some(body)"), find("        let error = to"));
    let plain = format!("{}{}{}", &MODEL[..escape], &MODEL[aim..dodge], &MODEL[end..])
        .replace("let mut to", "let to");
    for cruise in ["0.05", "0.1", "0.2"] {
        let new = format!("const CRUISE: f64 = {cruise};");
        let source = plain.replace("const CRUISE: f64 = 0.1;", &new);
        let (_, report) = build(&source, ShipId::Kestrel);
        println!("{cruise}: {report:?}");
        assert!(report.passed(), "{cruise}: {report:?}");
    }
}

fn model() -> Arc<dyn AutopilotProgram> {
    static PROGRAM: OnceLock<Arc<dyn AutopilotProgram>> = OnceLock::new();
    PROGRAM.get_or_init(|| build(MODEL, ShipId::Kestrel).0).clone()
}

/// The free game docked at Harbor 1; with `own` the program is offered and switched on.
fn voyage(own: Option<Arc<dyn AutopilotProgram>>) -> Voyage {
    let mut v = captain::trial::world(ShipId::Kestrel).unwrap();
    if let Some(program) = own {
        v.set_autopilot_program(Offer::Ready(program));
        v.toggle_own_autopilot();
        assert!(v.own_autopilot_on());
    }
    v
}

const DAY: u64 = 86_400 * 64;

/// One frame at the highest warp up to `most`, never past `tick`: short of it the warp is 1x.
fn frame(v: &mut Voyage, dt: f64, most: u32, tick: u64) {
    let left = tick.saturating_sub(v.clock().ticks()) as f64;
    let dt = if left > dt * 64.0 * f64::from(most) + 1.0 {
        if v.clock().warp() < most {
            v.faster();
        }
        while v.clock().warp() > most {
            v.slower();
        }
        dt
    } else {
        for _ in 0..8 {
            v.slower();
        }
        ((left - 0.999).max(0.001) / 64.0).min(0.1)
    };
    v.control(Controls::default(), dt);
    v.advance(dt);
    assert!(v.crash().is_none(), "{:?}", v.crash());
    if v.is_replanning() {
        std::thread::sleep(Duration::from_millis(1));
    }
}

fn arrived(v: &Voyage) -> bool {
    !v.own_flying() && !v.departing() && !v.is_replanning() && v.vessel().arrived()
}

/// Distance in m and speed in m/s to the place beside the station.
fn off(v: &Voyage, site: Site) -> (f64, f64) {
    let ship = v.vessel().state();
    let there = autopilot::destination(&v.station(site), ship.t);
    ((ship.pos - there.pos).length(), (ship.vel - there.vel).length())
}

/// Flies to `site` and says how long it took, days, and what it cost, t.
fn leg(v: &mut Voyage, site: Site) -> (f64, f64) {
    let (start, fuel) = (v.clock().ticks(), v.vessel().ship().propellant);
    v.fly_there(Destination::Station(site));
    for _ in 0..4_000_000 {
        if v.clock().warp() < 100_000 {
            v.faster();
        }
        v.advance(1.0 / 60.0);
        assert!(v.crash().is_none(), "{:?}", v.crash());
        if let Some(error) = v.error() {
            // The built-in autopilot refuses what the tank cannot do: lower thrust.
            println!("{site:?}: {error}");
            v.step_thrust(-1);
            v.fly_there(Destination::Station(site));
        }
        if v.is_replanning() {
            std::thread::sleep(Duration::from_millis(1));
        }
        if arrived(v) && v.clock().ticks() > start + 64 {
            let days = (v.clock().ticks() - start) as f64 / DAY as f64;
            return (days, (fuel - v.vessel().ship().propellant) / 1e3);
        }
    }
    panic!("never arrives at {site:?}: {:?} {:?}", v.own_line(), off(v, site));
}

#[test]
fn the_real_voyage_to_the_stations_and_back_beside_the_built_in_autopilot() {
    for own in [true, false] {
        let mut v = voyage(own.then(model));
        for site in [Site::Depot2, Site::Harbor1, Site::CeresPort] {
            let (days, fuel) = leg(&mut v, site);
            let (distance, speed) = off(&v, site);
            let who = if own { "own" } else { "built-in" };
            println!("{who} {site:?}: {days:.2} d, {fuel:.1} t, {distance:.0} m, {speed:.2} m/s");
            assert!(distance < 5000.0 && speed < 5.0, "{distance} {speed}");
            assert_eq!(v.mode(), Mode::Autopilot);
            // The built-in autopilot holds the place from here on.
            let tick = v.clock().ticks() + DAY;
            while v.clock().ticks() < tick {
                frame(&mut v, 1.0 / 30.0, 10_000, tick);
            }
            let (distance, speed) = off(&v, site);
            assert!(distance < 5000.0 && speed < 5.0, "held: {distance} {speed}");
        }
    }
}

/// The save without what belongs to the frames rather than to the flight.
fn save(v: &Voyage) -> Value {
    let mut out = v.to_json().unwrap();
    for key in ["clock", "trail", "next_trail", "prediction"] {
        out.as_object_mut().unwrap().remove(key);
    }
    if let Some(run) = out["autopilot"]["run"].as_object_mut() {
        run.remove("warp");
    }
    out
}

fn load(v: &Voyage) -> Voyage {
    let json = serde_json::to_string(&v.to_json().unwrap()).unwrap();
    let mut loaded = Voyage::from_json(&serde_json::from_str(&json).unwrap()).unwrap();
    loaded.set_autopilot_program(Offer::Ready(model()));
    loaded
}

#[test]
fn the_same_at_every_frame_rate_and_warp_and_after_saving_in_the_middle() {
    let start = {
        let mut v = voyage(Some(model()));
        v.fly_there(Destination::Station(Site::Depot2));
        v
    };
    let end = start.clock().ticks() + 9 * DAY;
    let run = |dt: f64, most: u32, save_every: Option<u64>| {
        let mut v = voyage(Some(model()));
        v.fly_there(Destination::Station(Site::Depot2));
        let mut next = v.clock().ticks();
        let mut loads = 0;
        for _ in 0..4_000_000 {
            if v.clock().ticks() >= end {
                break;
            }
            frame(&mut v, dt, most, end);
            if let Some(every) = save_every
                && v.clock().ticks() >= next + every
            {
                next = v.clock().ticks();
                v = load(&v);
                loads += 1;
            }
        }
        assert!(arrived(&v), "{:?}", v.own_line());
        println!("{dt:.4} s x{most}: {loads} loads");
        save(&v)
    };
    let expected = run(1.0 / 60.0, 100_000, None);
    assert_eq!(run(1.0 / 23.0, 10_000, None), expected);
    assert_eq!(run(0.1, 100_000, Some(DAY / 3 + 7)), expected);
}

#[test]
fn any_steering_takes_the_ship_back_at_once() {
    let mut v = voyage(Some(model()));
    v.fly_there(Destination::Station(Site::Depot2));
    let tick = v.clock().ticks() + DAY / 24;
    while v.clock().ticks() < tick {
        frame(&mut v, 1.0 / 60.0, 1000, tick);
    }
    assert!(v.own_flying());
    assert_eq!(v.mode(), Mode::Program);
    assert!(v.vessel().main_engine() > 0.0);
    let steer = Controls { rotate: sim::Vec3::new(1.0, 0.0, 0.0), ..Controls::default() };
    v.control(steer, 1.0 / 60.0);
    assert!(!v.own_flying());
    assert_eq!(v.mode(), Mode::Manual);
    v.advance(1.0 / 60.0);
    assert_eq!(v.vessel().main_engine(), 0.0);
}

#[test]
fn an_impact_is_found_at_every_warp() {
    // Straight at the Earth, whatever the destination.
    let diver = "use crate::*; pub struct Autopilot; impl Autopilot {\n\
        pub fn new() -> Self { Autopilot }\n\
        pub fn step(&mut self, ship: &Ship) -> Order {\n\
        Order::Burn { along: ship.gravity, g: 0.5, seconds: 10.0 } } }";
    let (program, report) = build(diver, ShipId::Kestrel);
    assert!(matches!(report.failure, Some(trial::Failure::Crash(_))), "{report:?}");
    let mut hits = Vec::new();
    for most in [100, 100_000] {
        let mut v = voyage(Some(program.clone()));
        v.fly_there(Destination::Station(Site::Depot2));
        for _ in 0..4_000_000 {
            if v.crash().is_some() {
                break;
            }
            if v.clock().warp() < most {
                v.faster();
            }
            v.advance(1.0 / 60.0);
        }
        assert!(v.crash().is_some(), "x{most}");
        assert!(!v.own_flying());
        hits.push(v.vessel().impact());
    }
    assert_eq!(hits[0], hits[1]);
}

#[test]
fn the_captain_makes_a_round_with_the_own_autopilot() {
    const CAPTAIN: &str = include_str!("../models/captain.rs");
    let (trader, _) =
        bord::captain::build_program(&[(bord::captain::MAIN, CAPTAIN)], ShipId::Kestrel)
            .unwrap_or_else(|e| panic!("{:?}", e.0));
    let mut v = voyage(Some(model()));
    v.set_captain_program(captain::Offer::Ready(trader));
    v.toggle_captain();
    assert!(v.captain_active());
    let end = v.clock().ticks() + 30 * DAY;
    let (mut own_flights, mut flying) = (0, false);
    while v.clock().ticks() < end {
        if v.clock().warp() < 100_000 {
            v.faster();
        }
        v.advance(1.0 / 30.0);
        assert!(v.crash().is_none(), "{:?}", v.crash());
        assert!(v.captain_active(), "{:?} {:?}", v.captain_notice(), v.captain_line());
        if v.is_replanning() {
            std::thread::sleep(Duration::from_millis(1));
        }
        own_flights += u32::from(v.own_flying() && !flying);
        flying = v.own_flying();
    }
    // Every flight was the own one, and it traded at both ends.
    let places: Vec<String> = v.captain_log().iter().map(mission::captain::Deal::text).collect();
    for line in &places {
        println!("{line}");
    }
    let at = |name: &str| places.iter().filter(|l| l.contains(name)).count();
    assert!(at("Depot 2") >= 2 && at("Hafen 1") >= 3, "{places:?}");
    assert!(own_flights >= 3, "{own_flights}");
}

/// One real voyage from Harbor 1 to Depot 2 with another ship than the Kestrel.
fn voyage_with(ship: ShipId) {
    let mut v = captain::trial::world(ship).unwrap();
    v.set_autopilot_program(Offer::Ready(model()));
    v.toggle_own_autopilot();
    let (days, fuel) = leg(&mut v, Site::Depot2);
    let (distance, speed) = off(&v, Site::Depot2);
    println!("{ship:?}: {days:.2} d, {fuel:.1} t, {distance:.0} m, {speed:.2} m/s");
    assert!(distance < 5000.0 && speed < 5.0, "{distance} {speed}");
    assert_eq!(v.mode(), Mode::Autopilot);
}

#[test]
fn the_swift_flies_to_depot_2_with_the_own_autopilot() {
    voyage_with(ShipId::Swift);
}

#[test]
fn the_heron_flies_to_depot_2_with_the_own_autopilot() {
    voyage_with(ShipId::Heron);
}

#[test]
fn the_albatross_flies_to_depot_2_with_the_own_autopilot() {
    voyage_with(ShipId::Albatross);
}
