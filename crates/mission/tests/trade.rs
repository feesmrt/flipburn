//! Trade, bought programs and the story in the free game: a round trip with the real voyage,
//! costs at any frame rate, nobody left stuck, saves and old saves.

use mission::{
    Controls, Destination, Flight, FlightConfig, Systems, Voyage,
    defence::Frequency,
    docking,
    station::Site,
    story::Message,
    trade::{FUEL_PRICE, Program, START_MONEY, market::Good},
    voyage::EMERGENCY_G,
};
use serde_json::{Value, json};
use sim::{Aim, Pilot, Vec3, time::from_date};
use std::{sync::Arc, thread, time::Duration};

const HARBOR: Destination = Destination::Station(Site::Harbor1);
const DEPOT: Destination = Destination::Station(Site::Depot2);
const DAY: f64 = 86_400.0;
const TANK: f64 = 250e3;

#[derive(Debug)]
struct Steady;

impl Pilot for Steady {
    fn steer(&self, angle: f64, rate: f64) -> Option<f64> {
        Some((0.5 * angle - 1.5 * rate).clamp(-1.0, 1.0))
    }
}

fn systems(solved: bool) -> Systems {
    Systems {
        yaw: true,
        thrusters: true,
        hold: true,
        throttle: true,
        boost: true,
        aim: true,
        engine: true,
        drill: true,
        guns: solved,
        arrays: true,
        repaired: true,
    }
}

fn equip(v: &mut Voyage) {
    v.set_systems(Some(systems(false)));
    v.set_pilot(Some(Arc::new(Steady)));
}

/// The free game right after the prologue, beside Harbor 1 on a fresh journey.
fn open() -> Voyage {
    let config = FlightConfig { date: from_date(2035, 9, 10), g: 0.3, destination: DEPOT };
    let mut v = Voyage::new(Flight::new(config).unwrap());
    v.start_outage();
    equip(&mut v);
    v.open_up();
    v.set_swarms(Frequency::Off);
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

fn wait(v: &mut Voyage) {
    for _ in 0..24_000 {
        if !v.is_replanning() && !v.is_planning() {
            return;
        }
        thread::sleep(Duration::from_millis(5));
        v.advance(0.0);
    }
    panic!("planning does not end");
}

fn fly_to(v: &mut Voyage, t: f64) {
    for level in [100_000_u32, 10_000, 1_000, 100, 10, 1] {
        warp(v, level);
        while t - v.clock().time() > f64::from(level) * 0.25 {
            v.advance(0.25);
            assert!(v.crash().is_none() && !v.clock().at_limit(), "{:?}", v.crash());
        }
    }
    while v.clock().time() < t {
        v.advance(1.0 / 64.0);
    }
}

/// A test pilot with the thruster keys only: lines up, flies in front of the port and pushes in.
fn dock(v: &mut Voyage) {
    warp(v, 1);
    v.toggle_docking();
    assert!(v.docking().is_some(), "{:?}", v.hint().map(|h| h.get()));
    v.aim(Aim::Target);
    let dt = 0.125;
    let mut time = 0.0;
    while v.docking().unwrap().1.turn.length() > 0.5_f64.to_radians() {
        v.control(Controls::default(), dt);
        v.advance(dt);
        time += dt;
        assert!(time < 300.0, "does not line up");
    }
    let mut last: Option<Vec3> = None;
    let mut ahead = 60.0;
    while !v.docked() {
        assert!(time < 3000.0, "no contact: {:?}", v.docking());
        let r = v.docking().unwrap().1;
        let error = r.offset + Vec3::new(0.0, ahead, 0.0);
        let speed = last.map_or(Vec3::ZERO, |l| (l - r.offset) * (1.0 / dt));
        last = Some(r.offset);
        if error.length() < 1.0 && speed.length() < 0.1 {
            ahead = if ahead > 1.0 { 1.0 } else { -0.5 };
        }
        let most = if ahead > 1.0 { 3.0 } else { 0.08 };
        let key = |e: f64, u: f64| {
            let wanted = (0.05 * e.abs()).sqrt().min(most);
            if e.abs() > 0.05 && u * e.signum() < wanted - 0.01 {
                e.signum()
            } else if u * e.signum() > wanted + 0.03 {
                -e.signum()
            } else {
                0.0
            }
        };
        let translate =
            Vec3::new(key(error.x, speed.x), key(error.y, speed.y), key(error.z, speed.z));
        v.control(Controls { translate, ..Controls::default() }, dt);
        v.advance(dt);
        time += dt;
    }
    for _ in 0..640 {
        v.advance(1.0 / 64.0);
    }
    assert!(v.vessel().secured());
}

/// Runs the station service until it ends.
fn serve(v: &mut Voyage, index: usize, dt: f64) {
    v.serve(index);
    warp(v, 1);
    for _ in 0..2_000_000 {
        let d = v.defence();
        if !(v.vessel().refuelling() || d.repairing() || d.reloading()) {
            break;
        }
        v.advance(dt);
    }
}

/// Leaves the dock for `to`, flies there and docks.
fn leg(v: &mut Voyage, to: Destination) -> (f64, f64) {
    let (start, tank) = (v.clock().time(), v.vessel().ship().propellant);
    v.pending.destination = to;
    v.pending.g = EMERGENCY_G;
    v.depart();
    wait(v);
    warp(v, 1);
    for _ in 0..100_000 {
        if !v.departing() && !v.is_replanning() {
            break;
        }
        if v.is_replanning() {
            wait(v);
        } else {
            v.advance(0.125);
        }
    }
    assert!(!v.departing(), "{:?}", v.refusal());
    let end = v.flight().track.end().t;
    fly_to(v, end + 60.0);
    dock(v);
    ((v.clock().time() - start) / DAY, tank - v.vessel().ship().propellant)
}

fn at_harbor() -> Voyage {
    let mut v = open();
    dock(&mut v);
    v
}

fn save(v: &Voyage) -> Value {
    serde_json::from_str(&v.to_json().expect("a save").to_string()).unwrap()
}

fn load(save: &Value) -> Voyage {
    let mut v = Voyage::from_json(save).unwrap();
    equip(&mut v);
    v
}

/// The voyage with money, debt and propellant as given.
fn with(v: &Voyage, money: u64, debt: u64, propellant: Option<f64>) -> Voyage {
    let mut s = save(v);
    if s.get("trade").is_none() {
        // A fresh trade is not written: buy and sell nothing to get one.
        let mut other = load(&s);
        other.buy(Good::Food, 1);
        s = save(&other);
        s["trade"]["cargo"] = json!([0, 0, 0, 0, 0, 0]);
    }
    s["trade"]["money"] = json!(money);
    s["trade"]["debt"] = json!(debt);
    if let Some(kg) = propellant {
        s["vessel"]["propellant"] = json!(kg);
    }
    load(&s)
}

fn money(v: &Voyage) -> (u64, u64) {
    let trade = v.trade().unwrap();
    (trade.money(), trade.debt())
}

/// Sells the hold, fills the tank if asked, then buys the goods in this order as far as the hold
/// and the money go.
fn deal(v: &mut Voyage, fill: bool, buy: &[Good]) {
    for good in Good::ALL {
        v.sell(good, u32::MAX);
    }
    if fill {
        serve(v, 0, 0.25);
        assert_eq!(v.vessel().ship().propellant, TANK);
    }
    for &good in buy {
        v.buy(good, u32::MAX);
    }
}

#[test]
fn a_round_trip_with_the_real_voyage_earns() {
    let mut v = at_harbor();
    assert_eq!(money(&v), (START_MONEY, 0));
    deal(&mut v, false, &[Good::Parts, Good::Food]);
    let (days, used) = leg(&mut v, DEPOT);
    println!("Earth-Mars at 0.1 g: {days:.1} days, {:.1} t", used / 1e3);
    deal(&mut v, true, &[Good::Platinum, Good::Ore]);
    let (days, used) = leg(&mut v, HARBOR);
    println!("Mars-Earth at 0.1 g: {days:.1} days, {:.1} t", used / 1e3);
    deal(&mut v, true, &[]);
    let (cash, debt) = money(&v);
    let profit = cash as i64 - debt as i64 - START_MONEY as i64;
    println!("round trip: {profit} Cr after all costs, {cash} Cr on hand");
    assert!((4_000..=10_000).contains(&profit), "{profit}");
    assert_eq!(
        v.story_log().log(),
        [Message::Harbor, Message::SecondShip, Message::Wreck, Message::FirstSale]
    );
}

/// With a full hold and a full tank the emergency autopilot reaches the belt and comes back, and
/// the tour pays.
#[test]
fn a_tour_through_the_belt_with_a_full_hold() {
    let ceres = Destination::Station(Site::CeresPort);
    let vesta = Destination::Station(Site::VestaPost);
    let mut v = with(&at_harbor(), 20_000, 0, Some(TANK));
    let load = |v: &Voyage| v.trade().unwrap().load();
    deal(&mut v, false, &[Good::Parts, Good::Medicine, Good::Food, Good::Ice]);
    assert_eq!(load(&v), 60);
    for (to, buy) in [
        (ceres, &[Good::Platinum, Good::Ice][..]),
        (vesta, &[Good::Platinum, Good::Ore][..]),
        (HARBOR, &[][..]),
    ] {
        let (days, used) = leg(&mut v, to);
        println!("to {}: {days:.1} days, {:.0} t", to.name(), used / 1e3);
        deal(&mut v, true, buy);
        assert!(buy.is_empty() || load(&v) == 60, "{}: {}", to.name(), load(&v));
    }
    let (cash, debt) = money(&v);
    let profit = cash as i64 - debt as i64 - 20_000;
    println!("tour: {profit} Cr after all costs");
    assert!(profit > 4_000, "{profit}");
    let log = v.story_log().log().to_vec();
    assert!(log.contains(&Message::CheapOre) && log.contains(&Message::Container), "{log:?}");
}

#[test]
fn services_cost_the_same_at_any_frame_rate() {
    let v = with(&at_harbor(), 1_000, 0, Some(40e3));
    let base = save(&v);
    let run = |dt: f64| {
        let mut v = load(&base);
        let end = v.clock().time() + 900.0;
        v.serve(0);
        while v.clock().time() + dt <= end {
            v.advance(dt);
        }
        fly_to(&mut v, end);
        (money(&v), v.vessel().ship().propellant.to_bits(), v.vessel().refuelling())
    };
    let first = run(1.0 / 64.0);
    // 1,000 Cr pay 83 t.
    assert_eq!(first, ((1_000 - 83 * FUEL_PRICE, 0), (123e3_f64).to_bits(), false));
    for dt in [0.1, 1.0, 17.0] {
        assert_eq!(run(dt), first, "{dt}");
    }
    // Stopped halfway and saved, it goes on to the same end.
    let mut half = load(&base);
    half.serve(0);
    for _ in 0..30 {
        half.advance(0.2);
    }
    assert!(half.vessel().refuelling());
    let mut back = load(&save(&half));
    serve(&mut half, 2, 0.25);
    serve(&mut back, 2, 0.25);
    assert_eq!(money(&back), money(&half));
    assert_eq!(
        back.vessel().ship().propellant.to_bits(),
        half.vessel().ship().propellant.to_bits()
    );
}

#[test]
fn nobody_gets_stuck() {
    // No money, a debt and an almost empty tank.
    let mut v = with(&at_harbor(), 0, 9_000, Some(1e3));
    let panel = docking::panel(&v).unwrap();
    assert!(panel.rows[0].status.contains("credit") || panel.rows[0].status.contains("Kredit"));
    serve(&mut v, 0, 0.25);
    let filled = v.vessel().ship().propellant;
    let (cash, debt) = money(&v);
    assert!(filled > 50e3 && filled < TANK, "{filled}");
    assert_eq!(cash, 0);
    assert_eq!(debt, 9_000 + ((filled - 1e3) / 1e3).round() as u64 * FUEL_PRICE);
    // Goods on credit too, and the way to the next station is open.
    v.buy(Good::Food, 100);
    assert!(v.trade().unwrap().cargo(Good::Food) > 0);
    let (_, used) = leg(&mut v, DEPOT);
    assert!(used < filled, "{used}");
    let before = money(&v).1;
    v.sell(Good::Food, 100);
    assert!(money(&v).1 < before);
    // And from there on again, without money.
    serve(&mut v, 0, 0.25);
    leg(&mut v, HARBOR);
}

#[test]
fn saves_keep_cargo_money_and_story_bit_for_bit() {
    let mut v = at_harbor();
    v.buy(Good::Ice, 40);
    let load_kg = f64::from(v.trade().unwrap().load()) * 1e3;
    assert_eq!(v.vessel().ship().cargo, load_kg);
    let empty = {
        let mut ship = *v.vessel().ship();
        ship.cargo = 0.0;
        ship.delta_v()
    };
    assert!(v.vessel().ship().delta_v() < empty);
    let mut back = load(&save(&v));
    assert_eq!(back.trade(), v.trade());
    assert_eq!(back.story_log(), v.story_log());
    assert_eq!(back.vessel().ship().cargo, load_kg);
    let (a, b) = (leg(&mut v, DEPOT), leg(&mut back, DEPOT));
    assert_eq!(a.1.to_bits(), b.1.to_bits());
    assert_eq!(back.to_json(), v.to_json());
    // The same prices at the far end.
    let prices = |v: &Voyage| {
        let at = v.dealer().unwrap();
        Good::ALL.map(|g| (at.buy_price(g, 0.0), at.sell_price(g, 0.0)))
    };
    assert_eq!(prices(&v), prices(&back));
}

#[test]
fn old_saves_start_with_the_start_money() {
    let v = at_harbor();
    let mut s = save(&v);
    let object = s.as_object_mut().unwrap();
    object.remove("trade");
    object.remove("story");
    let old = load(&s);
    assert_eq!(money(&old), (START_MONEY, 0));
    assert_eq!(old.vessel().ship().cargo, 0.0);
    assert_eq!(old.story_log().log(), [Message::Harbor]);
    assert_eq!(old.story_message(), None);
}

#[test]
fn bought_programs_work_and_can_be_switched_back() {
    let mut v = at_harbor();
    assert!(!v.buy_program(Program::Defence), "no money for it");
    let mut v = with(&v, 200_000, 0, None);
    assert!(!v.defended());
    assert_eq!(v.autopilot_limit(), Some(EMERGENCY_G));
    for program in Program::ALL {
        assert!(v.buy_program(program));
        assert!(!v.buy_program(program), "only once");
    }
    let price: u64 = Program::ALL.iter().map(|p| p.price()).sum();
    assert_eq!(money(&v).0, 200_000 - price);
    assert!(v.defended() && v.defence().automatic());
    assert_eq!(v.autopilot_limit(), Some(0.3));
    v.step_thrust(50);
    assert_eq!(v.pending.g, 0.3);
    // Switching to the own one counts only once it is solved.
    v.switch_program(Program::Scanner);
    assert!(v.bought(Program::Scanner));
    v.set_own_solved([true, false, false]);
    assert!(!v.bought(Program::Scanner));
    v.switch_program(Program::Scanner);
    assert!(v.bought(Program::Scanner));
    assert!(v.bought(Program::Arrays) && v.bought(Program::Defence));
    let back = load(&save(&v));
    assert_eq!(back.autopilot_limit(), Some(0.3));
    assert!(back.bought(Program::Defence) && back.defended());
    // Away from the dock the bought arrays are out by themselves and fold at the key.
    let mut v = back;
    v.press_fresh();
    v.press_fresh();
    wait(&mut v);
    // Under thrust they would be folded.
    v.coast();
    let unfolded = |v: &mut Voyage| {
        for _ in 0..1_000 {
            v.advance(0.25);
        }
        v.power().share()
    };
    assert_eq!(unfolded(&mut v), 1.0);
    v.toggle_arrays();
    assert_eq!(unfolded(&mut v), 0.0);
}

#[test]
fn story_messages_come_once_and_in_order() {
    let mut v = at_harbor();
    assert_eq!(v.story_message(), Some(Message::Harbor));
    v.dismiss_story();
    assert_eq!(v.story_message(), Some(Message::SecondShip));
    v.set_own_solved([true, false, false]);
    v.set_own_solved([true, false, false]);
    v.set_own_solved([true, true, true]);
    let log = [
        Message::Harbor,
        Message::SecondShip,
        Message::Recordings,
        Message::Handwriting,
        Message::Key,
    ];
    assert_eq!(v.story_log().log(), log);
    let back = load(&save(&v));
    assert_eq!(back.story_log().log(), log);
    assert_eq!(back.story_message(), Some(Message::SecondShip));
}

/// Kills the speed around the Earth with the main engine and lets the ship fall.
fn crash(v: &mut Voyage) {
    warp(v, 1);
    if v.docked() {
        v.toggle_docking();
        for _ in 0..640 {
            v.advance(1.0 / 8.0);
        }
    }
    if v.vessel().docking().is_some() {
        v.toggle_docking();
    }
    v.coast();
    // Speed and retrograde against the orbit, not against the station.
    v.comma(false);
    v.aim(Aim::Retrograde);
    for _ in 0..640 {
        v.advance(1.0 / 8.0);
    }
    let speed = |v: &Voyage| {
        let ship = v.vessel().state();
        (ship.vel - sim::Body::Earth.state(ship.t).vel).length()
    };
    // Without programs to ask, the lever is the throttle.
    v.set_systems(None);
    v.set_throttle(1.0);
    let mut steps = 0;
    while speed(v) > 300.0 {
        v.advance(1.0 / 16.0);
        steps += 1;
        assert!(steps < 100_000, "the burn does not slow the ship: {} m/s", speed(v));
    }
    v.set_throttle(0.0);
    warp(v, 1_000);
    for _ in 0..100_000 {
        if v.crash().is_some() {
            equip(v);
            return;
        }
        v.advance(0.25);
    }
    panic!("no impact, {} m/s", speed(v));
}

#[test]
fn a_save_after_a_crash_leads_where_r_would_from_the_dock() {
    let mut v = with(&at_harbor(), 100_000, 0, None);
    assert!(v.buy_program(Program::Scanner));
    v.buy(Good::Food, 5);
    for _ in 0..8 {
        v.advance(0.125);
    }
    let docked = v.trade().unwrap().clone();
    v.dismiss_story();
    crash(&mut v);
    assert!(v.to_json().is_none());
    let save = v.to_save().expect("the wallet is kept");
    let mut back = load(&serde_json::from_str(&save.to_string()).unwrap());
    assert!(back.docked());
    let kept = back.trade().unwrap();
    assert_eq!((money(&back).0, kept.load()), (docked.money(), docked.load()));
    assert!(kept.owns(Program::Scanner));
    assert_eq!(back.story_log(), v.story_log());
    v.press_restart();
    equip(&mut v);
    assert_eq!(back.to_json(), v.to_json());
    back.advance(0.25);
}

#[test]
fn a_save_after_a_crash_without_a_dock_is_a_new_start_with_the_same_wallet() {
    let mut v = with(&at_harbor(), 100_000, 0, None);
    assert!(v.buy_program(Program::Defence));
    v.buy(Good::Food, 5);
    v.press_fresh();
    v.press_fresh();
    wait(&mut v);
    let (cash, debt) = money(&v);
    crash(&mut v);
    let save = v.to_save().expect("the wallet is kept");
    let back = load(&serde_json::from_str(&save.to_string()).unwrap());
    assert!(back.crash().is_none() && !back.docked());
    assert_eq!(money(&back), (cash, debt));
    assert!(back.bought(Program::Defence));
    assert_eq!(back.trade().unwrap().load(), 0);
    assert_eq!(back.story_log(), v.story_log());
    v.press_restart();
    equip(&mut v);
    assert_eq!(back.to_json(), v.to_json());
}

#[test]
fn a_fresh_journey_keeps_money_and_charges_the_filling() {
    let mut v = with(&at_harbor(), 5_000, 0, Some(200e3));
    v.buy(Good::Food, 3);
    let (cash, _) = money(&v);
    v.press_fresh();
    v.press_fresh();
    wait(&mut v);
    assert_eq!(money(&v), (cash, 50 * FUEL_PRICE));
    assert_eq!(v.trade().unwrap().load(), 0);
    assert_eq!(v.vessel().ship().cargo, 0.0);
    assert_eq!(v.story_log().log()[0], Message::Harbor);
}
