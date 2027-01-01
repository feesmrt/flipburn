//! Wrong captains: each ends with a clear message, harms nothing and does not take long.

use bord::{
    captain::{self, MAIN, build_program},
    docking,
};
use mission::{
    captain::{
        Why,
        trial::{Failure, Report},
    },
    docking::trial::Failure as Approach,
};
use sim::ShipId;
use std::time::Instant;

/// A captain with `body` as its `step`.
fn captain(body: &str) -> Report {
    let source = format!(
        "use crate::*;\n\
         pub struct Captain {{ n: u64, to: Place }}\n\
         impl Captain {{\n\
             pub fn new() -> Self {{ Self {{ n: 0, to: Place::Depot2 }} }}\n\
             pub fn step(&mut self, ship: &Ship) -> Order {{ self.n += 1; {body} }}\n\
         }}\n"
    );
    let start = Instant::now();
    let built = build_program(&[(MAIN, &source)], ShipId::Kestrel);
    let report = built.map_err(|e| format!("{:?}", e.0)).unwrap().1;
    println!("{:?}: {body}\n    {report:?}", start.elapsed());
    report
}

#[test]
fn the_template_compiles_and_does_nothing() {
    let report = build_program(&[(MAIN, captain::TEMPLATE.get())], ShipId::Kestrel)
        .map_err(|_| "no build")
        .unwrap()
        .1;
    println!("{report:?}");
    assert!(!report.passed());
    assert_eq!(report.deals, 0);
    assert_eq!(report.profit, 0);
    assert_eq!(report.failure, Some(Failure::Stuck(None)));
}

#[test]
fn a_captain_that_only_waits_gets_nowhere() {
    assert_eq!(captain("Order::Wait").failure, Some(Failure::Stuck(None)));
}

#[test]
fn an_endless_loop_and_a_panic_are_crashes() {
    let endless = captain("loop { self.n = self.n.wrapping_add(ship.money); }");
    assert_eq!(endless.failure, Some(Failure::Program));
    let panic =
        captain("let i = self.n as usize + 10; let a = [0u8; 4]; let _ = a[i]; Order::Wait");
    assert_eq!(panic.failure, Some(Failure::Program));
}

#[test]
fn buying_again_and_again_stops_after_ten_refusals() {
    let report = captain("Order::Buy(Good::Platinum, 1000)");
    assert!(matches!(
        report.failure,
        Some(Failure::Stuck(Some(Why::NoMoney | Why::NoRoom | Why::SoldOut)))
    ));
    assert!(report.calls < 40, "{}", report.calls);
}

#[test]
fn selling_what_is_not_there_stops() {
    let report = captain("Order::Sell(Good::Ice, 5)");
    assert_eq!(report.failure, Some(Failure::Stuck(Some(Why::NotAboard))));
}

#[test]
fn a_captain_that_never_sells_still_passes_and_sees_its_loss() {
    let report = captain(
        "if ship.last == Last::Running { return Order::Wait; } \
         if ship.near == Some(self.to) && ship.docked.is_none() { return Order::Dock; } \
         if ship.docked == Some(self.to) { \
             self.to = if self.to == Place::Depot2 { Place::Harbor1 } else { Place::Depot2 }; } \
         if ship.load() == 0 { return Order::Buy(Good::Food, 30); } \
         Order::FlyTo(self.to)",
    );
    assert!(report.passed(), "{report:?}");
    // What it carried home counts with what the dock pays for it: still a loss.
    assert!(report.cargo_counted && report.profit < 0, "{report:?}");
}

#[test]
fn flying_to_and_fro_ends_at_the_limit() {
    let report = captain(
        "if ship.last == Last::Running && self.n % 3 != 0 { return Order::Wait; } \
         self.to = if self.to == Place::Depot2 { Place::Harbor1 } else { Place::Depot2 }; \
         Order::FlyTo(self.to)",
    );
    assert!(!report.passed());
}

#[test]
fn flying_on_without_end_ends() {
    let report = captain(
        "if ship.last != Last::Running { \
             self.to = Place::ALL[(self.to as usize + 1) % 4]; } \
         Order::FlyTo(self.to)",
    );
    assert!(!report.passed());
}

#[test]
fn much_computing_in_every_call_ends_early() {
    let report = captain(
        "let mut x = ship.money; \
         for i in 0..80_000u64 { x = x.wrapping_mul(31).wrapping_add(i); } \
         self.n ^= x & 1; Order::Wait",
    );
    assert_eq!(report.failure, Some(Failure::TooMuchWork));
}

#[test]
fn a_docking_program_that_computes_much_or_burns_everything_ends_soon() {
    for (body, expected) in [
        (
            "let mut x = self.n; \
             for i in 0..30_000u64 { x = x.wrapping_mul(31).wrapping_add(i); } \
             self.n ^= x & 1; Order::Nothing",
            true,
        ),
        ("Order::Steer { turn: [1.0, 1.0, 1.0], push: [1.0, 1.0, 1.0], thrust: 0.0 }", false),
        (
            "let s = if self.n % 2 == 0 { 1.0 } else { -1.0 }; \
             Order::Steer { turn: [s, s, s], push: [s, s, s], thrust: 0.0 }",
            false,
        ),
        ("Order::Nothing", false),
    ] {
        let source = format!(
            "use crate::*;\n\
             pub struct DockingPilot {{ n: u64 }}\n\
             impl DockingPilot {{\n\
                 pub fn new() -> Self {{ Self {{ n: 0 }} }}\n\
                 pub fn step(&mut self, ship: &Ship) -> Order {{ self.n += 1; {body} }}\n\
             }}\n"
        );
        let start = Instant::now();
        let built = docking::build_program(&[(docking::MAIN, &source)], ShipId::Kestrel);
        let report = built.map_err(|_| "no build").unwrap().1;
        println!("docking {:?}: {body}\n    {report:?}", start.elapsed());
        assert!(!report.passed());
        let over = report.approaches.iter().any(|a| a.failure == Some(Approach::TooMuchWork));
        assert_eq!(over, expected, "{report:?}");
    }
}
