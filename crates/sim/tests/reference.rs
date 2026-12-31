//! Prograde and retrograde relative to a station: retrograde ends at rest and stays there, the
//! result does not depend on how the time is divided, and the range limits are decided by the
//! ship.

use sim::{
    Aim, Anchor, Assist, Body, Choice, G0, ManualInput, Mode, Near, Quat, ShipId, State, Station,
    Vec3, Vessel,
    autopilot::Target,
    clock::TICKS_PER_SECOND,
    docking,
    ship::Ship,
    time::from_date,
    vessel::{RCS_MANUAL, REST_SPEED, STEP_MANUAL},
};

const MAX_ACCEL: f64 = 0.3 * G0;
const SECOND: u64 = TICKS_PER_SECOND as u64;

fn harbor() -> Station {
    let t = from_date(2035, 9, 10);
    let ship = Target::circular_orbit(Body::Earth, 42_164e3, Vec3::new(1.0, 0.3, 0.0), Vec3::Z);
    Station::new(ship.state(t), Vec3::new(1000.0, 0.0, 0.0))
}

fn depot() -> Station {
    let t = from_date(2035, 9, 10);
    let (radial, along) = (Vec3::new(1.0, 0.0, 0.0), Vec3::new(0.0, 1.0, 0.0));
    Station::circular(Body::Mars, t, 20_428e3, radial, along)
}

/// Manual control `aside` metres from `station` with `relative` m/s against it.
fn ship(station: Station, aside: Vec3, relative: Vec3, attitude: Quat) -> Vessel {
    let t = from_date(2035, 9, 10);
    let there = station.state(t);
    let state = State { t, pos: there.pos + aside, vel: there.vel + relative };
    let mut v = Vessel::new(state, Ship::default(), MAX_ACCEL);
    v.set_mode(Mode::Manual);
    v.set_attitude(attitude);
    v
}

fn anchor(station: Station, auto: f64, choose: f64, choice: Choice) -> Anchor {
    Anchor { choice, near: [Some(Near { station, auto, choose }), None, None, None] }
}

fn retrograde(mut v: Vessel, station: Station, throttle: f64) -> Vessel {
    v.set_anchor(anchor(station, 1e5, 1e8, Choice::Auto));
    v.set_input(ManualInput { throttle, ..ManualInput::default() });
    v.set_assist(Some(Assist { aim: Aim::Retrograde, body: station.body(), station: None }));
    v
}

fn relative(v: &Vessel, station: Station) -> Vec3 {
    let now = v.state();
    now.vel - station.state(now.t).vel
}

fn bits(v: &Vessel) -> [u64; 11] {
    let (s, q) = (v.state(), v.attitude());
    [s.pos.x, s.pos.y, s.pos.z, s.vel.x, s.vel.y, s.vel.z, q.w, q.x, q.y, q.z, v.ship().propellant]
        .map(f64::to_bits)
}

#[test]
fn retrograde_with_thrust_ends_at_rest_and_stays_there() {
    let directions =
        [Vec3::new(1.0, 0.0, 0.0), Vec3::new(-0.3, 0.9, 0.3), Vec3::new(0.2, -0.4, -0.9)];
    let attitudes = [
        Quat::identity(),
        Quat::from_axis_angle(Vec3::Z, 2.5),
        Quat::from_axis_angle(Vec3::new(0.0, 1.0, 0.0), -1.3),
    ];
    let mut slowest = 0;
    let mut worst = (0.0_f64, 0.0_f64);
    for station in [harbor(), depot()] {
        for speed in [200.0, 20.0, 1.0] {
            for (direction, attitude) in directions.into_iter().zip(attitudes) {
                for throttle in [1.0, 0.1] {
                    let case = format!("{speed} {direction:?} {throttle}");
                    let aside = Vec3::new(300.0, -500.0, 200.0);
                    let velocity = direction.normalize() * speed;
                    let v = ship(station, aside, velocity, attitude);
                    let mut v = retrograde(v, station, throttle);
                    let mut seconds = 0;
                    while v.at_rest().is_none() {
                        seconds += 1;
                        assert!(seconds < 900, "{case}: {} m/s", relative(&v, station).length());
                        v.advance_to(seconds * SECOND);
                        // The engines only ever take speed out; gravity may differ a little.
                        assert!(relative(&v, station).length() <= speed + 0.1, "{case}");
                    }
                    slowest = slowest.max(seconds);
                    let place = v.state().pos - station.state(v.state().t).pos;
                    for i in 1..=600 {
                        v.advance_to((seconds + i) * SECOND);
                        let left = relative(&v, station).length();
                        worst.0 = worst.0.max(left);
                        assert!(left < REST_SPEED, "{case}: {left}");
                        assert_eq!(v.activity().main, 0.0, "{case}");
                        assert!(v.activity().rcs.length() <= RCS_MANUAL);
                    }
                    let now = v.state().pos - station.state(v.state().t).pos;
                    worst.1 = worst.1.max((now - place).length());
                    assert!((now - place).length() < 1.0, "{case}: {}", (now - place).length());
                }
            }
        }
    }
    println!("slowest {slowest} s, worst {} m/s, drift {} m", worst.0, worst.1);
}

#[test]
fn the_nose_keeps_still_once_at_rest() {
    let station = harbor();
    let v = ship(station, Vec3::Z * 800.0, Vec3::new(3.0, 1.0, 0.0), Quat::identity());
    let mut v = retrograde(v, station, 0.5);
    v.advance_to(120 * SECOND);
    let attitude = v.attitude();
    v.advance_to(720 * SECOND);
    assert!(attitude.angle_to(v.attitude()) < 1e-3, "{}", attitude.angle_to(v.attitude()));
    assert!(v.rates().length() < 1e-6);
}

#[test]
fn a_thruster_key_keeps_its_axis() {
    let station = harbor();
    let v = ship(station, Vec3::Z * 800.0, Vec3::new(0.3, 0.0, 0.0), Quat::identity());
    let mut v = retrograde(v, station, 0.0);
    v.advance_to(10 * SECOND);
    assert!(v.at_rest().is_some());
    let push = ManualInput { translate: Vec3::new(0.0, 1.0, 0.0), ..v.input() };
    v.set_input(push);
    v.advance_to(12 * SECOND);
    assert_eq!(v.at_rest(), None);
    let moving = relative(&v, station);
    assert!((v.attitude().inverse().rotate(moving).y - 2.0 * RCS_MANUAL).abs() < 0.05);
    v.set_input(ManualInput { translate: Vec3::ZERO, ..push });
    v.advance_to(60 * SECOND);
    // Above 0.5 m/s the thrusters wait for the main engine again.
    assert!(relative(&v, station).length() > 0.5);
}

#[test]
fn without_thrust_above_half_a_metre_per_second_nothing_brakes() {
    let station = harbor();
    let v = ship(station, Vec3::Z * 800.0, Vec3::new(20.0, 0.0, 0.0), Quat::identity());
    let mut v = retrograde(v, station, 0.0);
    v.advance_to(100 * SECOND);
    assert!((relative(&v, station).length() - 20.0).abs() < 0.1);
    assert_eq!(v.activity().rcs, Vec3::ZERO);
}

#[test]
fn the_result_does_not_depend_on_how_the_time_is_divided() {
    let station = harbor();
    let fresh = || {
        let v = ship(station, Vec3::Z * 800.0, Vec3::new(40.0, -7.0, 2.0), Quat::identity());
        retrograde(v, station, 0.7)
    };
    let end = 200 * SECOND;
    let mut whole = fresh();
    whole.advance_to(end);
    for step in [1, 5, STEP_MANUAL, 13, 640, 1600] {
        let mut v = fresh();
        let mut t = 0;
        while t < end {
            t = (t + step).min(end);
            v.render_state(t);
            v.advance_to(t);
        }
        assert_eq!(bits(&v), bits(&whole), "{step}");
    }
}

/// With the orbit chosen, or no station in range, the flight is bit for bit that without any
/// station.
#[test]
fn with_the_orbit_as_reference_nothing_changes() {
    let station = harbor();
    let fresh = |anchor: Anchor| {
        let v = ship(station, Vec3::Z * 800.0, Vec3::new(3.0, 1.0, 0.0), Quat::identity());
        let mut v = retrograde(v, station, 0.5);
        v.set_anchor(anchor);
        v.advance_to(100 * SECOND);
        bits(&v)
    };
    let plain = fresh(Anchor::default());
    assert_eq!(fresh(anchor(station, 1e5, 1e8, Choice::Orbit)), plain);
    assert_eq!(fresh(anchor(station, 10.0, 10.0, Choice::Auto)), plain);
    assert_ne!(fresh(anchor(station, 1e5, 1e8, Choice::Auto)), plain);
}

#[test]
fn the_ship_decides_at_the_range_limit() {
    let station = harbor();
    let fresh = || {
        let v = ship(station, Vec3::Z * 5200.0, Vec3::new(0.0, 0.0, -10.0), Quat::identity());
        let mut v = retrograde(v, station, 0.0);
        v.set_anchor(anchor(station, 5e3, 5e3, Choice::Auto));
        v
    };
    let beside =
        |v: &Vessel| v.anchor().station(ShipId::Kestrel, v.state(), v.attitude()).is_some();
    let mut v = fresh();
    assert!(!beside(&v) && !v.stopping());
    v.advance_to(60 * SECOND);
    assert!(beside(&v) && v.stopping());
    assert!(docking::distance(ShipId::Kestrel, &station, v.state(), v.attitude()) <= 5e3);
    let mut other = fresh();
    for t in 1..=60 * 64 {
        other.advance_to(t);
    }
    assert_eq!(bits(&other), bits(&v));
}

#[test]
fn a_choice_ends_where_nothing_can_be_chosen() {
    let station = harbor();
    for choice in [Choice::Orbit, Choice::Station] {
        let v = ship(station, Vec3::Z * 900.0, Vec3::new(0.0, 0.0, 10.0), Quat::identity());
        let mut v = retrograde(v, station, 0.0);
        v.set_assist(None);
        v.set_anchor(anchor(station, 500.0, 1000.0, choice));
        v.advance_to(5 * SECOND);
        assert_eq!(v.anchor().choice, choice);
        v.advance_to(30 * SECOND);
        assert_eq!(v.anchor().choice, Choice::Auto);
    }
}
