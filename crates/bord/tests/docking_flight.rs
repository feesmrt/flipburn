//! The docking program in the flight of the game: it docks, the result depends neither on the
//! frame rate nor on the time warp, a save in the middle goes on bit for bit, and the pilot takes
//! over at once. With a real `rustc`.

use bord::docking::{MAIN, TEMPLATE, build_program};
use mission::{
    Controls, Destination, Flight, FlightConfig, Systems, Voyage,
    docking::program::{DockingProgram, Notice, Offer},
};
use serde_json::{Value, json};
use sim::{Body, ShipId, Vec3, docking::Touch, time::from_date};
use std::sync::{Arc, OnceLock};

const MODEL: &str = include_str!("../models/docking.rs");

fn compile(source: &str) -> Arc<dyn DockingProgram> {
    build_program(&[(MAIN, source)], ShipId::Kestrel).map_err(|_| "no build").unwrap().0
}

fn model() -> Arc<dyn DockingProgram> {
    static PROGRAM: OnceLock<Arc<dyn DockingProgram>> = OnceLock::new();
    PROGRAM.get_or_init(|| compile(MODEL)).clone()
}

fn systems() -> Systems {
    Systems {
        yaw: true,
        thrusters: true,
        hold: true,
        throttle: true,
        boost: true,
        aim: true,
        engine: true,
        drill: true,
        guns: true,
        arrays: true,
        repaired: true,
    }
}

/// The free game after the prologue, in docking mode beside Harbor 1.
fn voyage() -> Voyage {
    let config = FlightConfig {
        date: from_date(2035, 9, 10),
        g: 0.3,
        destination: Destination::usual(Body::Mars),
    };
    let mut v = Voyage::new(Flight::new(config).unwrap());
    v.start_outage();
    v.set_systems(Some(systems()));
    v.open_up();
    v.toggle_docking();
    assert!(v.program_possible());
    v
}

fn flying(program: Arc<dyn DockingProgram>) -> Voyage {
    let mut v = voyage();
    v.set_docking_program(Offer::Ready(program));
    v.toggle_program();
    assert!(v.program_flying());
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

/// Frames until the clamps catch; the tick of the contact, the propellant and how often it was
/// asked.
fn dock(v: &mut Voyage, dt: f64, level: u32) -> (u64, u64) {
    warp(v, level);
    for _ in 0..200_000 {
        v.control(Controls::default(), dt);
        v.advance(dt);
        assert!(v.crash().is_none(), "{:?}", v.crash());
        if let Some((tick, Touch::Docked)) = v.vessel().touch() {
            assert!(!v.program_flying());
            assert_eq!(v.program_notice(), Some(Notice::Docked));
            return (tick, v.vessel().ship().propellant.to_bits());
        }
    }
    panic!("not docked: {:?}", v.program_notice());
}

#[test]
fn frames_and_time_warp_change_nothing() {
    let first = dock(&mut flying(model()), 1.0 / 60.0, 1);
    for (dt, level) in [(1.0 / 144.0, 1), (0.25, 1), (1.0 / 30.0, 10), (0.25, 10)] {
        assert_eq!(dock(&mut flying(model()), dt, level), first, "{dt} {level}");
    }
}

fn reload(v: &Voyage) -> (Voyage, Value) {
    let text = v.to_json().expect("a save").to_string();
    let save: Value = serde_json::from_str(&text).unwrap();
    let mut back = Voyage::from_json(&save).unwrap();
    // As the game does after loading.
    back.set_systems(v.systems());
    (back, save)
}

#[test]
fn a_save_in_the_middle_goes_on_bit_for_bit() {
    let first = dock(&mut flying(model()), 1.0 / 60.0, 1);
    for frames in [1, 137, 2000] {
        let mut v = flying(model());
        for _ in 0..frames {
            v.advance(1.0 / 60.0);
        }
        let (mut back, save) = reload(&v);
        println!(
            "state of the program: {} bytes",
            save["program"]["state"].as_str().unwrap().len()
        );
        assert!(back.program_flying());
        // Until the program is built the clock stands.
        let time = back.clock().time();
        back.set_docking_program(Offer::Pending);
        back.advance(0.25);
        assert_eq!(back.clock().time(), time);
        // Saved again before that: nothing lost.
        assert_eq!(back.to_json().unwrap()["program"], save["program"]);
        // A fresh build of the same files, as after a new start of the game.
        back.set_docking_program(Offer::Ready(compile(MODEL)));
        assert_eq!(back.program_notice(), None, "{frames}");
        assert_eq!(dock(&mut back, 1.0 / 60.0, 1), first, "{frames}");
    }
}

#[test]
fn a_changed_program_starts_anew_and_says_so() {
    let mut v = flying(model());
    for _ in 0..600 {
        v.advance(1.0 / 60.0);
    }
    let changed = compile(&MODEL.replace("clamp(0.1, 0.2)", "clamp(0.1, 0.19)"));
    let (mut back, _) = reload(&v);
    back.set_docking_program(Offer::Ready(changed.clone()));
    assert_eq!(back.program_notice(), Some(Notice::Changed));
    dock(&mut back, 0.25, 10);
    // While it flies as well.
    v.set_docking_program(Offer::Ready(changed));
    assert_eq!(v.program_notice(), Some(Notice::Changed));
    assert!(v.program_flying());
    // Without one that passes, the controls go back.
    let (mut back, _) = reload(&v);
    back.set_docking_program(Offer::Unavailable);
    assert!(!back.program_flying());
    assert_eq!(back.program_notice(), Some(Notice::NotReady));
}

#[test]
fn the_pilot_takes_over_at_once() {
    let mut taken: Vec<fn(&mut Voyage)> = vec![
        |v| v.control(Controls { translate: Vec3::Z, ..Controls::default() }, 1.0 / 60.0),
        |v| v.control(Controls { rotate: Vec3::Z, ..Controls::default() }, 1.0 / 60.0),
        |v| v.toggle_program(),
        |v| v.toggle_hold(),
        |v| v.toggle_docking(),
        |v| v.toggle_manual(),
    ];
    for (n, take) in taken.drain(..).enumerate() {
        let mut v = flying(model());
        for _ in 0..200 {
            v.advance(1.0 / 60.0);
        }
        take(&mut v);
        v.advance(1.0 / 60.0);
        assert!(!v.program_flying(), "{n}");
        assert_eq!(v.program_notice(), Some(Notice::TakenOver), "{n}");
        assert!(v.to_json().unwrap().get("program").is_none(), "{n}");
    }
}

#[test]
fn n_takes_over_from_the_program_and_keeps_the_approach() {
    let mut v = flying(model());
    let lit = |v: &Voyage| {
        let all = mission::modes::switches(v).unwrap();
        all.into_iter().find(|s| s.state == mission::modes::State::Active).map(|s| s.kind)
    };
    assert_eq!(lit(&v), None);
    v.toggle_manual();
    assert!(!v.program_flying() && v.docking().is_some() && v.mode() == sim::Mode::Manual);
    v.toggle_manual();
    assert!(v.docking().is_some() && v.mode() == sim::Mode::Manual);
    assert_eq!(v.hint(), Some(mission::voyage::COAST_DOCKING_HINT));
    assert_eq!(lit(&v), Some(mission::modes::Kind::Manual));
}

#[test]
fn another_dock_chosen_in_flight_is_where_the_program_goes() {
    let mut v = flying(model());
    for _ in 0..200 {
        v.advance(1.0 / 60.0);
    }
    v.next_dock(false);
    let port = v.docking().unwrap().0;
    v.advance(1.0 / 60.0);
    assert!(v.program_flying());
    dock(&mut v, 0.25, 10);
    assert_eq!(v.docking().unwrap().0, port);
}

#[test]
fn a_program_that_dies_in_flight_gives_the_controls_back() {
    let dies = TEMPLATE.get().replace(
        "        match self.task {",
        "        if ship.time > 2.0 {\n            loop {}\n        }\n        match self.task {",
    );
    let mut v = flying(compile(&dies));
    // The ship first goes round the station to the front of the port; then the program is asked.
    for _ in 0..4000 {
        v.advance(0.25);
        if !v.program_flying() {
            break;
        }
    }
    assert!(!v.program_flying());
    assert_eq!(v.program_notice(), Some(Notice::Failed));
    assert_eq!(v.crash().map(|_| ()), None);
    let before = v.vessel().ticks();
    v.advance(0.25);
    assert!(v.vessel().ticks() > before);
}

#[test]
fn a_damaged_save_is_refused_or_starts_anew() {
    let mut v = flying(model());
    for _ in 0..100 {
        v.advance(1.0 / 60.0);
    }
    let save = v.to_json().unwrap();
    // Without the key the save is one as before.
    let mut old = save.clone();
    old.as_object_mut().unwrap().remove("program");
    assert!(!Voyage::from_json(&old).unwrap().program_flying());
    for (key, value) in [
        ("fingerprint", json!("xyz")),
        ("state", json!("%%%")),
        ("state", json!("A".repeat(5 << 20))),
        ("state", json!(7)),
        ("since", json!(u64::MAX)),
        ("bumped", json!(9)),
        ("turn", json!([1e9, 0, 0])),
        ("push", json!([0, 0])),
    ] {
        let mut broken = save.clone();
        broken["program"][key] = value;
        assert!(Voyage::from_json(&broken).is_err(), "{key}");
    }
    // A state that is well formed but nonsense: the program starts anew and says so.
    for state in ["", "AAAA", "eJwDAAAAAAE="] {
        let mut broken = save.clone();
        broken["program"]["state"] = json!(state);
        let mut back = Voyage::from_json(&broken).unwrap();
        back.set_docking_program(Offer::Ready(model()));
        assert_eq!(back.program_notice(), Some(Notice::Lost), "{state:?}");
        assert!(back.program_flying());
        back.advance(0.25);
    }
}
