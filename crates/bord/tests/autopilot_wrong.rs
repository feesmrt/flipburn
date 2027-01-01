//! Wrong autopilots end their trial with a clear reason, and do no harm in flight.

use bord::autopilot::{MAIN, TEMPLATE, build_program, open};
use mission::{
    Destination, Voyage,
    autopilot::{Notice, Offer, trial},
    captain,
    station::Site,
};
use sim::{Mode, ShipId};
use std::time::Instant;

fn source(body: &str) -> String {
    format!(
        "use crate::*;\npub struct Autopilot {{ n: u32 }}\nimpl Autopilot {{\n\
         pub fn new() -> Self {{ Self {{ n: 0 }} }}\n\
         pub fn step(&mut self, ship: &Ship) -> Order {{ self.n += 1; {body} }}\n}}\n"
    )
}

/// Builds, tries and flies the program: the report, and what happens to the real ship.
fn try_out(body: &str) -> Option<trial::Report> {
    let start = Instant::now();
    let built = build_program(&[(MAIN, &source(body))], ShipId::Kestrel);
    let (program, report) = match built {
        Ok(built) => built,
        Err((problem, _)) => {
            println!("{body}: {problem:?}");
            return None;
        }
    };
    println!("{body}: {:.2} s {:?}", start.elapsed().as_secs_f64(), report.failure);
    let mut v: Voyage = captain::trial::world(ShipId::Kestrel)?;
    v.set_autopilot_program(Offer::Ready(program));
    v.toggle_own_autopilot();
    v.fly_there(Destination::Station(Site::Depot2));
    let propellant = v.vessel().ship().propellant;
    for _ in 0..600 {
        if v.clock().warp() < 100_000 {
            v.faster();
        }
        v.advance(0.05);
    }
    assert!(v.crash().is_none(), "{body}: {:?}", v.crash());
    assert!(v.vessel().ship().propellant <= propellant);
    if !v.own_flying() && !v.departing() {
        assert_eq!(v.mode(), Mode::Coast, "{body}");
        assert_eq!(v.vessel().main_engine(), 0.0);
    }
    Some(report)
}

#[test]
fn the_template_compiles_and_does_nothing_harmful() {
    for lang in [lang::Lang::German, lang::Lang::English] {
        lang::with(lang, || {
            let (_, report) = build_program(&[(MAIN, TEMPLATE.get())], ShipId::Kestrel)
                .unwrap_or_else(|e| {
                    panic!("{:?}", e.0);
                });
            assert!(!report.passed());
            assert_eq!(report.milestones(), [false; 3]);
        });
    }
    let folder = std::env::temp_dir().join(format!("flipburn-autopilot-{}", std::process::id()));
    let mut project = open(&folder, ShipId::Kestrel).unwrap();
    for _ in 0..6000 {
        project.poll(ShipId::Kestrel);
        if !project.translating() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(matches!(project.autopilot_offer(), Offer::Unavailable), "{:?}", project.state());
    assert!(project.lines(60).iter().any(|l| l.text.contains("[ ] 1.")));
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn wrong_autopilots_fail_with_a_reason() {
    use trial::Failure as F;
    // Never brakes.
    let r = try_out("Order::Burn { along: -ship.pos, g: 0.1, seconds: 60.0 }").unwrap();
    assert!(matches!(r.failure, Some(F::TooFast(_))), "{r:?}");
    assert_eq!(r.milestones(), [true, false, false]);
    // Brakes too late: pushes for two thirds of the way.
    let late = "if ship.distance > 2.0e10 && self.n < 400 { \
                Order::Burn { along: -ship.pos, g: 0.1, seconds: 600.0 } } else { \
                Order::Burn { along: -ship.velocity, g: 0.1, seconds: 10.0 } }";
    let r = try_out(late).unwrap();
    assert!(r.failure.is_some() && !r.passed(), "{r:?}");
    // Thrusts sideways.
    let side = "Order::Burn { along: Vector { x: 0.0, y: 0.0, z: 1.0 }, g: 0.1, seconds: 600.0 }";
    let r = try_out(side).unwrap();
    assert!(matches!(r.failure, Some(F::Missed(_))), "{r:?}");
    // Burns everything.
    let r = try_out(
        "let s = if self.n % 2 == 0 { 1.0 } else { -1.0 }; \
         Order::Burn { along: ship.pos * s, g: 5.0, seconds: 3600.0 }",
    )
    .unwrap();
    assert!(matches!(r.failure, Some(F::Propellant | F::Missed(_))), "{r:?}");
    // Endless loop and panic.
    let r = try_out("loop { self.n = self.n.wrapping_add(1); if self.n == 7 { self.n = 9 } }");
    assert!(r.is_none_or(|r| r.failure == Some(F::Program)));
    let r = try_out("panic!(\"no\")");
    assert!(r.is_none_or(|r| r.failure == Some(F::Program)));
    // Not a number.
    let r = try_out("Order::Coast { seconds: 0.0 / (ship.time - ship.time) }").unwrap();
    assert_eq!(r.failure, Some(F::Program));
    // Arrived without being there.
    let r = try_out("Order::Arrived").unwrap();
    assert!(matches!(r.failure, Some(F::Missed(_))), "{r:?}");
    // Seconds out of range are clamped: it never gets anywhere, in time.
    let r = try_out("Order::Coast { seconds: 0.0 }").unwrap();
    assert!(matches!(r.failure, Some(F::NoEnd(_))), "{r:?}");
    let r = try_out("Order::Coast { seconds: 1.0e9 }").unwrap();
    assert!(matches!(r.failure, Some(F::NoEnd(_) | F::Missed(_))), "{r:?}");
}

#[test]
fn a_program_that_fails_in_flight_leaves_the_ship_coasting() {
    // Passes nothing, but is offered all the same, as if it failed only in the real world.
    let (program, _) = build_program(
        &[(MAIN, &source("if self.n > 3 { panic!(\"boom\") } Order::Coast { seconds: 5.0 }"))],
        ShipId::Kestrel,
    )
    .unwrap_or_else(|e| panic!("{:?}", e.0));
    let mut v = captain::trial::world(ShipId::Kestrel).unwrap();
    v.set_autopilot_program(Offer::Ready(program));
    v.toggle_own_autopilot();
    v.fly_there(Destination::Station(Site::Depot2));
    for _ in 0..3000 {
        if v.clock().warp() < 100 {
            v.faster();
        }
        v.advance(0.05);
    }
    assert!(!v.own_flying());
    assert_eq!(v.mode(), Mode::Coast);
    assert!(v.own_notice() == Some(Notice::Failed) || v.own_notice().is_none());
}
