//! Saves written before the legs: they load and fly on bit for bit. The saves and the states they
//! reached were recorded with the code of that time (commit 1e47ceb).

use mission::Voyage;
use serde_json::{Value, json};
use std::{thread, time::Duration};

const FILE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/saves-before-legs.json");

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

/// 120 frames of unequal length; then the autopilot is asked for and another 60 frames.
fn fly_on(v: &mut Voyage) {
    wait(v);
    for k in 0..120 {
        v.advance([0.1, 0.25, 0.0137, 0.2][k % 4]);
    }
    v.autopilot();
    wait(v);
    for k in 0..60 {
        v.advance([0.25, 0.05][k % 2]);
    }
}

/// FNV-1a.
fn hash(text: &str) -> String {
    let h = text
        .bytes()
        .fold(0xcbf2_9ce4_8422_2325_u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3));
    format!("{h:016x}")
}

fn reached(save: &Value) -> Value {
    let mut v = Voyage::from_json(save).unwrap();
    fly_on(&mut v);
    let mut after = v.to_json().unwrap();
    // Arrays, battery and the docks held against other ships came later: an old save has nothing
    // to say about them, and they do not touch the flight that the hash is about.
    after.as_object_mut().unwrap().remove("power");
    after.as_object_mut().unwrap().remove("traffic");
    json!({
        "hash": hash(&after.to_string()),
        "pos": after["vessel"]["pos"],
        "vel": after["vessel"]["vel"],
        "ticks": after["vessel"]["ticks"],
        "propellant": after["vessel"]["propellant"],
    })
}

#[test]
fn saves_from_before_the_legs_fly_on_bit_for_bit() {
    let cases: Value = serde_json::from_str(&std::fs::read_to_string(FILE).unwrap()).unwrap();
    let cases = cases.as_array().unwrap();
    assert_eq!(cases.len(), 15);
    for case in cases {
        let name = case["name"].as_str().unwrap();
        let loaded = Voyage::from_json(&case["save"]).unwrap().to_json().unwrap();
        // A replanning starts again when loading, everything else comes back as it was.
        assert_eq!(loaded, case["save"], "{name}");
        assert_eq!(reached(&case["save"]), case["after"], "{name}");
    }
}
