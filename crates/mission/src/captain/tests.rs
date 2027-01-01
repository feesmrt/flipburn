//! The rules of the captain, with scripted programs.

use super::*;
use crate::{Controls, Stage, Voyage, trade::Program};
use crate::{defence::Frequency, mining::FieldSite, station::Site};
use serde_json::{Value, json};
use sim::{Mode, ShipId, Vec3};
use std::sync::Arc;

/// The program; the number is its memory.
type Script = fn(&View, &mut u8) -> Option<Order>;

struct Scripted(Script);

struct Instance(Script, u8);

impl CaptainProgram for Scripted {
    fn fingerprint(&self) -> u64 {
        7
    }

    fn start(&self) -> Option<Box<dyn CaptainInstance>> {
        Some(Box::new(Instance(self.0, 0)))
    }
}

impl CaptainInstance for Instance {
    fn step(&mut self, view: &View) -> Option<Order> {
        (self.0)(view, &mut self.1)
    }

    fn snapshot(&self) -> Vec<u8> {
        vec![1, self.1]
    }

    fn restore(&mut self, state: &[u8]) -> bool {
        let &[1, memory] = state else { return false };
        self.1 = memory;
        true
    }
}

/// Docked at Harbor 1 with the captain of `script` started.
fn started(script: Script) -> Voyage {
    start(ShipId::Kestrel, script)
}

fn start(ship: ShipId, script: Script) -> Voyage {
    let mut v = trial::world(ship).unwrap();
    v.set_captain_program(Offer::Ready(Arc::new(Scripted(script))));
    v.toggle_captain();
    assert!(v.captain_active());
    v
}

fn run(v: &mut Voyage, seconds: f64) {
    let end = v.clock.elapsed() + seconds;
    while v.clock.elapsed() < end {
        v.run_on(8.0);
    }
}

#[test]
fn without_a_docking_program_the_pilot_docks_and_the_captain_goes_on() {
    let mut v = started(|view, _| {
        Some(match (view.docked, view.last) {
            (Some(_), Last::Done) if view.cargo == [0; 6] => Order::Buy(Good::Food, 2),
            (Some(_), _) => Order::Wait,
            (None, _) => Order::Dock,
        })
    });
    // Away from the port, without a helper of any kind.
    v.captain.acting = true;
    v.toggle_docking();
    v.captain.acting = false;
    v.trade.owned[Program::Docking.index()] = false;
    run(&mut v, 300.0);
    assert!(v.captain_active(), "{:?}", v.captain_notice());
    assert_eq!(v.captain_last(), Some(Last::Refused(Why::NoDockingProgram)));
    assert!(v.captain_line().unwrap().contains("dock"), "{:?}", v.captain_line());
    assert!(v.vessel().docked().is_none());

    // Steering and the docking aids are the pilot's part now and do not stop it.
    v.control(Controls { translate: Vec3::new(0.1, 0.0, 0.0), ..Controls::default() }, 0.05);
    assert!(v.captain_active());
    // By hand: here the bought program stands in for the pilot's hands.
    v.trade.owned[Program::Docking.index()] = true;
    if v.vessel().docking().is_none() {
        v.toggle_docking();
    }
    v.toggle_program();
    assert!(v.captain_active() && v.program_flying());
    v.trade.owned[Program::Docking.index()] = false;
    run(&mut v, 1800.0);
    assert!(v.vessel().secured(), "{:?}", v.docking());
    assert!(v.captain_active());
    assert_eq!(v.captain_log().len(), 1);
}

#[test]
fn what_the_pilot_does_stops_it_and_the_same_key_starts_it_again() {
    let mut v = started(|_, _| Some(Order::Wait));
    let stops: [fn(&mut Voyage); 3] = [
        |v| v.depart(),
        |v| {
            v.buy(Good::Food, 1);
        },
        |v| v.toggle_docking(),
    ];
    for stop in stops {
        assert!(v.captain_active());
        stop(&mut v);
        assert!(v.captain_paused());
        assert_eq!(v.captain_notice(), Some(Notice::Paused));
        assert_eq!(v.captain_last(), Some(Last::Refused(Why::Interrupted)));
        v.toggle_captain();
    }
    v.toggle_captain();
    assert!(v.captain_paused());
}

#[test]
fn n_takes_the_ship_from_the_captain_and_p_leaves_its_flight_alone() {
    let mut v = started(|_, _| Some(Order::FlyTo(Site::Depot2)));
    run(&mut v, 3600.0);
    assert_eq!(v.mode(), Mode::Autopilot);
    v.choose_autopilot();
    assert!(v.captain_active());
    v.toggle_manual();
    assert!(v.captain_paused() && v.mode() == Mode::Manual);
    v.toggle_manual();
    assert_eq!(v.mode(), Mode::Coast);
}

#[test]
fn ten_refusals_in_a_row_stop_it() {
    let mut v = started(|_, _| Some(Order::Sell(Good::Ore, 1)));
    run(&mut v, 60.0);
    assert!(v.captain_paused());
    assert_eq!(v.captain_notice(), Some(Notice::Stuck(Why::NotAboard)));
    assert!(v.captain_log().is_empty());
}

#[test]
fn a_program_that_fails_leaves_the_ship_to_the_pilot() {
    let mut v = started(|view, _| (view.time < 100.0).then_some(Order::Wait));
    run(&mut v, 400.0);
    assert!(!v.captain_active() && !v.captain_paused());
    assert_eq!(v.captain_notice(), Some(Notice::Failed));
    assert!(v.vessel().secured() && v.crash().is_none());
}

#[test]
fn saves_carry_the_captain_and_only_once_there_is_one() {
    let mut without = trial::world(ShipId::Kestrel).unwrap();
    assert!(without.to_json().unwrap().get("captain").is_none());
    let mut v = started(|view, _| {
        Some(if view.cargo == [0; 6] { Order::Buy(Good::Food, 3) } else { Order::Wait })
    });
    run(&mut v, 100.0);
    let save = v.to_json().unwrap();
    assert!(save.get("captain").is_some());
    let mut back = Voyage::from_json(&save).unwrap();
    assert_eq!(back.captain_log(), v.captain_log());
    // The clock stands until the program is there again.
    let tick = back.clock.ticks();
    back.advance(0.1);
    assert_eq!(back.clock.ticks(), tick);
    back.set_captain_program(Offer::Ready(Arc::new(Scripted(|_, _| Some(Order::Wait)))));
    back.advance(1.0 / 30.0);
    assert!(back.clock.ticks() > tick && back.captain_active());
    assert_eq!(back.stage(), Stage::Open);
    // Damage is foreign input, not a panic.
    for key in ["next", "order", "warp", "state", "last"] {
        let mut broken = save.clone();
        broken["captain"]["run"][key] = serde_json::json!(-1);
        assert!(Voyage::from_json(&broken).is_err(), "{key}");
    }
    without.toggle_captain();
    assert_eq!(without.captain_notice(), Some(Notice::NotReady));
}

/// Docks at the stations of `route` one after the other, refuelling at each; then waits.
fn travel(view: &View, leg: &mut u8, route: &[Site]) -> Option<Order> {
    if view.last == Last::Running {
        return Some(Order::Wait);
    }
    let Some(&to) = route.get(usize::from(*leg)) else { return Some(Order::Wait) };
    if view.docked == Some(to) {
        *leg += 1;
        return Some(Order::Refuel);
    }
    Some(if view.near == Some(to) { Order::Dock } else { Order::FlyTo(to) })
}

const THREE: [Site; 3] = [Site::CeresPort, Site::VestaPost, Site::Harbor1];
const THERE_AND_BACK: [Site; 2] = [Site::Depot2, Site::Harbor1];

fn legs(v: &Voyage) -> u8 {
    v.captain.run.as_ref().map_or(0, |r| match &r.flying {
        voyage::Flying::Running { instance, .. } => instance.snapshot()[1],
        voyage::Flying::Waiting(saved) => saved.state[1],
    })
}

/// Runs until `done` or for `days`; what was last seen if the captain stopped.
fn until(v: &mut Voyage, days: f64, done: impl Fn(&Voyage) -> bool) -> bool {
    let end = v.clock.elapsed() + days * 86_400.0;
    while v.clock.elapsed() < end {
        if done(v) {
            return true;
        }
        if !v.captain_active() {
            return false;
        }
        let step = if v.docking().is_some() { 60.0 } else { 3600.0 };
        v.run_on(step);
    }
    done(v)
}

fn story(v: &Voyage) -> String {
    format!(
        "{:?} {:?} {:?} day {:.1} fuel {:.0} hull {}",
        v.captain_line(),
        v.captain_last(),
        v.captain_notice(),
        v.clock.elapsed() / 86_400.0,
        v.vessel().ship().propellant / 1e3,
        v.defence.hull()
    )
}

#[test]
fn harbor_ceres_vesta_and_home() {
    let mut v = started(|view, leg| travel(view, leg, &THREE));
    let home = until(&mut v, 90.0, |v| legs(v) == 3);
    assert!(home && v.captain_active(), "leg {} {}", legs(&v), story(&v));
    println!("{}", story(&v));
}

/// Every other ship either makes the round or stops with a reason.
fn round_with(ship: ShipId) {
    let mut v = start(ship, |view, leg| travel(view, leg, &THERE_AND_BACK));
    let home = until(&mut v, 60.0, |v| legs(v) == 2);
    println!("{ship:?}: {home} {}", story(&v));
    if !home {
        let stuck = matches!(v.captain_notice(), Some(Notice::Stuck(Why::NoPropellant)));
        assert!(ship == ShipId::Swift && stuck, "{ship:?}: {}", story(&v));
    }
}

#[test]
fn the_swift_makes_the_round_or_says_why_not() {
    round_with(ShipId::Swift);
}

#[test]
fn the_heron_makes_the_round() {
    round_with(ShipId::Heron);
}

#[test]
fn the_albatross_makes_the_round() {
    round_with(ShipId::Albatross);
}

#[test]
fn undock_alone_and_followed_by_a_flight() {
    let mut v = started(|view, step| {
        if view.last == Last::Running {
            return Some(Order::Wait);
        }
        *step += 1;
        Some(match *step {
            1 => Order::Undock,
            2 => Order::Wait,
            3 => Order::FlyTo(Site::Depot2),
            4 => Order::Dock,
            _ => Order::Wait,
        })
    });
    assert!(until(&mut v, 0.1, |v| v.captain_last() == Some(Last::Done)), "{}", story(&v));
    assert!(v.vessel().docked().is_none(), "{:?}", v.docking());
    let arrived = until(&mut v, 30.0, |v| {
        v.vessel().secured() && v.docking().is_some() && v.vessel().docked().is_some()
    });
    assert!(arrived, "{}", story(&v));
    let there = Site::of(&v.vessel().docking().unwrap().station);
    assert_eq!(there, Site::Depot2);
    assert!(v.crash().is_none());
}

/// Flies the captain to `tick` with frames of `dt`, pressing "faster" as a player would.
fn frames(v: &mut Voyage, tick: u64, dt: f64) -> bool {
    let mut swarm = false;
    for _ in 0..4_000_000 {
        swarm |= v.defence.running();
        if v.crash.is_some() || (v.clock.ticks() >= tick && !v.is_replanning()) {
            return swarm;
        }
        v.clock.set_limit(Some(tick as f64 / 64.0));
        if v.captain_active() && !v.defence.running() {
            v.faster();
        }
        v.advance(dt);
        if v.is_replanning() {
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
    }
    panic!("stalls: {}", story(v));
}

fn physics(v: &Voyage) -> Value {
    let mut out = v.to_json().unwrap();
    // The prediction is a drawing, made anew every so many seconds of wall time.
    for key in ["clock", "trail", "next_trail", "prediction"] {
        out.as_object_mut().unwrap().remove(key);
    }
    if let Some(run) = out["captain"]["run"].as_object_mut() {
        run.remove("warp");
    }
    out
}

/// A flight to Depot 2 with swarms often, flown at two frame rates.
fn swarms(automatic: bool) {
    let flown = |dt: f64| {
        let mut v = started(|view, leg| travel(view, leg, &[Site::Depot2]));
        v.set_swarms(Frequency::Often);
        v.defence.set_automatic(automatic);
        let end = v.clock.ticks() + 7 * 86_400 * 64;
        let met = frames(&mut v, end, dt);
        (v, met)
    };
    let (a, met) = flown(1.0 / 20.0);
    let (b, _) = flown(1.0 / 31.0);
    println!("automatic {automatic}: swarm met {met}, {}", story(&a));
    assert!(met, "no swarm came");
    if let Some(crash) = a.crash() {
        // Nobody shot: the rocks took the ship, and the captain ends with it.
        assert!(!automatic && !a.captain_active(), "{}", story(&a));
        let other = b.crash().expect("one frame rate only");
        assert_eq!((crash.obstacle, crash.velocity), (other.obstacle, other.velocity));
        assert_eq!(a.clock.ticks(), b.clock.ticks());
        return;
    }
    let (x, y) = (physics(&a), physics(&b));
    let keys = x.as_object().unwrap().keys().chain(y.as_object().unwrap().keys());
    for key in keys {
        assert_eq!(x[key], y[key], "{key}");
    }
    if a.defence.hull() >= LEAST_HULL {
        assert!(a.captain_active() && legs(&a) == 1, "{}", story(&a));
    } else {
        assert!(a.captain_paused(), "{}", story(&a));
        assert_eq!(a.captain_last(), Some(Last::Refused(Why::Interrupted)));
    }
}

#[test]
fn a_swarm_on_the_way_with_automatic_defence() {
    swarms(true);
}

#[test]
fn a_swarm_on_the_way_without_automatic_defence() {
    swarms(false);
}

#[test]
fn a_hull_below_half_stops_it_docked_until_repaired() {
    let mut v = started(|_, _| Some(Order::Wait));
    v.defence.set_hull(LEAST_HULL - 1);
    run(&mut v, 120.0);
    assert!(v.captain_paused());
    assert_eq!(v.captain_notice(), Some(Notice::Hull));
    // Without a repair the same key does not help.
    v.toggle_captain();
    run(&mut v, 10.0);
    assert!(v.captain_paused());
    v.toggle_service(crate::docking::Service::Repair);
    run(&mut v, 3600.0);
    assert!(v.defence.hull() >= LEAST_HULL, "{}", v.defence.hull());
    v.toggle_captain();
    run(&mut v, 120.0);
    assert!(v.captain_active());
}

#[test]
fn a_hull_below_half_stops_it_in_flight_and_the_ship_flies_on() {
    let mut v = started(|view, leg| travel(view, leg, &[Site::Depot2]));
    assert!(until(&mut v, 2.0, |v| v.mode() == sim::Mode::Autopilot));
    v.defence.set_hull(LEAST_HULL - 1);
    run(&mut v, 3600.0);
    assert!(v.captain_paused());
    assert_eq!(v.captain_notice(), Some(Notice::Hull));
    assert_eq!(v.mode(), sim::Mode::Autopilot, "the flight goes on");
    v.defence.set_hull(100);
    v.toggle_captain();
    assert!(until(&mut v, 30.0, |v| legs(v) == 1), "{}", story(&v));
    assert!(v.captain_active());
}

#[test]
fn a_port_taken_by_another_ship_is_passed_over() {
    let mut v = trial::world(ShipId::Kestrel).unwrap();
    let ports = Site::Harbor1.ports();
    let number = |v: &Voyage| {
        let port = v.vessel().docking().unwrap().port;
        ports.iter().position(|&p| p == port).unwrap()
    };
    let own = number(&v);
    // Waiting at one port until another ship lies at some other port.
    let end = v.clock.elapsed() + 100.0 * 86_400.0;
    let other = loop {
        if let Some(&p) = v.ports_taken(Site::Harbor1).iter().find(|&&p| p != own) {
            break p;
        }
        assert!(v.clock.elapsed() < end, "no other ship ever came");
        v.run_on(600.0);
    };
    // The ship is set down in front of that port.
    v.toggle_docking();
    v.run_on(8.0);
    v.toggle_docking();
    let (station, t) = (v.station(Site::Harbor1), v.clock.time());
    let (port, there) = (ports[other], station.state(t));
    let pos = there.pos + station.attitude(t).rotate(port.position + port.axis * 60.0);
    let mut json = v.to_json().unwrap();
    let ship = &mut json["vessel"];
    ship["pos"] = json!([pos.x, pos.y, pos.z]);
    ship["vel"] = json!([there.vel.x, there.vel.y, there.vel.z]);
    ship["route"] = Value::Null;
    ship["hold"] = Value::Null;
    ship["mode"] = json!("Coast");
    ship.as_object_mut().unwrap().remove("docking");
    let mut v = Voyage::from_json(&json).unwrap();
    v.trade.owned[Program::Docking.index()] = true;
    let taken = v.ports_taken(Site::Harbor1);
    assert!(taken.contains(&other), "{taken:?}");
    v.set_captain_program(Offer::Ready(Arc::new(Scripted(|_, _| Some(Order::Dock)))));
    v.toggle_captain();
    assert!(until(&mut v, 0.2, |v| v.vessel().secured()), "{}", story(&v));
    println!("in front of port {other}, taken {taken:?}, docked at {}", number(&v));
    assert!(!v.ports_taken(Site::Harbor1).contains(&number(&v)), "shares a port");
    assert_ne!(number(&v), other);
}

/// At rest in the middle of the field at Vesta.
fn in_field() -> Voyage {
    let world = trial::world(ShipId::Kestrel).unwrap();
    let mut json = world.to_json().unwrap();
    let middle = world.field_centre(FieldSite::Vesta);
    let ship = &mut json["vessel"];
    ship["pos"] = json!([middle.pos.x, middle.pos.y, middle.pos.z]);
    ship["vel"] = json!([middle.vel.x, middle.vel.y, middle.vel.z]);
    ship["route"] = Value::Null;
    ship["hold"] = Value::Null;
    ship["mode"] = json!("Coast");
    ship.as_object_mut().unwrap().remove("docking");
    let mut v = Voyage::from_json(&json).unwrap();
    v.advance(1.0 / 64.0);
    assert_eq!(v.field(), Some(FieldSite::Vesta));
    v
}

#[test]
fn dock_in_a_mining_field_is_refused_and_says_why() {
    let mut v = in_field();
    v.set_captain_program(Offer::Ready(Arc::new(Scripted(|_, _| Some(Order::Dock)))));
    v.toggle_captain();
    assert!(v.captain_active(), "{:?}", v.captain_notice());
    run(&mut v, 600.0);
    assert!(v.captain_paused(), "{}", story(&v));
    assert_eq!(v.captain_last(), Some(Last::Refused(Why::NoStation)));
    assert_eq!(v.captain_notice(), Some(Notice::Stuck(Why::NoStation)));
    assert!(v.crash().is_none());
}

#[test]
fn the_playground_has_everything_at_every_station_with_every_ship() {
    use crate::{station::Site, trade::Program};
    std::thread::scope(|scope| {
        for site in Site::ALL {
            scope.spawn(move || {
                for ship in sim::ShipId::ALL {
                    let v = super::trial::playground(*ship, site).expect("docked");
                    let docking = v.vessel().docking().expect("at a port");
                    assert_eq!(Site::of(&docking.station), site, "{ship:?}");
                    assert!(v.vessel().secured() && v.crash().is_none() && !v.learning());
                    assert!(Program::ALL.iter().all(|&p| v.bought(p)));
                    assert!(v.trade().unwrap().money() >= 1_000_000);
                }
            });
        }
    });
}
