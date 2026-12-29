//! Das Programm in `wasmi`: Laufzeitfehler, Zustand und Kosten.

mod common;

use bord::VORLAGE;
use common::{datei, programm};
use sim::Pilot;
use std::time::Instant;

#[test]
fn template_compiles_and_does_nothing() {
    let p = programm(VORLAGE);
    assert_eq!(p.steer(90.0, 0.0), Some(0.0));
    assert_eq!(p.fehler(), None);
    assert_eq!(p.meldung(), None);
}

#[test]
fn messages_and_crlf_and_bom() {
    let quelle = datei("    melde!(\"Winkel {:.1}\", s.winkel);\n    VOLLE_KRAFT / 4.0");
    let p = programm(&format!("\u{feff}{}", quelle.replace('\n', "\r\n")));
    assert_eq!(p.steer(12.34, 0.0), Some(0.5));
    assert_eq!(p.meldung().as_deref(), Some("Winkel 12.3"));
    p.steer(-1.0, 0.0);
    assert_eq!(p.meldung().as_deref(), Some("Winkel -1.0"));
}

/// Nichts überlebt einen Aufruf: weder Statics noch der Heap.
#[test]
fn every_call_starts_alike() {
    let quelle = "use crate::*;
use std::cell::RefCell;
use std::sync::atomic::{AtomicU32, Ordering};

static ZAEHLER: AtomicU32 = AtomicU32::new(0);
thread_local!(static LISTE: RefCell<Vec<f64>> = RefCell::new(Vec::new()));

pub fn ausrichten(s: &Sensoren) -> f64 {
    let n = ZAEHLER.fetch_add(1, Ordering::Relaxed);
    let m = LISTE.with_borrow_mut(|l| {
        l.push(s.winkel);
        l.len()
    });
    let gross = vec![1u8; if s.drehrate > 0.0 { 1 << 20 } else { 16 }];
    melde!(\"{n} {m} {}\", gross.len());
    f64::from(n) + m as f64 * 0.001
}
";
    let p = programm(quelle);
    for i in 0..300 {
        // Abwechselnd mit wachsendem Speicher.
        assert_eq!(p.steer(f64::from(i), f64::from(i % 2)), Some(0.001), "{i}");
    }
    assert_eq!(p.fehler(), None);
}

#[test]
fn runtime_errors_stop_the_program_for_good() {
    let cases = [
        ("    if s.winkel > 0.0 {\n        panic!(\"Hilfe, Mond!\");\n    }\n    0.5", Some(5)),
        ("    let a = [0.0, 1.0];\n    a[s.winkel as usize]", Some(5)),
        ("    loop {}", None),
        ("    let mut x = 0.0;\n    while s.winkel > 0.0 {\n        x += 0.0;\n    }\n    x", None),
        ("    (s.winkel - s.winkel) / 0.0", None),
        ("    s.winkel / 0.0", None),
        ("    let v = vec![1u8; 100_000_000];\n    f64::from(v[s.winkel as usize])", None),
        ("    ausrichten(&Sensoren { winkel: s.winkel + 1.0, drehrate: 0.0 }) + 1.0", None),
    ];
    for (rumpf, line) in cases {
        let p = programm(&datei(rumpf));
        let start = Instant::now();
        assert_eq!(p.steer(90.0, 0.0), None, "{rumpf}");
        assert!(start.elapsed().as_secs_f64() < 2.0, "{rumpf}");
        assert_eq!(p.steer(-90.0, 0.0), None, "{rumpf}");
        let e = p.fehler().unwrap();
        println!("{} | {:?} {:?} | {} | {}", e.title, e.line, e.source, e.explanation, e.original);
        assert_eq!(e.line, line, "{rumpf}");
        assert_eq!(e.source.is_some(), line.is_some());
    }
}

#[test]
fn restart_revives_a_crashed_program() {
    let p = programm(&datei("    assert!(s.winkel > 0.0);\n    1.0"));
    assert_eq!(p.steer(-1.0, 0.0), None);
    assert!(p.fehler().is_some());
    p.neu_starten();
    assert_eq!(p.steer(1.0, 0.0), Some(1.0));
    assert_eq!(p.fehler(), None);
}

#[test]
fn cost_per_call() {
    let cases = [
        ("leer", VORLAGE.to_owned()),
        ("Regler", datei("    s.winkel * 0.1 - s.drehrate * 0.5")),
        ("mit melde!", datei("    melde!(\"{:.2} {:.2}\", s.winkel, s.drehrate);\n    0.1")),
    ];
    for (name, quelle) in cases {
        let p = programm(&quelle);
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
