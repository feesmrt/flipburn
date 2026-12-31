//! Depot 2 at Mars: where it is, how the autopilot arrives beside it, also after replanning, and
//! its saves. The places are checked against the circle of Kepler computed here.

use mission::{
    Destination, Flight, FlightConfig, Voyage,
    docking::RANGE,
    station::{BESIDE, Site},
};
use serde_json::{Value, json};
use sim::{
    Body, G0, Mode, State, Track, Vec3, Vessel, autopilot::replan_moving, docking::HATCH,
    ship::Ship, time::from_date,
};
use std::{f64::consts::TAU, thread, time::Duration};

const DAY: f64 = 86_400.0;

fn voyage(date: f64, g: f64) -> Voyage {
    let config = FlightConfig { date, g, destination: Destination::usual(Body::Mars) };
    Voyage::new(Flight::new(config).unwrap())
}

fn usual() -> Voyage {
    voyage(from_date(2035, 9, 10), 0.3)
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

/// Flies on to the time `t`, then 1x.
fn fly_to(v: &mut Voyage, t: f64) {
    for level in [100_000_u32, 10_000, 1_000, 100, 10, 1] {
        warp(v, level);
        while t - v.clock().time() > f64::from(level) * 0.25 {
            v.advance(0.25);
            assert!(v.crash().is_none() && !v.clock().at_limit());
        }
    }
    while v.clock().time() < t {
        v.advance(1.0 / 64.0);
    }
}

fn wait(v: &mut Voyage) {
    for _ in 0..6000 {
        if !v.is_replanning() {
            return;
        }
        thread::sleep(Duration::from_millis(5));
        v.advance(0.0);
    }
    panic!("planning does not end");
}

/// Distance and relative speed of a ship at `ship` to Depot 2.
fn gap(v: &Voyage, ship: State) -> (f64, f64) {
    let depot = v.station(Site::Depot2).state(ship.t);
    ((ship.pos - depot.pos).length(), (ship.vel - depot.vel).length())
}

fn beside(v: &Voyage, ship: State, label: &str) -> (f64, f64) {
    let (d, s) = gap(v, ship);
    assert!((2e3..4e3).contains(&d) && s < 1.0, "{label}: {d} m, {s} m/s");
    (d, s)
}

/// Flies the plan to its end. The last bit of speed is gone a minute later.
fn arrive(v: &mut Voyage, label: &str) {
    let end = v.flight().track.end().t;
    let planned = beside(v, *v.flight().track.end(), label);
    fly_to(v, end + 60.0);
    let flown = beside(v, v.render_state().0, label);
    assert!(v.vessel().arrived(), "{label}");
    println!(
        "{label}: planned {:.1} m, {:.3} m/s; flown {:.1} m, {:.3} m/s",
        planned.0, planned.1, flown.0, flown.1
    );
}

#[test]
fn circles_mars_beside_the_end_of_the_flight() {
    let v = usual();
    let depot = v.station(Site::Depot2);
    let radius = Site::Depot2.orbit_radius();
    assert_eq!((depot.body(), depot.radius()), (Body::Mars, radius));
    let speed = (Body::Mars.mu() / radius).sqrt();
    let period = TAU * radius / speed;
    let end = v.flight().track.end().t;
    for t in [end, end + 0.25 * period, end - 3.0 * DAY] {
        let (pos, vel) = depot.relative(t);
        assert!((pos.length() - radius).abs() < 1e-3 && (vel.length() - speed).abs() < 1e-9);
        // In the ecliptic, prograde.
        assert!(pos.z.abs() < 1e-6 && vel.z.abs() < 1e-9 && pos.x * vel.y > pos.y * vel.x);
        assert!((depot.relative(t + period).0 - pos).length() < 0.01);
    }
    // 3 km ahead, along the arc, of where the plan ends.
    let arrival = v.flight().track.end().pos - Body::Mars.position(end);
    let station = depot.relative(end).0;
    let angle = arrival.cross(station).z.atan2(arrival.dot(station));
    assert!((angle * radius - BESIDE).abs() < 20.0, "{}", angle * radius);
    // Harbor 1 stays at the Earth.
    assert_eq!(v.station(Site::Harbor1).body(), Body::Earth);
}

#[test]
fn a_flight_elsewhere_leaves_it_standing() {
    let config = FlightConfig {
        date: from_date(2036, 2, 1),
        g: 0.3,
        destination: Destination::usual(Body::Venus),
    };
    let v = Voyage::new(Flight::new(config).unwrap());
    let depot = v.station(Site::Depot2);
    let pos = depot.relative(v.flight().plan.start.t).0;
    let radius = Site::Depot2.orbit_radius();
    assert!((pos - Vec3::new(radius, 0.0, 0.0)).length() < 1e-3, "{pos:?}");
}

/// 14 start dates over 20 years.
#[test]
fn the_plan_ends_beside_it_on_every_date() {
    let (mut least, mut most, mut fastest) = (f64::MAX, 0.0_f64, 0.0_f64);
    for k in 0..14 {
        let date = from_date(2028, 1, 15) + f64::from(k) * 1.45 * 365.25 * DAY;
        for g in [0.2, 0.3, 0.5] {
            let v = voyage(date, g);
            let (d, s) = beside(&v, *v.flight().track.end(), &format!("{k} {g}"));
            (least, most, fastest) = (least.min(d), most.max(d), fastest.max(s));
        }
    }
    println!("planned: {least:.1} to {most:.1} m, at most {fastest:.3} m/s");
}

/// Only dates and thrusts whose flight one tank allows.
#[test]
fn the_ship_arrives_beside_it() {
    let cases = [
        (from_date(2030, 3, 1), 0.2),
        (from_date(2035, 9, 10), 0.3),
        (from_date(2035, 9, 10), 0.5),
        (from_date(2041, 6, 20), 0.2),
        (from_date(2047, 11, 5), 0.2),
    ];
    for (date, g) in cases {
        let mut v = voyage(date, g);
        assert!(v.flight().plan.delta_v() < 1.75e6, "{date} {g}");
        arrive(&mut v, &format!("{date} {g}"));
        // It flies along behind the station: still in docking range an hour later.
        let t = v.clock().time() + 3600.0;
        fly_to(&mut v, t);
        beside(&v, v.render_state().0, "an hour later");
    }
}

/// Engine off for a while on the way, then the autopilot plans anew. The last case is minutes
/// before the arrival.
#[test]
fn the_ship_arrives_beside_it_after_replanning() {
    for (share, seconds) in [(0.3, 600.0), (0.7, 600.0), (0.995, 60.0), (0.999, 30.0)] {
        let mut v = usual();
        let (start, end) = (v.flight().plan.start.t, v.flight().track.end().t);
        fly_to(&mut v, start + share * (end - start));
        v.coast();
        let t = v.clock().time() + seconds;
        fly_to(&mut v, t);
        v.autopilot();
        assert!(v.is_replanning(), "{share}");
        wait(&mut v);
        assert_eq!((v.error(), v.mode()), (None, Mode::Autopilot), "{share}");
        arrive(&mut v, &format!("after coasting at {share}"));
    }
}

/// Away from the station by hand after the arrival, so that the way back takes minutes: the
/// station moves further in that time than the ship has to go.
fn strayed(seconds: f64) -> Voyage {
    let mut v = usual();
    let end = v.flight().track.end().t;
    fly_to(&mut v, end + 600.0);
    v.toggle_manual();
    v.set_throttle(1.0);
    warp(&mut v, 10);
    let t = v.clock().time() + seconds;
    while v.clock().time() < t {
        v.advance(0.1);
    }
    v.set_throttle(0.0);
    warp(&mut v, 1);
    v.coast();
    v
}

fn replanned(seconds: f64) -> Voyage {
    let mut v = strayed(seconds);
    v.autopilot();
    assert!(v.is_replanning(), "{seconds}");
    wait(&mut v);
    assert_eq!((v.error(), v.mode()), (None, Mode::Autopilot), "{seconds}");
    v
}

#[test]
fn replanning_close_to_mars_finds_the_station() {
    for seconds in [2.0, 15.0, 60.0, 600.0] {
        let mut v = replanned(seconds);
        arrive(&mut v, &format!("{seconds} s of thrust"));
    }
}

fn reload(v: &Voyage) -> (Voyage, Value) {
    let json: Value = serde_json::from_str(&v.to_json().unwrap().to_string()).unwrap();
    (Voyage::from_json(&json).unwrap(), json)
}

/// Both fly on and stay equal to the last bit.
fn same(v: &mut Voyage) {
    let (mut copy, _) = reload(v);
    assert_eq!(copy.station(Site::Depot2), v.station(Site::Depot2));
    assert_eq!(copy.flight().target().offset, v.flight().target().offset);
    for k in 0..100 {
        for voyage in [&mut *v, &mut copy] {
            voyage.advance(if k % 2 == 0 { 0.1 } else { 0.25 });
        }
    }
    assert_eq!(format!("{:?}", v.render_state()), format!("{:?}", copy.render_state()));
    assert_eq!(v.to_json(), copy.to_json());
}

#[test]
fn saves_on_the_way_and_at_mars() {
    let mut v = usual();
    warp(&mut v, 10_000);
    for _ in 0..40 {
        v.advance(0.2);
    }
    // The target of the configuration is not written.
    assert!(v.to_json().unwrap()["flight"].get("target").is_none());
    same(&mut v);

    let mut v = replanned(60.0);
    let (copy, json) = reload(&v);
    assert_eq!(json["flight"]["target"]["body"], "Mars");
    assert!(json["origin"].get("target").is_none());
    assert_eq!(copy.flight().target().velocity, v.flight().target().velocity);
    same(&mut v);
}

/// A save from before Depot 2 has neither a site nor a target; its flight to Mars goes on and
/// the depot is where it follows from that flight.
#[test]
fn an_old_save_with_a_flight_to_mars_loads() {
    let mut v = replanned(60.0);
    let mut old = v.to_json().unwrap();
    old["flight"].as_object_mut().unwrap().remove("target").unwrap();
    let mut copy = Voyage::from_json(&old).unwrap();
    assert_eq!(copy.station(Site::Depot2), v.station(Site::Depot2));
    assert_eq!(copy.station(Site::Harbor1), v.station(Site::Harbor1));
    // The route of the ship was saved as it was: the flight goes on unchanged.
    for voyage in [&mut v, &mut copy] {
        for _ in 0..100 {
            voyage.advance(0.25);
        }
    }
    assert_eq!(format!("{:?}", v.render_state()), format!("{:?}", copy.render_state()));
}

/// At Depot 2 with the docking mode on.
fn docking_at_the_depot() -> Voyage {
    let mut v = usual();
    let end = v.flight().track.end().t;
    fly_to(&mut v, end + 60.0);
    v.toggle_docking();
    assert_eq!(v.dock_site(), Some(Site::Depot2));
    v
}

#[test]
fn docking_mode_picks_the_depot_and_goes_round_its_two_ports() {
    let mut v = docking_at_the_depot();
    let (ship, attitude) = v.render_state();
    let hatch = ship.pos + attitude.rotate(HATCH.position);
    assert!((hatch - v.station(Site::Depot2).state(ship.t).pos).length() < RANGE);
    let first = v.docking().unwrap().0;
    v.next_dock(false);
    assert_eq!(v.docking().unwrap().0, 1 - first);
    v.next_dock(false);
    assert_eq!(v.docking().unwrap().0, first);
    v.next_dock(true);
    assert_eq!(v.docking().unwrap().0, 1 - first);

    let (copy, json) = reload(&v);
    assert_eq!(json["vessel"]["docking"]["site"], "Depot2");
    assert_eq!((copy.dock_site(), copy.docking().unwrap().0), (Some(Site::Depot2), 1 - first));
    same(&mut v);
}

#[test]
fn wrong_saves_are_an_error() {
    let good = docking_at_the_depot().to_json().unwrap();
    assert!(Voyage::from_json(&good).is_ok());
    for (path, value) in [
        ("/vessel/docking/port", json!(2)),
        ("/vessel/docking/port", json!(u64::MAX)),
        ("/vessel/docking/site", json!("Depot3")),
        ("/vessel/docking/site", json!(1)),
        ("/vessel/docking/site", Value::Null),
    ] {
        let mut broken = good.clone();
        *broken.pointer_mut(path).unwrap() = value;
        assert!(Voyage::from_json(&broken).is_err(), "{path} {broken}");
    }

    let good = replanned(60.0).to_json().unwrap();
    for (path, value) in [
        ("/flight/target/body", json!("Venus")),
        ("/flight/target/body", json!("Vulcan")),
        ("/flight/target/offset", json!([0.0, 0.0])),
        ("/flight/target/offset", json!([1e300, 0.0, 0.0])),
        ("/flight/target/velocity", json!("x")),
        ("/flight/target", Value::Null),
    ] {
        let mut broken = good.clone();
        *broken.pointer_mut(path).unwrap() = value;
        assert!(Voyage::from_json(&broken).is_err(), "{path}");
    }
}

/// Here a trial plan of the search leads through the middle of a planet, where the integration
/// would creep on for ever; it is given up instead.
#[test]
fn a_trial_plan_through_a_planet_does_not_hang() {
    let v = voyage(from_date(2028, 1, 15) + 12.0 * 13_100_000.0, 0.2);
    let flight = v.flight();
    let start = flight.plan.start.t;
    let t = start + 0.7 * (flight.track.end().t - start);
    let at = flight.track.sample(t);
    let state = State { vel: at.vel + Vec3::new(300.0, -200.0, 100.0), ..at };
    let ship = Vessel::new(state, Ship::default(), 0.2 * G0);
    let depot = v.station(Site::Depot2);
    let (plan, _) = replan_moving(&ship, |t| depot.alongside(t, -BESIDE)).unwrap();
    let end = *Track::from_plan(&plan).end();
    let off = (end.pos - depot.state(end.t).pos).length();
    assert!((off - BESIDE).abs() < 20.0, "{off}");
}

/// The autopilot stays 3 km behind Depot 2 for a month, with almost no propellant.
#[test]
fn the_autopilot_holds_the_place_beside_the_depot() {
    let mut v = usual();
    let end = v.flight().track.end().t;
    fly_to(&mut v, end + 600.0);
    let place = |v: &Voyage| {
        let ship = v.render_state().0;
        let goal = v.station(Site::Depot2).alongside(ship.t, -BESIDE).state(ship.t);
        ((ship.pos - goal.pos).length(), (ship.vel - goal.vel).length())
    };
    let fuel = v.vessel().ship().propellant;
    let (mut far, mut fast) = (0.0_f64, 0.0_f64);
    for hour in 1..=30 * 24 {
        fly_to(&mut v, end + f64::from(hour) * 3600.0);
        let (d, s) = place(&v);
        (far, fast) = (far.max(d), fast.max(s));
    }
    let used = fuel - v.vessel().ship().propellant;
    println!("held: {far:.4} m, {fast:.6} m/s; {:.4} kg per day", used / 30.0);
    assert!(far < 50.0 && fast < 0.05, "{far} m, {fast} m/s");
    assert!(used / 30.0 < 1.0, "{used} kg in 30 days");
    assert!(v.vessel().arrived());
}

/// Braking the time warp changes nothing about the path, only how long it takes to watch.
#[test]
fn the_time_warp_falls_to_1x_at_the_arrival_from_every_level() {
    const FRAME: f64 = 0.05;
    let end = usual().flight().track.end().t;
    let tick = ((end - usual().flight().plan.start.t + 10_000.0) * 64.0).ceil() as u64;
    let mut states = Vec::new();
    for level in [1_u32, 10, 100, 1_000, 10_000, 100_000] {
        let mut v = usual();
        // From far out the low levels would take all day.
        fly_to(&mut v, end - (30.0 * f64::from(level)).min(300_000.0));
        warp(&mut v, level);
        let (mut watched, mut slow) = (0.0, 0.0);
        while v.clock().time() < end {
            v.advance(FRAME);
            watched += FRAME;
            if v.clock().warp() == 1 {
                slow += FRAME;
            }
            assert!(watched < 300.0, "{level}");
        }
        assert_eq!(v.clock().warp(), 1, "{level}");
        assert!(slow > 4.4, "{level}: {slow} s at 1x");
        println!("arrival from {level}x: {watched:.0} s watched, the last {slow:.1} s at 1x");
        // Afterwards the player may speed up again.
        warp(&mut v, level);
        v.advance(FRAME);
        assert_eq!(v.clock().warp(), level);
        fly_to(&mut v, end + 5000.0);
        // Exactly the same tick for every level.
        while v.vessel().ticks() < tick {
            v.advance(1.0 / 64.0);
        }
        states.push(format!("{:?} {}", v.render_state(), v.clock().ticks()));
    }
    assert!(states.iter().all(|s| *s == states[0]), "{states:#?}");
}

#[test]
fn a_save_keeps_the_place_and_an_old_one_drifts_as_before() {
    let mut v = usual();
    let end = v.flight().track.end().t;
    fly_to(&mut v, end + 60.0);
    let (_, json) = reload(&v);
    assert_eq!(json["vessel"]["route"]["beside"], -BESIDE);
    same(&mut v);

    let mut old = v.to_json().unwrap();
    old["vessel"]["route"].as_object_mut().unwrap().remove("beside").unwrap();
    let mut old = Voyage::from_json(&old).unwrap();
    fly_to(&mut old, end + 3.0 * DAY);
    fly_to(&mut v, end + 3.0 * DAY);
    let (drifted, held) = (gap(&old, old.render_state().0).0, gap(&v, v.render_state().0).0);
    assert!((drifted - held).abs() > 500.0, "{drifted} {held}");
    assert!(old.to_json().unwrap()["vessel"]["route"].get("beside").is_none());

    let mut wrong = v.to_json().unwrap();
    wrong["vessel"]["route"]["target"]["body"] = json!("Venus");
    assert!(Voyage::from_json(&wrong).is_err());
}
