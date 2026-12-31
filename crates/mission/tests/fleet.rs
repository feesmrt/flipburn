//! Nothing assumes the Kestrel: the test ship `Probe` (feature `test-ship`), with two arrays, four
//! engines, six guns, another hatch and another size, flies, docks, defends itself and is saved and
//! loaded.

use lang::Lang;
use mission::{Controls, Destination, Flight, FlightConfig, Voyage, fleet::design, station::Site};
use sim::{Aim, Body, Mode, ShipId, Vec3, time::from_date};

const PROBE: ShipId = ShipId::Probe;

fn probe() -> Voyage {
    let config = FlightConfig {
        date: from_date(2035, 9, 10),
        g: 0.3,
        destination: Destination::usual(Body::Mars),
    };
    Voyage::with_ship(Flight::new(config).unwrap(), PROBE)
}

fn warp(v: &mut Voyage, level: u32) {
    for _ in 0..10 {
        if v.clock().warp() < level {
            v.faster();
        } else if v.clock().warp() > level {
            v.slower();
        }
    }
}

/// Flies on for `seconds` of the voyage, as fast as the warp is allowed: it falls before the
/// arrival and is raised again.
fn run(v: &mut Voyage, seconds: f64) {
    let end = v.clock().elapsed() + seconds;
    for _ in 0..200_000 {
        if v.clock().elapsed() >= end {
            return;
        }
        warp(v, 100_000);
        v.advance(0.1);
    }
    panic!("the clock hangs at {}", v.clock().elapsed());
}

/// The thruster keys alone: the hatch 60 m in front of the port, then up to it, until docked.
fn dock(v: &mut Voyage) {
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
    while !v.docked() {
        assert!(time < 5000.0, "not there: {:?}", v.docking());
        assert!(v.crash().is_none());
        if let Some((_, r)) = v.docking() {
            let error = r.offset + Vec3::new(0.0, ahead, 0.0);
            let speed = last.map_or(Vec3::ZERO, |l| (l - r.offset) * (1.0 / dt));
            last = Some(r.offset);
            if ahead > -1.0 && error.length() < 1.0 && speed.length() < 0.1 {
                ahead = -1.0;
            }
            let key = |e: f64, u: f64| {
                let wanted = (0.02 * e.abs()).sqrt().min(2.0);
                if e.abs() > 0.2 && u * e.signum() < wanted - 0.01 { e.signum() } else { 0.0 }
            };
            let translate =
                Vec3::new(key(error.x, speed.x), key(error.y, speed.y), key(error.z, speed.z));
            v.control(Controls { translate, ..Controls::default() }, dt);
        }
        v.advance(dt);
        time += dt;
    }
}

#[test]
fn it_is_not_the_kestrel() {
    let v = probe();
    assert_eq!(v.ship_id(), PROBE);
    assert_eq!(v.vessel().ship().mass(), PROBE.spec().dry_mass + PROBE.spec().tank);
    assert_eq!(v.defence().turrets().len(), 6);
    assert_eq!(v.power().turns().len(), 2);
    assert_eq!(design(PROBE).nozzles.len(), 4);
    assert_eq!(v.thruster_levels().len(), design(PROBE).thrusters.len());
}

#[test]
fn it_docks() {
    let mut v = probe();
    v.toggle_docking();
    assert!(v.docking().is_some());
    v.aim(Aim::Target);
    dock(&mut v);
    let (ship, attitude) = v.render_state();
    // Docked, its own hatch is at the port.
    let (port, _) = v.docking().unwrap();
    let hatch = ship.pos + attitude.rotate(PROBE.spec().hatch.position);
    let station = v.station(Site::Harbor1).state(ship.t).pos;
    let dock = Site::Harbor1.ports()[port].position.length();
    assert!(((hatch - station).length() - dock).abs() < 2.0, "{}", (hatch - station).length());
}

#[test]
fn it_flies_to_mars_and_keeps_its_arrays_on_the_sun() {
    let mut v = probe();
    run(&mut v, 2.0 * 86_400.0);
    assert_eq!(v.mode(), Mode::Autopilot);
    assert!(v.vessel().ship().propellant < PROBE.spec().tank);
    let (share, turns) = v.arrays_shown();
    assert_eq!(turns.len(), 2);
    assert!((0.0..=1.0).contains(&share));
    run(&mut v, 40.0 * 86_400.0);
    let (ship, _) = v.render_state();
    let away = (v.station(Site::Depot2).state(ship.t).pos - ship.pos).length();
    assert!(v.crash().is_none() && away < 10_000.0, "{away}");
}

#[test]
fn it_defends_itself_and_is_saved_and_loaded() {
    let mut v = probe();
    run(&mut v, 86_400.0);
    warp(&mut v, 1);
    assert!(v.practice_alarm());
    let full = v.defence().ammunition();
    let mut saved = None;
    for step in 0..6000 {
        v.advance(0.1);
        if saved.is_none() && !v.defence().rounds().is_empty() {
            saved = Some((v.to_json().unwrap(), step));
        }
        if !v.defence().running() {
            break;
        }
    }
    assert!(!v.defence().running());
    assert!(v.defence().ammunition() < full, "no shot");

    // Saved in the middle of the fight and flown on, it ends the same.
    let (json, _) = saved.expect("saved while firing");
    assert_eq!(json["vessel"]["ship"], "probe", "{json}");
    let mut a = Voyage::from_json(&json).unwrap();
    assert_eq!(a.ship_id(), PROBE);
    assert_eq!(a.to_json().unwrap(), json);
    let mut b = Voyage::from_json(&json).unwrap();
    for _ in 0..600 {
        a.advance(0.1);
        b.advance(0.1);
    }
    assert_eq!(a.to_json(), b.to_json());
}

#[test]
fn only_another_ship_is_written_and_an_unknown_one_is_said() {
    let mut json = probe().to_json().unwrap();
    let kestrel = Voyage::new(probe().flight().clone()).to_json().unwrap();
    assert!(kestrel["vessel"].get("ship").is_none(), "{kestrel}");
    assert_eq!(Voyage::from_json(&kestrel).unwrap().ship_id(), ShipId::Kestrel);
    json["vessel"]["ship"] = "dreadnought".into();
    for (lang, words) in [(Lang::German, "unbekanntes Schiff"), (Lang::English, "unknown ship")] {
        let why = lang::with(lang, || Voyage::from_json(&json)).err().unwrap();
        assert!(why.contains(words) && why.contains("dreadnought"), "{why}");
    }
}
