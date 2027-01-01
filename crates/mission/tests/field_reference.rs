//! Coming alongside in a field: speed, marks and aids refer to its middle or to the chosen rock
//! or piece.

use mission::{
    Destination, Flight, FlightConfig, Voyage, hud,
    mining::{FieldMark, FieldRock, FieldSite, LOST_AID_HINT, LOST_HINT, REST_ROCK_HINT},
    voyage::Reference,
};
use serde_json::{Value, json};
use sim::{Aim, Choice, ShipId, State, Vec3, attitude::NOSE, time::from_date};

const SITE: FieldSite = FieldSite::Vesta;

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

/// A free flight of `ship` at rest in the middle of the field.
fn in_field(ship: ShipId) -> Voyage {
    let date = from_date(2036, 3, 1);
    let config = FlightConfig { date, g: 0.3, destination: Destination::Field(SITE) };
    let v = Voyage::with_ship(Flight::new(config).unwrap(), ship);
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

/// The save without what is the player's choice (warp) or only drawn.
fn physics(v: &Voyage) -> String {
    let mut json = v.to_json().unwrap();
    json["clock"]["level"] = json!(0);
    json["clock"]["remainder"] = json!(0);
    json["prediction"] = Value::Null;
    json.to_string()
}

fn rock(v: &Voyage, id: u32) -> FieldRock {
    *v.field_view().unwrap().rocks.iter().find(|r| r.id == id).unwrap()
}

/// Chooses the fastest rock within 1,500 m, so that the directions are clear.
fn pick_moving(v: &mut Voyage) -> u32 {
    let view = v.field_view().unwrap();
    let id = view
        .rocks
        .iter()
        .filter(|r| r.pos.length() < 1500.0 && r.pos.length() - r.radius > 150.0)
        .max_by(|a, b| a.vel.length().total_cmp(&b.vel.length()))
        .unwrap()
        .id;
    v.select_rock(id);
    assert_eq!(v.field_pick(), Some(id));
    id
}

/// Gives the ship the velocity `rel` (m/s) relative to the chosen rock.
fn closing(v: &Voyage, id: u32, rel: Vec3) -> Voyage {
    let (ship, _) = v.render_state();
    let vel = ship.vel + rock(v, id).vel + rel;
    let mut out = placed(v, State { vel, ..ship });
    out.advance(0.0);
    out
}

fn relative(v: &Voyage, id: u32) -> (Vec3, f64) {
    let r = rock(v, id);
    (r.pos, r.vel.length())
}

#[test]
fn without_a_choice_the_field_is_the_reference() {
    let mut v = in_field(ShipId::Kestrel);
    assert_eq!(v.speed_reference(), Reference::Field(FieldMark::Middle(SITE)));
    assert_eq!(v.mark_reference(), Some("Feld"));
    assert!(v.switchable());
    let i = hud::instruments(&v);
    assert_eq!(i.speed_label, "relativ zum Feld bei Vesta");
    assert_eq!(i.target.name, "Feld bei Vesta");
    let english = lang::with(lang::Lang::English, || hud::instruments(&v));
    assert_eq!(english.speed_label, "relative to the field at Vesta");
    // Not kilometres per second around the asteroid.
    assert!(!i.speed.contains("km/s"), "{}", i.speed);
    // Comma: the orbit, and back.
    v.toggle_reference();
    assert_eq!(v.speed_reference(), Reference::Orbit);
    assert_eq!(v.mark_reference(), Some("Vesta"));
    v.toggle_reference();
    assert_eq!(v.speed_reference(), Reference::Field(FieldMark::Middle(SITE)));
    assert_eq!(v.vessel().anchor().choice, Choice::Station);
}

#[test]
fn the_directions_follow_the_chosen_rock() {
    let mut v = in_field(ShipId::Kestrel);
    v.select_next_rock(false);
    let first = v.field_pick().unwrap();
    assert_eq!(v.defence().selected(), Some(first));
    let id = pick_moving(&mut v);
    let mut v = closing(&v, id, Vec3::new(2.0, -1.0, 0.5));
    v.toggle_manual();
    for aim in [Aim::Prograde, Aim::Retrograde, Aim::Target] {
        v.aim(aim);
        let (ship, _) = v.render_state();
        let r = rock(&v, id);
        // Directly: the rock's place and velocity relative to the ship.
        let own = -r.vel;
        let want = match aim {
            Aim::Prograde => own.normalize(),
            Aim::Retrograde => -own.normalize(),
            _ => r.pos.normalize(),
        };
        let got = v.assist_direction().unwrap();
        assert!((got - want).length() < 1e-6, "{aim:?} {got:?} {want:?} {}", ship.t);
        let mark = v.marks().into_iter().find(|m| m.aim == aim).unwrap();
        assert!((mark.direction - want).length() < 1e-6, "{aim:?}");
    }
    let i = hud::instruments(&v);
    assert_eq!(i.speed_label, "relativ zum Brocken");
    assert!(i.target.name.starts_with("Brocken ("), "{}", i.target.name);
    // The nose follows the aid.
    run(&mut v, 64 * 40, &[0.1]);
    let (_, attitude) = v.render_state();
    let to = rock(&v, id).pos.normalize();
    assert!(attitude.rotate(NOSE).dot(to) > 0.9999);
}

/// Aid 6 with a little thrust stops beside a moving rock, in the time and distance that follow
/// from the two accelerations, and holds there.
#[test]
fn retrograde_comes_to_rest_beside_a_rock_and_holds() {
    for ship in ShipId::ALL.iter().copied().filter(|s| s.code() != "probe") {
        let mut v = in_field(ship);
        let id = pick_moving(&mut v);
        // Across the line of sight, so that 5 m/s lead past the rock, not into it.
        let line = rock(&v, id).pos.normalize();
        let across = line.cross(Vec3::Z).normalize();
        let mut v = closing(&v, id, across * 5.0);
        v.toggle_manual();
        v.aim(Aim::Retrograde);
        // Turn first, without thrust: above 3 m/s the thrusters stay off.
        run(&mut v, 64 * 60, &[0.1]);
        let speed = relative(&v, id).1;
        assert!((speed - 5.0).abs() < 0.3, "{ship:?} {speed}");
        let accel = 0.5;
        v.set_throttle(accel / v.vessel().max_accel());
        let (mut last, mut travelled, mut ticks) = (rock(&v, id).pos, 0.0, 0);
        while v.vessel().at_rest().is_none() {
            run(&mut v, 8, &[1.0 / 64.0]);
            let pos = rock(&v, id).pos;
            travelled += (pos - last).length();
            last = pos;
            ticks += 8;
            assert!(ticks < 64 * 60, "{ship:?} never at rest: {}", relative(&v, id).1);
        }
        let seconds = ticks as f64 / 64.0;
        // Main engine down to 3 m/s, the thrusters (rcs_manual) the rest.
        let rcs = sim::ship::Ship::new(ship).id.spec().rcs_manual;
        let time = (speed - 3.0) / accel + 3.0 / rcs;
        let way = (speed * speed - 9.0) / (2.0 * accel) + 9.0 / (2.0 * rcs);
        println!("{ship:?}: {seconds:.1} s (analytic {time:.1}), {travelled:.1} m ({way:.1})");
        assert!((seconds - time).abs() < 1.0, "{ship:?} {seconds} {time}");
        assert!((travelled - way).abs() < 2.0, "{ship:?} {travelled} {way}");
        assert_eq!(v.throttle(), 0.0, "the lever went back");
        assert_eq!(v.hint(), Some(REST_ROCK_HINT));

        // Ten minutes at 1x and at 10x.
        let from = rock(&v, id).pos;
        let mut slow = Voyage::from_json(&v.to_json().unwrap()).unwrap();
        let mut fast = Voyage::from_json(&v.to_json().unwrap()).unwrap();
        while fast.clock().warp() < 10 {
            fast.faster();
        }
        let (mut worst, mut drift) = (0.0_f64, 0.0_f64);
        for _ in 0..600 {
            run(&mut slow, 64, &[1.0 / 60.0, 0.007, 0.1]);
            worst = worst.max(relative(&slow, id).1);
            drift = drift.max((rock(&slow, id).pos - from).length());
        }
        run(&mut fast, 64 * 600, &[0.1, 0.017, 0.25]);
        println!("{ship:?}: held within {worst:.4} m/s and {drift:.2} m");
        assert!(worst < 0.1 && drift < 3.0, "{ship:?} {worst} m/s {drift} m");
        assert_eq!(physics(&slow), physics(&fast), "{ship:?}");
    }
}

#[test]
fn a_save_while_braking_goes_on_bit_for_bit() {
    let mut a = in_field(ShipId::Kestrel);
    let id = pick_moving(&mut a);
    let mut a = closing(&a, id, Vec3::new(3.0, 2.0, 1.0));
    a.toggle_manual();
    a.aim(Aim::Retrograde);
    run(&mut a, 64 * 40, &[0.1]);
    a.set_throttle(0.3 / a.vessel().max_accel());
    run(&mut a, 64 * 2 + 3, &[1.0 / 64.0]);
    assert!(a.vessel().at_rest().is_none());
    let text = a.to_json().unwrap().to_string();
    let mut b = Voyage::from_json(&serde_json::from_str(&text).unwrap()).unwrap();
    assert_eq!(b.to_json().unwrap().to_string(), text);
    assert_eq!(b.field_pick(), Some(id));
    assert_eq!(b.assist_direction(), a.assist_direction());
    run(&mut a, 64 * 60, &[1.0 / 64.0]);
    run(&mut b, 64 * 60, &[0.09, 0.013]);
    assert_eq!(physics(&a), physics(&b));
    assert!(a.vessel().at_rest().is_some());
}

#[test]
fn a_broken_rock_leaves_the_field_as_reference() {
    for aid in [Aim::Target, Aim::Retrograde] {
        let mut v = in_field(ShipId::Kestrel);
        v.select_next_rock(false);
        let id = v.field_pick().unwrap();
        v.toggle_manual();
        v.toggle_hold();
        v.aim(aid);
        v.set_fire(true);
        let mut waited = 0;
        while v.field_pick() == Some(id) {
            let before = v.vessel().state().vel;
            run(&mut v, 1, &[1.0 / 64.0]);
            // No jump of the ship.
            assert!((v.vessel().state().vel - before).length() < 0.1);
            waited += 1;
            assert!(waited < 64 * 300, "never broken");
        }
        assert_eq!(v.speed_reference(), Reference::Field(FieldMark::Middle(SITE)));
        let on = v.assist().map(|a| a.aim);
        let (hint, kept) = match aid {
            Aim::Retrograde => (LOST_HINT, Some(Aim::Retrograde)),
            _ => (LOST_AID_HINT, None),
        };
        assert_eq!((on, v.hint()), (kept, Some(hint)), "{aid:?}");
    }
}

#[test]
fn choosing_a_piece_leaves_the_guns_alone() {
    let mut v = in_field(ShipId::Kestrel);
    v.toggle_beam();
    v.select_next_rock(false);
    let gun = v.defence().selected().unwrap();
    v.set_fire(true);
    let mut waited = 0;
    while v.field_view().unwrap().pieces.is_empty() {
        run(&mut v, 64, &[1.0 / 64.0]);
        waited += 1;
        assert!(waited < 300, "no pieces");
    }
    v.set_fire(false);
    let piece = v.field_view().unwrap().pieces[0].id;
    let selected = v.defence().selected();
    let mut plain = Voyage::from_json(&v.to_json().unwrap()).unwrap();
    v.select_rock(piece);
    assert_eq!(v.field_pick(), Some(piece));
    assert_eq!(v.defence().selected(), selected, "{gun}");
    assert!(matches!(v.speed_reference(), Reference::Field(FieldMark::Piece(Some(_)))));
    for w in [&mut v, &mut plain] {
        w.set_fire(true);
        run(w, 64 * 20, &[1.0 / 64.0]);
        w.set_fire(false);
        run(w, 64 * 5, &[1.0 / 64.0]);
    }
    let without_pick = |w: &Voyage| {
        let mut json: Value = serde_json::from_str(&physics(w)).unwrap();
        json["mining"]["field"].as_object_mut().unwrap().remove("pick");
        json.to_string()
    };
    assert_eq!(without_pick(&v), without_pick(&plain));
}

#[test]
fn a_piece_is_the_reference_until_the_beam_takes_it_and_until_it_is_loaded() {
    let mut v = in_field(ShipId::Kestrel);
    v.toggle_beam();
    v.set_fire(true);
    run(&mut v, 64 * 40, &[1.0 / 64.0]);
    v.set_fire(false);
    let hatch_near = v
        .field_view()
        .unwrap()
        .pieces
        .iter()
        .min_by(|a, b| a.distance.total_cmp(&b.distance))
        .map(|p| p.id)
        .unwrap();
    v.select_rock(hatch_near);
    v.toggle_beam();
    let (mut drawn, mut waited) = (false, 0);
    while v.field_pick() == Some(hatch_near) && waited < 64 * 600 {
        run(&mut v, 8, &[1.0 / 64.0]);
        waited += 8;
        let pieces = v.field_view().unwrap().pieces;
        if pieces.iter().any(|p| p.id == hatch_near && p.locked) {
            drawn = true;
            assert_eq!(v.speed_reference(), Reference::Field(FieldMark::Middle(SITE)));
            assert!(matches!(v.field_target().unwrap().mark, FieldMark::Piece(_)));
        }
    }
    assert!(drawn, "the beam never took it");
    assert_eq!(v.field_pick(), None, "loaded");
    assert_eq!(v.speed_reference(), Reference::Field(FieldMark::Middle(SITE)));
}

#[test]
fn leaving_the_field_ends_the_reference() {
    let mut v = in_field(ShipId::Kestrel);
    let id = pick_moving(&mut v);
    v.toggle_manual();
    v.aim(Aim::Target);
    let far = {
        let mut s = v.render_state().0;
        s.pos += Vec3::new(2e4, 0.0, 0.0);
        s
    };
    let mut away = changed(&v, |json| {
        json["vessel"]["pos"] = json!([far.pos.x, far.pos.y, far.pos.z]);
    });
    run(&mut away, 16, &[1.0 / 64.0]);
    assert!(away.field().is_none());
    assert_eq!(away.speed_reference(), Reference::Orbit);
    assert!(away.assist().is_none() && away.field_pick().is_none());
    assert!(away.vessel().local().is_none());

    // No swarm comes into a field, so its rocks can never be a swarm's.
    assert!(!v.practice_alarm());
    assert_eq!(v.field_pick(), Some(id));
}

/// Below 3 m/s no thrust is needed: the thrusters stop the ship with the nose kept still.
#[test]
fn slow_speeds_need_no_main_engine() {
    let mut v = in_field(ShipId::Kestrel);
    let id = pick_moving(&mut v);
    let mut v = closing(&v, id, Vec3::new(0.2, 1.5, -0.5));
    v.toggle_manual();
    v.set_throttle(1.0);
    v.set_throttle(0.0);
    v.aim(Aim::Retrograde);
    let nose = v.nose();
    let propellant = v.vessel().ship().propellant;
    run(&mut v, 32, &[1.0 / 64.0]);
    let assist = hud::instruments(&v).assist.unwrap();
    assert_eq!(assist.angle, "RETROGRAD: Düsen bremsen");
    run(&mut v, 64 * 20, &[0.1]);
    assert!(v.vessel().at_rest().is_some() && relative(&v, id).1 < 0.02);
    assert!((v.nose() - nose).length() < 1e-6, "the nose turned");
    assert!(propellant - v.vessel().ship().propellant < 20.0);
    assert_eq!(v.exhaust(), 0.0);
}

#[test]
fn a_second_click_lets_go_of_the_rock() {
    let mut v = in_field(ShipId::Kestrel);
    let id = pick_moving(&mut v);
    assert_eq!((v.field_pick(), v.defence().selected()), (Some(id), Some(id)));
    v.aim(Aim::Target);
    v.select_rock(id);
    assert_eq!((v.field_pick(), v.defence().selected()), (None, None));
    assert!(v.assist().is_none());
    assert!(matches!(v.speed_reference(), Reference::Field(FieldMark::Middle(_))));
    // Tab and a click choose again.
    v.select_rock(id);
    assert_eq!(v.field_pick(), Some(id));
}
