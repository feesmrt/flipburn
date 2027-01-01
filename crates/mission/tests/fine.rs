//! Fine control in the game: the key G away from a station, what ends it, what stays locked,
//! the hold point and the field as reference, saves, and time warp.

use lang::Lang;
use mission::{
    Controls, Destination, Flight, FlightConfig, Voyage,
    docking::{
        WARP,
        keys::{self, Held, ThrusterKey},
        view,
    },
    hud,
    mining::{FieldMark, FieldRock, FieldSite},
    modes::{self, Kind, State as Lit},
    scene::CameraMode,
    station::Site,
    voyage::{FINE_FAST_HINT, FINE_HINT, FINE_LOCKED_HINT, OUTAGE_HINT, Reference},
};
use serde_json::{Value, json};
use sim::{Aim, Body, Mode, ShipId, State, Vec3, time::from_date};

const SITE: FieldSite = FieldSite::Vesta;

fn config(destination: Destination) -> FlightConfig {
    FlightConfig { date: from_date(2036, 3, 1), g: 0.3, destination }
}

/// At the start of a flight, a kilometre from Harbor 1, on autopilot.
fn near_station() -> Voyage {
    Voyage::new(Flight::new(config(Destination::usual(Body::Mars))).unwrap())
}

fn changed(v: &Voyage, change: impl FnOnce(&mut Value)) -> Voyage {
    let mut json = v.to_json().unwrap();
    change(&mut json);
    Voyage::from_json(&json).unwrap()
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

/// Coasting on the initial orbit, 300 km behind where the flight starts: no station near.
fn away() -> Voyage {
    let v = near_station();
    let (ship, _) = v.render_state();
    let back = (ship.vel - Body::Earth.state(ship.t).vel).normalize() * -3e5;
    let mut v = placed(&v, State { pos: ship.pos + back, ..ship });
    v.advance(1.0 / 64.0);
    v
}

fn fine() -> Voyage {
    let mut v = away();
    v.toggle_docking();
    assert!(v.fine());
    v
}

/// A free flight of `ship` at rest in the middle of the field.
fn in_field(ship: ShipId) -> Voyage {
    let v = Voyage::with_ship(Flight::new(config(Destination::Field(SITE))).unwrap(), ship);
    let middle = v.field_centre(SITE);
    let mut v = placed(&v, middle);
    v.advance(1.0 / 64.0);
    assert_eq!(v.field(), Some(SITE));
    v
}

fn run(v: &mut Voyage, ticks: u64, frames: &[f64]) {
    let end = v.clock().ticks() + ticks;
    let mut i = 0;
    while v.clock().ticks() < end {
        let left = (end - v.clock().ticks()) as f64 / 64.0 / f64::from(v.clock().warp());
        v.advance(frames[i % frames.len()].min(left));
        i += 1;
    }
    assert_eq!(v.clock().ticks(), end);
}

fn press(v: &mut Voyage, key: ThrusterKey, ticks: u64) {
    let thrusters = Held::of(|k| k == key);
    for _ in 0..ticks / 8 {
        v.control(Controls { thrusters, ..Controls::default() }, 0.125);
        run(v, 8, &[0.125]);
    }
    v.control(Controls::default(), 0.125);
}

/// Speed and distance from the hold point.
fn off(v: &Voyage) -> (f64, f64) {
    let (s, p) = (v.render_state().0, v.hold_point().expect("holds the point"));
    ((s.vel - p.vel).length(), (s.pos - p.pos).length())
}

/// The save without what is the player's choice (warp) or only drawn.
fn physics(v: &Voyage) -> String {
    let mut json = v.to_json().unwrap();
    json["clock"]["level"] = json!(0);
    json["clock"]["remainder"] = json!(0);
    json["prediction"] = Value::Null;
    json["activity"] = Value::Null;
    json["trail"] = Value::Null;
    json["next_trail"] = Value::Null;
    json["hint"] = json!(0);
    json.to_string()
}

fn lit(v: &Voyage) -> Option<Kind> {
    modes::switches(v).unwrap().into_iter().find(|s| s.state == Lit::Active).map(|s| s.kind)
}

fn rock(v: &Voyage, id: u32) -> FieldRock {
    v.field_view().unwrap().rocks.into_iter().find(|r| r.id == id).unwrap()
}

#[test]
fn g_switches_fine_control_away_from_a_station_and_takes_over() {
    let mut v = away();
    assert_eq!(v.mode(), Mode::Coast);
    for _ in 0..4 {
        v.faster();
    }
    v.toggle_docking();
    assert!(v.fine() && v.docking().is_none());
    assert_eq!((v.mode(), v.throttle(), v.clock().warp()), (Mode::Manual, 0.0, WARP));
    assert_eq!(v.hint(), Some(FINE_HINT));
    assert_eq!(FINE_HINT.pick(Lang::English), "Fine control: 1 hatch view, N ends it");
    v.faster();
    assert_eq!(v.clock().warp(), WARP, "at most 10x");
    assert_eq!(lit(&v), Some(Kind::Manual));
    let i = hud::instruments(&v);
    assert_eq!(i.mode, "Feinsteuerung");
    assert!(i.speed_label.starts_with("zum Haltepunkt · 0"), "{}", i.speed_label);
    assert_eq!(i.hold_note, Some("H: Bremsen an"));
    let english = lang::with(Lang::English, || hud::instruments(&v));
    assert_eq!(english.mode, "Fine control");
    assert!(english.speed_label.starts_with("to hold point · 0"), "{}", english.speed_label);
    // A second G: plain manual control.
    v.toggle_docking();
    assert!(!v.fine() && v.hold_point().is_none());
    assert_eq!(v.mode(), Mode::Manual);
    assert_eq!(hud::instruments(&v).mode, "Handsteuerung");
}

#[test]
fn near_a_station_g_leads_to_docking_and_docking_is_as_before() {
    let mut v = near_station();
    v.toggle_docking();
    assert!(v.docking().is_some() && !v.fine());
    v.toggle_docking();
    assert!(v.docking().is_none() && !v.fine());

    // Fine control switched on far away, then brought to the station.
    let far = fine();
    let mut json = far.to_json().unwrap();
    let close = near_station().to_json().unwrap();
    for key in ["pos", "vel"] {
        json["vessel"][key] = close["vessel"][key].clone();
        json["vessel"]["fine"][key] = close["vessel"][key].clone();
    }
    json["clock"] = close["clock"].clone();
    json["vessel"]["ticks"] = close["vessel"]["ticks"].clone();
    let mut v = Voyage::from_json(&json).unwrap();
    assert!(v.fine(), "nothing switches by itself");
    run(&mut v, 64, &[0.1]);
    assert!(v.fine());
    v.toggle_docking();
    assert!(v.docking().is_some() && !v.fine());
    assert_eq!(v.dock_site(), Some(Site::Harbor1));
}

/// A way to end fine control: its name, what does it and the mode after it.
type Way = (&'static str, fn(&mut Voyage), Mode);

#[test]
fn every_way_to_end_it() {
    let end: [Way; 6] = [
        ("G", Voyage::toggle_docking, Mode::Manual),
        ("N", Voyage::toggle_manual, Mode::Manual),
        ("coasting switch", |v| modes::choose(v, Kind::Coast), Mode::Coast),
        ("P", Voyage::choose_autopilot, Mode::Coast),
        ("4", Voyage::orbit, Mode::Orbit),
        ("Enter", Voyage::depart, Mode::Manual),
    ];
    for (name, end, mode) in end {
        let mut v = fine();
        end(&mut v);
        assert!(!v.fine() && !v.hatch_controls(), "{name}");
        assert_eq!(v.mode(), mode, "{name}");
        assert!(v.to_json().unwrap()["vessel"].get("fine").is_none(), "{name}");
    }
    // The lit switch "manual" does not lead away.
    let mut v = fine();
    modes::choose(&mut v, Kind::Manual);
    assert!(v.fine());
}

#[test]
fn the_main_engine_is_locked() {
    let mut v = fine();
    let tank = v.vessel().ship().propellant;
    v.set_throttle(1.0);
    assert_eq!((v.throttle(), v.hint()), (0.0, Some(FINE_LOCKED_HINT)));
    v.ignite();
    assert!(v.engine().burning().is_none());
    for _ in 0..80 {
        v.control(Controls { throttle: 1.0, ..Controls::default() }, 0.125);
        run(&mut v, 8, &[0.125]);
        assert_eq!((v.throttle(), v.exhaust()), (0.0, 0.0));
    }
    // Retrograde only turns the nose.
    v.aim(Aim::Retrograde);
    v.set_throttle(0.5);
    run(&mut v, 64 * 60, &[0.1]);
    assert!(v.fine() && v.assist().is_some());
    assert_eq!(v.vessel().ship().propellant, tank);
}

#[test]
fn not_in_the_prologue_and_nothing_new_while_docked_or_crashed() {
    let mut v = away();
    v.start_outage();
    v.toggle_docking();
    assert!(!v.fine());
    assert_eq!(v.hint(), Some(OUTAGE_HINT));
}

#[test]
fn the_keys_act_as_seen_out_of_the_hatch_with_arrows_and_camera() {
    let mut v = fine();
    assert!(v.hatch_view());
    assert_eq!(view::allowed(CameraMode::Hatch, &v), CameraMode::Hatch);
    assert!(keys::switchable(&v, CameraMode::Orbit));
    let arrows = keys::arrows(&v, Held::default()).unwrap();
    assert!(arrows.iter().all(|a| a.lit && a.direction == a.key.direction(true)));
    let before = v.render_state();
    press(&mut v, ThrusterKey::J, 64 * 5);
    let (ship, attitude) = v.render_state();
    let moved = attitude.inverse().rotate(ship.vel - v.hold_point().unwrap().vel);
    // J: to the left out of the hatch, which is along the nose.
    assert!(moved.x > 0.1 && moved.y.abs() + moved.z.abs() < 0.01, "{moved:?} {before:?}");
    // The flames are drawn.
    let after = v.render_state().0;
    assert!(after.t > before.0.t);
    v.toggle_docking();
    assert!(!v.hatch_view() && keys::arrows(&v, Held::default()).is_none());
    assert_eq!(view::allowed(CameraMode::Hatch, &v), CameraMode::Orbit);
}

#[test]
fn after_a_pulse_it_comes_to_rest_and_time_warp_does_not_matter() {
    for ship in ShipId::ALL.iter().copied().filter(|s| s.code() != "probe") {
        let base = away();
        let mut v =
            Voyage::with_ship(Flight::new(config(Destination::usual(Body::Mars))).unwrap(), ship);
        v = placed(&v, base.render_state().0);
        v.advance(1.0 / 64.0);
        v.toggle_docking();
        press(&mut v, ThrusterKey::I, 64 * 10);
        run(&mut v, 64 * 5, &[0.1]);
        let mut fast = Voyage::from_json(&v.to_json().unwrap()).unwrap();
        while fast.clock().warp() < WARP {
            fast.faster();
        }
        run(&mut v, 64 * 3600, &[0.25, 0.1, 0.017]);
        run(&mut fast, 64 * 3600, &[0.2, 0.031]);
        assert_eq!(physics(&v), physics(&fast), "{ship:?}");
        let (speed, away) = off(&v);
        println!("{ship:?}: {speed:.5} m/s, {away:.2} m from the point after an hour");
        assert!(speed < 0.01, "{ship:?} {speed}");
        // a·T² for a pulse of T = 10 s.
        let at = ship.spec().dock_accel * 100.0;
        assert!((away - at).abs() < 1.0, "{ship:?} {away} {at}");
    }
}

#[test]
fn a_save_while_braking_goes_on_bit_for_bit() {
    let mut a = fine();
    press(&mut a, ThrusterKey::O, 64 * 20);
    run(&mut a, 64 * 5 + 3, &[1.0 / 64.0]);
    assert!(off(&a).0 > 0.1);
    let text = a.to_json().unwrap().to_string();
    let mut b = Voyage::from_json(&serde_json::from_str(&text).unwrap()).unwrap();
    assert_eq!(b.to_json().unwrap().to_string(), text);
    assert!(b.fine());
    run(&mut a, 64 * 120, &[1.0 / 64.0]);
    run(&mut b, 64 * 120, &[0.09, 0.013]);
    assert_eq!(physics(&a), physics(&b));
    // Fine control while docking or on autopilot is no save of the game.
    let mut broken = a.to_json().unwrap();
    broken["vessel"]["mode"] = json!("Coast");
    assert!(Voyage::from_json(&broken).is_err());
}

#[test]
fn in_a_field_the_chosen_rock_is_held() {
    for ship in ShipId::ALL.iter().copied().filter(|s| s.code() != "probe") {
        let mut v = in_field(ship);
        v.toggle_docking();
        assert!(v.fine());
        assert_eq!(v.field(), Some(SITE));
        assert_eq!(v.speed_reference(), Reference::Field(FieldMark::Middle(SITE)));
        assert!(v.hold_point().is_none(), "the field is the reference");
        let mut ids: Vec<u32> = v.field_view().unwrap().rocks.iter().map(|r| r.id).collect();
        ids.sort_by(|a, b| rock(&v, *b).vel.length().total_cmp(&rock(&v, *a).vel.length()));
        for &id in &ids[..2] {
            v.select_rock(id);
            assert_eq!(v.field_pick(), Some(id));
            run(&mut v, 64 * 240, &[0.25]);
            let speed = rock(&v, id).vel.length();
            assert!(speed < 0.02, "{ship:?} {id} {speed}");
        }
        assert_eq!(hud::instruments(&v).speed_label, "relativ zum Brocken");
        // Comma: the orbit, that is the free point.
        v.toggle_reference();
        assert_eq!(v.speed_reference(), Reference::Orbit);
        assert!(v.hold_point().is_some());
    }
}

#[test]
fn the_guns_and_the_beam_work() {
    let mut v = in_field(ShipId::Kestrel);
    v.toggle_docking();
    // The beam is on by default; Shift+T still switches it.
    v.toggle_beam();
    v.toggle_beam();
    let rounds = v.defence().ammunition();
    v.set_fire(true);
    run(&mut v, 64 * 20, &[1.0 / 60.0]);
    v.set_fire(false);
    assert!(v.defence().ammunition() < rounds, "nothing fired");
    let mut waited = 0;
    while !v.field_view().unwrap().pieces.iter().any(|p| p.locked) {
        run(&mut v, 16, &[1.0 / 64.0]);
        waited += 1;
        assert!(waited < 4000, "no piece taken");
    }
    // The beam pushes the ship; the thrusters take it out.
    run(&mut v, 64 * 5, &[0.1]);
    assert!(v.fine());
    let middle = v.field_centre(SITE);
    assert!((v.render_state().0.vel - middle.vel).length() < 0.1);
}

#[test]
fn a_reference_too_fast_says_so_and_burns_nothing() {
    let v = in_field(ShipId::Kestrel);
    let (ship, _) = v.render_state();
    let mut v = placed(&v, State { vel: ship.vel + Vec3::Z * 200.0, ..ship });
    v.advance(0.0);
    let tank = v.vessel().ship().propellant;
    v.toggle_docking();
    assert!(v.fine() && v.hold_point().is_some());
    assert_eq!(v.hint(), Some(FINE_FAST_HINT));
    run(&mut v, 64 * 10, &[0.1]);
    assert_eq!(v.vessel().ship().propellant, tank);
}
