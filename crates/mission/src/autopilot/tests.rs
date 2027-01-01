use super::*;
use crate::{Controls, Destination, Voyage, captain, defence::Frequency, docking, station::Site};
use serde_json::Value;
use sim::{Mode, ShipId, clock::TICKS_PER_SECOND, ship::Ship, time::from_date};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

#[test]
fn orders_are_brought_within_limits() {
    let along = Vec3::new(0.0, 3.0, 0.0);
    let burn = |g, seconds| Order::Burn { along, g, seconds }.cleaned(0.4);
    let unit = Vec3::new(0.0, 1.0, 0.0);
    assert_eq!(burn(9.0, 1e9), Order::Burn { along: unit, g: 0.4, seconds: 3600.0 });
    assert_eq!(burn(-1.0, 0.0), Order::Burn { along: unit, g: 0.0, seconds: 1.0 });
    assert_eq!(burn(f64::NAN, f64::NAN), Order::Burn { along: unit, g: 0.0, seconds: 1.0 });
    let nowhere = Order::Burn { along: Vec3::ZERO, g: 0.1, seconds: 10.4 };
    assert_eq!(nowhere.cleaned(1.0), Order::Coast { seconds: 10.0 });
    assert_eq!(Order::Coast { seconds: 2.5 }.ticks(), 3 * STEP);
}

/// A classic Runge-Kutta flight of a constant acceleration, independent of the ship's steps.
fn fine(start: State, accel: Vec3, seconds: f64, step: f64) -> State {
    let mut s = start;
    let pull = |t: f64, pos: Vec3| gravity(t, pos) + accel;
    let end = start.t + seconds;
    while s.t < end - 1e-6 {
        let h = step.min(end - s.t);
        let (p, v) = (s.pos, s.vel);
        let (k1p, k1v) = (v, pull(s.t, p));
        let (k2p, k2v) = (v + k1v * (h / 2.0), pull(s.t + h / 2.0, p + k1p * (h / 2.0)));
        let (k3p, k3v) = (v + k2v * (h / 2.0), pull(s.t + h / 2.0, p + k2p * (h / 2.0)));
        let (k4p, k4v) = (v + k3v * h, pull(s.t + h, p + k3p * h));
        s.pos = p + (k1p + k2p * 2.0 + k3p * 2.0 + k4p) * (h / 6.0);
        s.vel = v + (k1v + k2v * 2.0 + k3v * 2.0 + k4v) * (h / 6.0);
        s.t += h;
    }
    s
}

#[test]
fn a_long_burn_matches_a_fine_independent_integration() {
    let date = from_date(2035, 9, 10);
    let station = crate::voyage::station_of(
        &crate::Flight::new(crate::FlightConfig {
            date,
            g: 0.1,
            destination: crate::Destination::usual(Body::Mars),
        })
        .unwrap(),
        crate::station::Site::Harbor1,
    );
    let start = destination(&station, station.alongside(date, 0.0).state(date).t);
    let a = 0.1 * G0;
    // Along the nose from the start: nothing to turn.
    let along = start.vel.normalize();
    let mut vessel = Vessel::new(start, Ship::new(ShipId::Kestrel), 5.0 * G0);
    vessel.burn_along(along, a);
    // Two days around the Earth and away from it.
    let seconds = 2.0 * 86_400.0;
    vessel.advance_to(seconds as u64 * u64::from(TICKS_PER_SECOND));
    let flown = vessel.state();
    let exact = fine(start, along * a, seconds, 0.25);
    let (pos, vel) = ((flown.pos - exact.pos).length(), (flown.vel - exact.vel).length());
    let way = (exact.pos - start.pos).length();
    println!("way {way:.3e} m, error {pos:.1} m, {vel:.5} m/s");
    assert!(pos < 2000.0 && vel < 1.0, "{pos} {vel}");
    assert!(vessel.impact().is_none());
}

/// A scripted program: the order for a view and the number of the call.
type Script = fn(&View, usize) -> Option<Order>;

struct Scripted(Script, Arc<AtomicUsize>);

struct Instance(Script, Arc<AtomicUsize>, usize);

impl AutopilotProgram for Scripted {
    fn fingerprint(&self) -> u64 {
        7
    }

    fn start(&self) -> Option<Box<dyn AutopilotInstance>> {
        Some(Box::new(Instance(self.0, self.1.clone(), 0)))
    }
}

impl AutopilotInstance for Instance {
    fn step(&mut self, view: &View) -> Option<Order> {
        self.1.fetch_add(1, Relaxed);
        self.2 += 1;
        (self.0)(view, self.2)
    }

    fn snapshot(&self) -> Vec<u8> {
        self.2.to_le_bytes().to_vec()
    }

    fn restore(&mut self, state: &[u8]) -> bool {
        let Ok(bytes) = state.try_into() else { return false };
        self.2 = usize::from_le_bytes(bytes);
        true
    }
}

/// A program that fails already while it is made.
struct Stillborn;

impl AutopilotProgram for Stillborn {
    fn fingerprint(&self) -> u64 {
        8
    }

    fn start(&self) -> Option<Box<dyn AutopilotInstance>> {
        None
    }
}

/// Flip and burn at a gentle 0.05 g, enough between the stations of Earth and Mars.
fn law(view: &View, _call: usize) -> Option<Order> {
    if arrived(view) {
        return Some(Order::Arrived);
    }
    let a = 0.05 * G0;
    let distance = view.pos.length();
    let seconds =
        (distance / view.velocity.length().max(50.0) / 20.0).clamp(2.0 * view.turn_seconds, 600.0);
    let ahead = view.pos + view.velocity * seconds;
    let fast = (2.0 * a * ahead.length()).sqrt().min(ahead.length() / 400.0 + 1.0);
    let error = -ahead.normalize() * fast - view.velocity;
    let g = (error.length() / seconds / G0).min(0.1);
    Some(Order::Burn { along: error, g, seconds })
}

/// Docked at Harbor 1 with `program` switched on.
fn offered(program: Arc<dyn AutopilotProgram>) -> Voyage {
    let mut v = captain::trial::world(ShipId::Kestrel).unwrap();
    v.set_autopilot_program(Offer::Ready(program));
    v.toggle_own_autopilot();
    v
}

/// Under way to Depot 2 with the program `script`, and the count of its calls.
fn flying(script: Script) -> (Voyage, Arc<AtomicUsize>) {
    let calls = Arc::new(AtomicUsize::new(0));
    let mut v = offered(Arc::new(Scripted(script, calls.clone())));
    v.fly_there(Destination::Station(Site::Depot2));
    for _ in 0..600 {
        if v.own_flying() {
            return (v, calls);
        }
        v.run_on(1.0);
    }
    panic!("does not set off: {:?}", v.own_notice());
}

/// Flies to `tick` with frames of `dt`, pressing "faster" up to the warp `most`.
fn frames(v: &mut Voyage, tick: u64, dt: f64, most: u32) -> bool {
    let mut swarm = false;
    for _ in 0..4_000_000 {
        swarm |= v.defence.running();
        if v.crash.is_some() || v.clock.ticks() >= tick {
            return swarm;
        }
        v.clock.set_limit(Some(tick as f64 / f64::from(TICKS_PER_SECOND)));
        if !v.defence.running() && v.clock.warp() < most {
            v.faster();
        }
        v.advance(dt);
    }
    panic!("stalls at tick {}", v.clock.ticks());
}

/// Everything but what hangs on the frames.
fn physics(v: &Voyage) -> Value {
    let mut out = v.to_json().unwrap();
    for key in ["clock", "trail", "next_trail", "prediction"] {
        out.as_object_mut().unwrap().remove(key);
    }
    if let Some(run) = out["autopilot"]["run"].as_object_mut() {
        run.remove("warp");
    }
    out
}

/// A flight to Depot 2 with swarms often, flown at two frame rates and warps.
fn swarms(automatic: bool) {
    let flown = |dt: f64, most: u32| {
        let (mut v, _) = flying(law);
        v.set_swarms(Frequency::Often);
        v.defence.set_automatic(automatic);
        let end = v.clock.ticks() + 7 * 86_400 * u64::from(TICKS_PER_SECOND);
        let met = frames(&mut v, end, dt, most);
        (v, met)
    };
    let (a, met) = flown(1.0 / 20.0, u32::MAX);
    let (b, _) = flown(1.0 / 31.0, 1000);
    assert!(met, "no swarm came");
    assert_eq!(a.clock.ticks(), b.clock.ticks());
    if let Some(crash) = a.crash() {
        assert!(!automatic && !a.own_flying(), "{:?}", a.own_notice());
        let other = b.crash().expect("one frame rate only");
        assert_eq!((crash.obstacle, crash.velocity), (other.obstacle, other.velocity));
        return;
    }
    let (x, y) = (physics(&a), physics(&b));
    let keys = x.as_object().unwrap().keys().chain(y.as_object().unwrap().keys());
    for key in keys {
        assert_eq!(x[key], y[key], "{key}");
    }
    assert!(a.own_flying() || a.vessel().arrived(), "{:?}", a.own_notice());
}

#[test]
fn a_swarm_during_an_own_flight_with_automatic_defence() {
    swarms(true);
}

#[test]
fn a_swarm_during_an_own_flight_without_automatic_defence() {
    swarms(false);
}

/// A key of the pilot.
type Press = fn(&mut Voyage);

#[test]
fn every_takeover_ends_the_program_for_good() {
    let keys: [(&str, Press); 6] = [
        ("P", Voyage::choose_autopilot),
        ("N", Voyage::toggle_manual),
        ("4", Voyage::orbit),
        ("G", Voyage::toggle_docking),
        ("I", |v| {
            let thrusters = docking::keys::Held::of(|k| k == docking::keys::ThrusterKey::I);
            v.control(Controls { thrusters, ..Controls::default() }, 0.02);
        }),
        ("throttle", |v| v.set_throttle(0.5)),
    ];
    for (key, press) in keys {
        let (mut v, calls) = flying(law);
        press(&mut v);
        assert!(!v.own_flying(), "{key}");
        assert_ne!(v.mode(), Mode::Program, "{key}");
        assert_eq!(v.own_notice(), Some(Notice::TakenOver), "{key}");
        let (before, mode) = (calls.load(Relaxed), v.mode());
        v.control(Controls::default(), 0.02);
        v.run_on(3600.0);
        assert_eq!((calls.load(Relaxed), v.mode()), (before, mode), "{key}");
    }
}

#[test]
fn n_takes_over_from_the_program_and_then_alternates() {
    let (mut v, _) = flying(law);
    let top = crate::modes::switches(&v).unwrap()[0];
    assert_eq!((top.state, top.label.get()), (crate::modes::State::Active, "DEIN AUTOPILOT"));
    for mode in [Mode::Manual, Mode::Coast, Mode::Manual] {
        v.toggle_manual();
        assert!(!v.own_flying() && v.mode() == mode);
    }
    // P hands over to the built-in autopilot, as `Voyage::autopilot` does.
    let (mut v, _) = flying(law);
    v.choose_autopilot();
    assert!(!v.own_flying());
    assert_ne!(v.mode(), Mode::Program);
}

/// The captain, who wants to go to Depot 2 and nowhere else.
struct ToDepot;

impl captain::CaptainProgram for ToDepot {
    fn fingerprint(&self) -> u64 {
        9
    }

    fn start(&self) -> Option<Box<dyn captain::CaptainInstance>> {
        Some(Box::new(ToDepot))
    }
}

impl captain::CaptainInstance for ToDepot {
    fn step(&mut self, _: &captain::View) -> Option<captain::Order> {
        Some(captain::Order::FlyTo(Site::Depot2))
    }

    fn snapshot(&self) -> Vec<u8> {
        Vec::new()
    }

    fn restore(&mut self, _: &[u8]) -> bool {
        true
    }
}

/// Runs the captain with `program` until it stops, which it has to: the ship then coasts.
fn given_up(program: Arc<dyn AutopilotProgram>) -> Voyage {
    let mut v = offered(program);
    v.set_captain_program(captain::Offer::Ready(Arc::new(ToDepot)));
    v.toggle_captain();
    for _ in 0..3000 {
        if v.captain_paused() {
            break;
        }
        v.run_on(60.0);
    }
    assert!(v.captain_paused(), "{:?} {:?}", v.captain_last(), v.own_notice());
    assert!(!v.own_flying() && !v.departing() && v.mode() == Mode::Coast, "{:?}", v.mode());
    assert!(v.crash().is_none());
    v
}

fn scripted(script: Script) -> Arc<dyn AutopilotProgram> {
    Arc::new(Scripted(script, Arc::default()))
}

fn stuck(why: captain::Why) -> Option<captain::Notice> {
    Some(captain::Notice::Stuck(why))
}

#[test]
fn the_captain_stops_when_the_program_fails_in_flight() {
    let v = given_up(scripted(|view, call| law(view, call).filter(|_| call < 5)));
    assert_eq!(v.captain_notice(), stuck(captain::Why::NoWay));
}

#[test]
fn the_captain_stops_when_the_program_claims_to_have_arrived() {
    let v = given_up(scripted(
        |view, call| {
            if call < 5 { law(view, call) } else { Some(Order::Arrived) }
        },
    ));
    assert_eq!(v.captain_notice(), stuck(captain::Why::NoWay));
}

#[test]
fn the_captain_stops_when_the_program_fails_at_once() {
    let v = given_up(Arc::new(Stillborn));
    assert_eq!(v.captain_notice(), stuck(captain::Why::NoWay));
}

#[test]
fn the_captain_stops_when_the_program_empties_the_tank() {
    // Everything the engine has, away from the Earth.
    let v = given_up(scripted(|view, _| {
        Some(Order::Burn { along: -view.gravity, g: view.max_g, seconds: 60.0 })
    }));
    assert!(v.vessel().ship().propellant <= 0.0);
    assert_eq!(v.captain_notice(), stuck(captain::Why::NoPropellant));
}
