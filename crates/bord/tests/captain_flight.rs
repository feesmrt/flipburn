//! The trade captain in the flight of the game, compiled with a real `rustc`.

use bord::captain::{MAIN, build_program};
use mission::{
    Controls, Voyage,
    captain::{CaptainProgram, Offer, trial},
};
use serde_json::Value;
use sim::ShipId;
use std::{
    sync::{Arc, OnceLock},
    time::{Duration, Instant},
};

const MODEL: &str = include_str!("../models/captain.rs");

fn build(source: &str, ship: ShipId) -> (Arc<dyn CaptainProgram>, trial::Report) {
    build_program(&[(MAIN, source)], ship).map_err(|e| format!("{:?} {:?}", e.1, e.0)).unwrap()
}

#[test]
fn the_model_passes_its_trial() {
    let start = Instant::now();
    let (_, report) = build(MODEL, ShipId::Kestrel);
    println!("{:?} {report:?}", start.elapsed());
    assert!(report.passed(), "{report:?}");
}

fn model() -> Arc<dyn CaptainProgram> {
    static PROGRAM: OnceLock<Arc<dyn CaptainProgram>> = OnceLock::new();
    PROGRAM.get_or_init(|| build(MODEL, ShipId::Kestrel).0).clone()
}

/// The free game docked at Harbor 1, the bought docking program owned and the captain started.
fn voyage(program: Arc<dyn CaptainProgram>) -> Voyage {
    let mut v = trial::world(ShipId::Kestrel).unwrap();
    v.set_captain_program(Offer::Ready(program));
    v.toggle_captain();
    assert!(v.captain_active());
    v
}

/// One frame that never runs past `tick`: short of it the warp goes to 1x.
fn frame(v: &mut Voyage, dt: f64, most: u32, tick: u64) {
    let left = tick.saturating_sub(v.clock().ticks()) as f64;
    let dt = if left > dt * 64.0 * f64::from(most) + 1.0 {
        // As a player would: faster whenever the flight allows it.
        if v.clock().warp() < most {
            v.faster();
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

fn fly(v: &mut Voyage, dt: f64, most: u32, tick: u64) {
    for _ in 0..4_000_000 {
        if v.clock().ticks() >= tick && !v.is_replanning() {
            return;
        }
        frame(v, dt, most, tick);
    }
    panic!("stalls at {}: {:?}", v.clock().ticks(), v.captain_line());
}

/// The save without what belongs to the frames rather than to the flight.
fn save(v: &Voyage) -> Value {
    let mut out = v.to_json().unwrap();
    for key in ["clock", "trail", "next_trail"] {
        out.as_object_mut().unwrap().remove(key);
    }
    if let Some(run) = out["captain"]["run"].as_object_mut() {
        run.remove("warp");
    }
    out
}

const DAY: u64 = 86_400 * 64;

#[test]
fn a_month_between_two_stations_earns_money() {
    let mut v = voyage(model());
    let start = v.clock().ticks();
    let money = v.trade().unwrap().money();
    while v.clock().ticks() < start + 30 * DAY {
        if v.clock().warp() < 100_000 {
            v.faster();
        }
        v.advance(1.0 / 30.0);
        assert!(v.crash().is_none());
        assert!(v.captain_active(), "{:?} {:?}", v.captain_notice(), v.captain_line());
        if v.is_replanning() {
            std::thread::sleep(Duration::from_millis(1));
        }
    }
    let trade = v.trade().unwrap();
    let gained = trade.money() as i64 - trade.debt() as i64 - money as i64;
    println!("gained {gained} in 30 days, {} deals", v.captain_log().len());
    for deal in v.captain_log() {
        println!("{}", deal.text());
    }
    assert!(gained > 0, "{gained}");
    assert!(v.captain_log().len() >= 6);
}

#[test]
fn the_same_at_every_frame_rate_and_warp_and_after_saving_in_the_middle() {
    let base = voyage(model());
    let start = base.clock().ticks();
    let end = start + 14 * DAY;
    let mut a = base;
    fly(&mut a, 1.0 / 60.0, 100_000, end);
    let expected = save(&a);
    assert!(a.captain_log().len() >= 3, "{:?}", a.captain_log());

    let mut b = voyage(model());
    fly(&mut b, 1.0 / 23.0, 10_000, end);
    assert_eq!(save(&b), expected);

    // Saving and loading again and again, each time in another situation.
    let mut c = voyage(model());
    let mut seen = Vec::new();
    let mut last = (String::new(), 0);
    let mut loads = 0;
    for _ in 0..4_000_000 {
        if c.clock().ticks() >= end && !c.is_replanning() {
            break;
        }
        frame(&mut c, 1.0 / 60.0, 100_000, end);
        let order = c.to_json().map(|j| j["captain"]["run"]["order"][0].to_string());
        let Some(order) = order else { continue };
        let now = (order, c.captain_log().len());
        if now != last && !c.is_replanning() && loads < 40 {
            last = now.clone();
            let json = serde_json::to_string(&c.to_json().unwrap()).unwrap();
            c = Voyage::from_json(&serde_json::from_str(&json).unwrap()).unwrap();
            c.set_captain_program(Offer::Ready(model()));
            seen.push(now.0);
            loads += 1;
        }
    }
    println!("loads during {seen:?}");
    for wanted in ["\"fly\"", "\"dock\"", "\"buy\""] {
        assert!(seen.iter().any(|s| s == wanted), "{wanted}: {seen:?}");
    }
    assert_eq!(save(&c), expected);
}
