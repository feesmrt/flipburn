//! Docking mode in the game: switching it on and off, locks, ports, flying to every port,
//! contact, the docked ship with its services and saves.

use lang::{Lang, Text};
use mission::{
    Controls, Destination, Flight, FlightConfig, Systems, Voyage,
    docking::{
        Closing, Display, RANGE, RowState, Service, WARP, choose, closing, display,
        keys::{Held, ThrusterKey},
        nearest, panel,
    },
    hud, lens,
    modes::{self, Kind, State as Lit},
    station::Site,
    voyage::{
        ASIDE_HINT, CAUGHT_HINT, COAST_DOCKING_HINT, DOCKED_HINT, DOCKING_RANGE_HINT, DRIFT_HINT,
        FAST_HINT, HINT, LOCKED_HINT, OUTAGE_HINT, SEVEN_HINT, TILTED_HINT,
    },
};
use serde_json::{Value, json};
use sim::{
    Aim, Body, Mode, Obstacle, Quat, ShipId, State, Vec3,
    docking::{HATCH, Relative},
    ship::TANK,
    time::{DAY, from_date},
};
use std::{thread, time::Duration};

fn voyage() -> Voyage {
    let config = FlightConfig {
        date: from_date(2035, 9, 10),
        g: 0.3,
        destination: Destination::usual(Body::Mars),
    };
    Voyage::new(Flight::new(config).unwrap())
}

fn docked_mode() -> Voyage {
    docked_mode_after(0)
}

/// In docking mode on the first day on which no other ship uses a dock of Harbor 1: a taken dock
/// cannot be chosen.
fn docked_free() -> Voyage {
    (0..60)
        .map(docked_mode_after)
        .find(|v| v.ports_taken(Site::Harbor1).is_empty())
        .expect("a day with every dock free")
}

/// In docking mode at the start of a flight `days` days later.
fn docked_mode_after(days: u32) -> Voyage {
    let config = FlightConfig {
        date: from_date(2035, 9, 10) + f64::from(days) * DAY,
        g: 0.3,
        destination: Destination::usual(Body::Mars),
    };
    let mut v = Voyage::new(Flight::new(config).unwrap());
    v.toggle_docking();
    assert!(v.docking().is_some());
    v
}

fn warp(v: &mut Voyage, level: u32) {
    for _ in 0..10 {
        if v.clock().warp() < level {
            v.faster();
        } else if v.clock().warp() > level {
            v.slower();
        }
    }
}

fn frames(v: &mut Voyage, count: usize) {
    for _ in 0..count {
        v.advance(0.25);
    }
}

fn hint(v: &Voyage) -> Option<Text> {
    v.hint()
}

/// Distance from the hatch to the centre of the station.
fn away(v: &Voyage) -> f64 {
    let (ship, attitude) = v.render_state();
    (ship.pos + attitude.rotate(HATCH.position) - v.station(Site::Harbor1).state(ship.t).pos)
        .length()
}

fn on(v: &Voyage) -> bool {
    v.docking().is_some()
}

#[test]
fn switches_on_and_off_near_the_station() {
    let mut v = voyage();
    assert!(!on(&v) && away(&v) < RANGE);
    v.toggle_docking();
    assert!(on(&v));
    assert_eq!((v.mode(), v.throttle(), v.dock_aligned()), (Mode::Manual, 0.0, false));
    v.toggle_docking();
    assert!(!on(&v));
    assert_eq!(v.mode(), Mode::Manual);
}

#[test]
fn not_beyond_five_kilometres() {
    let mut v = voyage();
    v.toggle_manual();
    v.set_throttle(1.0);
    frames(&mut v, 60);
    v.set_throttle(0.0);
    warp(&mut v, 100);
    frames(&mut v, 20);
    assert!(away(&v) > RANGE, "{}", away(&v));
    v.coast();
    v.toggle_docking();
    assert!(!on(&v));
    assert_eq!((v.mode(), hint(&v)), (Mode::Coast, Some(DOCKING_RANGE_HINT)));
    assert_eq!(DOCKING_RANGE_HINT.pick(Lang::German), "Andocken erst unter 5 km");
    assert_eq!(DOCKING_RANGE_HINT.pick(Lang::English), "Docking only within 5 km");
}

#[test]
fn takes_over_from_autopilot_replanning_and_coasting_and_slows_time() {
    let mut v = voyage();
    warp(&mut v, 100);
    v.toggle_docking();
    assert!(on(&v));
    assert_eq!((v.mode(), v.clock().warp()), (Mode::Manual, WARP));
    v.faster();
    assert_eq!(v.clock().warp(), WARP);

    let mut v = voyage();
    // After an orbit the plan is left, the autopilot has to plan anew.
    v.orbit();
    v.autopilot();
    assert!(v.is_replanning());
    v.toggle_docking();
    assert!(on(&v) && !v.is_replanning());
    assert_eq!(v.throttle(), 0.0);
}

#[test]
fn not_during_an_outage() {
    let mut v = voyage();
    v.set_attitude_failure(true);
    v.toggle_docking();
    assert_eq!((on(&v), hint(&v)), (false, Some(OUTAGE_HINT)));
    let mut v = voyage();
    v.set_systems(Some(Systems { thrusters: true, ..Systems::default() }));
    v.toggle_docking();
    assert_eq!((on(&v), hint(&v)), (false, Some(OUTAGE_HINT)));
}

#[test]
fn the_main_engine_is_locked() {
    let mut v = docked_mode();
    v.set_throttle(0.5);
    assert_eq!((v.throttle(), hint(&v)), (0.0, Some(LOCKED_HINT)));
    frames(&mut v, 20);
    assert_eq!(hint(&v), None);
    v.set_throttle(0.0);
    v.control(Controls { throttle: -1.0, ..Controls::default() }, 0.1);
    assert_eq!(hint(&v), None);
    v.control(Controls { throttle: 1.0, ..Controls::default() }, 0.1);
    v.advance(0.1);
    assert_eq!((v.throttle(), v.exhaust(), hint(&v).is_some()), (0.0, 0.0, true));
    assert_eq!(LOCKED_HINT.pick(Lang::German), "Haupttriebwerk im Andockmodus gesperrt");
    assert_eq!(LOCKED_HINT.pick(Lang::English), "Main engine locked in docking mode");
}

#[test]
fn shift_alone_is_no_input() {
    let shift = Controls { full: true, ..Controls::default() };
    let mut v = voyage();
    v.control(shift, 0.1);
    assert_eq!(hint(&v), None);
    v.control(Controls { translate: Vec3::Z, ..shift }, 0.1);
    assert_eq!(hint(&v), Some(HINT));
    let mut v = voyage();
    v.set_systems(Some(Systems::default()));
    v.control(shift, 0.1);
    assert_eq!((hint(&v), v.mode()), (None, Mode::Autopilot));
}

#[test]
fn shift_gives_full_force_only_while_docking() {
    let push = |docking: bool, full: bool| {
        let mut v = voyage();
        if docking {
            v.toggle_docking();
            v.toggle_hold();
        } else {
            v.toggle_manual();
        }
        v.control(Controls { translate: Vec3::Z, full, ..Controls::default() }, 0.1);
        v.advance(0.1);
        v.activity().rcs.length()
    };
    assert!((push(true, false) - 0.05).abs() < 1e-9);
    assert!((push(true, true) - 0.5).abs() < 1e-9);
    assert!((push(false, false) - 0.5).abs() < 1e-9);
}

#[test]
fn the_target_aid_lines_the_ship_up() {
    let mut v = docked_mode();
    v.aim(Aim::Target);
    assert!(v.dock_aligned() && v.assist().is_none());
    v.aim(Aim::AntiTarget);
    assert!(!v.dock_aligned());
    v.aim(Aim::Target);
    // Only 7 works here: the other aids leave everything as it is and say so.
    v.aim(Aim::Prograde);
    assert!(v.dock_aligned() && v.assist().is_none() && on(&v));
    assert_eq!(hint(&v), Some(SEVEN_HINT));
    v.control(Controls { rotate: Vec3::Z, ..Controls::default() }, 0.1);
    assert!(!v.dock_aligned());
}

#[test]
fn tab_goes_round_all_four_ports() {
    let mut v = docked_free();
    let first = v.docking().unwrap().0;
    let (ship, attitude) = v.render_state();
    assert_eq!(
        first,
        nearest(ShipId::Kestrel, Site::Harbor1, &v.station(Site::Harbor1), ship, attitude)
    );
    v.aim(Aim::Target);
    for (back, step) in [(false, 1), (true, 3)] {
        for k in 1..=4 {
            v.next_dock(back);
            assert_eq!(v.docking().unwrap().0, (first + k * step) % 4);
        }
    }
    assert!(v.dock_aligned());
    let mut v = voyage();
    v.next_dock(false);
    assert!(!on(&v) && v.mode() == Mode::Autopilot);
}

#[test]
fn the_port_in_front_of_the_hatch_is_chosen() {
    let v = voyage();
    let station = v.station(Site::Harbor1);
    let t = v.render_state().0.t;
    let at = station.state(t);
    let frame = station.attitude(t);
    for (i, dock) in Site::Harbor1.ports().iter().enumerate() {
        // The hatch 20 m in front of this port.
        let attitude = frame;
        let hatch = frame.rotate(dock.position + dock.axis * 20.0);
        let pos = at.pos + hatch - attitude.rotate(HATCH.position);
        assert_eq!(
            nearest(ShipId::Kestrel, Site::Harbor1, &station, State { pos, ..at }, attitude),
            i
        );
    }
}

#[test]
fn every_other_command_ends_it() {
    type Command = fn(&mut Voyage);
    let commands: [(&str, Command); 4] = [
        ("restart", Voyage::restart),
        ("coast", Voyage::coast),
        ("autopilot", Voyage::autopilot),
        ("orbit", Voyage::orbit),
    ];
    for (name, command) in commands {
        let mut v = docked_mode();
        command(&mut v);
        assert!(!on(&v), "{name}");
    }
    let mut v = docked_mode();
    v.plan_new();
    for _ in 0..6000 {
        if !v.is_planning() {
            break;
        }
        thread::sleep(Duration::from_millis(5));
        v.advance(0.0);
    }
    assert!(!on(&v) && v.mode() == Mode::Autopilot);
}

#[test]
fn the_flight_does_not_depend_on_the_frame_rate() {
    let fly = |ticks: u32| {
        let mut v = docked_mode();
        v.aim(Aim::Target);
        let keys = Controls { translate: Vec3::new(1.0, 0.0, 0.0), ..Controls::default() };
        let dt = f64::from(ticks) / 64.0;
        for _ in 0..1280 / ticks {
            v.control(keys, dt);
            v.advance(dt);
        }
        assert_eq!(v.clock().ticks(), 1280);
        format!("{:?}{:?}", v.vessel().snapshot(), v.docking())
    };
    let once = fly(16);
    for ticks in [1, 4, 5, 8] {
        assert_eq!(fly(ticks), once, "{ticks}");
    }
}

/// A test pilot with the thruster keys only: it flies the hatch 60 m in front of the port and then
/// up to 1 m. The speed it sees from how the offset changes. Returns the flight time in s.
fn fly_to_port(v: &mut Voyage) -> f64 {
    let dt = 0.125;
    let mut time = 0.0;
    // The nose is lined up first.
    while v.docking().unwrap().1.turn.length() > 0.5_f64.to_radians() {
        v.control(Controls::default(), dt);
        v.advance(dt);
        time += dt;
        assert!(time < 300.0, "does not line up");
    }
    let mut last: Option<Vec3> = None;
    let mut ahead = 60.0;
    while time < 3000.0 {
        let r = v.docking().unwrap().1;
        // Lined up, the port axis is +Y of the ship.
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
            return time;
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
    }
    panic!("not there: {:?}", v.docking());
}

#[test]
fn every_dock_can_be_reached() {
    for port in 0..4 {
        let mut v = docked_free();
        while v.docking().unwrap().0 != port {
            v.next_dock(false);
        }
        v.aim(Aim::Target);
        let time = fly_to_port(&mut v);
        let r = v.docking().unwrap().1;
        println!(
            "dock {}: {time:.0} s, {:.2} m in front, {:.3} m aside, {:.3} m/s, {:.2}°",
            port + 1,
            r.along,
            r.aside.length(),
            r.closing.hypot(r.drift),
            r.turn.length().to_degrees()
        );
    }
}

/// Flies with a key for `seconds`.
fn hold_key(v: &mut Voyage, controls: Controls, seconds: f64) {
    for _ in 0..(seconds * 8.0) as usize {
        v.control(controls, 0.125);
        v.advance(0.125);
    }
}

/// Lined up, after `keys` have been held for a while.
fn lined_up(keys: Controls, seconds: f64) -> Display {
    let mut v = docked_mode();
    v.aim(Aim::Target);
    hold_key(&mut v, Controls::default(), 200.0);
    assert!(v.docking().unwrap().1.turn.length() < 1e-3);
    hold_key(&mut v, keys, seconds);
    display(0, &v.docking().unwrap().1, 250e3, true, true)
}

/// The keys on the rim: J left, L right, I top, K bottom. Each moves the cross away from its side,
/// that is towards the middle when the cross is there.
#[test]
fn the_cross_answers_to_the_key_on_its_side() {
    let still = lined_up(Controls::default(), 8.0);
    let push = |key: ThrusterKey| {
        let thrusters = Held::of(|k| k == key);
        lined_up(Controls { thrusters, full: true, ..Controls::default() }, 8.0).cross
    };
    assert!(push(ThrusterKey::J)[0] > still.cross[0], "J moves it to the right");
    assert!(push(ThrusterKey::L)[0] < still.cross[0], "L moves it to the left");
    assert!(push(ThrusterKey::I)[1] < still.cross[1], "I moves it down");
    assert!(push(ThrusterKey::K)[1] > still.cross[1], "K moves it up");
    // The lit keys are those on the side of the cross.
    let [x, y] = still.cross;
    let [j, l, i, k] = still.keys;
    assert!(!(j && x > 0.0) && !(l && x < 0.0) && !(i && y < 0.0) && !(k && y > 0.0));
    assert!(j || l || i || k);
}

/// From lined up: which way the ring and its notch go with each turning key. The book says: move
/// the ring back with the opposite key.
#[test]
fn the_ring_answers_to_the_turning_keys() {
    let turn = |x: f64, y: f64, z: f64| {
        let rotate = Vec3::new(x, y, z);
        let mut v = docked_mode();
        v.aim(Aim::Target);
        hold_key(&mut v, Controls::default(), 200.0);
        hold_key(&mut v, Controls { rotate, ..Controls::default() }, 8.0);
        display(0, &v.docking().unwrap().1, 250e3, false, true)
    };
    // A (nose left) moves the ring right, D left; so A brings back a ring on the left.
    assert!(turn(0.0, 0.0, 1.0).ring[0] > 0.1 && turn(0.0, 0.0, -1.0).ring[0] < -0.1);
    // Q (roll left) moves it down, E up; so Q brings back a ring at the top.
    assert!(turn(-1.0, 0.0, 0.0).ring[1] < -0.1 && turn(1.0, 0.0, 0.0).ring[1] > 0.1);
    // S (nose up) turns the notch down, W up; so S brings back a notch at the top.
    assert!(turn(0.0, -1.0, 0.0).notch[1] < -0.05 && turn(0.0, 1.0, 0.0).notch[1] > 0.05);
}

/// The ring is where the port axis leads back to, seen from the hatch: computed here from the
/// station and the attitude of the ship.
#[test]
fn the_ring_matches_the_port_axis() {
    let mut v = docked_mode();
    for _ in 0..3 {
        let (port, r) = v.docking().unwrap();
        let (ship, attitude) = v.render_state();
        let station = v.station(Site::Harbor1);
        let into = attitude
            .inverse()
            .rotate(station.attitude(ship.t).rotate(-Site::Harbor1.ports()[port].axis));
        let angle = (-into.y).clamp(-1.0, 1.0).acos();
        let radius = lens::radius(angle);
        let flat = into.x.hypot(into.z);
        let at = [-into.x / flat * radius, into.z / flat * radius];
        let ring = display(port, &r, 0.0, false, true).ring;
        assert!((ring[0] - at[0]).hypot(ring[1] - at[1]) < 1e-9, "{ring:?} {at:?}");
        hold_key(&mut v, Controls { rotate: Vec3::new(1.0, 0.5, 0.3), ..Controls::default() }, 9.0);
    }
}

#[test]
fn the_speed_colour_follows_the_braking_distance() {
    let v = docked_mode();
    let base = v.docking().unwrap().1;
    let at = |along: f64, speed: f64| closing(&Relative { along, closing: speed, ..base });
    // Fine thrusters stop 1 m/s within 10 m, full force within 1 m.
    assert_eq!(at(10.1, 1.0), Closing::Safe);
    assert_eq!(at(9.9, 1.0), Closing::Brake);
    assert_eq!(at(1.1, 1.0), Closing::Brake);
    assert_eq!(at(0.9, 1.0), Closing::Collision);
    assert_eq!(at(0.9, -1.0), Closing::Safe);
    assert_eq!(at(-20.0, 1.0), Closing::Safe);
    // Within 10 m more than the clamps take is no longer safe, whatever the thrusters can.
    assert_eq!(at(9.9, 0.31), Closing::Brake);
    assert_eq!(at(9.9, 0.29), Closing::Safe);
    assert_eq!(at(10.1, 0.31), Closing::Safe);
    let lined = |along: f64| Relative { along, turn: Vec3::ZERO, ..base };
    assert_eq!(display(0, &lined(9.9), 0.0, false, true).approach, "höchstens 0,3 m/s");
    assert_eq!(display(0, &lined(10.1), 0.0, false, true).approach, "O: näher · U: zurück");
    lang::with(Lang::English, || {
        assert_eq!(display(0, &lined(9.9), 0.0, false, true).approach, "at most 0.3 m/s");
    });
}

#[test]
fn the_display_speaks_both_languages() {
    let v = docked_mode();
    let r = v.docking().unwrap().1;
    let r = Relative { offset: Vec3::new(0.0, -20.0, 0.0), closing: -0.3, ..r };
    let de = display(1, &r, 250e3, false, true);
    assert_eq!(de.distance_name, "ABSTAND · DOCK 2");
    assert_eq!((de.distance.as_str(), de.closing.as_str()), ("20,0 m", "-0,30 m/s"));
    assert_eq!((de.closing_name.as_str(), de.button), ("ANNÄHERUNG", "DOCK"));
    lang::with(Lang::English, || {
        let en = display(1, &r, 250e3, true, true);
        assert_eq!(en.distance_name, "DISTANCE · DOCK 2");
        assert_eq!((en.closing_name.as_str(), en.align.as_str()), ("CLOSING", "7: lining up"));
    });
}

/// A tenth of the force would hardly show, so the flames are drawn stronger; the thrust itself
/// stays.
#[test]
fn fine_thrust_shows_clearly() {
    let mut v = docked_mode();
    v.toggle_hold();
    v.control(Controls { translate: Vec3::Z, ..Controls::default() }, 0.1);
    v.advance(0.1);
    assert!((v.activity().rcs.length() - 0.05).abs() < 1e-9);
    let strongest = v.thruster_levels().into_iter().fold(0.0, f64::max);
    assert!((strongest - 0.4).abs() < 0.01, "{strongest}");
}

/// How a planted ship comes towards a port.
#[derive(Clone, Copy)]
struct Approach {
    port: usize,
    /// m/s towards the port.
    closing: f64,
    /// m beside the axis, along the nose.
    aside: f64,
    /// m/s along the nose.
    drift: f64,
    /// Degrees off the docked attitude.
    tilt: f64,
    propellant: f64,
}

const CLEAN: Approach =
    Approach { port: 0, closing: 0.2, aside: 0.0, drift: 0.0, tilt: 0.0, propellant: TANK };

/// A docking voyage whose hatch reaches the port in the middle of the first step, put there through
/// the saved game.
fn arriving(a: Approach) -> Voyage {
    let v = docked_mode();
    let station = v.station(Site::Harbor1);
    let t = v.render_state().0.t;
    let at = station.state(t);
    // The station: +X north, +Z towards the Sun.
    let y = (-at.pos).cross(Vec3::Z).normalize();
    let frame = |p: Vec3| Vec3::Z * p.x + y * p.y + Vec3::Z.cross(y) * p.z;
    let dock = Site::Harbor1.ports()[a.port];
    let (nose, axis) = (frame(dock.nose), frame(dock.axis));
    let docked = Quat::look_along(nose, nose.cross(axis));
    let q = docked * Quat::from_axis_angle(Vec3::new(1.0, 1.0, 0.0), a.tilt.to_radians());
    let along = a.closing / 16.0;
    let aside = a.aside - a.drift / 16.0;
    let hatch = frame(dock.position) + axis * along + nose * aside;
    let pos = at.pos + (hatch - q.rotate(HATCH.position));
    let vel = at.vel - axis * a.closing + nose * a.drift;
    let mut json = v.to_json().unwrap();
    let ship = &mut json["vessel"];
    ship["pos"] = json!([pos.x, pos.y, pos.z]);
    ship["vel"] = json!([vel.x, vel.y, vel.z]);
    ship["attitude"] = json!([q.w, q.x, q.y, q.z]);
    ship["propellant"] = json!(a.propellant);
    ship["docking"] = json!({ "port": a.port, "align": false });
    Voyage::from_json(&json).unwrap()
}

/// Lets `seconds` of game time pass at 1x, in frames of one step.
fn pass(v: &mut Voyage, seconds: f64) {
    for _ in 0..(seconds * 8.0) as usize {
        v.advance(0.125);
    }
}

/// Docked and pulled in.
fn secured(a: Approach) -> Voyage {
    let mut v = arriving(a);
    pass(&mut v, 8.0);
    assert!(v.docked() && v.vessel().secured());
    v
}

fn said(v: &Voyage, hint: Text, german: &str, english: &str) {
    assert_eq!(v.hint(), Some(hint));
    assert_eq!((hint.pick(Lang::German), hint.pick(Lang::English)), (german, english));
}

#[test]
fn each_contact_says_what_happened() {
    let cases = [
        (CLEAN, CAUGHT_HINT, "Angedockt", "Docked"),
        (
            Approach { closing: 0.5, ..CLEAN },
            FAST_HINT,
            "Zu schnell: höchstens 0,3 m/s",
            "Too fast: at most 0.3 m/s",
        ),
        (
            Approach { aside: 1.0, ..CLEAN },
            ASIDE_HINT,
            "Zu weit daneben: Kreuz in die Mitte",
            "Too far off: cross to the middle",
        ),
        (
            Approach { drift: 0.2, ..CLEAN },
            DRIFT_HINT,
            "Seitlich zu schnell: erst abbremsen",
            "Sliding sideways: brake first",
        ),
        (
            Approach { tilt: 10.0, ..CLEAN },
            TILTED_HINT,
            "Schief: mit 7 ausrichten",
            "Tilted: line up with 7",
        ),
    ];
    for (approach, hint, german, english) in cases {
        for port in 0..4 {
            let mut v = arriving(Approach { port, ..approach });
            v.advance(0.125);
            said(&v, hint, german, english);
            assert_eq!(v.docked(), hint == CAUGHT_HINT, "{german}");
            // It is said once.
            pass(&mut v, 3.5);
            assert_eq!(v.hint(), None, "{german}");
        }
    }
}

#[test]
fn a_crash_at_the_station_names_it_and_the_speed() {
    // Attitude hold brakes 0.05 m/s² in the step of the contact.
    let mut v = arriving(Approach { closing: 3.00625, ..CLEAN });
    v.advance(0.125);
    let crash = v.crash().unwrap();
    assert!(matches!(crash.obstacle, Obstacle::Station { .. }) && crash.normal == Vec3::ZERO);
    assert!(!v.docked() && v.docking().is_none() && v.to_json().is_none());
    let line = |v: &Voyage| hud::instruments(v).destroyed.unwrap()[0].clone();
    assert_eq!(line(&v), "Zerstört: Aufschlag auf Hafen 1 mit 3,00 m/s");
    assert!(hud::text(&v).contains(&line(&v)));
    lang::with(Lang::English, || assert_eq!(line(&v), "Destroyed: hit Harbor 1 at 3.00 m/s"));
    let ticks = v.clock().ticks();
    frames(&mut v, 10);
    assert_eq!(v.clock().ticks(), ticks);
    v.restart();
    assert!(v.crash().is_none() && v.vessel().impact().is_none() && !on(&v));
}

#[test]
fn n_and_its_switches_keep_a_docking_approach() {
    let mut v = docked_mode();
    v.toggle_manual();
    said(
        &v,
        COAST_DOCKING_HINT,
        "Andockmodus: erst mit G beenden",
        "Docking mode: end it with G first",
    );
    assert!(on(&v) && v.mode() == Mode::Manual);
    let states = modes::switches(&v).unwrap().map(|s| s.state);
    assert_eq!(states, [Lit::Available, Lit::Active, Lit::Blocked]);
    modes::choose(&mut v, Kind::Coast);
    assert!(on(&v));
    v.toggle_docking();
    v.toggle_manual();
    assert_eq!(v.mode(), Mode::Coast);
}

/// Docked and after a crash there is nothing to switch.
#[test]
fn the_switches_are_gone_docked_and_crashed() {
    assert!(modes::switches(&secured(CLEAN)).is_none());
    let mut v = arriving(Approach { closing: 3.0, ..CLEAN });
    v.advance(0.125);
    assert!(v.crash().is_some() && modes::switches(&v).is_none());
}

#[test]
fn docked_nothing_flies() {
    type Command = fn(&mut Voyage);
    fn keys(v: &mut Voyage, controls: Controls) {
        v.control(controls, 0.125);
    }
    let refused: [(&str, Command); 9] = [
        ("P", Voyage::autopilot),
        ("N", Voyage::coast),
        ("manual", Voyage::choose_manual),
        ("4", Voyage::orbit),
        ("B", |v| v.set_throttle(1.0)),
        ("V", |v| keys(v, Controls { throttle: 1.0, ..Controls::default() })),
        ("turn", |v| keys(v, Controls { rotate: Vec3::Z, ..Controls::default() })),
        ("push", |v| keys(v, Controls { translate: Vec3::Z, ..Controls::default() })),
        ("A", |v| keys(v, Controls { left: true, ..Controls::default() })),
    ];
    let mut v = secured(CLEAN);
    let seen =
        |v: &Voyage| format!("{:?} {:?} {}", v.vessel().snapshot(), v.docking(), v.is_replanning());
    for (name, command) in refused {
        pass(&mut v, 3.5);
        assert_eq!(v.hint(), None);
        let before = seen(&v);
        command(&mut v);
        said(&v, DOCKED_HINT, "Angedockt: ablegen mit G", "Docked: undock with G");
        assert_eq!(seen(&v), before, "{name}");
    }
    pass(&mut v, 3.5);
    let before = seen(&v);
    for aim in Aim::ALL {
        v.aim(aim);
    }
    v.next_dock(false);
    v.next_dock(true);
    v.control(Controls::default(), 0.125);
    v.control(Controls { full: true, ..Controls::default() }, 0.125);
    assert_eq!((seen(&v), v.hint()), (before, None));
    assert_eq!(hud::instruments(&v).mode, "Angedockt");
    lang::with(Lang::English, || assert_eq!(hud::instruments(&v).mode, "Docked"));

    // Time runs up to 100x, and back to 10x on the way out.
    for _ in 0..10 {
        v.faster();
    }
    assert_eq!(v.clock().warp(), 100);
    v.toggle_docking();
    assert!(!v.docked() && on(&v));
    assert_eq!(v.clock().warp(), WARP);
    v.toggle_docking();
    assert!(!on(&v));
}

#[test]
fn a_row_does_what_it_names() {
    let mut v = secured(Approach { propellant: 100e3, ..CLEAN });
    let rows = panel(&v).unwrap().rows.len();
    choose(&mut v, rows);
    assert!(v.docked() && !v.vessel().refuelling());
    choose(&mut v, 0);
    assert!(v.vessel().refuelling());
    choose(&mut v, 0);
    assert!(!v.vessel().refuelling());
    choose(&mut v, rows - 1);
    assert!(!v.docked() && on(&v));
    // Free again the rows are gone; the last one must not end the mode.
    choose(&mut v, rows - 1);
    assert!(on(&v));
}

#[test]
fn the_panel_lists_refuelling_and_undocking() {
    assert_eq!(panel(&docked_mode()), None);
    let mut v = arriving(Approach { port: 1, propellant: 100e3, ..CLEAN });
    pass(&mut v, 1.0);
    let pulling = panel(&v).unwrap();
    assert!(pulling.rows.iter().all(|r| r.status == "zieht ein"), "{pulling:?}");
    // Not yet: neither service nor undocking.
    v.serve(0);
    v.toggle_docking();
    assert!(v.docked() && on(&v) && !v.vessel().refuelling());
    pass(&mut v, 4.0);

    let p = panel(&v).unwrap();
    assert_eq!(p.title, "Angedockt · Dock 2");
    assert_eq!(p.tank, "Treibstoff 100 t von 250 t");
    assert!((p.share - 0.4).abs() < 1e-3);
    let rows: Vec<_> =
        p.rows.iter().map(|r| (r.key.as_str(), r.name.as_str(), r.status.as_str())).collect();
    assert_eq!(
        rows,
        [
            ("5", "Auftanken", "bereit"),
            ("6", "Rumpf reparieren", "Rumpf heil"),
            ("7", "Munition laden", "Magazin voll"),
            ("Enter", "Nach Depot 2 (Mars)", "3 T 6 h · 97 t"),
            ("G", "Ablegen", "bereit"),
        ]
    );
    assert_eq!(Service::ALL, [Service::Refuel, Service::Repair, Service::Reload]);
    v.serve(3);
    assert!(!v.vessel().refuelling());

    v.serve(0);
    assert_eq!(panel(&v).unwrap().rows[0].state, RowState::Running);
    lang::with(Lang::English, || {
        let p = panel(&v).unwrap();
        assert_eq!(
            (p.title.as_str(), p.tank.as_str()),
            ("Docked · Dock 2", "Propellant 100 t of 250 t")
        );
        assert_eq!((p.rows[0].name.as_str(), p.rows[0].status.as_str()), ("Refuel", "running"));
        assert_eq!(
            (p.rows[1].name.as_str(), p.rows[1].status.as_str()),
            ("Repair hull", "hull whole")
        );
        assert_eq!(
            (p.rows[2].name.as_str(), p.rows[2].status.as_str()),
            ("Reload guns", "magazine full")
        );
        assert_eq!(p.rows[3].name, "To Depot 2 (Mars)");
        assert_eq!(p.rows[4].name, "Undock");
    });
    v.serve(0);
    assert!(!v.vessel().refuelling());
    v.serve(0);
    pass(&mut v, 31.0);
    let p = panel(&v).unwrap();
    assert_eq!(
        (p.rows[0].state, p.rows[0].status.as_str(), p.share),
        (RowState::Done, "Tank voll", 1.0)
    );
}

#[test]
fn the_pilot_docks_refuels_and_leaves_at_every_port() {
    for port in 0..4 {
        // Almost empty.
        let mut json = docked_free().to_json().unwrap();
        json["vessel"]["propellant"] = json!(1e3);
        let mut v = Voyage::from_json(&json).unwrap();
        while v.docking().unwrap().0 != port {
            v.next_dock(false);
        }
        v.aim(Aim::Target);
        fly_to_port(&mut v);
        let mut time = 0.0;
        while !v.docked() {
            let closing = v.docking().unwrap().1.closing;
            let y = if closing < 0.15 { -1.0 } else { 0.0 };
            hold_key(
                &mut v,
                Controls { translate: Vec3::new(0.0, y, 0.0), ..Default::default() },
                0.125,
            );
            time += 0.125;
            assert!(time < 60.0 && v.crash().is_none(), "{port}: {:?}", v.docking());
        }
        assert_eq!(v.hint(), Some(CAUGHT_HINT), "{port}");
        pass(&mut v, 4.0);
        let start = v.vessel().ship().propellant;
        assert!(start < 1e3);
        v.serve(0);
        let mut filling = 0.0;
        while v.vessel().refuelling() {
            v.advance(0.125);
            filling += 0.125;
            assert!(filling < 60.0);
        }
        println!("dock {}: {filling:.3} s to fill from {:.0} kg", port + 1, start);
        assert_eq!(v.vessel().ship().propellant, TANK);
        assert!((filling - (TANK - start) / 5e3).abs() <= 0.125, "{filling}");

        v.toggle_docking();
        assert!(!v.docked() && on(&v));
        pass(&mut v, 120.0);
        let r = v.docking().unwrap().1;
        println!("dock {}: {:.3} m out, {:.2e} m/s", port + 1, r.along, r.closing);
        assert!((10.0..11.0).contains(&r.along) && r.closing.abs() < 1e-3, "{r:?}");
        v.toggle_docking();
        assert!(!on(&v));
        // The plan knows nothing of the station: anew.
        v.autopilot();
        assert!(v.is_replanning(), "{port}");
    }
}

#[test]
fn restart_and_new_flight_leave_nothing_behind() {
    let mut docked = secured(Approach { propellant: 1e3, ..CLEAN });
    docked.serve(0);
    let json = docked.to_json().unwrap();
    let clean = |v: &Voyage| {
        !v.docked() && !on(v) && !v.vessel().refuelling() && v.vessel().touch().is_none()
    };
    let mut v = Voyage::from_json(&json).unwrap();
    v.restart();
    assert!(clean(&v));
    let mut v = Voyage::from_json(&json).unwrap();
    v.plan_new();
    for _ in 0..6000 {
        if !v.is_planning() {
            break;
        }
        thread::sleep(Duration::from_millis(5));
        v.advance(0.0);
    }
    assert!(clean(&v) && v.mode() == Mode::Autopilot);
    // Loading does not report the contact again.
    let mut v = Voyage::from_json(&json).unwrap();
    pass(&mut v, 3.5);
    assert_eq!(v.hint(), None);
}

/// The voyages in every state of the clamps.
fn states() -> Vec<(&'static str, Voyage)> {
    let start = Approach { aside: 0.3, tilt: 3.0, propellant: 50e3, ..CLEAN };
    let mut pulling = arriving(start);
    pass(&mut pulling, 1.0);
    let docked = secured(start);
    let mut refuelling = secured(start);
    refuelling.serve(0);
    pass(&mut refuelling, 2.0);
    let mut leaving = secured(start);
    leaving.toggle_docking();
    let mut moved = secured(start);
    moved.toggle_docking();
    pass(&mut moved, 1.0);
    let mut bumped = arriving(Approach { closing: 1.0, ..CLEAN });
    pass(&mut bumped, 1.0);
    vec![
        ("pulling in", pulling),
        ("docked", docked),
        ("refuelling", refuelling),
        ("just left", leaving),
        ("leaving", moved),
        ("bumped", bumped),
    ]
}

#[test]
fn saves_in_every_state_continue_bit_for_bit() {
    for (name, mut v) in states() {
        let json = v.to_json().unwrap();
        let text = serde_json::to_string(&json).unwrap();
        let mut copy = Voyage::from_json(&serde_json::from_str(&text).unwrap()).unwrap();
        assert_eq!(copy.to_json().unwrap(), json, "{name}");
        for _ in 0..3 {
            pass(&mut v, 7.0);
            pass(&mut copy, 7.0);
            assert_eq!(copy.to_json(), v.to_json(), "{name}");
        }
    }
    // Only what is set is written.
    let plain = docked_mode().to_json().unwrap();
    let docking = plain["vessel"]["docking"].as_object().unwrap();
    assert_eq!(docking.keys().collect::<Vec<_>>(), ["align", "port"]);
}

#[test]
fn a_tampered_docked_state_is_an_error() {
    let mut v = secured(Approach { propellant: 50e3, ..CLEAN });
    v.serve(0);
    pass(&mut v, 1.0);
    let good = v.to_json().unwrap();
    assert!(Voyage::from_json(&good).is_ok());
    let ticks = good["vessel"]["ticks"].as_u64().unwrap();
    let x = good["vessel"]["pos"][0].as_f64().unwrap();
    type Change = Box<dyn Fn(&mut Value)>;
    let set = |path: &'static [&'static str], value: Value| -> Change {
        Box::new(move |json| {
            let mut at = &mut json["vessel"];
            for key in path {
                at = &mut at[*key];
            }
            *at = value.clone();
        })
    };
    let changes: Vec<(&str, Change)> = vec![
        ("since in the future", set(&["docking", "docked", "since"], json!(ticks + 1))),
        ("since no tick", set(&["docking", "docked", "since"], json!(-1))),
        ("offset too far", set(&["docking", "docked", "offset"], json!([2.0, 0.0, 0.0]))),
        ("offset huge", set(&["docking", "docked", "offset"], json!([1e300, 0.0, 0.0]))),
        ("turn too far", set(&["docking", "docked", "turn"], json!([0.08, 0.08, 0.0]))),
        ("offset missing", set(&["docking", "docked", "offset"], Value::Null)),
        ("another port", set(&["docking", "port"], json!(2))),
        (
            "elsewhere",
            set(&["pos"], json!([x + 1.0, good["vessel"]["pos"][1], good["vessel"]["pos"][2]])),
        ),
        ("turning", set(&["rates"], json!([0.1, 0.0, 0.0]))),
        ("leaving while held", set(&["docking", "leaving"], json!(true))),
        ("refuelling while free", set(&["docking", "docked"], Value::Null)),
        ("refuelling while full", set(&["propellant"], json!(TANK))),
        ("no flag", set(&["docking", "refuelling"], json!(1))),
    ];
    for (name, change) in changes {
        let mut json = good.clone();
        change(&mut json);
        assert!(Voyage::from_json(&json).is_err(), "{name}");
    }
}

#[test]
fn contact_and_services_do_not_depend_on_the_frame_rate() {
    let fly = |ticks: u32| {
        let mut v = arriving(Approach { aside: 0.3, tilt: 3.0, propellant: 50e3, ..CLEAN });
        let dt = f64::from(ticks) / 64.0;
        for frame in 0..2560 / ticks {
            match frame * ticks {
                640 => v.serve(0),
                1280 => v.toggle_docking(),
                _ => {}
            }
            v.control(Controls::default(), dt);
            v.advance(dt);
        }
        assert_eq!(v.clock().ticks(), 2560);
        assert!(!v.docked() && v.vessel().ship().propellant > 60e3);
        format!("{:?}{:?}", v.vessel().snapshot(), v.docking())
    };
    let once = fly(16);
    for ticks in [1, 4, 5, 8] {
        assert_eq!(fly(ticks), once, "{ticks}");
    }
}

/// Docking mode on at Depot 2, just after the arrival of a flight, with `propellant` kg left.
fn at_the_depot(propellant: f64) -> Value {
    let mut v = voyage();
    let end = v.flight().track.end().t;
    for level in [100_000, 1_000, 10, 1] {
        warp(&mut v, level);
        while end + 60.0 - v.clock().time() > f64::from(level) * 0.25 {
            v.advance(0.25);
        }
    }
    v.toggle_docking();
    assert_eq!(v.dock_site(), Some(Site::Depot2));
    let mut json = v.to_json().unwrap();
    json["vessel"]["propellant"] = json!(propellant);
    json
}

#[test]
fn the_pilot_docks_refuels_and_leaves_at_both_ports_of_the_depot() {
    let start = at_the_depot(1e3);
    for port in 0..Site::Depot2.ports().len() {
        let mut v = Voyage::from_json(&start).unwrap();
        while v.docking().unwrap().0 != port {
            v.next_dock(false);
        }
        v.aim(Aim::Target);
        let flight = fly_to_port(&mut v);
        let mut time = 0.0;
        while !v.docked() {
            let closing = v.docking().unwrap().1.closing;
            let y = if closing < 0.15 { -1.0 } else { 0.0 };
            let push = Controls { translate: Vec3::new(0.0, y, 0.0), ..Default::default() };
            hold_key(&mut v, push, 0.125);
            time += 0.125;
            assert!(time < 60.0 && v.crash().is_none(), "{port}: {:?}", v.docking());
        }
        println!("depot dock {}: {flight:.0} s to the port", port + 1);
        assert_eq!(v.hint(), Some(CAUGHT_HINT), "{port}");
        pass(&mut v, 4.0);
        v.serve(0);
        assert!(v.vessel().refuelling(), "{port}");

        // Saved docked at the depot, refuelling: it goes on to the last bit.
        let json = v.to_json().unwrap();
        assert_eq!(json["vessel"]["docking"]["site"], "Depot2");
        let mut copy = Voyage::from_json(&json).unwrap();
        for voyage in [&mut v, &mut copy] {
            pass(voyage, 60.0);
        }
        assert_eq!(v.to_json(), copy.to_json(), "{port}");
        assert_eq!(v.vessel().ship().propellant, TANK);
        // The clamps of another station do not hold it here.
        let mut wrong = json.clone();
        wrong["vessel"]["docking"].as_object_mut().unwrap().remove("site");
        assert!(Voyage::from_json(&wrong).is_err(), "{port}");

        v.toggle_docking();
        assert!(!v.docked() && on(&v));
        pass(&mut v, 120.0);
        let r = v.docking().unwrap().1;
        assert!((10.0..11.0).contains(&r.along) && r.closing.abs() < 1e-3, "{r:?}");
        v.toggle_docking();
        assert!(!on(&v));
        v.autopilot();
        assert!(v.is_replanning(), "{port}");
    }
}

#[test]
fn the_solar_arrays_fold_for_docking_and_come_back() {
    use mission::power::Forced;
    let mut v = voyage();
    pass(&mut v, 20.0);
    v.toggle_docking();
    assert_eq!(v.arrays_forced(), Some(Forced::Docking));
    pass(&mut v, 20.0);
    assert_eq!(v.arrays_shown(), (0.0, vec![0.0; 3]));
    v.toggle_docking();
    assert_eq!(v.arrays_forced(), None);
    pass(&mut v, 20.0);
    assert_eq!(v.arrays_shown().0, 1.0);

    let mut v = secured(CLEAN);
    pass(&mut v, 20.0);
    assert_eq!(v.arrays_forced(), Some(Forced::Docked));
    assert_eq!(v.arrays_shown(), (0.0, vec![0.0; 3]));
    // The station feeds the ship.
    assert_eq!(v.power().charge(), 1.0);
    assert!(v.power().wanted_open());
}

#[test]
fn a_dock_with_a_ship_on_it_is_passed_over() {
    // A day on which some dock of Harbor 1 is in use.
    let mut v = (0..60)
        .map(docked_mode_after)
        .find(|v| !v.ports_taken(Site::Harbor1).is_empty())
        .expect("a day with a ship at a dock");
    let taken = v.ports_taken(Site::Harbor1)[0];
    assert_ne!(v.docking().unwrap().0, taken, "the first choice");
    v.choose_dock(taken);
    assert_ne!(v.docking().unwrap().0, taken);
    assert_eq!(v.hint(), Some(mission::traffic::TAKEN_HINT));
    for _ in 0..8 {
        v.next_dock(false);
        assert!(!v.ports_taken(Site::Harbor1).contains(&v.docking().unwrap().0));
    }
}
