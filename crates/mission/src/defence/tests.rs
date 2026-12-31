//! The defence in a voyage and against single rocks.

use super::{
    mounts::{MOUNTS, MUZZLE},
    *,
};
use crate::fleet::design;
use crate::{Destination, Flight, FlightConfig, Voyage, docking::Service, voyage::CONFIRM_TIME};
use lang::Lang;
use sim::{AU, Body, G0, Obstacle, attitude::NOSE, time::from_date};

fn voyage() -> Voyage {
    let config = FlightConfig {
        date: from_date(2035, 9, 10),
        g: 0.3,
        destination: Destination::usual(Body::Mars),
    };
    Voyage::new(Flight::new(config).unwrap())
}

fn warp(v: &mut Voyage, level: u32) {
    while v.clock.warp() < level {
        v.faster();
    }
    while v.clock.warp() > level {
        v.slower();
    }
}

/// Frames of irregular length exactly up to the tick `tick`.
fn run_to(v: &mut Voyage, tick: u64, frame: f64, seed: &mut u64) {
    v.clock.set_limit(Some(tick as f64 / 64.0));
    while !v.clock.at_limit() && v.crash.is_none() {
        *seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        v.advance(frame * (0.25 + 1.5 * (*seed >> 11) as f64 / (1u64 << 53) as f64));
    }
    v.clock.set_limit(Some(from_date(2050, 1, 1) - v.origin.plan.start.t));
}

/// Days into the flight, where swarms are allowed.
fn underway() -> Voyage {
    let mut v = voyage();
    warp(&mut v, 100_000);
    let mut seed = 1;
    run_to(&mut v, 24 * 3600 * 64, 0.1, &mut seed);
    warp(&mut v, 1);
    v
}

type State = (u64, Vec<u64>, u32, u32, Vec<Rock>, Vec<Round>, Vec<Turret>);

/// Vessel, clock and everything about the defence, as numbers that must match to the bit.
fn state(v: &Voyage) -> State {
    let (s, q) = v.render_state();
    let p = v.vessel.ship().propellant;
    let ship = [s.pos.x, s.pos.y, s.pos.z, s.vel.x, s.vel.y, s.vel.z, q.w, q.x, q.y, q.z, p]
        .map(f64::to_bits)
        .to_vec();
    let d = &v.defence;
    let rocks = d.field.rocks.clone();
    (v.clock.ticks(), ship, d.hull, d.ammunition, rocks, d.field.rounds.clone(), d.turrets.clone())
}

/// Flies with swarms on until the first one is there.
fn until_alarm(v: &mut Voyage, level: u32, frame: f64) -> u64 {
    v.set_swarms(Frequency::Rare);
    warp(v, level);
    for _ in 0..2_000_000 {
        v.advance(frame);
        if v.defence.running() {
            return v.defence.since;
        }
    }
    panic!("no swarm");
}

#[test]
fn a_scheduled_swarm_comes_at_the_same_tick_whatever_the_frames_and_warp() {
    let run = |level, frame: f64, seed: u64| {
        let mut v = voyage();
        let since = until_alarm(&mut v, level, frame);
        assert_eq!(v.clock.warp(), 1, "the alarm sets 1x");
        assert_eq!(v.clock.ticks(), since, "the clock stops at the alarm");
        assert_eq!(v.hint(), Some(ALARM_HINT));
        v.faster();
        assert_eq!(v.clock.warp(), 1, "held while the swarm is around");
        let mut seed = seed;
        run_to(&mut v, since + 20 * 64, frame.min(0.05), &mut seed);
        (since, state(&v))
    };
    let slow = run(1_000, 0.1, 3);
    assert!(slow.0 > 3600 * 64);
    let fast = run(100_000, 0.23, 4);
    assert_eq!(slow.0, fast.0);
    assert_eq!(slow.1, fast.1);
    let fine = run(10_000, 1.0 / 60.0, 5);
    assert_eq!(slow.1, fine.1);
}

#[test]
fn swarms_change_nothing_about_the_flight() {
    let mut bare = voyage();
    let mut armed = voyage();
    let since = until_alarm(&mut armed, 100_000, 0.2);
    let mut seed = 9;
    run_to(&mut armed, since + 150 * 64, 0.05, &mut seed);
    assert!(!armed.defence.running());
    warp(&mut bare, 100_000);
    run_to(&mut bare, since + 150 * 64, 0.2, &mut seed);
    assert_eq!(state(&bare).1, state(&armed).1);
    assert_eq!(bare.trail(), armed.trail());
    assert_eq!(bare.defence.hull, HULL);
}

#[test]
fn a_bare_voyage_has_no_swarms() {
    let mut v = voyage();
    warp(&mut v, 100_000);
    for _ in 0..400 {
        v.advance(0.25);
        assert!(!v.defence.running());
    }
    assert!(v.defence_display().is_none());
    assert!(v.to_json().unwrap().get("defence").is_none());
}

#[test]
fn no_swarm_near_planets_and_stations_or_without_the_autopilot() {
    let mut v = voyage();
    v.set_swarms(Frequency::Often);
    // The start is within 100,000 km of the Earth and beside Harbor 1.
    assert!(!v.swarm_allowed(0));
    let mut far = underway();
    assert!(far.swarm_allowed(far.clock.ticks()));
    far.coast();
    assert!(!far.swarm_allowed(far.clock.ticks()));
    // A swarm that is due then is put off, not lost.
    let now = far.clock.ticks();
    far.defence.frequency = Frequency::Rare;
    (far.defence.schedule.planned, far.defence.schedule.due) =
        (Some(Frequency::Rare), vec![now + 64]);
    let mut seed = 2;
    run_to(&mut far, now + 128, 0.05, &mut seed);
    assert!(!far.defence.running());
    assert_eq!(far.defence.schedule.due, [now + 64 + 60 * 64]);
}

#[test]
fn the_schedule_follows_leg_and_frequency() {
    let windows = [(1000, 501_000), (600_000, 1_100_000)];
    assert!(swarm::due(1, Frequency::Off, windows).is_empty());
    let rare = swarm::due(1, Frequency::Rare, windows);
    let often = swarm::due(1, Frequency::Often, windows);
    assert_eq!((rare.len(), often.len()), (1, 3));
    assert_eq!(often, swarm::due(1, Frequency::Often, windows));
    assert_ne!(often, swarm::due(2, Frequency::Often, windows));
    assert!(often.is_sorted());
    for t in rare.into_iter().chain(often) {
        assert!(windows.iter().any(|w| (w.0..w.1).contains(&t)), "{t}");
    }
    let mut d = Defence::default();
    d.schedule.planned = Some(Frequency::Rare);
    d.new_leg();
    assert_eq!((d.schedule.leg, d.schedule.planned), (1, None));
}

#[test]
fn a_practice_alarm_only_away_from_stations() {
    let mut v = voyage();
    assert!(!v.practice_alarm());
    assert_eq!(v.hint(), Some(NO_PRACTICE_HINT));
    let mut v = underway();
    warp(&mut v, 1000);
    assert!(v.practice_alarm());
    assert!(v.defence.running() && v.clock.warp() == 1);
    assert!(!v.practice_alarm(), "one at a time");
    let display = v.defence_display().unwrap();
    assert_eq!(display.marks.len(), v.defence.rocks().len());
    assert!(display.alarm.unwrap().starts_with("Asteroiden: "));
    assert_eq!((display.hull.as_str(), display.rounds.as_str()), ("Rumpf 100 %", "Munition 6.000"));
}

/// A field with exactly these rocks around a coasting ship.
fn with(rocks: &[(Size, Vec3, Vec3)]) -> Defence {
    let mut d = Defence::default();
    for &(size, pos, vel) in rocks {
        d.field.add(size, pos, vel).unwrap();
    }
    d
}

fn coasting() -> Env {
    Env { thrust: Vec3::ZERO, from: Quat::identity(), to: Quat::identity() }
}

#[test]
fn the_lead_solution_meets_a_crossing_rock() {
    for (pos, vel) in [
        (Vec3::new(0.0, 1500.0, 200.0), Vec3::new(250.0, -40.0, 0.0)),
        (Vec3::new(-900.0, 300.0, 1200.0), Vec3::new(0.0, 0.0, -200.0)),
        (Vec3::new(700.0, -1400.0, -300.0), Vec3::new(-120.0, 90.0, 260.0)),
    ] {
        let (point, t) = fire::lead(pos, vel).unwrap();
        // The round is where the rock is, after the barrel and the flight.
        assert!((point - (pos + vel * t)).length() < 1e-9);
        assert!((point.length() - (MUZZLE + fire::MUZZLE_SPEED * t)).abs() < 1e-6, "{t}");
    }
    assert!(fire::lead(Vec3::new(3000.0, 0.0, 0.0), Vec3::new(1600.0, 0.0, 0.0)).is_none());
    // In a whole engagement the crossing rock breaks, also while the ship thrusts.
    for g in [0.0, 1.0] {
        let env = Env { thrust: Vec3::new(g * G0, 0.0, 0.0), ..coasting() };
        let mut d =
            with(&[(Size::Small, Vec3::new(0.0, 1200.0, 200.0), Vec3::new(150.0, 0.0, 0.0))]);
        d.set_automatic(false);
        d.select_next(false);
        d.set_fire(true);
        for _ in 0..3 * 64 {
            d.tick(env);
        }
        assert!(d.rocks().is_empty(), "{g} g");
        assert!(d.ammunition < AMMUNITION && d.ammunition > AMMUNITION - 600);
    }
}

#[test]
fn a_small_rock_takes_about_a_second_and_large_ones_several_guns() {
    let kill = |size| {
        // Slowly straight at the ship.
        let pos = Vec3::new(0.0, 1500.0, 100.0);
        let mut d = with(&[(size, pos, pos.normalize() * -20.0)]);
        d.judge(Vec3::ZERO, Quat::identity(), true);
        let mut guns = 0;
        for tick in 0..10 * 64 {
            d.tick(coasting());
            guns = guns.max(d.turrets.iter().filter(|t| t.flash || t.spin > 0.9).count());
            if d.rocks().iter().all(|r| r.size != size) {
                return (f64::from(tick) / 64.0, guns);
            }
        }
        panic!("{size:?} lives");
    };
    // Turning to it and the flight of the rounds come before.
    let (small, _) = kill(Size::Small);
    assert!((1.0..3.0).contains(&small), "{small}");
    let (large, guns) = kill(Size::Large);
    assert!(large < 5.0 && guns >= 2, "{large} {guns}");
}

#[test]
fn choosing_and_firing_by_hand() {
    let mut d = with(&[
        (Size::Medium, Vec3::new(0.0, 2500.0, 0.0), Vec3::new(0.0, -100.0, 0.0)),
        (Size::Medium, Vec3::new(0.0, 0.0, 2000.0), Vec3::new(0.0, 0.0, -200.0)),
        (Size::Small, Vec3::new(0.0, -2000.0, 0.0), Vec3::new(100.0, 0.0, 0.0)),
    ]);
    d.judge(Vec3::ZERO, Quat::identity(), true);
    // On course first, by time left, then the one that passes.
    assert_eq!(d.by_urgency(), [2, 1, 3]);
    d.select_next(false);
    assert_eq!(d.selected(), Some(2));
    d.select_next(false);
    assert_eq!(d.selected(), Some(1));
    d.select_next(true);
    d.select_next(true);
    assert_eq!(d.selected(), Some(3));
    d.select(1);
    d.select(99);
    assert_eq!(d.selected(), Some(1));
    d.set_automatic(false);
    for _ in 0..2 * 64 {
        d.tick(coasting());
    }
    assert_eq!(d.ammunition, AMMUNITION, "no fire without the key");
    assert!(d.turrets.iter().any(|t| t.target == Some(1)), "the guns already point");
    d.set_fire(true);
    d.tick(coasting());
    d.tick(coasting());
    assert!(d.ammunition < AMMUNITION);
    assert!(d.rounds().iter().all(|r| r.target == 1));
}

#[test]
fn the_automatic_defence_leaves_passing_rocks_alone() {
    let mut d = with(&[(Size::Small, Vec3::new(0.0, -2000.0, 0.0), Vec3::new(100.0, 0.0, 0.0))]);
    d.judge(Vec3::ZERO, Quat::identity(), true);
    for _ in 0..5 * 64 {
        d.tick(coasting());
    }
    assert_eq!(d.ammunition, AMMUNITION);
}

#[derive(Debug)]
struct Program {
    lead: bool,
    fire: bool,
}

impl Gunner for Program {
    fn choose(&self, rocks: &[RockView]) -> Option<usize> {
        let coming = rocks.iter().enumerate().filter(|(_, r)| r.miss.is_some_and(|m| m < 50.0));
        let soonest = coming.min_by(|a, b| a.1.time.total_cmp(&b.1.time)).map(|(i, _)| i);
        // Otherwise the first one, for the tests with a single rock.
        soonest.or((rocks.len() == 1).then_some(0))
    }
    fn aim(&self, r: &RockView) -> Option<Vec3> {
        let time = r.position.length() / fire::MUZZLE_SPEED;
        Some(if self.lead { r.position + r.velocity * time } else { r.position })
    }
    fn fire(&self, _: &RockView, error: f64) -> bool {
        self.fire && error < 0.01
    }
}

#[test]
fn the_guns_do_what_a_program_says() {
    // A rock crossing at 150 m/s: only fire ahead of it can meet it.
    let play = |lead, fire| {
        let mut d =
            with(&[(Size::Medium, Vec3::new(-300.0, 0.0, 1200.0), Vec3::new(150.0, 0.0, 0.0))]);
        d.set_gunner(Some(Arc::new(Program { lead, fire })));
        for _ in 0..5 * 64 {
            d.tick(coasting());
        }
        let whole = d.rocks().iter().filter(|r| r.size == Size::Medium).count();
        (whole, AMMUNITION - d.ammunition)
    };
    let (whole, used) = play(true, true);
    assert!(whole == 0 && used > 0, "{whole} {used}");
    assert_eq!(play(true, false), (1, 0));
    // Aimed at where the rock is, the rounds pass behind it.
    let (whole, used) = play(false, true);
    assert!(whole == 1 && used > 0, "{whole} {used}");
}

#[test]
fn a_save_in_the_middle_of_a_swarm_goes_on_the_same() {
    let mut v = underway();
    assert!(v.practice_alarm());
    let start = v.clock.ticks();
    let mut seed = 3;
    // Save while rounds are in the air.
    let mut tick = start;
    while v.defence.field.rounds.is_empty() {
        tick += 64;
        run_to(&mut v, tick, 0.05, &mut seed);
        assert!(v.defence.running(), "no shot");
    }
    let save = v.to_json().unwrap();
    let mut loaded = Voyage::from_json(&save).unwrap();
    assert_eq!(state(&v), state(&loaded));
    assert_eq!(loaded.to_json().unwrap(), save);
    let mut other = 8;
    for k in 1..=30 * 8 {
        run_to(&mut v, tick + k * 8, 0.05, &mut seed);
        run_to(&mut loaded, tick + k * 8, 0.11, &mut other);
        let (a, b) = (state(&v), state(&loaded));
        assert_eq!((k, a.0, &a.1), (k, b.0, &b.1), "ship");
        assert_eq!((k, a.3, a.4.len(), a.5.len()), (k, b.3, b.4.len(), b.5.len()), "counts");
        assert_eq!((k, a.6), (k, b.6), "turrets");
        assert_eq!((k, a.4, a.5), (k, b.4, b.5), "debris");
    }
    assert_eq!(state(&v), state(&loaded));
}

#[test]
fn a_save_with_waves_still_to_come_goes_on_the_same() {
    let mut v = underway();
    assert!(v.practice_alarm());
    let start = v.clock.ticks();
    let save = v.to_json().unwrap();
    assert_eq!(save["defence"]["field"]["stream"][1].as_array().unwrap().len(), 2);
    let mut loaded = Voyage::from_json(&save).unwrap();
    let (mut seed, mut other) = (3, 8);
    let first = v.defence.field.last_id;
    for k in 1..=25 {
        run_to(&mut v, start + k * 64, 0.05, &mut seed);
        run_to(&mut loaded, start + k * 64, 0.11, &mut other);
        assert_eq!(state(&v), state(&loaded), "{k}");
    }
    assert!(v.defence.field.last_id > first, "the later waves came");
    // A save from before the waves: its rocks are all there are.
    let mut old = save;
    old["defence"]["field"].as_object_mut().unwrap().remove("stream");
    let mut old = Voyage::from_json(&old).unwrap();
    old.defence.automatic = false;
    run_to(&mut old, start + 20 * 64, 0.05, &mut seed);
    assert_eq!(old.defence.field.last_id, first);
}

#[test]
fn an_old_save_is_whole_full_and_automatic() {
    let v = voyage();
    let save = v.to_json().unwrap();
    assert!(save.get("defence").is_none());
    let d = Voyage::from_json(&save).unwrap().defence.clone();
    assert_eq!((d.hull, d.ammunition, d.automatic), (HULL, AMMUNITION, true));
    let mut broken = save;
    broken["defence"] = serde_json::json!({ "hull": 101 });
    assert!(Voyage::from_json(&broken).is_err());
}

/// A voyage under way with a large rock about to strike a ship with little hull.
fn about_to_die() -> Voyage {
    let mut v = underway();
    v.defence.automatic = false;
    v.defence.hull = 40;
    v.defence.since = v.clock.ticks();
    v.defence.field.add(Size::Large, Vec3::new(0.0, 0.0, 300.0), Vec3::new(0.0, 0.0, -200.0));
    v
}

#[test]
fn a_hit_costs_hull_and_at_zero_the_ship_is_gone() {
    let mut v = about_to_die();
    v.defence.hull = 50;
    let mut seed = 1;
    let start = v.clock.ticks();
    run_to(&mut v, start + 3 * 64, 0.05, &mut seed);
    assert_eq!((v.defence.hull, v.crash()), (5, None));
    assert_eq!(v.defence_display().unwrap().hull, "Rumpf 5 %");

    let mut v = about_to_die();
    let start = v.clock.ticks();
    run_to(&mut v, start + 3 * 64, 0.05, &mut seed);
    let crash = v.crash().unwrap();
    assert_eq!((crash.obstacle, v.defence.hull), (Obstacle::Rock, 0));
    assert!((crash.velocity.length() - 200.0).abs() < 40.0);
    let at = v.clock.ticks();
    assert!(at < start + 2 * 64);
    v.advance(1.0);
    assert_eq!(v.clock.ticks(), at);
    assert!(v.to_json().is_none());
    assert!(crate::hud::text(&v).contains("Asteroidentreffer"));
    lang::with(Lang::English, || {
        assert!(crate::hud::text(&v).contains("Destroyed: hit by an asteroid"));
    });
    v.advance(CONFIRM_TIME);
    v.press_restart();
    assert!(v.crash().is_none() && v.defence.hull == HULL && !v.defence.running());
}

#[test]
fn the_station_repairs_and_reloads() {
    let mut d = Defence { hull: 10, ammunition: 100, ..Defence::default() };
    d.set_repairing(true);
    d.set_reloading(true);
    d.idle(10 * 64, true);
    assert_eq!((d.hull, d.ammunition), (30, 100 + 2560));
    // In small pieces it is the same.
    let mut fine = Defence { hull: 10, ammunition: 100, ..Defence::default() };
    fine.set_repairing(true);
    fine.set_reloading(true);
    (1..=640).for_each(|t| fine.idle(t, true));
    assert_eq!((fine.hull, fine.ammunition), (d.hull, d.ammunition));
    d.idle(100 * 64, true);
    assert_eq!((d.hull, d.ammunition), (HULL, AMMUNITION));
    assert!(!d.repairing() && !d.reloading());
    // Undocking stops the work.
    let mut d = Defence { hull: 10, ..Defence::default() };
    d.set_repairing(true);
    d.idle(64, false);
    d.idle(640, true);
    assert_eq!((d.hull, d.repairing()), (10, false));
    assert_eq!(
        Service::ALL.map(Service::name),
        ["Auftanken", "Rumpf reparieren", "Munition laden"]
    );
}

#[test]
fn the_learning_mode_has_guns_only_in_its_practice() {
    let mut v = voyage();
    v.start_outage();
    v.set_swarms(Frequency::Often);
    assert!(!v.practice_alarm() && !v.defence.running());
    let mut free = voyage();
    free.start_drill(1, None);
    assert!(!free.defence.drilling());

    v.start_drill(1, Some(Arc::new(Program { lead: true, fire: true })));
    assert!(v.defence.drilling() && v.defence.running());
    assert_eq!(v.defence.rocks().len(), 9);
    assert!(v.defence.rocks().iter().all(|r| r.size != Size::Large));
    assert!(v.to_json().unwrap().get("defence").is_none());
    // Locked until the chapter is done: keys do nothing to the program's guns.
    v.set_fire(true);
    v.toggle_automatic();
    v.select_next_rock(false);
    assert!(!v.defence.fire && v.defence.automatic && v.defence.selected.is_none());
    assert!(!v.defence_display().unwrap().armed);
    v.set_systems(Some(crate::Systems { guns: true, ..Default::default() }));
    v.toggle_automatic();
    assert!(!v.defence.automatic && v.defence_display().unwrap().armed);
    v.stop_drill();
    assert!(!v.defence.running() && !v.defence.drilling() && v.defence.automatic);
    assert_eq!(v.take_drill_report(), None);
}

/// The practice with this program to its end, in frames of about `frame` seconds.
fn drill(number: u64, program: Program, frame: f64) -> (DrillReport, u32, u64) {
    let mut v = voyage();
    v.start_outage();
    v.start_drill(number, Some(Arc::new(program)));
    let (mut tick, mut seed, mut least) = (v.clock.ticks(), number, AMMUNITION);
    while v.defence.drilling() {
        tick += 64;
        run_to(&mut v, tick, frame, &mut seed);
        if v.defence.drilling() {
            least = v.defence.ammunition;
        }
        assert!(v.crash().is_none() && tick < 300 * 64);
    }
    assert_eq!((v.defence.hull, v.defence.running()), (HULL, false));
    let report = v.take_drill_report().unwrap();
    assert_eq!(v.take_drill_report(), None);
    (report, least, v.clock.ticks() / 64)
}

#[test]
fn a_practice_is_the_same_at_every_frame_rate() {
    let run = |frame| drill(3, Program { lead: true, fire: true }, frame);
    let fine = run(1.0 / 144.0);
    assert_eq!(fine, run(1.0 / 30.0));
    assert_eq!(fine, run(0.1));
    assert!(fine.0.passed, "{fine:?}");
}

#[test]
fn a_practice_says_why_it_failed() {
    let (report, ..) = drill(3, Program { lead: false, fire: true }, 0.1);
    assert!(!report.passed && report.flaw == Some(Flaw::NoLead), "{report:?}");
    let (report, ..) = drill(3, Program { lead: true, fire: false }, 0.1);
    assert!(!report.passed && report.flaw == Some(Flaw::NoFire), "{report:?}");
}

#[test]
fn docking_and_docked_the_guns_rest_along_the_hull() {
    let mut v = voyage();
    v.toggle_docking();
    assert!(v.vessel.docking().is_some());
    v.defence.field.add(Size::Small, Vec3::new(AU, 0.0, 0.0), Vec3::ZERO);
    v.advance(0.1);
    assert!(!v.defence.running());
    for (turret, mount) in v.defence.turrets.iter().zip(&MOUNTS) {
        assert!(turret.direction(mount).dot(NOSE) < -0.99);
    }
}

#[test]
fn every_text_speaks_english() {
    lang::with(Lang::English, || {
        let mut v = underway();
        assert!(v.practice_alarm());
        let d = v.defence_display().unwrap();
        assert!(d.alarm.unwrap().contains("impact in"));
        assert_eq!((d.hull.as_str(), d.rounds.as_str()), ("Hull 100%", "Rounds 6,000"));
        assert_eq!(d.mode, "Defence: automatic");
        v.toggle_automatic();
        assert_eq!(v.defence_display().unwrap().mode, "Defence: by hand");
        assert_eq!(Frequency::ALL.map(Frequency::label), ["off", "rare", "often"]);
        for hint in [ALARM_HINT, HIT_HINT, OVER_HINT, EMPTY_HINT, NO_PRACTICE_HINT] {
            assert!(hint.get().is_ascii());
        }
    });
}

#[test]
fn only_a_rock_outside_every_field_of_fire_is_marked() {
    let mut v = underway();
    assert!(v.practice_alarm());
    let attitude = v.render_state().1;
    let marked = |v: &Voyage| {
        let display = v.defence_display().unwrap();
        v.defence
            .rocks()
            .iter()
            .zip(display.marks)
            .filter(|(r, _)| v.defence.time_to_hit(r.id).is_some())
            .filter(|(_, m)| m.label.ends_with("no gun bears") || m.label.ends_with("Schussfeld"))
            .count()
    };
    let out_of_reach = v
        .defence
        .rocks()
        .iter()
        .filter(|r| v.defence.time_to_hit(r.id).is_some())
        .filter(|r| {
            let body = attitude.inverse().rotate(r.pos).normalize();
            !design(v.ship_id()).mounts.iter().any(|m| m.reaches(body))
        })
        .count();
    assert_eq!(marked(&v), out_of_reach);
    let coming = v.defence.rocks().iter().filter(|r| v.defence.time_to_hit(r.id).is_some()).count();
    assert!(out_of_reach < coming, "the four guns of the Kestrel reach {coming} rocks");
}
