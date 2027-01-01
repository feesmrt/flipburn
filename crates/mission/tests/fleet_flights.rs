//! Every ship makes the same journey: from the Earth to Mars, both docks of Depot 2, back to the
//! Earth, every dock of Harbor 1; saved and loaded on the way.

use mission::{
    Controls, Destination, Flight, FlightConfig, Voyage, leg::Refusal, station::Site,
    voyage::CAUGHT_HINT,
};
use serde_json::json;
use sim::{Aim, Body, G0, Mode, ShipId, Vec3, ship::Ship, time::from_date};
use std::{thread, time::Duration};

const HARBOR: Destination = Destination::Station(Site::Harbor1);
const DEPOT: Destination = Destination::Station(Site::Depot2);

fn config(destination: Destination, g: f64) -> FlightConfig {
    FlightConfig { date: from_date(2035, 9, 10), g, destination }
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

/// Waits for the planning thread; the clock stands meanwhile.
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

/// Flies the autopilot until it has arrived, and returns the hours it took.
fn arrive(v: &mut Voyage) -> f64 {
    let start = v.clock().time();
    for _ in 0..400_000 {
        if v.vessel().arrived() {
            return (v.clock().time() - start) / 3600.0;
        }
        warp(v, 100_000);
        v.advance(0.1);
        assert!(v.crash().is_none() && !v.clock().at_limit(), "{:?}", v.crash());
        assert_eq!(v.mode(), Mode::Autopilot);
    }
    panic!("no arrival: {:?}", v.vessel().state());
}

fn reload(v: &Voyage) -> Voyage {
    let text = v.to_json().expect("no crash").to_string();
    let back = Voyage::from_json(&serde_json::from_str(&text).unwrap()).unwrap();
    assert_eq!(back.ship_id(), v.ship_id());
    assert_eq!(back.to_json(), v.to_json());
    back
}

/// The thruster keys alone: lines up, flies in front of the port and pushes in.
fn dock(v: &mut Voyage, port: usize) {
    warp(v, 1);
    if v.docking().is_none() {
        v.toggle_docking();
    }
    v.choose_dock(port);
    assert_eq!(v.docking().map(|d| d.0), Some(port), "{:?}", v.hint());
    if !v.dock_aligned() {
        v.aim(Aim::Target);
    }
    let dt = 0.125;
    let mut time = 0.0;
    while v.docking().unwrap().1.turn.length() > 0.5_f64.to_radians() {
        v.control(Controls::default(), dt);
        v.advance(dt);
        time += dt;
        assert!(time < 600.0, "does not line up");
    }
    let mut last: Option<Vec3> = None;
    let mut ahead = 60.0;
    loop {
        let r = v.docking().unwrap().1;
        let error = r.offset + Vec3::new(0.0, ahead, 0.0);
        let speed = last.map_or(Vec3::ZERO, |l| (l - r.offset) * (1.0 / dt));
        last = Some(r.offset);
        if ahead > 1.0 && error.length() < 1.0 && speed.length() < 0.1 {
            ahead = 1.0;
        }
        let done = (0.5..1.5).contains(&r.along)
            && r.aside.length() < 0.5
            && r.closing.hypot(r.drift) < 0.1
            && r.turn.length() < 5.0_f64.to_radians();
        if ahead == 1.0 && done {
            break;
        }
        let key = |e: f64, u: f64| {
            let wanted = (0.02 * e.abs()).sqrt().min(2.0);
            if e.abs() > 0.2 && u * e.signum() < wanted - 0.01 { e.signum() } else { 0.0 }
        };
        let translate =
            Vec3::new(key(error.x, speed.x), key(error.y, speed.y), key(error.z, speed.z));
        v.control(Controls { translate, ..Controls::default() }, dt);
        v.advance(dt);
        time += dt;
        assert!(time < 3000.0 && v.crash().is_none(), "not there: {:?}", v.docking());
    }
    time = 0.0;
    while !v.docked() {
        let closing = v.docking().unwrap().1.closing;
        let y = if closing < 0.15 { -1.0 } else { 0.0 };
        v.control(Controls { translate: Vec3::new(0.0, y, 0.0), ..Controls::default() }, dt);
        v.advance(dt);
        time += dt;
        assert!(time < 90.0 && v.crash().is_none(), "{:?}", v.docking());
    }
    assert_eq!(v.hint(), Some(CAUGHT_HINT));
    for _ in 0..40 {
        v.advance(0.125);
    }
    println!("  docked at port {port}");
}

/// Docks at every port of the station, one after the other.
fn dock_everywhere(v: &mut Voyage, site: Site) {
    for port in 0..site.ports().len() {
        if v.docked() {
            v.toggle_docking();
            for _ in 0..240 {
                v.advance(0.125);
            }
        }
        keep_free(v, site, port);
        dock(v, port);
    }
}

/// Other ships use the docks too, and a taken one cannot be chosen. A save that has held the port
/// since ever makes the ship concerned take another one.
fn keep_free(v: &mut Voyage, site: Site, port: usize) {
    if !v.ports_taken(site).contains(&port) {
        return;
    }
    let mut json = v.to_json().unwrap();
    let index = Site::ALL.iter().position(|&s| s == site);
    json["traffic"] = json!({ "holds": [[index, port, -1e15, null]] });
    *v = Voyage::from_json(&json).unwrap();
    assert!(!v.ports_taken(site).contains(&port), "{site:?} {port}");
}

fn refuel(v: &mut Voyage) {
    v.serve(0);
    while v.vessel().refuelling() {
        v.advance(0.125);
    }
    assert_eq!(v.vessel().ship().propellant, v.ship_id().spec().tank);
}

/// Leaves the port for `to`, with the thrust asked for or the highest the ship says it can fly.
fn depart(v: &mut Voyage, to: Destination) {
    v.pending.destination = to;
    for _ in 0..2 {
        warp(v, 1);
        v.depart();
        let mut time = 0.0;
        while v.departing() || v.is_replanning() {
            if v.is_replanning() {
                wait(v);
            } else {
                v.advance(0.125);
                time += 0.125;
                assert!(time < 900.0, "the departure does not end");
            }
        }
        match v.refusal() {
            None => return,
            Some(Refusal::Fuel(Some(g))) => v.pending.g = g,
            Some(other) => panic!("{other:?}"),
        }
    }
    panic!("refused twice");
}

fn journey(ship: ShipId) {
    let mut v = Voyage::new_journey(ship, config(DEPOT, 0.3)).unwrap();
    assert_eq!(v.ship_id(), ship);
    println!("{ship:?}: out at {} g", v.flight().config.g);
    let used = v.flight().plan.delta_v() / Ship::new(ship).delta_v();
    let out = arrive(&mut v);
    println!("  Mars after {out:.1} h, {:.0} % of the tank", 100.0 * used);
    v = reload(&v);
    dock_everywhere(&mut v, Site::Depot2);
    refuel(&mut v);
    v = reload(&v);
    v.pending.g = 0.3_f64.min(ship.spec().thrust_g.1);
    depart(&mut v, HARBOR);
    let g = v.flight().config.g;
    let back = arrive(&mut v);
    println!("  Earth after {back:.1} h at {g} g");
    dock_everywhere(&mut v, Site::Harbor1);
    let _ = reload(&v);
}

#[test]
fn the_swift_goes_to_mars_and_back() {
    journey(ShipId::Swift);
}

#[test]
fn the_kestrel_goes_to_mars_and_back() {
    journey(ShipId::Kestrel);
}

#[test]
fn the_heron_goes_to_mars_and_back() {
    journey(ShipId::Heron);
}

#[test]
fn the_albatross_goes_to_mars_and_back() {
    journey(ShipId::Albatross);
}

/// The Swift reaches Mars, and Jupiter only very gently; the Heron reaches everything.
#[test]
fn ranges() {
    let dates = [from_date(2035, 9, 10), from_date(2036, 10, 1), from_date(2038, 3, 1)];
    for &ship in ShipId::ALL.iter().filter(|s| s.code() != "probe") {
        let (least, most) = ship.spec().thrust_g;
        let full = Ship::new(ship).delta_v();
        println!("{ship:?}: {:.0} km/s", full / 1e3);
        for body in [Body::Mercury, Body::Venus, Body::Mars, Body::Jupiter] {
            let mut line = format!("  {body:?}:");
            for date in dates {
                let config = FlightConfig { date, ..config(Destination::usual(body), most) };
                match Voyage::new_journey(ship, config) {
                    Ok(v) => {
                        let f = v.flight();
                        let days = (f.track.end().t - f.track.start().t) / 86_400.0;
                        line += &format!(" {:.2} g {days:.1} d;", f.config.g);
                    }
                    Err(e) => line += &format!(" {e:?};"),
                }
            }
            println!("{line}");
            // At the smallest thrust the least propellant.
            let slow = Flight::new(FlightConfig {
                date: dates[0],
                ..config(Destination::usual(body), least)
            });
            let fits = slow.is_ok_and(|f| f.plan.delta_v() * 1.02 <= full);
            match (ship, body) {
                (ShipId::Heron, _) => assert!(fits, "{body:?}"),
                (ShipId::Swift, Body::Jupiter) => {
                    assert!(fits);
                    let brisk =
                        FlightConfig { date: dates[0], ..config(Destination::usual(body), 0.1) };
                    let brisk = Flight::new(brisk).unwrap();
                    assert!(brisk.plan.delta_v() > full);
                }
                (ShipId::Swift, Body::Mars) => assert!(fits),
                _ => {}
            }
        }
        assert!(most * G0 > 0.0);
    }
}

#[test]
fn a_destination_beyond_the_tank_is_said_and_nothing_changes() {
    // Jupiter behind the Sun and far out: too much even for the gentlest thrust.
    let date = from_date(2040, 10, 10);
    let jupiter = Destination::usual(Body::Jupiter);
    let why = Voyage::new_journey(ShipId::Swift, FlightConfig { date, ..config(jupiter, 0.3) });
    let why = why.err();
    assert_eq!(why, Some(Refusal::Range(ShipId::Swift)));

    let mut v = Voyage::new_journey(ShipId::Swift, config(DEPOT, 0.3)).unwrap();
    let before = v.flight().config;
    (v.pending.destination, v.pending.date) = (jupiter, date);
    v.plan_new();
    wait(&mut v);
    assert_eq!(v.refusal(), Some(Refusal::Range(ShipId::Swift)));
    assert_eq!(v.flight().config, before);
    assert_eq!(v.to_json().map(|j| j["refusal"]["kind"].clone()), Some("range".into()));
    reload(&v);

    // Too much thrust for Mars: the highest step that does is named, and it does.
    v.pending = config(DEPOT, 1.5);
    v.plan_new();
    wait(&mut v);
    let Some(Refusal::Fuel(Some(g))) = v.refusal() else { panic!("{:?}", v.refusal()) };
    v.pending.g = g;
    v.plan_new();
    wait(&mut v);
    assert_eq!(v.refusal(), None);
    assert_eq!(v.flight().config.g, g);
}
