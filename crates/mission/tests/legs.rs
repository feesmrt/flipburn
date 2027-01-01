//! Further legs: from wherever the ship is, `Enter` flies on. Every pair of destinations, a long
//! journey with docking and refuelling recomputed here, departures, refusals, saves, the way back
//! after a crash and the guard against starting over.

use lang::Lang;
use mission::mining::FieldSite;
use mission::{
    Controls, DESTINATIONS, Destination, Flight, FlightConfig, Systems, Voyage, closest,
    docking::RowState,
    flight::parking_radius,
    hud,
    leg::{Outlook, Refusal},
    modes,
    station::{BESIDE, Site},
    voyage::{CAUGHT_HINT, FRESH_HINT, RESTART_HINT},
};
use serde_json::{Value, json};
use sim::{
    Aim, Body, G0, Mode, State, Vec3,
    autopilot::Target,
    docking::{DEPART_DISTANCE, HATCH, REFUEL_RATE},
    ship::{Ship, TANK},
    time::from_date,
};
use std::{thread, time::Duration};

const DAY: f64 = 86_400.0;
const HARBOR: Destination = Destination::Station(Site::Harbor1);
const DEPOT: Destination = Destination::Station(Site::Depot2);
const EARTH: Destination = Destination::Planet(Body::Earth);
const MARS: Destination = Destination::Planet(Body::Mars);
const VENUS: Destination = Destination::Planet(Body::Venus);
const MERCURY: Destination = Destination::Planet(Body::Mercury);
const JUPITER: Destination = Destination::Planet(Body::Jupiter);

fn voyage_at(date: f64, g: f64, destination: Destination) -> Voyage {
    Voyage::new(Flight::new(FlightConfig { date, g, destination }).unwrap())
}

fn usual() -> Voyage {
    voyage_at(from_date(2035, 9, 10), 0.3, DEPOT)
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

/// Waits for the planning thread; the clock stands meanwhile.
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

/// Flies on to the time `t`, then 1x.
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

/// Lets `seconds` of game time pass at 1x, in frames of one step.
fn pass(v: &mut Voyage, seconds: f64) {
    warp(v, 1);
    for _ in 0..(seconds * 8.0) as usize {
        v.advance(0.125);
    }
}

fn reload(v: &Voyage) -> Voyage {
    let text = v.to_json().expect("no crash").to_string();
    Voyage::from_json(&serde_json::from_str(&text).unwrap()).unwrap()
}

/// The voyage with a value of its save changed.
fn changed(v: &Voyage, change: impl FnOnce(&mut Value)) -> Voyage {
    let mut json = v.to_json().unwrap();
    change(&mut json);
    Voyage::from_json(&json).unwrap()
}

/// A voyage begun on `date` whose ship is at `place`: beside the station, or on the parking orbit.
fn at(date: f64, place: Destination) -> Voyage {
    let v = voyage_at(date, 0.3, DEPOT);
    let t = v.clock().time();
    let state = match place {
        Destination::Station(site) => v.station(site).alongside(t, -BESIDE).state(t),
        Destination::Field(_) => unreachable!("legs start at a station or a planet"),
        Destination::Planet(body) => {
            let radius = parking_radius(body).unwrap();
            let x = Vec3::new(1.0, 0.0, 0.0);
            Target::circular_orbit(body, radius, x, Vec3::Z).state(t)
        }
    };
    placed(&v, state)
}

/// The voyage with its ship coasting at `state`.
fn placed(v: &Voyage, state: State) -> Voyage {
    changed(v, |json| {
        let ship = &mut json["vessel"];
        ship["pos"] = json!([state.pos.x, state.pos.y, state.pos.z]);
        ship["vel"] = json!([state.vel.x, state.vel.y, state.vel.z]);
        ship["route"] = Value::Null;
        ship["hold"] = Value::Null;
        ship["mode"] = json!("Coast");
    })
}

/// Δv in m/s that `kg` of propellant give a ship with `propellant` kg in the tank.
fn delta_v_of(propellant: f64, kg: f64) -> f64 {
    let ship = Ship::default();
    let mass = ship.dry_mass + propellant;
    ship.exhaust_velocity * (mass / (mass - kg)).ln()
}

/// Propellant in kg that `delta_v` takes, by the rocket equation.
fn burnt(propellant: f64, delta_v: f64) -> f64 {
    let ship = Ship::default();
    (ship.dry_mass + propellant) * (1.0 - (-delta_v / ship.exhaust_velocity).exp())
}

/// What a leg did.
struct Report {
    g: f64,
    seconds: f64,
    propellant: f64,
    /// Shares by which the estimate was off.
    time_off: f64,
    fuel_off: f64,
    /// The share of the thrust with which the plan was solved.
    margin: f64,
    /// Distance to the station at the end, m.
    beside: Option<f64>,
    /// Smallest height above the destination's surface on the way, m.
    lowest: f64,
}

/// Asks for the leg to `to`, taking the suggested thrust if 0.3 g takes too much.
fn set_out(v: &mut Voyage, to: Destination) -> Result<mission::leg::NextLeg, Refusal> {
    set_out_with(v, to, 0.3)
}

/// [`set_out`] with the thrust `g` first.
fn set_out_with(v: &mut Voyage, to: Destination, g: f64) -> Result<mission::leg::NextLeg, Refusal> {
    v.pending.destination = to;
    v.pending.g = g;
    for _ in 0..2 {
        let estimate = v.next_leg();
        v.depart();
        wait(v);
        match v.refusal() {
            None => return Ok(estimate),
            Some(Refusal::Fuel(Some(lower))) if v.pending.g == g => v.pending.g = lower,
            Some(refusal) => return Err(refusal),
        }
    }
    Err(v.refusal().unwrap())
}

/// The ship is on the circular parking orbit of `body`, computed from the raw state and the
/// ephemeris: radius, speed, no motion towards or away from the planet, and its plane.
fn parked(v: &Voyage, body: Body, label: &str) {
    let ship = v.render_state().0;
    let centre = body.state(ship.t);
    let (r, u) = (ship.pos - centre.pos, ship.vel - centre.vel);
    let radius = parking_radius(body).unwrap();
    let speed = (body.mu() / radius).sqrt();
    assert!((r.length() / radius - 1.0).abs() < 0.01, "{label}: radius {} m", r.length());
    assert!((u.length() / speed - 1.0).abs() < 0.01, "{label}: {} of {speed} m/s", u.length());
    let climb = r.normalize().dot(u.normalize());
    assert!(climb.abs() < 0.01, "{label}: climbing {climb}");
    let normal = r.cross(u).normalize();
    assert!(normal.z > 0.999, "{label}: plane {normal:?}");
}

/// Flies the leg just planned to its end and checks the arrival.
fn arrive(
    v: &mut Voyage,
    to: Destination,
    estimate: &mission::leg::NextLeg,
    label: &str,
) -> Report {
    let plan = v.flight().plan;
    let tank = v.vessel().ship().propellant;
    let start = v.clock().time();
    assert_eq!(v.mode(), Mode::Autopilot, "{label}");
    assert_eq!(v.vessel().max_accel(), estimate.g * G0, "{label}");
    assert_eq!(v.flight().config.destination, to, "{label}");
    assert!(plan.accel <= 0.95 * estimate.g * G0 + 1e-9, "{label}");
    let end = v.flight().track.end().t;
    let lowest = closest(v.flight().track.states(), to.body()) - to.body().radius();
    assert!(lowest > 0.0, "{label}: {lowest} m");
    fly_to(v, end + 60.0);
    assert!(v.vessel().arrived(), "{label}");
    let used = tank - v.vessel().ship().propellant;
    let planned = burnt(tank, plan.delta_v());
    assert!((used - planned).abs() < 0.01 * planned + 100.0, "{label}: {used} {planned}");
    let ship = v.render_state().0;
    if let Destination::Planet(body) = to {
        parked(v, body, label);
    }
    let beside = to.site().map(|site| {
        let station = v.station(site).state(ship.t);
        let (d, s) = ((ship.pos - station.pos).length(), (ship.vel - station.vel).length());
        assert!((2e3..4e3).contains(&d) && s < 1.0, "{label}: {d} m, {s} m/s");
        d
    });
    let estimated_dv = delta_v_of(tank, estimate.propellant);
    Report {
        g: estimate.g,
        seconds: end - start,
        propellant: used,
        time_off: estimate.seconds / plan.duration() - 1.0,
        fuel_off: estimated_dv / plan.delta_v() - 1.0,
        margin: plan.accel / (estimate.g * G0),
        beside,
        lowest,
    }
}

/// The start dates, spread over 14 years.
fn date(k: usize) -> f64 {
    from_date(2028, 2, 1) + k as f64 * 2.63 * 365.25 * DAY
}

fn pairs() -> Vec<(Destination, Destination)> {
    let inner = || DESTINATIONS.into_iter().filter(|d| !d.body().is_small());
    inner().flat_map(|a| inner().filter(move |&b| b != a).map(move |b| (a, b))).collect()
}

const CERES_PORT: Destination = Destination::Station(Site::CeresPort);
const VESTA_POST: Destination = Destination::Station(Site::VestaPost);
const CERES: Destination = Destination::Planet(Body::Ceres);
const VESTA: Destination = Destination::Planet(Body::Vesta);
const PALLAS: Destination = Destination::Planet(Body::Pallas);
const HYGIEA: Destination = Destination::Planet(Body::Hygiea);

/// To the belt from both stations and back to one, on changing dates.
#[test]
fn flights_to_the_asteroids_arrive() {
    let targets = [CERES_PORT, CERES, VESTA_POST, VESTA, PALLAS, HYGIEA];
    for (i, to) in targets.into_iter().enumerate() {
        for (from, k) in [(HARBOR, i), (DEPOT, i + 3)] {
            for (from, to) in [(from, to), (to, from)] {
                pair(from, to, k % 6).unwrap_or_else(|r| panic!("{from:?} to {to:?}: {r:?}"));
            }
        }
    }
}

/// Between the two stations of the belt, and at both of them one can dock and refuel.
#[test]
fn one_docks_at_both_stations_of_the_belt() {
    let mut v = at(date(1), DEPOT);
    for to in [CERES_PORT, VESTA_POST] {
        let estimate = set_out(&mut v, to).unwrap_or_else(|r| panic!("{to:?}: {r:?}"));
        arrive(&mut v, to, &estimate, &to.name());
        dock(&mut v);
        refuel(&mut v);
        let copy = reload(&v);
        assert!(copy.docked());
        assert_eq!(copy.to_json(), v.to_json());
        leave_dock(&mut v);
    }
}

/// Undocks by hand and backs off, to where the next leg may start.
fn leave_dock(v: &mut Voyage) {
    v.toggle_docking();
    pass(v, 120.0);
    v.coast();
}

/// Flies the pair from the date; `None` with the reason if it is refused.
fn pair(from: Destination, to: Destination, k: usize) -> Result<Report, Refusal> {
    let mut v = at(date(k), from);
    let label = format!("{from:?} to {to:?}, date {k}");
    let estimate = set_out(&mut v, to)?;
    let report = arrive(&mut v, to, &estimate, &label);
    if report.margin > 0.949 {
        assert!(report.fuel_off.abs() < 0.03, "{label}: {}", report.fuel_off);
        assert!(report.time_off.abs() < 0.03, "{label}: {}", report.time_off);
    } else {
        // Flown gentler than estimated: less propellant than shown, and longer. The estimate itself
        // may be off by its 3 % on top.
        println!("{label}: flown with {:.2} of the thrust", report.margin);
        assert!(
            report.fuel_off > -0.03 && report.time_off < 0.03,
            "{label}: {} {}",
            report.fuel_off,
            report.time_off
        );
    }
    Ok(report)
}

/// Pairs and dates for which the planner finds no way, as the full sweep shows: none.
const NO_WAY: [(Destination, Destination, usize); 0] = [];

/// Every pair once, the dates taking turns, past those without a way.
#[test]
fn every_pair_of_destinations_is_flown() {
    let pairs = pairs();
    assert_eq!(pairs.len(), 42);
    for (i, (from, to)) in pairs.into_iter().enumerate() {
        let k = (i..i + 6).map(|k| k % 6).find(|&k| !NO_WAY.contains(&(from, to, k))).unwrap();
        pair(from, to, k).unwrap_or_else(|r| panic!("{from:?} to {to:?}: {r:?}"));
    }
}

/// Every pair on six dates, with the figures. Run with `--release -- --ignored --nocapture`.
#[test]
#[ignore = "a few minutes even in release"]
fn every_pair_on_every_date() {
    let (mut time_off, mut fuel_off, mut near, mut far) = (0.0_f64, 0.0_f64, f64::MAX, 0.0_f64);
    let (mut failures, mut refused) = (Vec::new(), Vec::new());
    println!("from             to               date  g     days    t    estimate: time   fuel");
    let mut low = f64::MAX;
    for (from, to) in pairs() {
        for k in 0..6 {
            match pair(from, to, k) {
                Ok(r) => {
                    println!(
                        "{:16} {:16} {k}  {:.2}  {:6.2}  {:5.1}  {:+.3}% {:+.3}% {:.2} {:.0} km",
                        from.name(),
                        to.name(),
                        r.g,
                        r.seconds / DAY,
                        r.propellant / 1e3,
                        100.0 * r.time_off,
                        100.0 * r.fuel_off,
                        r.margin,
                        r.lowest / 1e3
                    );
                    low = low.min(r.lowest);
                    if r.margin > 0.949 {
                        time_off = time_off.max(r.time_off.abs());
                        fuel_off = fuel_off.max(r.fuel_off.abs());
                    }
                    if let Some(d) = r.beside {
                        (near, far) = (near.min(d), far.max(d));
                    }
                }
                Err(refusal) => {
                    failures.push(format!("{from:?} to {to:?}, date {k}: {refusal:?}"));
                    refused.push((from, to, k));
                }
            }
        }
    }
    println!(
        "at 0.95: estimate at most {:.4}% time, {:.4}% Δv",
        100.0 * time_off,
        100.0 * fuel_off
    );
    println!("beside a station: {near:.1} to {far:.1} m");
    println!("lowest above the destination: {:.0} km", low / 1e3);
    println!("failures: {failures:#?}");
    // A date that newly fails is a regression; one that now works leaves the list.
    assert_eq!(refused, NO_WAY);
}

/// The test pilot of the docking tests: lines up, flies in front of the port and pushes in.
fn dock(v: &mut Voyage) {
    dock_at(v, None);
}

/// [`dock`], to a given port.
fn dock_at(v: &mut Voyage, port: Option<usize>) {
    warp(v, 1);
    v.toggle_docking();
    assert!(v.docking().is_some(), "{:?}", v.hint());
    // A taken dock is passed over, so this may not end.
    for _ in 0..8 {
        if port.is_some_and(|p| v.docking().unwrap().0 != p) {
            v.next_dock(false);
        }
    }
    assert!(port.is_none_or(|p| v.docking().unwrap().0 == p), "{:?}", v.hint());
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
    loop {
        let r = v.docking().unwrap().1;
        let error = r.offset + Vec3::new(0.0, ahead, 0.0);
        let speed = last.map_or(Vec3::ZERO, |l| (l - r.offset) * (1.0 / dt));
        last = Some(r.offset);
        if ahead > 1.0 && error.length() < 1.0 && speed.length() < 0.1 {
            ahead = 1.0;
        }
        let done = (0.5..1.5).contains(&r.along)
            && r.aside.length() < 0.5
            && r.closing.hypot(r.drift) < 0.1
            && r.turn.length() < 5.0_f64.to_radians();
        if ahead == 1.0 && done {
            break;
        }
        let key = |e: f64, u: f64| {
            let wanted = (0.05 * e.abs()).sqrt().min(3.0);
            if e.abs() > 0.2 && u * e.signum() < wanted - 0.01 { e.signum() } else { 0.0 }
        };
        let translate =
            Vec3::new(key(error.x, speed.x), key(error.y, speed.y), key(error.z, speed.z));
        v.control(Controls { translate, ..Controls::default() }, dt);
        v.advance(dt);
        time += dt;
        assert!(time < 3000.0 && v.crash().is_none(), "not there: {:?}", v.docking());
    }
    time = 0.0;
    while !v.docked() {
        let closing = v.docking().unwrap().1.closing;
        let y = if closing < 0.15 { -1.0 } else { 0.0 };
        v.control(Controls { translate: Vec3::new(0.0, y, 0.0), ..Controls::default() }, dt);
        v.advance(dt);
        time += dt;
        assert!(time < 60.0 && v.crash().is_none(), "{:?}", v.docking());
    }
    assert_eq!(v.hint(), Some(CAUGHT_HINT));
    pass(v, 4.0);
}

/// Fills the tank and returns the seconds it took.
fn refuel(v: &mut Voyage) -> f64 {
    let before = v.vessel().ship().propellant;
    let start = v.clock().time();
    v.serve(0);
    while v.vessel().refuelling() {
        v.advance(0.125);
    }
    let seconds = v.clock().time() - start;
    assert_eq!(v.vessel().ship().propellant, TANK);
    assert!((seconds - (TANK - before) / REFUEL_RATE).abs() <= 0.125, "{seconds}");
    seconds
}

/// Waits until the departure is over and the leg is planned.
fn leave(v: &mut Voyage) {
    let mut time = 0.0;
    while v.departing() || v.is_replanning() {
        if v.is_replanning() {
            wait(v);
        } else {
            v.advance(0.125);
            time += 0.125;
            assert!(time < 600.0, "the departure does not end");
        }
    }
}

/// Ten legs from the docks, with a full tank from each, over weeks of one clock.
#[test]
fn a_journey_of_ten_legs() {
    let mut v = usual();
    dock(&mut v);
    let mut sum = 0.0;
    // There and back to a planet without a station has to fit into one tank: with less thrust.
    let legs = [
        (DEPOT, 0.3),
        (HARBOR, 0.3),
        (VENUS, 0.1),
        (HARBOR, 0.1),
        (DEPOT, 0.3),
        (HARBOR, 0.3),
        (DEPOT, 0.2),
        (VENUS, 0.1),
        (DEPOT, 0.1),
        (HARBOR, 0.3),
    ];
    for (i, (to, g)) in legs.into_iter().enumerate() {
        let label = format!("leg {} to {to:?}", i + 1);
        if v.docked() {
            let filled = refuel(&mut v);
            println!("{label}: filled in {filled:.1} s");
        }
        let journey = v.journey();
        let (before, tank) = (v.clock().time(), v.vessel().ship().propellant);
        let docked = v.docked();
        let estimate = set_out_with(&mut v, to, g).unwrap_or_else(|r| panic!("{label}: {r:?}"));
        if docked {
            assert!(v.departing(), "{label}");
            leave(&mut v);
            assert_eq!((v.refusal(), v.mode()), (None, Mode::Autopilot), "{label}");
            // A few minutes and, for the thrusters' way up to 10 m/s and back down and the
            // holding, a few tonnes.
            let took = v.clock().time() - before;
            let used = tank - v.vessel().ship().propellant;
            assert!((150.0..300.0).contains(&took), "{label}: {took} s");
            let speeds = (burnt(tank, 19.5), burnt(tank, 25.0));
            assert!((speeds.0..speeds.1).contains(&used), "{label}: {used} kg, {speeds:?}");
        }
        // The plan says when it ends: both burns at its acceleration and the turn.
        let plan = v.flight().plan;
        let lasts = plan.boost.length() / plan.accel + 120.0 + plan.brake.length() / plan.accel;
        let end = plan.start.t + lasts;
        assert!((v.flight().track.end().t - end).abs() < 1e-3, "{label}");
        let r = arrive(&mut v, to, &estimate, &label);
        assert!((v.clock().time() - end - 60.0).abs() < 1.0, "{label}");
        sum += r.seconds;
        println!(
            "{label}: {:.2} g, {:.2} days, {:.1} t, {:?} m beside",
            r.g,
            r.seconds / DAY,
            r.propellant / 1e3,
            r.beside
        );
        assert_eq!(v.journey(), journey, "{label}: one journey");
        assert!(v.trail().len() <= mission::trail::TRAIL_POINTS);
        if to.site().is_some() {
            dock(&mut v);
        }
    }
    let elapsed = v.clock().elapsed();
    println!("journey: {:.2} days, {:.2} of them on the legs", elapsed / DAY, sum / DAY);
    assert!(elapsed > sum && elapsed < sum + 10.0 * DAY);
}

/// Docked at Harbor 1 with a full tank, the next leg to Mars.
fn docked_at_harbor() -> Value {
    let mut v = usual();
    dock(&mut v);
    refuel(&mut v);
    v.pending.destination = DEPOT;
    v.to_json().unwrap()
}

/// Every place of the ship during a departure: straight out along the port axis.
#[test]
fn the_departure_clears_the_station() {
    for (site, port) in [(Site::Harbor1, 0), (Site::Harbor1, 2), (Site::Depot2, 1)] {
        // Other ships use the docks too: the first flight that finds all of this station's free.
        let arrive = |days: u32| {
            let date = from_date(2035, 9, 10) + f64::from(days) * DAY;
            let mut v = voyage_at(date, 0.3, DEPOT);
            if site == Site::Depot2 {
                let end = v.flight().track.end().t;
                fly_to(&mut v, end + 60.0);
            }
            v
        };
        let mut v = (0..60)
            .map(arrive)
            .find(|v| v.ports_taken(site).is_empty())
            .expect("a day with every dock free");
        dock_port(&mut v, port);
        refuel(&mut v);
        v.pending.destination = if site == Site::Harbor1 { DEPOT } else { HARBOR };
        v.depart();
        wait(&mut v);
        assert!(v.departing(), "{:?}", v.refusal());
        warp(&mut v, 100);
        assert_eq!(v.clock().warp(), 100);
        warp(&mut v, 1);
        let hold = v.docking().unwrap().1;
        assert!(hold.along.abs() < 0.02, "{}", hold.along);
        let away = |v: &Voyage| {
            let (ship, attitude) = v.render_state();
            let station = v.station(site).state(ship.t);
            (ship.pos + attitude.rotate(HATCH.position) - station.pos).length()
        };
        let (mut last, mut along, mut fastest) = (away(&v), 0.0, 0.0_f64);
        let start = v.clock().time();
        while v.departing() {
            v.advance(0.125);
            if !v.departing() {
                break;
            }
            let r = v.docking().unwrap().1;
            let now = away(&v);
            // Seconds since J2000 resolve 0.24 us, in which the Earth moves 7 mm: that much the
            // places sway.
            assert!(now >= last - 0.02, "{site:?}: {now} after {last} at {}", r.along);
            assert!(r.along >= along - 0.02, "{site:?}: back at {} after {along}", r.along);
            assert!(r.aside.length() < 0.05 && r.turn.length() < 1e-3, "{site:?}: {r:?}");
            (last, along, fastest) = (now, r.along, fastest.max(-r.closing));
        }
        let took = v.clock().time() - start;
        println!("{site:?} {port}: {along:.2} m, {took:.0} s, at most {fastest:.2} m/s");
        assert!((along - DEPART_DISTANCE).abs() < 1.0, "{along}");
        assert!((9.5..10.1).contains(&fastest), "{fastest}");
        wait(&mut v);
        assert_eq!((v.refusal(), v.mode()), (None, Mode::Autopilot));
    }
}

/// Docks at this port of the station in range.
fn dock_port(v: &mut Voyage, port: usize) {
    dock_at(v, Some(port));
}

/// Each of these ends the departure and leaves the ship to the player.
#[test]
fn the_player_can_end_a_departure() {
    type Act = fn(&mut Voyage);
    let push = |v: &mut Voyage| {
        let translate = Vec3::new(1.0, 0.0, 0.0);
        v.control(Controls { translate, ..Controls::default() }, 0.1);
    };
    let turn = |v: &mut Voyage| {
        v.control(Controls { rotate: Vec3::Z, ..Controls::default() }, 0.1);
    };
    let cases: [(&str, Act, Mode, bool); 7] = [
        ("thruster", push, Mode::Manual, true),
        ("rotation", turn, Mode::Manual, true),
        ("M", Voyage::toggle_manual, Mode::Manual, false),
        ("N", Voyage::coast, Mode::Coast, false),
        ("G", Voyage::toggle_docking, Mode::Manual, true),
        ("4", Voyage::orbit, Mode::Orbit, false),
        ("P", Voyage::autopilot, Mode::Autopilot, false),
    ];
    let start = docked_at_harbor();
    for (name, act, mode, docking) in cases {
        let mut v = Voyage::from_json(&start).unwrap();
        v.depart();
        wait(&mut v);
        pass(&mut v, 60.0);
        warp(&mut v, 100);
        assert!(v.departing(), "{name}");
        // Nothing else about docking changes meanwhile.
        let chosen = v.docking().unwrap().0;
        v.next_dock(false);
        v.aim(Aim::Prograde);
        v.depart();
        v.set_throttle(1.0);
        assert!(v.departing() && v.docking().unwrap().0 == chosen && v.assist().is_none());
        act(&mut v);
        wait(&mut v);
        assert!(!v.departing(), "{name}");
        assert_eq!((v.mode(), v.docking().is_some()), (mode, docking), "{name}");
        assert!(v.to_json().unwrap().get("leg").is_none(), "{name}");
        if docking {
            assert!(v.clock().warp() <= mission::docking::WARP, "{name}");
        }
    }
}

/// Frames and warp change neither the step at which the departure ends nor the flight.
#[test]
fn a_leg_from_the_dock_does_not_depend_on_frames_and_warp() {
    let start = docked_at_harbor();
    let first = Voyage::from_json(&start).unwrap().clock().ticks();
    let run = |dt: f64, level: u32| {
        let mut v = Voyage::from_json(&start).unwrap();
        v.depart();
        wait(&mut v);
        warp(&mut v, level);
        while v.departing() {
            v.advance(dt);
        }
        let stopped = v.clock().ticks();
        wait(&mut v);
        assert_eq!(v.clock().ticks(), stopped);
        let plan = format!("{:?}", v.flight().plan);
        let end = v.flight().track.end().t;
        fly_to(&mut v, end + 600.0);
        let target = first + ((end - v.flight().plan.start.t) as u64 + 2000) * 64;
        warp(&mut v, 1);
        while v.clock().ticks() < target {
            v.advance(1.0 / 64.0);
        }
        let state =
            format!("{:?} {:?} {:?}", v.render_state(), v.vessel().ship().propellant, v.trail());
        (stopped, plan, state)
    };
    let reference = run(0.125, 1);
    println!("departure: {} ticks", reference.0 - first);
    for (dt, level) in [(1.0 / 60.0, 10), (0.25, 100), (0.043, 100), (1.0 / 144.0, 1)] {
        assert!(run(dt, level) == reference, "{dt} at {level}x");
    }
}

/// Both go on equally to the last bit.
fn same(v: &mut Voyage, frames: usize, label: &str) {
    let mut copy = reload(v);
    assert_eq!(copy.to_json(), v.to_json(), "{label}: loaded");
    for k in 0..frames {
        for voyage in [&mut *v, &mut copy] {
            voyage.advance([0.1, 0.25, 0.0137][k % 3]);
            wait(voyage);
        }
    }
    assert_eq!(copy.to_json(), v.to_json(), "{label}");
    assert_eq!(hud::text(&copy), hud::text(v), "{label}");
}

#[test]
fn saves_in_every_phase_of_a_leg() {
    let start = docked_at_harbor();
    let load = || Voyage::from_json(&start).unwrap();
    // The trial plan is running.
    let mut v = load();
    v.depart();
    assert_eq!(v.to_json().unwrap()["leg"]["stage"], "Check");
    let mut copy = reload(&v);
    wait(&mut v);
    wait(&mut copy);
    assert_eq!(copy.to_json(), v.to_json());
    // Pushed off, speeding up, cruising, braking, paused.
    for seconds in [5.0, 55.0, 100.0, 170.0] {
        let mut v = load();
        v.depart();
        wait(&mut v);
        pass(&mut v, seconds);
        assert!(v.departing(), "{seconds}");
        let json = v.to_json().unwrap();
        assert_eq!(json["leg"]["stage"], "Departing");
        assert_eq!(json["vessel"]["docking"]["departing"], true);
        same(&mut v, 40, "departing");
        warp(&mut v, 100);
        same(&mut v, 60, "departing fast");
    }
    let mut v = load();
    v.depart();
    wait(&mut v);
    v.toggle_pause();
    same(&mut v, 10, "paused");
    v.toggle_pause();
    // The leg is being planned.
    warp(&mut v, 100);
    while v.departing() {
        v.advance(0.1);
    }
    assert_eq!(v.to_json().unwrap()["leg"]["stage"], "Planning");
    let mut copy = reload(&v);
    wait(&mut v);
    wait(&mut copy);
    assert_eq!(copy.to_json(), v.to_json(), "planning");
    // On the leg.
    let json = v.to_json().unwrap();
    assert!(json.get("leg").is_none() && json["flown"] == true);
    warp(&mut v, 10_000);
    same(&mut v, 60, "on the leg");
    // A leg from the parking orbit, saved while it is planned.
    let mut v = at(date(1), VENUS);
    v.pending.destination = MERCURY;
    v.depart();
    assert_eq!(v.to_json().unwrap()["leg"]["stage"], "Planning");
    let mut copy = reload(&v);
    wait(&mut v);
    wait(&mut copy);
    assert_eq!(copy.to_json(), v.to_json(), "from Venus");
    same(&mut v, 30, "from Venus");

    // Wrong files.
    let mut v = load();
    v.depart();
    wait(&mut v);
    let good = v.to_json().unwrap();
    for (path, value) in [
        ("/leg/stage", json!("Planning")),
        ("/leg/stage", json!("Check")),
        ("/leg/stage", json!("Soon")),
        ("/leg/config/destination", json!("Vulcan")),
        ("/leg", Value::Null),
        ("/vessel/docking/departing", json!(false)),
    ] {
        let mut broken = good.clone();
        *broken.pointer_mut(path).unwrap() = value;
        assert!(Voyage::from_json(&broken).is_err(), "{path}");
    }
}

/// Nothing changes when a leg is refused.
fn refused(v: &mut Voyage, german: &str, english: &str) -> Refusal {
    // A frame first, so that the preview of the path is there.
    v.advance(0.0);
    let before = v.to_json().unwrap();
    v.depart();
    wait(v);
    let refusal = v.refusal().expect("refused");
    assert_eq!(v.error().as_deref(), Some(german));
    lang::with(Lang::English, || assert_eq!(v.error().as_deref(), Some(english)));
    let mut after = v.to_json().unwrap();
    assert!(after.as_object_mut().unwrap().remove("refusal").is_some());
    let mut before = before;
    before.as_object_mut().unwrap().remove("refusal");
    assert_eq!(after, before, "{german}");
    assert_eq!(reload(v).refusal(), Some(refusal));
    assert!(hud::instruments(v).alerts.iter().any(|a| a.text.ends_with(german)));
    refusal
}

#[test]
fn already_there() {
    let mut v = usual();
    v.pending.destination = HARBOR;
    assert_eq!(v.next_leg().outlook, Outlook::Here);
    refused(&mut v, "Schon da: Hafen 1 (Erde)", "Already there: Harbor 1 (Earth)");
    // Docked there all the same.
    let mut v = Voyage::from_json(&docked_at_harbor()).unwrap();
    v.pending.destination = HARBOR;
    refused(&mut v, "Schon da: Hafen 1 (Erde)", "Already there: Harbor 1 (Earth)");
    assert!(v.docked());
    let mut v = at(date(0), DEPOT);
    v.pending.destination = DEPOT;
    refused(&mut v, "Schon da: Depot 2 (Mars)", "Already there: Depot 2 (Mars)");
    // The parking orbit of a planet, within a twentieth of its radius.
    for (body, german, english) in [
        (Body::Earth, "Schon da: Erde", "Already there: Earth"),
        (Body::Mars, "Schon da: Mars", "Already there: Mars"),
        (Body::Venus, "Schon da: Venus", "Already there: Venus"),
    ] {
        let mut v = at(date(0), Destination::Planet(body));
        v.pending.destination = Destination::Planet(body);
        assert_eq!(v.next_leg().outlook, Outlook::Here);
        refused(&mut v, german, english);
    }
    let v = at(date(0), MARS);
    let t = v.clock().time();
    for (share, here) in [(0.97, true), (1.03, true), (0.93, false), (1.07, false)] {
        let radius = share * parking_radius(Body::Mars).unwrap();
        let x = Vec3::new(1.0, 0.0, 0.0);
        let mut off = placed(&v, Target::circular_orbit(Body::Mars, radius, x, Vec3::Z).state(t));
        off.pending.destination = MARS;
        assert_eq!(off.next_leg().outlook == Outlook::Here, here, "{share}");
    }
    // At the planet's orbit the station is another destination, and the other way round.
    let mut v = at(date(0), MARS);
    v.pending.destination = DEPOT;
    assert_ne!(v.next_leg().outlook, Outlook::Here);
    let mut v = at(date(0), DEPOT);
    v.pending.destination = MARS;
    assert_ne!(v.next_leg().outlook, Outlook::Here);
}

#[test]
fn an_empty_tank_and_the_thrust_that_suffices() {
    let mut v = at(date(0), HARBOR);
    v.pending.destination = DEPOT;
    let mut v = changed(&v, |json| json["vessel"]["propellant"] = json!(1e3));
    let r = refused(
        &mut v,
        "Treibstoff reicht nicht: erst auftanken",
        "Not enough propellant: refuel first",
    );
    assert_eq!(r, Refusal::Fuel(None));
    assert_eq!(v.next_leg().outlook, Outlook::Short);
    let line = hud::instruments(&v);
    assert!(line.next_flight_short && line.next_flight.ends_with("Tank zu klein"));

    // From the dock and in flight: the step named really suffices.
    let docked = Voyage::from_json(&docked_at_harbor()).unwrap();
    let mut free = at(date(2), HARBOR);
    free.pending.destination = DEPOT;
    for (start, from_dock) in [(docked, true), (free, false)] {
        let mut v = changed(&start, |json| json["vessel"]["propellant"] = json!(100e3));
        v.pending.destination = DEPOT;
        v.pending.g = 1.0;
        v.depart();
        wait(&mut v);
        let Some(Refusal::Fuel(Some(g))) = v.refusal() else { panic!("{:?}", v.refusal()) };
        assert!(g < 1.0 && !v.departing() && v.docked() == from_dock);
        let german =
            format!("Treibstoff reicht nicht: höchstens {} g (Umschalt+C)", hud::grouped(g, 2));
        assert_eq!(v.error(), Some(german));
        v.pending.g = g;
        assert_eq!(v.next_leg().outlook, Outlook::Ready);
        v.depart();
        wait(&mut v);
        assert_eq!(v.refusal(), None, "{g}");
        leave(&mut v);
        assert_eq!((v.refusal(), v.mode()), (None, Mode::Autopilot));
        let end = v.flight().track.end().t;
        fly_to(&mut v, end + 60.0);
        assert!(v.vessel().arrived() && v.vessel().ship().propellant > 0.0);
        println!("suggested {g} g, {:.1} t left", v.vessel().ship().propellant / 1e3);
    }
}

/// The least propellant with which the leg is accepted still brings the ship there.
#[test]
fn a_tank_that_is_just_enough() {
    let docked = Voyage::from_json(&docked_at_harbor()).unwrap();
    let mut free = at(date(2), DEPOT);
    free.pending.destination = VENUS;
    for start in [docked, free] {
        let accepted = |kg: f64| {
            let mut v = changed(&start, |json| json["vessel"]["propellant"] = json!(kg));
            v.pending.destination = start.pending.destination;
            v.depart();
            wait(&mut v);
            v.refusal().is_none().then_some(v)
        };
        let (mut low, mut high) = (1e3, TANK);
        while high - low > 100.0 {
            let middle = 0.5 * (low + high);
            if accepted(middle).is_some() {
                high = middle;
            } else {
                low = middle;
            }
        }
        let mut v = accepted(high).unwrap();
        leave(&mut v);
        assert_eq!((v.refusal(), v.mode()), (None, Mode::Autopilot), "{high}");
        let end = v.flight().track.end().t;
        let need = v.flight().plan.delta_v();
        fly_to(&mut v, end + 60.0);
        let left = v.vessel().ship().propellant;
        println!(
            "just enough: {:.1} t for {:.0} km/s, {:.0} kg left",
            high / 1e3,
            need / 1e3,
            left
        );
        assert!(v.vessel().arrived() && left > 0.0);
    }
}

#[test]
fn the_end_of_the_orbit_data() {
    let mut v = voyage_at(from_date(2049, 12, 15), 0.3, DEPOT);
    v.pending.destination = JUPITER;
    v.pending.g = 0.1;
    refused(&mut v, "Ankunft außerhalb 1800 bis 2050", "Arrival outside 1800 to 2050");
}

#[test]
fn a_fresh_journey_cannot_go_to_the_earth() {
    for destination in [HARBOR, EARTH] {
        let mut v = usual();
        v.pending.destination = destination;
        v.press_fresh();
        assert!(!v.is_planning());
        assert_eq!(v.refusal(), Some(Refusal::FromEarth));
        assert_eq!(v.error().unwrap(), "Die Reise beginnt an der Erde: anderes Ziel wählen");
        lang::with(Lang::English, || {
            let english = "The journey starts at Earth: choose another destination";
            assert_eq!(v.error().unwrap(), english);
        });
    }
    for destination in [DEPOT, MARS, VENUS] {
        let mut v = usual();
        v.pending.destination = destination;
        v.press_fresh();
        wait(&mut v);
        assert_eq!((v.journey(), v.flight().config.destination), (1, destination));
    }
}

/// From behind the Earth the straight way to Harbor 1 leads through it.
#[test]
fn a_way_through_a_body() {
    let v = usual();
    let t = v.clock().time();
    let harbor = v.station(Site::Harbor1).state(t);
    let earth = Body::Earth.state(t);
    let out = (harbor.pos - earth.pos).normalize();
    // Far side of the Earth, at rest relative to it: the ship falls towards it, and every way
    // to the station starts that way.
    let state = State { t, pos: earth.pos - out * 1.2e7, vel: earth.vel };
    let mut v = placed(&v, state);
    v.pending.destination = HARBOR;
    refused(&mut v, "Der Weg führt durch die Erde", "The way leads through Earth");
}

#[test]
fn the_line_about_the_next_leg() {
    let mut v = usual();
    v.pending.destination = VENUS;
    let line = hud::instruments(&v).next_flight;
    assert!(line.starts_with("Enter: Venus · 0,30 g · "), "{line}");
    assert!(line.contains(" T ") && line.ends_with(" t"), "{line}");
    v.pending.destination = DEPOT;
    lang::with(Lang::English, || {
        let line = hud::instruments(&v).next_flight;
        assert!(line.starts_with("Enter: Depot 2 (Mars) · 0.30 g · "), "{line}");
        assert!(line.contains(" d "), "{line}");
    });
    // The fresh journey for five seconds after its date has changed.
    v.pending.date += 3.0 * DAY;
    v.advance(0.1);
    let fresh = "Neuer Flug: 13.09.2035 · 0,30 g · Depot 2 (Mars)";
    assert_eq!(hud::instruments(&v).next_flight, fresh);
    assert!(hud::text(&v).contains("Neuer Flug: Start 2035-09-13"));
    for _ in 0..19 {
        v.advance(0.25);
    }
    assert!(hud::instruments(&v).next_flight.starts_with("Neuer Flug"));
    for _ in 0..2 {
        v.advance(0.25);
    }
    assert!(hud::instruments(&v).next_flight.starts_with("Enter: "));
    assert!(!hud::text(&v).contains("Neuer Flug"));
    let mut v = Voyage::from_json(&docked_at_harbor()).unwrap();
    v.depart();
    wait(&mut v);
    assert_eq!(hud::instruments(&v).mode, "Abflug");
    lang::with(Lang::English, || assert_eq!(hud::instruments(&v).mode, "Departure"));
}

/// Retrograde at full thrust until the Earth is hit.
fn crash(v: &mut Voyage) {
    if v.docked() {
        v.toggle_docking();
        pass(v, 120.0);
    }
    v.coast();
    // Against the orbit, not a station beside the ship.
    if v.speed_station().is_some() {
        v.toggle_reference();
    }
    v.aim(Aim::Retrograde);
    for _ in 0..100 {
        v.advance(0.25);
    }
    v.set_throttle(1.0);
    while v.collision().is_none() {
        assert!(v.clock().elapsed() < 1e5);
        v.advance(0.25);
        v.faster();
    }
    v.set_throttle(0.0);
    while v.crash().is_none() {
        assert!(v.clock().elapsed() < 1e6);
        v.advance(0.25);
        v.faster();
    }
}

fn keys_line(v: &Voyage) -> String {
    hud::instruments(v).destroyed.unwrap()[1].clone()
}

#[test]
fn after_a_crash_back_to_the_last_dock() {
    let mut v = usual();
    dock(&mut v);
    let held = v.vessel().ship().propellant;
    let since = v.vessel().docked().unwrap().since;
    crash(&mut v);
    assert_eq!(keys_line(&v), "R: zurück zum letzten Dock    Umschalt+Enter: neue Reise");
    lang::with(Lang::English, || {
        assert_eq!(keys_line(&v), "R: back to the last dock    Shift+Enter: new journey");
    });
    // Enter would throw the dock away, so it asks.
    v.depart();
    assert!(!v.is_planning() && v.hint() == Some(FRESH_HINT));
    let journey = v.journey();
    v.press_restart();
    assert!(v.crash().is_none() && v.docked() && v.journey() == journey + 1);
    assert_eq!(v.vessel().ship().propellant, held);
    assert_eq!(v.vessel().docked().unwrap().since, since);
    // And again, as often as it takes.
    crash(&mut v);
    v.press_restart();
    assert!(v.docked());
}

#[test]
fn after_a_crash_without_a_dock() {
    let mut v = usual();
    crash(&mut v);
    assert_eq!(keys_line(&v), "R: Neustart    Enter: neuer Flug");
    v.press_restart();
    assert!(v.crash().is_none() && v.clock().ticks() == 0 && !v.docked());
    // A loaded state is one to return to.
    pass(&mut v, 100.0);
    let mut v = reload(&v);
    let ticks = v.clock().ticks();
    crash(&mut v);
    assert_eq!(keys_line(&v), "R: zurück zum geladenen Stand    Umschalt+Enter: neue Reise");
    v.press_restart();
    assert!(v.crash().is_none() && v.clock().ticks() == ticks);
}

#[test]
fn starting_over_asks_first_once_there_is_progress() {
    // Nothing done yet: at once.
    let mut v = usual();
    v.press_fresh();
    assert!(v.is_planning());

    let start = docked_at_harbor();
    let mut v = Voyage::from_json(&start).unwrap();
    let journey = v.journey();
    v.press_fresh();
    assert!(!v.is_planning() && v.hint() == Some(FRESH_HINT) && v.journey() == journey);
    // Too late.
    for _ in 0..13 {
        v.advance(0.25);
    }
    v.press_fresh();
    assert!(!v.is_planning() && v.hint() == Some(FRESH_HINT) && v.journey() == journey);
    for _ in 0..11 {
        v.advance(0.25);
    }
    v.press_fresh();
    assert!(v.is_planning());
    wait(&mut v);
    assert!(!v.docked() && v.journey() == journey + 1);

    // A leg flown counts too, also after loading.
    let mut v = at(date(0), DEPOT);
    set_out(&mut v, HARBOR).unwrap();
    let mut v = reload(&v);
    v.press_fresh();
    assert_eq!(v.hint(), Some(FRESH_HINT));
    // And the first flight once it has arrived.
    let mut v = usual();
    let end = v.flight().track.end().t;
    fly_to(&mut v, end + 60.0);
    v.coast();
    v.press_fresh();
    assert_eq!(v.hint(), Some(FRESH_HINT));
}

/// Outside a crash R changes nothing, however often it is pressed.
#[test]
fn restarting_on_the_way_is_only_in_the_menu() {
    let mut v = usual();
    pass(&mut v, 10.0);
    let ticks = v.clock().ticks();
    for _ in 0..3 {
        v.press_restart();
        assert_eq!((v.journey(), v.clock().ticks(), v.hint()), (0, ticks, Some(RESTART_HINT)));
    }
}

/// P always means the autopilot, N takes the controls from whatever flies the ship.
#[test]
fn p_engages_the_autopilot_and_n_takes_over() {
    let mut v = usual();
    pass(&mut v, 10.0);
    assert_eq!(v.mode(), Mode::Autopilot);
    v.choose_autopilot();
    assert_eq!(v.mode(), Mode::Autopilot);
    v.toggle_manual();
    assert_eq!(v.mode(), Mode::Manual);
    v.choose_autopilot();
    wait(&mut v);
    assert_eq!(v.mode(), Mode::Autopilot);
    v.orbit();
    assert_eq!(v.mode(), Mode::Orbit);
    v.toggle_manual();
    assert_eq!(v.mode(), Mode::Manual);
    v.toggle_manual();
    v.choose_autopilot();
    // While it still plans anew, N takes over again.
    if v.is_replanning() {
        v.toggle_manual();
        assert!(!v.is_replanning() && v.mode() == Mode::Manual);
    }
    // A departure is the autopilot's: P leaves it alone, N makes the ship the player's.
    let mut v = Voyage::from_json(&docked_at_harbor()).unwrap();
    assert!(modes::switches(&v).is_none());
    v.depart();
    wait(&mut v);
    pass(&mut v, 60.0);
    assert!(v.departing());
    let top = modes::switches(&v).unwrap()[0];
    assert_eq!((top.state, top.label.get()), (modes::State::Active, "AUTOPILOT"));
    v.choose_autopilot();
    assert!(v.departing());
    v.toggle_manual();
    assert!(!v.departing() && v.mode() == Mode::Manual);
    v.toggle_manual();
    assert_eq!(v.mode(), Mode::Coast);
}

/// From coasting one touch of the controls is enough; X alone changes nothing.
#[test]
fn steering_takes_over_from_coasting() {
    type Touch = fn(&mut Voyage);
    let touches: [(&str, Touch); 4] = [
        ("turn", |v| v.control(Controls { rotate: Vec3::Z, ..Controls::default() }, 0.1)),
        ("push", |v| v.control(Controls { translate: Vec3::Z, ..Controls::default() }, 0.1)),
        ("V", |v| v.control(Controls { throttle: 1.0, ..Controls::default() }, 0.1)),
        ("B", |v| v.set_throttle(1.0)),
    ];
    for (name, touch) in touches {
        let mut v = usual();
        v.coast();
        v.set_throttle(0.0);
        v.control(Controls { full: true, ..Controls::default() }, 0.1);
        assert_eq!(v.mode(), Mode::Coast, "{name}");
        touch(&mut v);
        assert_eq!(v.mode(), Mode::Manual, "{name}");
    }
}

#[test]
fn the_learning_mode_stays_as_it_was() {
    for outage in [true, false] {
        let mut v = usual();
        if outage {
            v.start_outage();
        } else {
            v.set_systems(Some(Systems::default()));
        }
        let line = hud::instruments(&v).next_flight;
        assert!(!line.starts_with("Enter"), "{line}");
        v.depart();
        assert!(v.is_planning());
        wait(&mut v);
        assert!(v.journey() == 1 && v.to_json().unwrap().get("flown").is_none());
        v.press_restart();
        assert_eq!((v.journey(), v.hint()), (2, None));
        v.press_fresh();
        assert!(v.is_planning());
    }
}

/// With Mercury in the way the autopilot waits on its orbit, and the display says for how long.
#[test]
fn waiting_on_the_orbit_is_told() {
    let mut v = at(date(1), MERCURY);
    set_out(&mut v, VENUS).unwrap();
    let wait = v.flight().plan.start.t - v.clock().time();
    assert!((14_000.0..16_000.0).contains(&wait), "{wait} s");
    let note = "Warte auf der Bahn: Triebwerk aus, Start in 4 h 10 min";
    let i = hud::instruments(&v);
    assert_eq!((i.phase, i.hints.as_slice()), (Some("Warten"), &[note.to_string()][..]));
    lang::with(Lang::English, || {
        let i = hud::instruments(&v);
        assert_eq!(i.hints, ["Waiting on the orbit: engine off, start in 4 h 10 min"]);
        assert_eq!(i.phase, Some("Waiting"));
    });
    let start = v.flight().plan.start.t;
    fly_to(&mut v, start + 60.0);
    let i = hud::instruments(&v);
    assert!(i.phase == Some("Schub") && i.hints.is_empty(), "{:?}", i.hints);
}

/// The row of the docked panel does what Enter does.
#[test]
fn the_panel_flies_on() {
    let mut v = Voyage::from_json(&docked_at_harbor()).unwrap();
    let row = |v: &Voyage| mission::docking::panel(v).unwrap().rows[3].clone();
    assert_eq!((row(&v).key.as_str(), row(&v).state), ("Enter", RowState::Ready));
    v.pending.destination = HARBOR;
    assert_eq!((row(&v).status.as_str(), row(&v).state), ("du bist da", RowState::Done));
    assert_eq!(row(&v).name, "Nach Hafen 1 (Erde)");
    v.pending.destination = EARTH;
    assert_eq!((row(&v).name.as_str(), row(&v).state), ("Zur Erde", RowState::Ready));
    lang::with(Lang::English, || assert_eq!(row(&v).name, "To Earth"));
    v.pending.destination = JUPITER;
    v.pending.g = 1.0;
    // The preview is computed again for the new choice.
    assert_eq!((row(&v).status.as_str(), row(&v).state), ("Tank zu klein", RowState::Short));
    let i = hud::instruments(&v);
    assert!(i.next_flight_short && i.next_flight.ends_with("\nTank zu klein"), "{}", i.next_flight);
    v.pending = FlightConfig { destination: DEPOT, g: 0.3, ..v.pending };
    mission::docking::choose(&mut v, 3);
    assert_eq!(row(&v).status, "wird geprüft");
    assert_eq!(hud::instruments(&v).next_flight, "Nächster Flug: Depot 2 (Mars)");
    wait(&mut v);
    assert!(v.departing(), "{:?}", v.refusal());
    let hints = hud::instruments(&v).hints;
    assert!(hints.iter().any(|h| h.starts_with("Abflug: ")), "{hints:?}");
}

/// Falling towards a planet with too little thrust to miss it, the answer comes at once: no
/// search could find a way.
#[test]
fn a_fall_that_no_thrust_can_stop_is_refused_at_once() {
    let v = usual();
    let t = v.clock().time();
    let earth = Body::Earth.state(t);
    let out = (v.station(Site::Harbor1).state(t).pos - earth.pos).normalize();
    let mut v = placed(&v, State { t, pos: earth.pos - out * 1.2e7, vel: earth.vel });
    v.pending = FlightConfig { destination: HARBOR, g: 0.05, ..v.pending };
    let asked = std::time::Instant::now();
    v.depart();
    wait(&mut v);
    assert_eq!(v.refusal(), Some(Refusal::Through(Body::Earth)));
    assert!(asked.elapsed() < Duration::from_secs(10), "{:?}", asked.elapsed());
}

/// Where a short leg starts, at one of several places of the orbit.
fn start_at(place: Destination, date: f64, angle: f64) -> Voyage {
    let v = at(date, place);
    let Destination::Planet(body) = place else { return v };
    let t = v.clock().time();
    let x = Vec3::new(angle.cos(), angle.sin(), 0.0);
    let radius = parking_radius(body).unwrap();
    placed(&v, Target::circular_orbit(body, radius, x, Vec3::Z).state(t))
}

/// Between a planet's orbit and its station, both ways.
const SHORT: [(Destination, Destination); 4] =
    [(HARBOR, EARTH), (EARTH, HARBOR), (DEPOT, MARS), (MARS, DEPOT)];

/// Flies a short leg with the thrust `g`; [`arrive`] checks the end from the raw state.
fn short(from: Destination, to: Destination, k: usize, g: f64) -> Report {
    let angle = k as f64 * 2.399_963;
    let mut v = start_at(from, date(k % 6) + k as f64 * 7.3 * 3600.0, angle);
    let label = format!("{from:?} to {to:?}, {k}, {g} g");
    let estimate = set_out_with(&mut v, to, g).unwrap_or_else(|r| panic!("{label}: {r:?}"));
    let report = arrive(&mut v, to, &estimate, &label);
    println!(
        "{:16} to {:16} {k} {g:.2} g: {:6.2} h, {:5.2} t, {:6.0} km above, estimate {:+.1}%",
        from.name(),
        to.name(),
        report.seconds / 3600.0,
        report.propellant / 1e3,
        report.lowest / 1e3,
        100.0 * report.time_off,
    );
    report
}

/// A short leg takes a few hours and a few tonnes, and stays clear of the planet: a twentieth of
/// its radius above it at least, where a flight would carry a warning.
fn sensible(to: Destination, r: &Report, label: &str) {
    assert!(r.seconds < 12.0 * 3600.0, "{label}: {} s", r.seconds);
    assert!(r.propellant < 20e3, "{label}: {} kg", r.propellant);
    assert!(r.lowest >= 0.05 * to.body().radius(), "{label}: {} m", r.lowest);
}

#[test]
fn short_legs_around_one_planet() {
    for (i, (from, to)) in SHORT.into_iter().enumerate() {
        for k in [i, i + 7] {
            sensible(to, &short(from, to, k, 0.3), &format!("{from:?} to {to:?}, {k}"));
        }
    }
}

/// From many places and with every kind of thrust. Run with `--release -- --ignored --nocapture`.
#[test]
#[ignore = "a few minutes even in release"]
fn short_legs_from_all_around() {
    for (from, to) in SHORT {
        for k in 0..24 {
            sensible(to, &short(from, to, k, 0.3), &format!("{from:?} to {to:?}, {k}"));
        }
        for g in [0.05, 0.15, 1.0] {
            for k in 0..6 {
                sensible(to, &short(from, to, k, g), &format!("{from:?} to {to:?}, {k}, {g}"));
            }
        }
    }
}

/// From the dock the ship first moves out, then flies the few hours down to the planet.
#[test]
fn from_the_dock_down_to_the_planet() {
    let mut v = Voyage::from_json(&docked_at_harbor()).unwrap();
    v.pending.destination = EARTH;
    let estimate = set_out(&mut v, EARTH).unwrap();
    assert!(v.departing());
    leave(&mut v);
    assert_eq!((v.refusal(), v.mode()), (None, Mode::Autopilot));
    let r = arrive(&mut v, EARTH, &estimate, "from the dock");
    sensible(EARTH, &r, "from the dock");
    // Arrived: there, and the station is the next thing to fly to.
    refused(&mut v, "Schon da: Erde", "Already there: Earth");
    let estimate = set_out(&mut v, HARBOR).unwrap();
    sensible(HARBOR, &arrive(&mut v, HARBOR, &estimate, "back up"), "back up");
    dock(&mut v);
}

#[test]
fn z_goes_through_all_destinations() {
    let mut v = usual();
    assert_eq!(v.pending.destination, DEPOT);
    let mut seen = Vec::new();
    for _ in 0..17 {
        v.choose_next_destination();
        seen.push(v.pending.destination);
    }
    #[rustfmt::skip]
    let all = [
        MARS, VENUS, MERCURY, JUPITER, CERES_PORT, CERES, VESTA_POST, VESTA, PALLAS, HYGIEA,
        Destination::Field(FieldSite::Ceres), Destination::Field(FieldSite::Vesta),
        Destination::Field(FieldSite::Pallas), Destination::Field(FieldSite::Hygiea),
        HARBOR, EARTH, DEPOT,
    ];
    assert_eq!(seen, all);
    // The learning mode goes through the planets as before, each with its station.
    v.set_systems(Some(Systems::default()));
    let mut names = Vec::new();
    for _ in 0..5 {
        v.choose_next_destination();
        names.push(v.pending.destination);
    }
    assert_eq!(names, [VENUS, MERCURY, JUPITER, HARBOR, DEPOT]);
    v.pending.date += 3.0 * DAY;
    v.advance(0.1);
    assert_eq!(hud::instruments(&v).next_flight, "Neuer Flug: 13.09.2035 · 0,30 g · Mars");
}

/// Heading for the planet, the readout, the mark and the speed mean the planet, and its station
/// counts only close by.
#[test]
fn the_readout_means_what_was_chosen() {
    for (destination, name, station) in
        [(MARS, "Mars", None), (DEPOT, "Depot 2", Some(Site::Depot2))]
    {
        let mut v = usual();
        set_out_with_start(&mut v, destination);
        let t = v.clock().time();
        let depot = v.station(Site::Depot2);
        // 50 km behind the depot, at its speed.
        let state = depot.alongside(t, -50e3).state(t);
        let mut v = placed(&v, state);
        v.pending.destination = destination;
        v.advance(0.0);
        assert_eq!(v.target_station(), station, "{destination:?}");
        assert_eq!(v.speed_station(), station, "{destination:?}");
        let i = hud::instruments(&v);
        assert_eq!(i.target.name, name);
        let label = station.map_or("relativ zum Mars", |_| "relativ zu Depot 2");
        assert_eq!(i.speed_label, label);
        // Aid 7 aims at the same thing.
        v.aim(Aim::Target);
        let aimed = v.assist().unwrap();
        assert_eq!(aimed.station.is_some(), station.is_some(), "{destination:?}");
        assert_eq!(aimed.body, Body::Mars);
    }
    // Within 5 km the station counts by itself.
    let mut v = usual();
    set_out_with_start(&mut v, MARS);
    let t = v.clock().time();
    let near = v.station(Site::Depot2).alongside(t, -3e3).state(t);
    let mut v = placed(&v, near);
    v.pending.destination = MARS;
    v.advance(0.0);
    assert_eq!(v.speed_station(), Some(Site::Depot2));
    assert_eq!(v.target_station(), None);
    assert_eq!(hud::instruments(&v).target.name, "Mars");
}

/// A fresh journey to `destination`.
fn set_out_with_start(v: &mut Voyage, destination: Destination) {
    v.pending.destination = destination;
    v.press_fresh();
    wait(v);
    assert_eq!(v.flight().config.destination, destination, "{:?}", v.refusal());
}

/// A first flight to the planet itself ends on its parking orbit and the autopilot holds it.
#[test]
fn a_fresh_journey_to_mars_itself() {
    let mut v = usual();
    set_out_with_start(&mut v, MARS);
    let end = v.flight().track.end().t;
    fly_to(&mut v, end + 60.0);
    // After the arrival the warp may be raised again.
    fly_to(&mut v, end + 3.0 * DAY);
    assert!(v.vessel().arrived() && v.mode() == Mode::Autopilot);
    parked(&v, Body::Mars, "three days after arrival");
    v.pending.destination = MARS;
    assert_eq!(v.next_leg().outlook, Outlook::Here);
    let lines = hud::instruments(&v);
    assert_eq!(lines.target.name, "Mars");
}

/// The choice is saved; a file without the mark means the station, as before.
#[test]
fn saves_keep_planet_and_station_apart() {
    for (destination, mark) in [(MARS, true), (DEPOT, false), (VENUS, false)] {
        let mut v = usual();
        set_out_with_start(&mut v, destination);
        v.pending.destination = destination;
        let json = v.to_json().unwrap();
        for path in ["/flight/config", "/pending", "/origin/config"] {
            let Some(config) = json.pointer(path) else { continue };
            assert_eq!(config.get("planet").is_some(), mark, "{path}: {config}");
        }
        let copy = reload(&v);
        assert_eq!(copy.to_json(), Some(json));
        assert_eq!(copy.flight().config.destination, destination);
        assert_eq!(copy.pending.destination, destination);
    }
    // "Already there" survives loading, for planet and station.
    for place in [MARS, DEPOT, EARTH, HARBOR] {
        let mut v = at(date(0), place);
        v.pending.destination = place;
        v.depart();
        assert_eq!(reload(&v).refusal(), Some(Refusal::Here(place)));
    }
    // A leg to the planet saved while it is planned.
    let mut v = at(date(0), DEPOT);
    v.pending.destination = MARS;
    v.depart();
    let mut copy = reload(&v);
    wait(&mut v);
    wait(&mut copy);
    assert_eq!(copy.to_json(), v.to_json());
    same(&mut v, 30, "down to Mars");
}

/// The map's button flies to what was clicked.
#[test]
fn the_map_flies_to_planet_or_station() {
    use mission::{Focus, map::info};
    let pairs = [
        (Focus::Body(Body::Mars), MARS),
        (Focus::Station(Site::Depot2), DEPOT),
        (Focus::Body(Body::Earth), EARTH),
        (Focus::Station(Site::Harbor1), HARBOR),
    ];
    for (focus, destination) in pairs {
        assert_eq!(info::destination_of(focus), Some(destination));
    }
    let mut v = usual();
    let to = info::destination_of(Focus::Body(Body::Mars)).unwrap();
    v.fly_there(to);
    wait(&mut v);
    assert_eq!((v.refusal(), v.flight().config.destination), (None, MARS));
    assert_eq!(info::flight(&v, false).unwrap().title, "FLUG NACH MARS");
}
