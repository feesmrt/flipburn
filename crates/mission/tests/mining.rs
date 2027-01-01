//! Mining: finding a field, shooting, the beam, the hold, saves, flights to the fields and a
//! scripted miner who fills the hold.

use mission::{
    Controls, Destination, Flight, FlightConfig, Voyage,
    mining::{FieldSite, ORBIT, panel::lines},
    trade::market::Good,
};
use serde_json::{Value, json};
use sim::{ShipId, State, Vec3, time::from_date};
use std::{collections::BTreeSet, thread, time::Duration};

/// The voyage with a value of its save changed.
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

fn voyage_to(destination: Destination) -> Voyage {
    let date = from_date(2036, 3, 1);
    let config = FlightConfig { date, g: 0.3, destination };
    Voyage::new(Flight::new(config).unwrap())
}

/// A free flight in the middle of the field, at rest.
fn in_field(site: FieldSite) -> Voyage {
    let v = voyage_to(Destination::Field(site));
    let middle = v.field_centre(site);
    let mut v = placed(&v, middle);
    v.advance(1.0 / 64.0);
    assert_eq!(v.field(), Some(site));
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

fn saved(v: &Voyage) -> String {
    v.to_json().unwrap().to_string()
}

/// The save without what is the player's choice (warp) or only drawn (the predicted path, made
/// anew at times that depend on the frames).
fn physics(v: &Voyage) -> String {
    let mut json = v.to_json().unwrap();
    json["clock"]["level"] = json!(0);
    json["clock"]["remainder"] = json!(0);
    json["prediction"] = Value::Null;
    json.to_string()
}

#[test]
fn a_field_appears_in_its_middle_with_forty_rocks_and_no_hint_of_them_elsewhere() {
    let v = in_field(FieldSite::Vesta);
    let view = v.field_view().unwrap();
    assert_eq!(view.rocks.len(), 40);
    assert!(view.pieces.is_empty() && view.powered);
    assert!(view.rocks.iter().all(|r| r.kind.is_some()), "the free flight scans");
    // Far from every field there is none, and the save says nothing of mining.
    let mut away = voyage_to(Destination::Field(FieldSite::Vesta));
    away.advance(0.1);
    assert!(away.field().is_none() && away.field_view().is_none());
    assert!(away.to_json().unwrap().get("mining").is_none());
    let body = FieldSite::Vesta.body();
    let (ship, _) = v.render_state();
    let from = (ship.pos - body.position(ship.t)).length();
    assert!((from - ORBIT).abs() < 5e3, "{from}");
}

/// Shooting at a near rock and hauling pieces in does not depend on frames or time warp.
#[test]
fn shooting_and_hauling_do_not_depend_on_frames_or_warp() {
    let start = in_field(FieldSite::Vesta);
    let shoot = |frames: &[f64], warp: u32| {
        let mut v = Voyage::from_json(&start.to_json().unwrap()).unwrap();
        while v.clock().warp() < warp {
            v.faster();
        }
        v.set_fire(true);
        run(&mut v, 64 * 30, frames);
        v.set_fire(false);
        run(&mut v, 64 * 40, frames);
        v
    };
    let a = shoot(&[1.0 / 64.0], 1);
    let b = shoot(&[0.1, 0.017, 0.25, 0.005], 10);
    assert!(a.defence().ammunition() < 6000, "nothing fired");
    assert!(a.broken_rocks(FieldSite::Vesta) > 0, "nothing broken");
    assert_eq!(physics(&a), physics(&b));
}

#[test]
fn a_save_in_the_middle_goes_on_bit_for_bit() {
    let mut a = in_field(FieldSite::Ceres);
    a.set_fire(true);
    run(&mut a, 64 * 20, &[1.0 / 60.0]);
    a.set_fire(false);
    // Until the beam holds a piece.
    let mut waited = 0;
    while !a.field_view().unwrap().pieces.iter().any(|p| p.locked) {
        run(&mut a, 16, &[1.0 / 64.0]);
        waited += 1;
        assert!(waited < 4000, "no piece taken: {:?}", a.field_view().unwrap().pieces.len());
    }
    let text = saved(&a);
    let mut b = Voyage::from_json(&serde_json::from_str(&text).unwrap()).unwrap();
    assert_eq!(saved(&b), text);
    assert_eq!(b.field(), Some(FieldSite::Ceres));
    run(&mut a, 64 * 40, &[1.0 / 64.0]);
    run(&mut b, 64 * 40, &[0.09]);
    assert_eq!(physics(&a), physics(&b));
    assert!(a.loose().iter().sum::<f64>() > 0.0 || a.loaded().is_some());
}

/// The ship takes the momentum that the beam gives the pieces, the other way round.
#[test]
fn the_ship_is_pushed_back_by_the_beam() {
    let mut v = in_field(FieldSite::Vesta);
    v.set_fire(true);
    run(&mut v, 64 * 20, &[1.0 / 64.0]);
    v.set_fire(false);
    v.toggle_beam();
    run(&mut v, 64 * 20, &[1.0 / 64.0]);
    let mut off = Voyage::from_json(&v.to_json().unwrap()).unwrap();
    let mut on = Voyage::from_json(&v.to_json().unwrap()).unwrap();
    on.toggle_beam();
    run(&mut on, 64 * 6, &[1.0 / 64.0]);
    run(&mut off, 64 * 6, &[1.0 / 64.0]);
    assert!(on.loaded().is_none(), "nothing loaded yet");
    // Velocities of pieces, from their places a tick later.
    let (pieces_a, pieces_b) = (on.field_view().unwrap(), off.field_view().unwrap());
    let ship_a = on.render_state().0;
    let ship_b = off.render_state().0;
    run(&mut on, 1, &[1.0 / 64.0]);
    run(&mut off, 1, &[1.0 / 64.0]);
    let (after_a, after_b) = (on.field_view().unwrap(), off.field_view().unwrap());
    let mut gained = Vec3::ZERO;
    for (k, view, after, ship, next) in [
        (1.0, &pieces_a, &after_a, ship_a, on.render_state().0),
        (-1.0, &pieces_b, &after_b, ship_b, off.render_state().0),
    ] {
        let moved = next.pos - ship.pos;
        for (p, q) in view.pieces.iter().zip(&after.pieces) {
            // Place relative to the ship plus the ship's motion, over one tick.
            let velocity = (q.pos - p.pos + moved) * 64.0;
            gained += velocity * (p.mass * k);
        }
    }
    let mass = on.vessel().ship().mass();
    let ship = (on.render_state().0.vel - off.render_state().0.vel) * mass;
    assert!(ship.length() > 500.0, "{ship:?}");
    // One more tick of beam lies between the two measurements: at most 5 kN/64.
    assert!((ship + gained).length() < 0.03 * ship.length() + 5000.0 / 32.0, "{ship:?} {gained:?}");
}

/// Loading a piece that still moves keeps the common momentum of ship and piece.
#[test]
fn a_loaded_piece_gives_the_ship_its_momentum() {
    let mut v = in_field(FieldSite::Vesta);
    v.set_fire(true);
    run(&mut v, 64 * 20, &[1.0 / 64.0]);
    v.set_fire(false);
    let pins = |v: &Voyage| v.field_view().unwrap().pieces;
    let (mut old, mut last) = (pins(&v), pins(&v));
    for _ in 0..64 * 180 {
        let (ship, mass) = (v.render_state().0, v.vessel().ship().mass());
        run(&mut v, 1, &[1.0 / 64.0]);
        if let Some(loaded) = v.loaded() {
            let gone = last.iter().find(|p| p.locked).unwrap();
            let was = old.iter().find(|p| p.id == gone.id).unwrap();
            let brought = (gone.pos - was.pos) * (64.0 * loaded.mass);
            let got = (v.render_state().0.vel - ship.vel) * (mass + loaded.mass);
            assert!(brought.length() > 450.0, "{brought:?}");
            // The last tick of the beam and gravity are in between.
            assert!((got - brought).length() < 150.0, "{got:?} {brought:?}");
            return;
        }
        (old, last) = (last, pins(&v));
    }
    panic!("nothing loaded");
}

/// A stateless miner with what a player has: fire, thrusters and the built-in beam.
fn mine(v: &mut Voyage, minutes: f64) -> f64 {
    mine_watched(v, minutes, 2000.0, |_| {})
}

/// The same until less than `room` kg are free, with a look at the voyage after every step.
fn mine_watched(v: &mut Voyage, minutes: f64, room: f64, mut look: impl FnMut(&Voyage)) -> f64 {
    let whole = f64::from(v.hold_tonnes()) * 1e3;
    let mut seconds = 0.0;
    let dt = 0.25;
    v.toggle_manual();
    v.toggle_hold();
    // Until the next piece of any size may not fit any more.
    while seconds < minutes * 60.0 && v.hold_room() > room {
        if (seconds % 300.0) == 0.0 {
            println!("  {:.0} min: {:.1} t on board", seconds / 60.0, 60.0 - v.hold_room() / 1e3);
        }
        let Some(view) = v.field_view() else { break };
        // With little room the beam leaves the ice, so the pilot looks for ore.
        let tight = v.hold_room() < 10_000.0_f64.min(whole / 6.0);
        let worth = |p: &&mission::mining::PiecePin| !tight || p.kind != mission::mining::Kind::Ice;
        let near = view.pieces.iter().filter(worth).filter(|p| p.distance < 380.0).count();
        let rock = view
            .rocks
            .iter()
            .filter(|r| !tight || r.kind != Some(mission::mining::Kind::Ice))
            .min_by(|a, b| (a.pos.length() - a.radius).total_cmp(&(b.pos.length() - b.radius)));
        let lone =
            view.pieces.iter().filter(worth).min_by(|a, b| a.distance.total_cmp(&b.distance));
        let mut fire = false;
        let mut goal = None;
        if near == 0 {
            if let Some(p) = lone {
                goal = Some((p.pos, 150.0));
            } else if let Some(r) = rock {
                if r.pos.length() - r.radius > 320.0 {
                    goal = Some((r.pos, r.radius + 250.0));
                } else {
                    fire = true;
                }
            }
        }
        v.set_fire(fire);
        let (ship, attitude) = v.render_state();
        let middle = v.field_centre(v.field().unwrap());
        let speed = ship.vel - middle.vel;
        let wanted = goal.map_or(Vec3::ZERO, |(pos, stop): (Vec3, f64)| {
            let left = (pos.length() - stop).max(0.0);
            pos.normalize() * (0.5 * left).sqrt().min(12.0)
        });
        let push = (wanted - speed) * 2.0;
        let push = if push.length() > 1.0 { push.normalize() } else { push };
        let translate = attitude.inverse().rotate(push);
        v.control(Controls { translate, ..Controls::default() }, dt);
        v.advance(dt);
        seconds += dt;
        look(v);
        assert!(v.crash().is_none(), "{:?}", v.crash());
    }
    seconds
}

/// About what a sensible trading flight brings, in about half an hour, without money first.
#[test]
fn a_scripted_miner_fills_the_hold() {
    for site in [FieldSite::Vesta, FieldSite::Ceres] {
        let mut v = in_field(site);
        let seconds = mine(&mut v, 60.0);
        let goods = [Good::Ice, Good::Ore, Good::Platinum];
        let loose = v.loose();
        let tonnes: Vec<f64> =
            goods.iter().zip(loose).map(|(&g, l)| f64::from(v.cargo_of(g)) + l / 1e3).collect();
        let value: f64 = goods.iter().zip(&tonnes).map(|(g, t)| g.usual() * t * 1.4).sum();
        println!(
            "{site:?}: {:.1} min, ice {:.1} t, iron {:.1} t, platinum {:.2} t, about {value:.0} Cr, \
             rounds {}, hull {}, broken {}",
            seconds / 60.0,
            tonnes[0],
            tonnes[1],
            tonnes[2],
            6000 - v.defence().ammunition(),
            v.defence().hull(),
            v.broken_rocks(site)
        );
        let total: f64 = tonnes.iter().sum();
        assert!(total > 57.0, "{total} t");
        assert!((10.0 * 60.0..40.0 * 60.0).contains(&seconds), "{seconds}");
        assert!(v.defence().hull() > 60, "{}", v.defence().hull());
    }
}

#[test]
fn a_mined_field_remembers_and_fills_again() {
    let mut v = in_field(FieldSite::Vesta);
    v.set_fire(true);
    run(&mut v, 64 * 30, &[1.0 / 64.0]);
    v.set_fire(false);
    let broken = v.broken_rocks(FieldSite::Vesta);
    assert!(broken > 0);
    // Away and back: the rocks broken are still gone.
    let far = {
        let mut s = v.field_centre(FieldSite::Vesta);
        s.pos += Vec3::new(5e4, 0.0, 0.0);
        s
    };
    let mut away = placed(&v, far);
    run(&mut away, 16, &[1.0 / 64.0]);
    assert!(away.field().is_none(), "left");
    let mut back = placed(&away, away.field_centre(FieldSite::Vesta));
    run(&mut back, 16, &[1.0 / 64.0]);
    assert_eq!(back.field_view().unwrap().rocks.len(), 40 - broken as usize);
    assert!(back.field_view().unwrap().pieces.is_empty());
}

fn wait(v: &mut Voyage) {
    for _ in 0..24_000 {
        if !v.is_replanning() && !v.is_planning() && v.pending_leg().is_none() {
            return;
        }
        thread::sleep(Duration::from_millis(5));
        v.advance(0.0);
    }
    panic!("planning does not end");
}

/// From the port at Ceres and Vesta the field is a short hop; the autopilot holds the ship in the
/// middle of it.
#[test]
fn a_leg_to_a_field_arrives_in_its_middle() {
    use mission::station::{BESIDE, Site};
    for (port, site) in [(Site::CeresPort, FieldSite::Ceres), (Site::VestaPost, FieldSite::Vesta)] {
        let v = voyage_to(Destination::Station(port));
        let t = v.clock().time();
        let start = v.station(port).alongside(t, -BESIDE).state(t);
        let mut v = placed(&v, start);
        v.pending.g = 0.1;
        v.fly_there(Destination::Field(site));
        wait(&mut v);
        assert_eq!(v.flight().config.destination, Destination::Field(site), "{:?}", v.refusal());
        let end = v.flight().plan.phases()[2].0;
        println!("{port:?} to {site:?}: {:.1} h", (end - t) / 3600.0);
        for warp in [1000, 100, 10] {
            while v.clock().warp() < warp {
                v.faster();
            }
            while end - v.clock().time() > f64::from(warp) {
                v.advance(0.25);
            }
        }
        while v.clock().time() < end + 120.0 {
            v.advance(0.25);
            assert!(v.crash().is_none());
        }
        assert_eq!(v.field(), Some(site));
        let (away, speed) = {
            let (ship, _) = v.render_state();
            let middle = v.field_centre(site);
            ((ship.pos - middle.pos).length(), (ship.vel - middle.vel).length())
        };
        assert!(away < 300.0 && speed < 1.0, "{away} m, {speed} m/s");
        assert!(v.clock().warp() <= 10);
        // The keeping of the field survives a save.
        let mut again = Voyage::from_json(&v.to_json().unwrap()).unwrap();
        run(&mut v, 64 * 60, &[0.1]);
        run(&mut again, 64 * 60, &[0.1]);
        assert_eq!(physics(&v), physics(&again));
    }
}

/// All four fields can be reached from the port at Ceres on several dates at 0.1 g (with less if
/// the propellant asks for it), and the flight ends in the field.
#[test]
fn every_field_is_reachable_on_several_dates() {
    use mission::{
        leg::Refusal,
        station::{BESIDE, Site},
    };
    for (date, site) in [(2035, 3), (2037, 8), (2040, 1)]
        .into_iter()
        .flat_map(|d| FieldSite::ALL.into_iter().map(move |s| (d, s)))
    {
        let base = Voyage::new(
            Flight::new(FlightConfig {
                date: from_date(date.0, date.1, 1),
                g: 0.3,
                destination: Destination::Station(Site::CeresPort),
            })
            .unwrap(),
        );
        let t = base.clock().time();
        let start = base.station(Site::CeresPort).alongside(t, -BESIDE).state(t);
        let mut v = placed(&base, start);
        v.pending.g = 0.1;
        v.fly_there(Destination::Field(site));
        wait(&mut v);
        if let Some(Refusal::Fuel(Some(lower))) = v.refusal() {
            v.pending.g = lower;
            v.fly_there(Destination::Field(site));
            wait(&mut v);
        }
        assert_eq!(v.refusal(), None, "{date:?} {site:?}");
        assert_eq!(v.flight().config.destination, Destination::Field(site), "{date:?} {site:?}");
        let end = v.flight().plan.phases()[2].0;
        println!("{date:?} {site:?}: {:.1} d at {:.3} g", (end - t) / 86400.0, v.pending.g);
        while end - v.clock().time() > 600.0 {
            let before = v.clock().time();
            while v.clock().warp() < 100_000
                && f64::from(v.clock().warp()) * 20.0 < end - v.clock().time()
            {
                let warp = v.clock().warp();
                v.faster();
                if v.clock().warp() == warp {
                    break;
                }
            }
            while v.clock().warp() > 1 && f64::from(v.clock().warp()) * 0.5 > end - v.clock().time()
            {
                v.slower();
            }
            v.advance(0.25);
            assert!(v.clock().time() > before && v.crash().is_none(), "{date:?} {site:?}");
        }
        while v.clock().time() < end + 120.0 {
            v.advance(0.25);
        }
        assert_eq!(v.field(), Some(site), "{date:?} {site:?}");
    }
}

/// Its hold of 5 t once counted as nearly full even when empty, so the beam left all the ice.
#[test]
fn the_swift_hauls_in_ice_and_the_panel_says_what_the_beam_lacks() {
    let config = FlightConfig {
        date: from_date(2036, 3, 1),
        g: 0.05,
        destination: Destination::Field(FieldSite::Ceres),
    };
    let v = Voyage::new_journey(ShipId::Swift, config).unwrap();
    let middle = v.field_centre(FieldSite::Ceres);
    let mut v = placed(&v, middle);
    v.advance(1.0 / 64.0);
    let says = |v: &Voyage, words: &str| lines(v).iter().any(|l| l.0.contains(words));
    assert!(says(&v, "erst Brocken zerschießen"), "{:?}", lines(&v));
    v.toggle_beam();
    assert!(!v.beam_on() && says(&v, "Strahl aus"));
    v.toggle_beam();
    assert!(v.beam_on());
    let mut reasons = BTreeSet::new();
    mine_watched(&mut v, 30.0, 1000.0, |v| {
        for words in ["reicht 400 m", "Zug"] {
            if says(v, words) {
                reasons.insert(words);
            }
        }
    });
    let ice = f64::from(v.cargo_of(Good::Ice)) + v.loose()[0] / 1e3;
    println!("ice {ice:.1} t, room {:.1} t", v.hold_room() / 1e3);
    assert!(ice > 1.0, "{ice}");
    assert!(reasons.contains("Zug"), "{reasons:?}");
}
