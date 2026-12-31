//! Saves: once loaded, the journey flies on bit for bit; broken files are only an error.

use mission::{
    Controls, Destination, Flight, FlightConfig, Systems, Voyage, burn::Program, station::Site,
};
use serde_json::{Value, json};
use sim::{Aim, Body, Helm, Mode, Pilot, Vec3, time::from_date};
use std::{fmt::Write, sync::Arc, thread, time::Duration};

fn voyage() -> Voyage {
    let config = FlightConfig {
        date: from_date(2035, 9, 10),
        g: 0.3,
        destination: Destination::usual(Body::Mars),
    };
    Voyage::new(Flight::new(config).unwrap())
}

#[derive(Debug)]
struct Steady;
impl Pilot for Steady {
    fn steer(&self, angle: f64, rate: f64) -> Option<f64> {
        Some((angle * 0.05 - rate * 0.4).clamp(-1.0, 1.0))
    }
}
impl Helm for Steady {
    fn turn(&self, left: bool, right: bool) -> Option<f64> {
        Some(f64::from(u8::from(left)) - f64::from(u8::from(right)))
    }
    fn brake(&self, rate: f64) -> Option<f64> {
        Some(-rate)
    }
    fn lever(&self, lever: f64) -> Option<f64> {
        Some(lever)
    }
}
impl Program for Steady {
    fn thrust(&self, gained: f64, goal: f64, _: f64) -> Option<f64> {
        Some(if gained < goal { 0.6 } else { 0.0 })
    }
}

/// What the game sets anew after loading.
fn programs(v: &mut Voyage) {
    v.set_pilot(Some(Arc::new(Steady)));
    v.set_helm(Some(Arc::new(Steady)));
    let long = v.engine().burning().is_some_and(|b| b.long);
    v.set_engine_program(Some(Arc::new(Steady)), long);
}

/// By way of a text, as in the file.
fn reload(v: &Voyage) -> Voyage {
    let text = v.to_json().expect("no crash").to_string();
    let mut copy = Voyage::from_json(&serde_json::from_str(&text).unwrap()).unwrap();
    if v.systems().is_some() {
        programs(&mut copy);
    }
    copy
}

/// Everything visible and saved. `Debug` and JSON write every `f64` unambiguously, -0.0 too: equal
/// text means equal bits.
fn print(v: &Voyage) -> String {
    let s = v.vessel();
    let mut out = String::new();
    let _ = write!(
        out,
        "{:?}",
        (v.render_state(), v.trail(), v.prediction(), v.plan_path(), v.collision(), v.marks())
    );
    let _ = write!(
        out,
        "{:?}",
        (v.activity(), v.thruster_levels(), v.engine(), v.hint(), v.error(), v.throttle())
    );
    let _ = write!(
        out,
        "{:?}",
        (v.hold(), v.assist(), v.mode(), v.steering(), v.delta_v_needed(), v.systems())
    );
    let _ = write!(
        out,
        "{:?}",
        (s.state(), s.attitude(), s.rates(), s.ship(), s.ticks(), s.orbit_body(), s.orbit_radius())
    );
    let _ = write!(out, "{:?}{:?}", (s.arrived(), s.needs_replan()), v.clock().snapshot());
    out + &v.to_json().map_or_else(String::new, |j| j.to_string())
}

fn wait(v: &mut Voyage) {
    for _ in 0..6000 {
        if !v.is_replanning() {
            return;
        }
        thread::sleep(Duration::from_millis(5));
        v.advance(0.0);
    }
    panic!("replanning does not end");
}

fn warp(v: &mut Voyage, level: u32) {
    while v.clock().warp() < level {
        let before = v.clock().warp();
        v.faster();
        if v.clock().warp() == before {
            break;
        }
    }
    while v.clock().warp() > level {
        v.slower();
    }
}

/// Up to at least the time `t`, slower towards the end.
fn fly_to(v: &mut Voyage, t: f64) {
    while v.clock().time() < t {
        let left = t - v.clock().time();
        let level = [100_000, 10_000, 1_000, 100, 10, 1]
            .into_iter()
            .find(|w| f64::from(*w) * 0.2 <= left)
            .unwrap_or(1);
        warp(v, level);
        v.advance(0.2);
    }
}

fn frames(v: &mut Voyage, count: usize) {
    for _ in 0..count {
        v.advance(0.1);
    }
}

/// Both equally long with the same irregular frames and keys.
fn alike(a: &mut Voyage, b: &mut Voyage, count: u64, controls: Controls) {
    let mut seed = 7_u64;
    for i in 0..count {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        let dt = 0.01 + 0.2 * (seed >> 11) as f64 / (1u64 << 53) as f64;
        for v in [&mut *a, &mut *b] {
            v.control(controls, dt);
            v.advance(dt);
            wait(v);
        }
        assert_eq!(a.take_readings(), b.take_readings(), "frame {i}");
        assert_eq!(a.take_burns(), b.take_burns(), "frame {i}");
        assert_eq!(print(a), print(b), "frame {i}");
    }
}

/// Saves, loads and compares, also after a restart.
fn same(v: &mut Voyage, count: u64, controls: Controls) {
    let mut copy = reload(v);
    assert_eq!(print(v), print(&copy), "right after loading");
    alike(v, &mut copy, count, controls);
    v.restart();
    copy.restart();
    alike(v, &mut copy, 10, controls);
}

#[test]
fn autopilot_in_every_phase() {
    let plan = voyage().flight().plan;
    let [(boost, _), (flip, _), (end, _)] = plan.phases();
    for (t, level, count) in [
        (plan.start.t + 3000.0, 1000, 60),
        (boost + 50.0, 10, 60),
        (flip + 3000.0, 1000, 60),
        (end + 20_000.0, 100_000, 30),
    ] {
        let mut v = voyage();
        fly_to(&mut v, t);
        warp(&mut v, level);
        v.advance(0.0137); // a tick under way
        assert_eq!(v.mode(), Mode::Autopilot);
        same(&mut v, count, Controls::default());
    }
}

/// Accelerated out of the initial orbit, then swung into orbit.
fn inserting() -> Voyage {
    let mut v = voyage();
    v.coast();
    v.aim(Aim::RadialOut);
    frames(&mut v, 300);
    v.set_throttle(1.0);
    warp(&mut v, 10);
    frames(&mut v, 100);
    v.orbit();
    v.advance(0.1);
    v
}

#[test]
fn orbit_during_and_after_insertion() {
    let mut v = inserting();
    assert!(v.mode() == Mode::Orbit && v.vessel().orbit_radius().is_none());
    same(&mut v, 60, Controls::default());
    let mut v = inserting();
    warp(&mut v, 10_000);
    frames(&mut v, 100);
    assert!(v.vessel().orbit_radius().is_some());
    same(&mut v, 60, Controls::default());
}

#[test]
fn manual_flight_with_rotation_and_assist() {
    let mut v = voyage();
    v.toggle_manual();
    let turn = Controls {
        rotate: Vec3::new(-0.0, 0.5, 1.0),
        translate: Vec3::new(1.0, -0.0, 0.3),
        throttle: 1.0,
        ..Controls::default()
    };
    for _ in 0..20 {
        v.control(turn, 0.05);
        v.advance(0.05);
    }
    assert!(v.vessel().rates() != Vec3::ZERO);
    let input = &v.to_json().unwrap()["input"];
    let zero = input["rotate"][0].as_f64().unwrap();
    assert_eq!(zero.to_bits(), (-0.0_f64).to_bits(), "-0.0 stays");
    same(&mut v, 40, turn);

    let mut v = voyage();
    v.coast();
    v.aim(Aim::Prograde);
    v.set_throttle(0.5);
    warp(&mut v, 10);
    frames(&mut v, 7);
    assert!(v.assist().is_some());
    same(&mut v, 60, Controls::default());
}

/// System outage with a running engine program, aiming aid and lever.
fn outage() -> Voyage {
    let mut v = voyage();
    v.set_systems(Some(Systems {
        yaw: true,
        thrusters: true,
        hold: true,
        throttle: true,
        boost: true,
        aim: true,
        engine: true,
        drill: false,
        guns: false,
        arrays: false,
        repaired: false,
    }));
    v.start_outage();
    programs(&mut v);
    v.aim(Aim::Prograde);
    frames(&mut v, 30);
    // A finished run stays in place.
    v.ignite();
    frames(&mut v, 3);
    v.ignite();
    v.ignite();
    frames(&mut v, 20);
    assert!(v.engine().burning().is_some() && v.engine().temperature() > 100.0);
    v
}

#[test]
fn outage_with_pilot_helm_and_engine() {
    same(&mut outage(), 120, Controls::default());
    let mut v = outage();
    let lever = Controls { left: true, throttle: -1.0, ..Controls::default() };
    for _ in 0..5 {
        v.control(lever, 0.1);
        v.advance(0.1);
    }
    same(&mut v, 60, lever);
}

#[test]
fn paused() {
    let mut v = voyage();
    warp(&mut v, 1000);
    frames(&mut v, 13);
    v.toggle_pause();
    let mut copy = reload(&v);
    alike(&mut v, &mut copy, 5, Controls::default());
    assert!(copy.clock().is_paused());
    v.toggle_pause();
    copy.toggle_pause();
    alike(&mut v, &mut copy, 30, Controls::default());
}

#[test]
fn replanning_starts_again_after_loading() {
    let mut v = voyage();
    v.toggle_manual();
    v.set_throttle(1.0);
    warp(&mut v, 100);
    frames(&mut v, 60);
    v.autopilot();
    assert!(v.is_replanning());
    let mut copy = reload(&v);
    assert!(copy.is_replanning());
    wait(&mut v);
    wait(&mut copy);
    assert_eq!((copy.mode(), copy.error()), (Mode::Autopilot, None));
    assert_eq!(v.plan_path(), copy.plan_path());
    alike(&mut v, &mut copy, 40, Controls::default());
    // The new plan survives saving, also once flown.
    same(&mut v, 20, Controls::default());
}

#[test]
fn nothing_is_saved_after_a_crash() {
    let mut v = voyage();
    v.coast();
    // Against the orbit, not the station beside the start.
    v.toggle_reference();
    v.aim(Aim::Retrograde);
    frames(&mut v, 300);
    v.set_throttle(1.0);
    warp(&mut v, 100);
    // Brake long enough, then fall.
    for _ in 0..40 {
        v.advance(0.2);
    }
    v.coast();
    warp(&mut v, 10_000);
    for _ in 0..4000 {
        v.advance(0.2);
        if v.crash().is_some() {
            break;
        }
    }
    assert!(v.crash().is_some() && v.to_json().is_none());
}

/// Paths to all values; of lists only the first entry.
fn paths(v: &Value, at: String, out: &mut Vec<String>) {
    let children: Vec<(String, &Value)> = match v {
        Value::Object(map) => map.iter().map(|(k, v)| (k.clone(), v)).collect(),
        Value::Array(a) => a.first().map(|v| ("0".into(), v)).into_iter().collect(),
        _ => Vec::new(),
    };
    for (key, child) in children {
        let path = format!("{at}/{key}");
        out.push(path.clone());
        paths(child, path, out);
    }
}

/// Loads, and if that works flies a stretch. Panics and hangs would show.
fn survive(v: &Value) -> bool {
    let Ok(mut copy) = Voyage::from_json(v) else { return false };
    programs(&mut copy);
    frames(&mut copy, 3);
    let _ = (copy.prediction(), copy.trail(), copy.marks(), mission::hud::text(&copy));
    true
}

#[test]
fn broken_files_are_only_an_error() {
    let mut arrived = voyage();
    let end = arrived.flight().plan.phases()[2].0;
    fly_to(&mut arrived, end + 1000.0);
    for state in [arrived, outage(), inserting()] {
        let good = state.to_json().unwrap();
        assert!(survive(&good));
        let mut all = Vec::new();
        paths(&good, String::new(), &mut all);
        for path in all {
            let (parent, key) = path.rsplit_once('/').unwrap();
            let mut gone = good.clone();
            if let Some(map) = gone.pointer_mut(parent).unwrap().as_object_mut() {
                map.remove(key);
                // Only `beside`, `flown` and `power` may be left out: saves from before the
                // autopilot stayed at a station, before the further legs or before the solar
                // arrays have none.
                let optional = ["/vessel/route/beside", "/flown", "/power"].contains(&&*path);
                assert_eq!(survive(&gone), optional, "without {path}");
            }
            for bad in [json!(null), json!(-1), json!(1e308), json!("x"), json!([])] {
                let mut broken = good.clone();
                *broken.pointer_mut(&path).unwrap() = bad;
                survive(&broken);
            }
        }
    }
    for junk in [json!(null), json!(1), json!([]), json!({}), json!("x")] {
        assert!(Voyage::from_json(&junk).is_err());
    }
}

/// Values with which the next step would compute endlessly or overflow.
#[test]
fn hostile_values_are_rejected() {
    let good = voyage().to_json().unwrap();
    let start = good["vessel"]["epoch"].clone();
    for (path, value) in [
        ("/clock/ticks", json!(u64::MAX)),
        ("/clock/ticks", json!(1u64 << 40)),
        ("/clock/limit", json!(u64::MAX)),
        ("/clock/level", json!(6)),
        ("/clock/remainder", json!(1.0)),
        ("/clock/epoch", json!(0.0)),
        ("/vessel/ticks", json!(u64::MAX)),
        ("/vessel/pos", json!([0.0, 0.0, 0.0])),
        ("/vessel/attitude", json!([0.0, 0.0, 0.0, 0.0])),
        ("/vessel/dry_mass", json!(-5.0)),
        ("/next_trail", json!(0)),
        ("/trail", json!([])),
        ("/flight/plan/accel", json!(1e-300)),
        ("/flight/plan/flip_time", json!(1e300)),
        ("/flight/plan/start/t", json!(1e300)),
        ("/flight/config/date", json!(1e12)),
        ("/origin/config/destination", json!("Sun")),
        (
            "/prediction",
            json!({ "age": 0.0, "start": good["origin"]["plan"]["start"], "end": 1e300 }),
        ),
    ] {
        let mut broken = good.clone();
        *broken.pointer_mut(path).unwrap() = value;
        assert!(Voyage::from_json(&broken).is_err(), "{path}");
    }
    // A plan through the Sun or with huge thrusts may fail, but must not hang.
    for (path, value) in [
        ("/flight/plan/start/pos", json!([0.0, 0.0, 0.0])),
        ("/flight/plan/boost", json!([9e7, 9e7, 9e7])),
        (
            "/origin/plan/start",
            json!({ "t": start, "pos": [1.0, 0.0, 0.0], "vel": [0.0, 0.0, 0.0] }),
        ),
    ] {
        let mut broken = good.clone();
        *broken.pointer_mut(path).unwrap() = value;
        survive(&broken);
    }
}

/// In docking mode, lining up and pushing with full force.
fn docking() -> (Voyage, Controls) {
    let mut v = voyage();
    v.toggle_docking();
    v.next_dock(false);
    v.aim(Aim::Target);
    let push = Controls { translate: Vec3::new(1.0, 0.0, -1.0), full: true, ..Controls::default() };
    for _ in 0..30 {
        v.control(push, 0.1);
        v.advance(0.1);
    }
    assert!(v.docking().is_some() && v.dock_aligned());
    (v, push)
}

#[test]
fn docking_continues_bit_for_bit() {
    let (mut v, push) = docking();
    let port = v.docking().unwrap().0;
    let copy = reload(&v);
    assert_eq!(copy.docking().unwrap().0, port);
    assert!(copy.dock_aligned() && copy.vessel().input().full);
    same(&mut v, 60, push);
    let (mut v, _) = docking();
    same(&mut v, 60, Controls::default());
}

#[test]
fn saves_without_the_docking_fields_load() {
    // Without docking mode they are not even written.
    let mut old = voyage().to_json().unwrap();
    assert!(old["vessel"].get("docking").is_none() && old["input"].get("full").is_none());
    assert!(Voyage::from_json(&old).unwrap().docking().is_none());
    // An older save has neither of them.
    old = docking().0.to_json().unwrap();
    for part in ["/input", "/vessel/input"] {
        assert!(old.pointer_mut(part).unwrap().as_object_mut().unwrap().remove("full").is_some());
    }
    old["vessel"].as_object_mut().unwrap().remove("docking").unwrap();
    let copy = Voyage::from_json(&old).unwrap();
    assert!(copy.docking().is_none() && !copy.vessel().input().full);
}

#[test]
fn a_broken_docking_mode_is_an_error() {
    let good = docking().0.to_json().unwrap();
    assert!(survive(&good));
    for (path, value) in [
        ("/vessel/docking/port", json!(4)),
        ("/vessel/docking/port", json!(u64::MAX)),
        ("/vessel/docking/port", json!(-1)),
        ("/vessel/docking/align", json!(1)),
        ("/vessel/docking", json!({ "port": 0 })),
        ("/vessel/docking", json!("x")),
        ("/vessel/mode", json!("Coast")),
    ] {
        let mut broken = good.clone();
        *broken.pointer_mut(path).unwrap() = value;
        assert!(Voyage::from_json(&broken).is_err(), "{path}");
    }
}

/// Hafen 1 is tied to the start of the flight: replanning, restart and loading do not move it, a
/// new flight begins next to it again.
#[test]
fn the_harbor_stays_where_the_journey_began() {
    let mut v = voyage();
    let harbor = v.station(Site::Harbor1);
    let start = v.render_state().0;
    let off = (harbor.state(start.t).pos - start.pos).length();
    assert!((900.0..1200.0).contains(&off), "{off}");
    v.toggle_manual();
    v.set_throttle(1.0);
    warp(&mut v, 100);
    frames(&mut v, 50);
    v.coast();
    v.autopilot();
    wait(&mut v);
    assert!(v.flight().plan.start.t > start.t);
    assert_eq!(v.station(Site::Harbor1), harbor);
    assert_eq!(reload(&v).station(Site::Harbor1), harbor);
    v.restart();
    assert_eq!(v.station(Site::Harbor1), harbor);
    v.pending.date += 40.0 * 86_400.0;
    v.plan_new();
    while v.is_planning() {
        thread::sleep(Duration::from_millis(5));
        v.advance(0.0);
    }
    let start = v.render_state().0;
    let off = (v.station(Site::Harbor1).state(start.t).pos - start.pos).length();
    assert!(v.station(Site::Harbor1) != harbor && (900.0..1200.0).contains(&off), "{off}");
}
