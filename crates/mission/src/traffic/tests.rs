//! The timetable: pure, smooth, clear of Sun and planets, never two ships on one port.

use super::*;
use crate::{Destination, Flight, FlightConfig, Voyage};
use sim::time::from_date;

fn voyage() -> Voyage {
    let config = FlightConfig {
        date: from_date(2035, 9, 10),
        g: 0.3,
        destination: Destination::Station(Site::Depot2),
    };
    Voyage::new(Flight::new(config).unwrap())
}

fn start() -> f64 {
    from_date(2035, 9, 10)
}

/// The slots of three years, for some seeds.
fn slots(table: &Timetable) -> Vec<(usize, i64)> {
    let mut out = Vec::new();
    for k in 0..SHIPS {
        let first = table.slot(k, start());
        out.extend((first..first + 37).map(|n| (k, n)));
    }
    out
}

#[test]
fn positions_are_a_function_of_the_time_alone() {
    let voyage = voyage();
    let table = voyage.timetable().unwrap();
    let times: Vec<f64> = (0..60).map(|i| start() + f64::from(i) * 4.7 * DAY).collect();
    let straight: Vec<Sail> = times.iter().map(|&t| table.sail(3, t)).collect();
    let memory = RefCell::default();
    let other = Timetable { memory: &memory, ..table };
    for i in (0..60).rev().chain([17, 3, 59, 0, 30]) {
        assert_eq!(other.sail(3, times[i]), straight[i], "{i}");
    }
    // Years later without anything in between.
    let late = from_date(2048, 1, 1);
    let fresh = RefCell::default();
    let jumped = Timetable { memory: &fresh, ..table };
    assert_eq!(jumped.sail(5, late), table.sail(5, late));
}

#[test]
fn place_speed_and_attitude_have_no_jumps() {
    let voyage = voyage();
    let table = voyage.timetable().unwrap();
    for k in 0..SHIPS {
        let first = table.slot(k, start());
        for n in first..first + 4 {
            let leg = table.leg(k, n);
            let whole = leg.t1 - leg.t0;
            let edges = [
                leg.t0 - UNDOCK,
                leg.t0,
                leg.t0 + TURN,
                leg.t0 + leg.tau,
                leg.t1 - leg.tau - FLIP,
                leg.t1 - leg.tau,
                leg.t0 + 0.5 * whole,
                leg.t1,
                leg.t1 + TURN,
                leg.t1 + UNDOCK,
                table.boundary(k, n),
            ];
            for (e, &edge) in edges.iter().enumerate() {
                // Half a millisecond either side; heliocentric metres are coarse to 2e-5.
                let (a, b) = (table.sail(k, edge - 5e-4), table.sail(k, edge + 5e-4));
                let moved = (b.pos - a.pos - (a.vel + b.vel) * 5e-4).length();
                // Seconds since J2000 resolve only 0.24 µs: at speed that is centimetres.
                assert!(moved < 1e-2 + 5e-7 * a.vel.length(), "{k} {n} {e} {edge}: {moved}");
                let kicked = (b.vel - a.vel).length();
                assert!(kicked < 0.01, "{k} {n} {e} {edge}: {kicked}");
                let turned = a.attitude.angle_to(b.attitude);
                assert!(turned < 1e-3, "{k} {n} {edge}: {turned}");
            }
            // The velocity is the derivative of the place, all along.
            for i in 1..200 {
                let t = leg.t0 - UNDOCK + (whole + 2.0 * UNDOCK) * f64::from(i) / 200.0;
                let (a, b) = (table.sail(k, t - 0.5), table.sail(k, t + 0.5));
                let speed = table.sail(k, t).vel;
                let off = (b.pos - a.pos - speed).length();
                assert!(off < 1.5, "{k} {n} {i}: {off}");
            }
        }
    }
}

#[test]
fn every_flight_of_three_years_is_possible_and_clear() {
    let voyage = voyage();
    let mut table = voyage.timetable().unwrap();
    let (mut bent, mut count) = (0, 0);
    for seed in [super::voyage::Traffic::default().holds.len() as u64 + 1, 0xabcd_1234] {
        table.seed = seed;
        for (k, n) in slots(&table) {
            let leg = table.leg(k, n);
            let (from, to) = (table.visit(k, n), table.visit(k, n + 1));
            assert_ne!(from.site, to.site, "{k} {n}");
            assert!(from.site == Site::Harbor1 || to.site == Site::Harbor1);
            let (a, b) = table.ends(k, from, to, leg);
            assert!(clear(a, b, leg, [from.site.body(), to.site.body()]), "{seed} {k} {n}");
            let whole = leg.t1 - leg.t0;
            assert!(leg.tau > 0.0 && leg.tau <= 0.5 * whole);
            let (boost, brake) = burns(a, b, leg.tau);
            for j in 0..=40 {
                let u = leg.tau * f64::from(j) / 40.0;
                for g in [felt(boost, leg.bend, u, whole), felt(brake, leg.bend, whole - u, whole)]
                {
                    assert!((THRUST_LEAST..=THRUST_MOST).contains(&g), "{seed} {k} {n}: {g}");
                }
            }
            // Between the burns the bend asks for a trim at most.
            assert!(felt(Vec3::ZERO, leg.bend, 0.5 * whole, whole) < THRUST_LEAST);
            bent += usize::from(leg.bend != Vec3::ZERO);
            count += 1;
            // The stays fit into their third of a slot.
            let arrived = table.leg(k, n - 1).t1;
            let boundary = table.boundary(k, n);
            assert!(boundary - arrived < 4.9 * DAY && leg.t0 - boundary < 4.9 * DAY);
            assert!(leg.t0 - UNDOCK - (arrived + UNDOCK) > 1.9 * DAY);
        }
    }
    println!("{bent} of {count} flights bent");
    assert!(bent * 4 < count, "{bent} of {count}");
}

#[test]
fn no_port_has_two_ships_and_one_is_always_free() {
    let voyage = voyage();
    let table = voyage.timetable().unwrap();
    let mut seen = [0_u32; 4];
    // Every hour of half a year.
    for i in 0..24 * 180 {
        let t = start() + f64::from(i) * 3600.0;
        let sails = table.sails(t);
        for (s, site) in Site::ALL.into_iter().enumerate() {
            let used: Vec<usize> = sails
                .iter()
                .filter_map(|s| s.berth())
                .filter(|b| b.0 == site)
                .map(|b| b.1)
                .collect();
            let mut distinct = used.clone();
            distinct.sort_unstable();
            distinct.dedup();
            assert_eq!(distinct.len(), used.len(), "{site:?} {t}: {used:?}");
            assert!(used.len() < site.ports().len(), "{site:?} {t}: {used:?}");
            seen[s] += u32::from(!used.is_empty());
        }
    }
    println!("hours with a ship at each station: {seen:?} of {}", 24 * 180);
    assert!(seen.iter().all(|&h| h > 24 * 20), "{seen:?}");
}

#[test]
fn a_held_port_is_left_to_the_player() {
    let voyage = voyage();
    let table = voyage.timetable().unwrap();
    // A stay at a depot and one at Harbor 1.
    let first = table.slot(0, start());
    for k in 0..SHIPS {
        let n = table.slot(k, start()) + 1;
        let visit = table.visit(k, n);
        let from = table.leg(k, n - 1).t1;
        let holds = [Hold { site: visit.site, port: visit.port, from: from - 10.0, to: None }];
        for player in ShipId::ALL.iter().copied() {
            let memory = RefCell::default();
            let held = Timetable { holds: &holds, player, memory: &memory, ..table };
            let other = held.visit(k, n);
            assert_eq!(other.site, visit.site);
            assert_ne!(other.port, visit.port, "{k} {first}");
            if !other.waits && visit.site != Site::Harbor1 {
                assert!(fits(visit.site, (kind(k), other.port), (player, visit.port)));
            }
            // A hold that begins once the ship is there does not move it; that port is taken.
            let holds = [Hold { from: from + 10.0, ..holds[0] }];
            let late = Timetable { holds: &holds, player, memory: &memory, ..table };
            assert_eq!(late.visit(k, n), visit);
            // Released during the stay: the ship stays where it went.
            let holds = [Hold { from: from - 10.0, to: Some(from + 20.0), ..holds[0] }];
            let gone = Timetable { holds: &holds, player, memory: &memory, ..table };
            assert_eq!(gone.visit(k, n), other);
        }
    }
}

#[test]
fn ships_pass_the_player_wide() {
    let voyage = voyage();
    let table = voyage.timetable().unwrap();
    for k in 0..SHIPS {
        let n = table.slot(k, start());
        let leg = table.leg(k, n);
        // The player sits right in the way, just outside the port phase.
        let there = leg.t0 + 300.0;
        let player = table.sail(k, there).pos;
        for i in -100..=100 {
            let t = there + f64::from(i);
            let sail = table.sail(k, t);
            let shown = give_way::place(sail.pos, player, sail.vel, 1.0);
            assert!((shown - player).length() >= 2_000.0, "{k} {i}");
        }
    }
    // As the voyage shows them: whatever is near and not at a port keeps 2 km.
    let ship = voyage.render_state().0.pos;
    for sail in voyage.sails() {
        if sail.port_distance > OUT {
            assert!((sail.pos - ship).length() > 2_000.0);
        }
    }
}

#[test]
fn trade_by_others_is_small_and_pure() {
    let (mut most, mut some) = (0.0_f64, false);
    for i in 0..400 {
        let t = start() + f64::from(i) * DAY;
        for site in Site::ALL {
            let supply = supply(77, site, t);
            assert_eq!(supply, super::supply(77, site, t));
            for (g, tonnes) in market::Good::ALL.into_iter().zip(supply) {
                most = most.max(tonnes.abs() / g.lot().max(market::MIN_DEPTH));
                some |= tonnes != 0.0;
            }
        }
    }
    println!("largest shift: {most} of a lot");
    assert!(some && most < 0.4, "{most}");
}

#[test]
fn a_held_port_is_saved_and_old_saves_stay_as_they_are() {
    let mut voyage = voyage();
    let before = voyage.to_save().unwrap();
    assert!(before.get("traffic").is_none());
    voyage.toggle_docking();
    assert!(voyage.docking().is_some());
    let save = voyage.to_save().unwrap();
    assert!(save.get("traffic").is_some(), "{save}");
    let mut back = Voyage::from_json(&save).unwrap();
    assert_eq!(back.to_save().unwrap()["traffic"], save["traffic"]);
    // A save without the key that is docking: held since ever, and written without it again.
    let mut old = save.clone();
    old.as_object_mut().unwrap().remove("traffic");
    let mut back = Voyage::from_json(&old).unwrap();
    assert!(back.to_save().unwrap().get("traffic").is_none());
}

#[test]
fn the_prologue_has_no_traffic() {
    let mut voyage = voyage();
    voyage.start_outage();
    assert!(voyage.timetable().is_none() && voyage.sails().is_empty());
}
