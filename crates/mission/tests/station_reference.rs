//! Orbit or station: what the speed on the left, prograde and retrograde refer to, the switch
//! between them, and retrograde ending at rest beside a station.

use lang::Lang;
use mission::{
    Destination, Flight, FlightConfig, Voyage, docking, hud,
    station::Site,
    voyage::{DOCK_REFERENCE_HINT, NO_STATION_HINT, REST_HARBOR_HINT, Reference, Systems},
};
use serde_json::{Value, json};
use sim::{Aim, Body, Choice, Vec3, attitude::NOSE, docking::HATCH, time::from_date};

fn voyage(destination: Body) -> Voyage {
    let config = FlightConfig {
        date: from_date(2035, 9, 10),
        g: 0.3,
        destination: Destination::usual(destination),
    };
    Voyage::new(Flight::new(config).unwrap())
}

/// A ship coasting with its hatch `metres` from the centre of `site`, moving with the station and
/// `velocity` m/s on top.
fn beside(destination: Body, site: Site, metres: f64, velocity: Vec3) -> Voyage {
    let mut v = voyage(destination);
    v.toggle_manual();
    let station = v.station(site);
    let (ship, attitude) = v.render_state();
    let there = station.state(ship.t);
    let pos = there.pos + Vec3::Z * metres - attitude.rotate(HATCH.position);
    let vel = there.vel + velocity;
    let mut json = v.to_json().unwrap();
    json["vessel"]["pos"] = json!([pos.x, pos.y, pos.z]);
    json["vessel"]["vel"] = json!([vel.x, vel.y, vel.z]);
    json["vessel"]["rates"] = json!([0.0, 0.0, 0.0]);
    Voyage::from_json(&json).unwrap()
}

fn near_harbor() -> Voyage {
    beside(Body::Mars, Site::Harbor1, 800.0, Vec3::new(20.0, 5.0, 0.0))
}

fn label(v: &Voyage) -> (String, bool) {
    let i = hud::instruments(v);
    (i.speed_label, i.speed_switch)
}

fn relative(v: &Voyage, site: Site) -> Vec3 {
    let ship = v.render_state().0;
    ship.vel - v.station(site).state(ship.t).vel
}

fn mark(v: &Voyage, aim: Aim) -> Vec3 {
    v.marks().into_iter().find(|m| m.aim == aim).unwrap().direction
}

fn shown(v: &Voyage) -> Option<&'static str> {
    v.hint().map(|h| h.pick(Lang::German))
}

#[test]
fn near_a_station_everything_refers_to_it() {
    let mut v = near_harbor();
    assert_eq!(v.speed_reference(), Reference::Station(Site::Harbor1));
    assert_eq!(label(&v), ("relativ zu Hafen 1".into(), true));
    assert_eq!(v.mark_reference(), Some("Hafen 1"));
    let forward = relative(&v, Site::Harbor1).normalize();
    assert!(mark(&v, Aim::Prograde).dot(forward) > 0.999_999);
    assert!(mark(&v, Aim::Retrograde).dot(forward) < -0.999_999);
    v.aim(Aim::Retrograde);
    assert!(v.assist_direction().unwrap().dot(forward) < -0.999_999);
}

#[test]
fn comma_switches_and_a_switched_on_aid_follows_at_once() {
    let mut v = near_harbor();
    v.aim(Aim::Prograde);
    let station = v.assist_direction().unwrap();
    v.toggle_reference();
    assert_eq!(v.speed_reference(), Reference::Orbit);
    assert_eq!(label(&v), ("relativ zur Erde".into(), true));
    assert_eq!(v.mark_reference(), Some("Erde"));
    lang::with(Lang::English, || assert_eq!(v.mark_reference(), Some("Earth")));
    let orbit = v.assist_direction().unwrap();
    assert!(orbit.dot(station) < 0.99);
    assert_eq!(orbit, mark(&v, Aim::Prograde));
    // The nose goes there.
    for _ in 0..400 {
        v.advance(0.25);
    }
    let nose = v.render_state().1.rotate(NOSE);
    assert!(nose.dot(v.assist_direction().unwrap()) > 0.999_9);
    v.toggle_reference();
    assert_eq!(v.speed_reference(), Reference::Station(Site::Harbor1));
    // It holds in every mode.
    v.toggle_reference();
    v.coast();
    v.advance(0.25);
    v.toggle_manual();
    v.advance(0.25);
    assert_eq!(v.speed_reference(), Reference::Orbit);
    // A new journey begins with the automatic choice.
    v.restart();
    assert_eq!(v.vessel().anchor().choice, Choice::Auto);
}

#[test]
fn at_the_destination_the_station_can_be_chosen_from_far_away() {
    let mut v = beside(Body::Mars, Site::Depot2, 1e6, Vec3::new(30.0, 0.0, 0.0));
    assert_eq!(v.speed_reference(), Reference::Orbit);
    assert_eq!(label(&v), ("relativ zum Mars".into(), true));
    assert_eq!(v.mark_reference(), Some("Mars"));
    v.toggle_reference();
    v.advance(0.25);
    assert_eq!(v.speed_reference(), Reference::Station(Site::Depot2));
    assert_eq!(label(&v).0, "relativ zu Depot 2");
    assert_eq!(hud::instruments(&v).speed, "30 m/s");
    // Beyond 100,000 km there is nothing to choose.
    let mut far = beside(Body::Mars, Site::Depot2, 1.01e8, Vec3::ZERO);
    assert!(!label(&far).1);
    assert_eq!(far.mark_reference(), None);
    far.toggle_reference();
    assert_eq!(far.hint(), Some(NO_STATION_HINT));
    // Nor at a station elsewhere beyond 5 km.
    let mut other = beside(Body::Mars, Site::Harbor1, docking::RANGE + 1.0, Vec3::ZERO);
    other.toggle_reference();
    assert_eq!((other.hint(), other.speed_reference()), (Some(NO_STATION_HINT), Reference::Orbit));
}

#[test]
fn a_choice_falls_back_once_no_station_is_in_range() {
    let mut v =
        beside(Body::Mars, Site::Harbor1, docking::RANGE - 100.0, Vec3::new(0.0, 0.0, 50.0));
    v.toggle_reference();
    assert_eq!(v.vessel().anchor().choice, Choice::Orbit);
    for _ in 0..40 {
        v.advance(0.25);
    }
    assert_eq!(v.vessel().anchor().choice, Choice::Auto);
}

#[test]
fn while_docking_it_is_always_the_station() {
    let mut v = near_harbor();
    v.toggle_reference();
    v.toggle_docking();
    assert_eq!(v.speed_reference(), Reference::Station(Site::Harbor1));
    v.toggle_reference();
    assert_eq!(v.hint(), Some(DOCK_REFERENCE_HINT));
    assert!(!v.switchable() && v.speed_station() == Some(Site::Harbor1));
    v.toggle_docking();
    assert_eq!(v.speed_reference(), Reference::Orbit, "the choice is still there");
}

#[test]
fn the_learning_mode_knows_no_station() {
    let mut v = near_harbor();
    v.start_outage();
    v.set_systems(Some(Systems::default()));
    v.toggle_reference();
    assert_eq!((v.speed_reference(), v.switchable(), v.hint()), (Reference::Orbit, false, None));
    assert_eq!(v.vessel().anchor(), Default::default());
    assert_eq!(v.mark_reference(), None);
}

/// Aid 6 on and full thrust, from 20 m/s.
fn braking() -> Voyage {
    let mut v = near_harbor();
    v.aim(Aim::Retrograde);
    v.set_throttle(1.0);
    v
}

#[test]
fn retrograde_brings_the_ship_to_rest_and_takes_the_lever_back() {
    let mut v = braking();
    let mut frames = 0;
    while v.vessel().at_rest().is_none() {
        v.advance(0.25);
        frames += 1;
        assert!(frames < 2000, "{}", relative(&v, Site::Harbor1).length());
    }
    assert_eq!((v.throttle(), v.exhaust()), (0.0, 0.0));
    assert_eq!(v.hint(), Some(REST_HARBOR_HINT));
    assert_eq!(shown(&v), Some("Steht relativ zu Hafen 1"));
    assert_eq!(hud::instruments(&v).assist.unwrap().angle, "RETROGRAD: steht");
    // Said once.
    for _ in 0..40 {
        v.advance(0.25);
    }
    assert_eq!(v.hint(), None);
    while v.clock().warp() < 100 {
        v.faster();
    }
    for _ in 0..24 {
        v.advance(0.25);
    }
    assert!(relative(&v, Site::Harbor1).length() < 0.02);
    assert_eq!((hud::instruments(&v).speed.as_str(), v.hint()), ("0,00 m/s", None));
}

fn bits(v: &Voyage) -> (Vec<u64>, u64) {
    let (s, q) = (v.vessel().state(), v.vessel().attitude());
    let all = [s.pos.x, s.pos.y, s.pos.z, s.vel.x, s.vel.y, s.vel.z, q.w, q.x, q.y, q.z];
    let mut all: Vec<u64> = all.map(f64::to_bits).into();
    all.push(v.vessel().ship().propellant.to_bits());
    (all, v.throttle().to_bits())
}

#[test]
fn the_stop_does_not_depend_on_frames_or_warp() {
    // 60 s of flight.
    let run = |frame: f64, warp: u32| {
        let mut v = braking();
        while v.clock().warp() < warp {
            v.faster();
        }
        let end = v.clock().ticks() + 60 * 64;
        while v.clock().ticks() < end {
            let left = (end - v.clock().ticks()) as f64 / 64.0 / f64::from(warp);
            v.advance(frame.min(left));
        }
        assert_eq!(v.clock().ticks(), end);
        bits(&v)
    };
    let one = run(0.25, 1);
    assert_eq!(one.1, 0.0_f64.to_bits(), "at rest, the lever is back");
    for (frame, warp) in [(1.0 / 64.0, 1), (0.125, 10), (0.25, 100), (1.0 / 32.0, 100)] {
        assert_eq!(run(frame, warp), one, "{frame} {warp}");
    }
}

#[test]
fn the_choice_is_saved_only_when_made() {
    let mut v = near_harbor();
    assert!(v.to_json().unwrap()["vessel"].get("reference").is_none());
    v.aim(Aim::Retrograde);
    v.set_throttle(0.4);
    v.toggle_reference();
    v.advance(0.25);
    let json = v.to_json().unwrap();
    assert_eq!(json["vessel"]["reference"], "Orbit");
    let mut copy = Voyage::from_json(&json).unwrap();
    assert_eq!(copy.to_json().unwrap(), json);
    assert_eq!(copy.speed_reference(), Reference::Orbit);
    v.toggle_reference();
    copy.toggle_reference();
    let json = v.to_json().unwrap();
    assert_eq!(json["vessel"]["reference"], "Station");
    for _ in 0..100 {
        v.advance(0.25);
        copy.advance(0.25);
    }
    assert_eq!(bits(&v), bits(&copy));
    let mut wrong = json.clone();
    wrong["vessel"]["reference"] = Value::from("Moon");
    assert!(Voyage::from_json(&wrong).is_err());
}

/// The stations are not saved; they follow from the flight.
#[test]
fn a_loaded_aid_flies_like_the_saved_one() {
    let mut v = braking();
    v.advance(0.25);
    let mut copy = Voyage::from_json(&v.to_json().unwrap()).unwrap();
    for _ in 0..200 {
        v.advance(0.25);
        copy.advance(0.25);
    }
    assert_eq!(bits(&v), bits(&copy));
}

/// H is always said while flying: it decides whether the ship stops turning, and while docking
/// whether it brakes by itself.
#[test]
fn the_state_of_h_is_always_shown() {
    let mut v = near_harbor();
    let note = |v: &Voyage| hud::instruments(v).hold_note;
    assert_eq!(note(&v), Some("H: an"));
    v.aim(Aim::Retrograde);
    v.toggle_hold();
    assert_eq!((note(&v), hud::instruments(&v).hold), (Some("H: aus"), false));
    lang::with(Lang::English, || assert_eq!(note(&v), Some("H: off")));
    let braking = |v: &Voyage| {
        let d = hud::instruments(v).docking.unwrap();
        (d.braking, d.braking_on)
    };
    v.toggle_docking();
    assert_eq!(braking(&v), ("H: Bremsen aus", false));
    v.toggle_hold();
    assert_eq!(braking(&v), ("H: Bremsen an", true));
    lang::with(Lang::English, || {
        assert_eq!(braking(&v), ("H: braking on", true));
        v.toggle_hold();
        assert_eq!(braking(&v), ("H: braking off", false));
    });
    // The learning mode says it only once H is unlocked.
    v.toggle_docking();
    v.set_systems(Some(Systems::default()));
    assert_eq!(note(&v), None);
    v.set_systems(Some(Systems { hold: true, ..Systems::default() }));
    assert!(note(&v).is_some());
}
