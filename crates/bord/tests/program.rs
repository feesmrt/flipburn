//! Das Programm in `wasmi`: Laufzeitfehler, Zustand und Kosten.

mod common;

use bord::TEMPLATE;
use common::{attitude_file, program};
use sim::Pilot;
use std::time::Instant;

#[test]
fn template_compiles_and_does_nothing() {
    let p = program(TEMPLATE.get());
    assert_eq!(p.steer(90.0, 0.0), Some(0.0));
    assert_eq!(p.problem(), None);
    assert_eq!(p.message(), None);
}

#[test]
fn messages_and_crlf_and_bom() {
    let source = attitude_file("    report!(\"Winkel {:.1}\", s.angle);\n    FULL_FORCE / 4.0");
    let p = program(&format!("\u{feff}{}", source.replace('\n', "\r\n")));
    assert_eq!(p.steer(12.34, 0.0), Some(0.5));
    assert_eq!(p.message().as_deref(), Some("Winkel 12.3"));
    p.steer(-1.0, 0.0);
    assert_eq!(p.message().as_deref(), Some("Winkel -1.0"));
}

/// Nichts überlebt einen Aufruf: weder Statics noch der Heap.
#[test]
fn every_call_starts_alike() {
    let source = "use crate::*;
use std::cell::RefCell;
use std::sync::atomic::{AtomicU32, Ordering};

static ZAEHLER: AtomicU32 = AtomicU32::new(0);
thread_local!(static LISTE: RefCell<Vec<f64>> = RefCell::new(Vec::new()));

pub fn align(s: &Sensors) -> f64 {
    let n = ZAEHLER.fetch_add(1, Ordering::Relaxed);
    let m = LISTE.with_borrow_mut(|l| {
        l.push(s.angle);
        l.len()
    });
    let gross = vec![1u8; if s.turn_rate > 0.0 { 1 << 20 } else { 16 }];
    report!(\"{n} {m} {}\", gross.len());
    f64::from(n) + m as f64 * 0.001
}

pub fn shortest_way(degrees: f64) -> f64 {
    degrees
}
";
    let p = program(source);
    for i in 0..300 {
        // Abwechselnd mit wachsendem Speicher.
        assert_eq!(p.steer(f64::from(i), f64::from(i % 2)), Some(0.001), "{i}");
    }
    assert_eq!(p.problem(), None);
}

#[test]
fn runtime_errors_stop_the_program_for_good() {
    let cases = [
        ("    if s.angle > 0.0 {\n        panic!(\"Hilfe, Mond!\");\n    }\n    0.5", Some(5)),
        ("    let a = [0.0, 1.0];\n    a[s.angle as usize]", Some(5)),
        ("    loop {}", None),
        ("    let mut x = 0.0;\n    while s.angle > 0.0 {\n        x += 0.0;\n    }\n    x", None),
        ("    (s.angle - s.angle) / 0.0", None),
        ("    s.angle / 0.0", None),
        ("    let v = vec![1u8; 100_000_000];\n    f64::from(v[s.angle as usize])", None),
        ("    align(&Sensors { angle: s.angle + 1.0, turn_rate: 0.0 }) + 1.0", None),
    ];
    for (body, line) in cases {
        let p = program(&attitude_file(body));
        let start = Instant::now();
        assert_eq!(p.steer(90.0, 0.0), None, "{body}");
        assert!(start.elapsed().as_secs_f64() < 2.0, "{body}");
        assert_eq!(p.steer(-90.0, 0.0), None, "{body}");
        let e = p.problem().unwrap();
        println!("{} | {:?} {:?} | {} | {}", e.title, e.line, e.source, e.explanation, e.original);
        assert_eq!(e.line, line, "{body}");
        assert_eq!(e.source.is_some(), line.is_some());
    }
}

#[test]
fn restart_revives_a_crashed_program() {
    let p = program(&attitude_file("    assert!(s.angle > 0.0);\n    1.0"));
    assert_eq!(p.steer(-1.0, 0.0), None);
    assert!(p.problem().is_some());
    p.restart();
    assert_eq!(p.steer(1.0, 0.0), Some(1.0));
    assert_eq!(p.problem(), None);
}

#[test]
fn cost_per_call() {
    let cases = [
        ("leer", TEMPLATE.get().to_owned()),
        ("Regler", attitude_file("    s.angle * 0.1 - s.turn_rate * 0.5")),
        (
            "mit report!",
            attitude_file("    report!(\"{:.2} {:.2}\", s.angle, s.turn_rate);\n    0.1"),
        ),
    ];
    for (name, source) in cases {
        let p = program(&source);
        let calls = 20_000;
        let start = Instant::now();
        for i in 0..calls {
            p.steer(f64::from(i) * 0.001, 0.0).unwrap();
        }
        let each = start.elapsed().as_secs_f64() / f64::from(calls);
        println!("{name}: {:.2} µs je Aufruf", each * 1e6);
        assert!(each < 200e-6);
    }
}
