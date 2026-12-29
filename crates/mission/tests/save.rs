//! Spielstände: Geladen fliegt die Reise bitgleich weiter, kaputte Dateien
//! sind nur ein Fehler.

use mission::{Controls, Flight, FlightConfig, Systems, Voyage, burn::Program};
use serde_json::{Value, json};
use sim::{Aim, Body, Helm, Mode, Pilot, Vec3, time::from_date};
use std::{fmt::Write, sync::Arc, thread, time::Duration};

fn voyage() -> Voyage {
    let config = FlightConfig { date: from_date(2035, 9, 10), g: 0.3, destination: Body::Mars };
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

/// Was das Spiel nach dem Laden neu setzt.
fn programs(v: &mut Voyage) {
    v.set_pilot(Some(Arc::new(Steady)));
    v.set_helm(Some(Arc::new(Steady)));
    let long = v.engine().burning().is_some_and(|b| b.long);
    v.set_engine_program(Some(Arc::new(Steady)), long);
}

/// Über einen Text, wie in der Datei.
fn reload(v: &Voyage) -> Voyage {
    let text = v.to_json().expect("kein Absturz").to_string();
    let mut copy = Voyage::from_json(&serde_json::from_str(&text).unwrap()).unwrap();
    if v.systems().is_some() {
        programs(&mut copy);
    }
    copy
}

/// Alles Sichtbare und Gespeicherte. `Debug` und JSON schreiben jedes `f64`
/// eindeutig, auch -0.0: Gleicher Text heißt gleiche Bits.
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
    panic!("Neuplanung endet nicht");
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

/// Bis mindestens zur Zeit `t`, zum Ende hin langsamer.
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

/// Beide gleich lang mit denselben ungleichmäßigen Bildern und Tasten.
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
        assert_eq!(a.take_readings(), b.take_readings(), "Bild {i}");
        assert_eq!(a.take_burns(), b.take_burns(), "Bild {i}");
        assert_eq!(print(a), print(b), "Bild {i}");
    }
}

/// Speichert, lädt und vergleicht, auch nach einem Neustart.
fn same(v: &mut Voyage, count: u64, controls: Controls) {
    let mut copy = reload(v);
    assert_eq!(print(v), print(&copy), "gleich nach dem Laden");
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
        v.advance(0.0137); // angebrochener Takt
        assert_eq!(v.mode(), Mode::Autopilot);
        same(&mut v, count, Controls::default());
    }
}

/// Aus der Startbahn heraus beschleunigt, dann eingeschwenkt.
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
    assert_eq!(zero.to_bits(), (-0.0_f64).to_bits(), "-0.0 bleibt");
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

/// Systemausfall mit laufendem Triebwerksprogramm, Ausrichthilfe und Hebel.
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
    }));
    v.start_outage();
    programs(&mut v);
    v.aim(Aim::Prograde);
    frames(&mut v, 30);
    // Ein beendeter Lauf bleibt liegen.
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
    // Der neue Plan übersteht das Speichern, auch als geflogener.
    same(&mut v, 20, Controls::default());
}

#[test]
fn nothing_is_saved_after_a_crash() {
    let mut v = voyage();
    v.coast();
    v.aim(Aim::Retrograde);
    frames(&mut v, 300);
    v.set_throttle(1.0);
    warp(&mut v, 100);
    // Lange genug bremsen, dann fallen.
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

/// Wege zu allen Werten; von Listen nur der erste Eintrag.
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

/// Lädt, und wenn das geht, fliegt es ein Stück. Panik und Hängen fielen auf.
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
                assert!(!survive(&gone), "ohne {path}");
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

/// Werte, mit denen der nächste Schritt endlos rechnen oder überlaufen würde.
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
    // Ein Plan durch die Sonne oder mit riesigen Schüben darf scheitern, aber
    // nicht hängen.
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

/// Hafen 1 hängt am Flugstart: Neuplanung, Neustart und Laden verschieben sie
/// nicht, ein neuer Flug beginnt wieder bei ihr.
#[test]
fn the_harbor_stays_where_the_journey_began() {
    let mut v = voyage();
    let harbor = v.station();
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
    assert_eq!(v.station(), harbor);
    assert_eq!(reload(&v).station(), harbor);
    v.restart();
    assert_eq!(v.station(), harbor);
    v.pending.date += 40.0 * 86_400.0;
    v.plan_new();
    while v.is_planning() {
        thread::sleep(Duration::from_millis(5));
        v.advance(0.0);
    }
    let start = v.render_state().0;
    let off = (v.station().state(start.t).pos - start.pos).length();
    assert!(v.station() != harbor && (900.0..1200.0).contains(&off), "{off}");
}
