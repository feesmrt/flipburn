//! Near a station the display shows speeds relative to it: left speed, target readout, target
//! marks and pointing aid 7.

use lang::Lang;
use mission::{Destination, Flight, FlightConfig, Voyage, docking, hud, station::Site};
use serde_json::{Value, json};
use sim::{Aim, Body, Vec3, attitude::NOSE, docking::HATCH, time::from_date};

fn voyage(destination: Body) -> Voyage {
    let config = FlightConfig {
        date: from_date(2035, 9, 10),
        g: 0.3,
        destination: Destination::usual(destination),
    };
    Voyage::new(Flight::new(config).unwrap())
}

/// A ship coasting with its hatch `metres` from the centre of `site`, moving with the station and
/// `speed` m/s on top.
fn beside(destination: Body, site: Site, metres: f64, speed: f64) -> Voyage {
    let mut v = voyage(destination);
    v.toggle_manual();
    let station = v.station(site);
    let (ship, attitude) = v.render_state();
    let there = station.state(ship.t);
    let pos = there.pos + Vec3::Z * metres - attitude.rotate(HATCH.position);
    let vel = there.vel + Vec3::Z * speed;
    let mut json = v.to_json().unwrap();
    json["vessel"]["pos"] = json!([pos.x, pos.y, pos.z]);
    json["vessel"]["vel"] = json!([vel.x, vel.y, vel.z]);
    json["vessel"]["rates"] = json!([0.0, 0.0, 0.0]);
    Voyage::from_json(&json).unwrap()
}

/// Label and value of the big speed on the left.
fn speed(v: &Voyage) -> (String, String) {
    let i = hud::instruments(v);
    (i.speed_label, i.speed)
}

fn target(v: &Voyage) -> &'static str {
    hud::instruments(v).target.name
}

#[test]
fn beside_harbor_1_at_rest_the_speed_is_that_to_the_station() {
    let v = beside(Body::Mars, Site::Harbor1, 800.0, 0.0);
    assert_eq!(speed(&v), ("relativ zu Hafen 1".into(), "0,00 m/s".into()));
    lang::with(Lang::English, || {
        assert_eq!(speed(&v), ("relative to Harbor 1".into(), "0.00 m/s".into()));
    });
    // The destination is Mars: the target stays the planet.
    assert_eq!(target(&v), "Mars");
    let fast = beside(Body::Mars, Site::Harbor1, 800.0, 3.0);
    assert_eq!(speed(&fast).1, "3,00 m/s");
}

#[test]
fn the_station_counts_within_5_km() {
    let near = beside(Body::Mars, Site::Harbor1, docking::RANGE - 1.0, 0.0);
    assert_eq!(speed(&near).0, "relativ zu Hafen 1");
    let far = beside(Body::Mars, Site::Harbor1, docking::RANGE + 1.0, 0.0);
    assert_eq!(speed(&far).0, "relativ zur Erde");
}

#[test]
fn at_the_destination_it_counts_within_100_km() {
    let near = beside(Body::Mars, Site::Depot2, 99_990.0, 0.5);
    assert_eq!(speed(&near), ("relativ zu Depot 2".into(), "0,50 m/s".into()));
    let far = beside(Body::Mars, Site::Depot2, 100_010.0, 0.5);
    assert_eq!(speed(&far).0, "relativ zum Mars");
    // The next destination, chosen with Z, counts as well.
    let mut v = beside(Body::Mars, Site::Harbor1, 99_990.0, 0.0);
    assert_eq!(speed(&v).0, "relativ zur Erde");
    v.pending.destination = Destination::usual(Body::Earth);
    assert_eq!(speed(&v).0, "relativ zu Hafen 1");
    let mut far = beside(Body::Mars, Site::Harbor1, 100_010.0, 0.0);
    far.pending.destination = Destination::usual(Body::Earth);
    assert_eq!(speed(&far).0, "relativ zur Erde");
}

#[test]
fn a_flight_elsewhere_keeps_its_readouts() {
    let v = beside(Body::Venus, Site::Harbor1, docking::RANGE + 100.0, 0.0);
    assert_eq!(speed(&v).0, "relativ zur Erde");
    assert_eq!(target(&v), "Venus");
}

#[test]
fn the_target_is_the_station_of_the_destination() {
    let v = beside(Body::Mars, Site::Depot2, 3000.0, 2.0);
    let i = hud::instruments(&v);
    assert_eq!(i.target.name, "Depot 2");
    assert_eq!(i.target.speed, "2,00 m/s");
    assert_eq!(i.target.distance, "3,0 km");
    assert_eq!(v.target_station(), Some(Site::Depot2));
    lang::with(Lang::English, || assert_eq!(target(&v), "Depot 2"));
    // 100,000 km, seen from the middle of the ship.
    assert_eq!(target(&beside(Body::Mars, Site::Depot2, 0.999e8, 0.0)), "Depot 2");
    assert_eq!(target(&beside(Body::Mars, Site::Depot2, 1.001e8, 0.0)), "Mars");
}

/// The lens mark and aid 7 mean the same place as the readout.
#[test]
fn aid_7_aims_at_the_station_too() {
    let mut v = beside(Body::Mars, Site::Depot2, 3000.0, 0.0);
    let to_station = |v: &Voyage| {
        let (ship, _) = v.render_state();
        (v.station(Site::Depot2).state(ship.t).pos - ship.pos).normalize()
    };
    let marked = |v: &Voyage| v.marks().into_iter().find(|m| m.aim == Aim::Target).unwrap();
    assert!(marked(&v).direction.dot(to_station(&v)) > 0.999_999);
    v.aim(Aim::Target);
    for _ in 0..200 {
        v.advance(0.25);
    }
    let nose = v.render_state().1.rotate(NOSE);
    assert!(nose.dot(to_station(&v)) > 0.999, "{}", nose.dot(to_station(&v)));
    assert!(marked(&v).active && marked(&v).angle < 0.05);
    // It comes back from a save.
    let json = v.to_json().unwrap();
    assert_eq!(json["vessel"]["assist"]["station"], Value::Bool(true));
    let copy = Voyage::from_json(&json).unwrap();
    assert_eq!(copy.to_json().unwrap(), json);
    assert_eq!(copy.assist(), v.assist());
    // Away from it: the opposite way.
    v.aim(Aim::AntiTarget);
    let away = v.marks().into_iter().find(|m| m.aim == Aim::AntiTarget).unwrap();
    assert!(away.direction.dot(to_station(&v)) < -0.999_999);
}

/// Far from any station the aid and its save are as they always were.
#[test]
fn elsewhere_aid_7_aims_at_the_planet() {
    let mut v = beside(Body::Venus, Site::Harbor1, 800.0, 0.0);
    v.aim(Aim::Target);
    assert_eq!(v.assist().unwrap().station, None);
    assert!(v.to_json().unwrap()["vessel"]["assist"].get("station").is_none());
}

#[test]
fn prograde_beside_a_station_is_relative_to_it() {
    let mut v = beside(Body::Mars, Site::Harbor1, 800.0, 1.0);
    v.aim(Aim::Prograde);
    let assist = v.assist().unwrap();
    // The aid itself is the usual one; the reference decides its direction.
    assert_eq!((assist.body, assist.station), (Body::Earth, None));
    assert!(v.assist_direction().unwrap().dot(Vec3::Z) > 0.999_999);
}

#[test]
fn not_in_the_learning_mode() {
    let mut v = beside(Body::Mars, Site::Harbor1, 800.0, 0.0);
    v.start_outage();
    v.set_systems(Some(Default::default()));
    assert_eq!((v.speed_station(), v.target_station()), (None, None));
}
