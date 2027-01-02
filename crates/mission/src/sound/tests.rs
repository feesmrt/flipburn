use super::{music::Library, *};
use crate::{
    Destination, Flight, FlightConfig, Systems, captain::trial, station::Site, voyage::Crash,
};
use sim::{Body, Obstacle, ShipId, Vec3, time::from_date};
use std::sync::Arc;

const FRAME: f64 = 1.0 / 30.0;

fn flight() -> Flight {
    Flight::new(FlightConfig {
        date: from_date(2035, 9, 10),
        g: 0.3,
        destination: Destination::usual(Body::Mars),
    })
    .unwrap()
}

/// The autopilot burning, away from planets and stations.
fn underway(ship: ShipId) -> Voyage {
    let mut v = Voyage::with_ship(flight(), ship);
    while v.clock().warp() < 10_000 {
        v.faster();
    }
    while v.clock().elapsed() < 20_000.0 {
        v.advance(0.25);
    }
    while v.clock().warp() > 1 {
        v.slower();
    }
    v.advance(FRAME);
    v
}

fn docked() -> Voyage {
    trial::playground(ShipId::Kestrel, Site::Harbor1).unwrap()
}

/// `frames` frames of flight with listening, returning all cues and the last scene.
fn hear(l: &mut Listener, v: &mut Voyage, hearing: Hearing, frames: usize) -> (Vec<Cue>, Scene) {
    let mut cues = Vec::new();
    let mut scene = Scene::default();
    for _ in 0..frames {
        v.advance(FRAME);
        let heard = l.listen(v, &hearing, FRAME);
        cues.extend(heard.cues);
        scene = heard.scene;
    }
    (cues, scene)
}

fn count(cues: &[Cue], wanted: fn(&Cue) -> bool) -> usize {
    cues.iter().filter(|c| wanted(c)).count()
}

fn silent_ship(scene: &Scene) -> bool {
    scene.jet == 0.0
        && scene.thrusters == [0.0; MAX_THRUSTERS]
        && scene.beam == 0.0
        && scene.arrays == 0.0
        && scene.refuel == 0.0
        && scene.power == 0.0
}

fn wreck(v: &mut Voyage) {
    let crash = Crash {
        obstacle: Obstacle::Body(Body::Earth),
        velocity: Vec3::new(1000.0, 0.0, 0.0),
        normal: Vec3::new(1.0, 0.0, 0.0),
        since: 0.0,
    };
    let tick = v.clock().ticks();
    v.wreck(crash, tick);
}

#[test]
fn the_engine_follows_the_jet_and_the_cabin_the_power() {
    let mut v = underway(ShipId::Kestrel);
    let mut l = Listener::new();
    let (cues, scene) = hear(&mut l, &mut v, Hearing::default(), 2);
    assert!(v.jet() > 0.0);
    assert_eq!(scene.jet, v.jet() as f32);
    assert_eq!((scene.power, scene.volume), (1.0, 1.0));
    assert!(cues.is_empty(), "{cues:?}");
    v.choose_coast();
    let (_, scene) = hear(&mut l, &mut v, Hearing::default(), 30);
    assert_eq!(scene.jet, 0.0);
}

#[test]
fn every_ship_has_its_voice() {
    let voice = |ship| {
        let v = Voyage::with_ship(flight(), ship);
        Listener::new().listen(&v, &Hearing::default(), FRAME).scene.engine
    };
    let (swift, albatross) = (voice(ShipId::Swift), voice(ShipId::Albatross));
    assert!(swift.pitch > albatross.pitch && swift.size < albatross.size);
    assert_eq!(voice(ShipId::Kestrel), EngineVoice::default());
}

#[test]
fn pause_menu_and_map() {
    let mut v = underway(ShipId::Kestrel);
    let mut l = Listener::new();
    let menu = Hearing { menu: true, clicked: true, ..Hearing::default() };
    let (cues, scene) = hear(&mut l, &mut v, menu, 1);
    assert!(silent_ship(&scene) && scene.volume == 1.0);
    assert_eq!(cues, [Cue::Key]);
    let map = Hearing { map: true, volume: 0.5, ..Hearing::default() };
    let (_, scene) = hear(&mut l, &mut v, map, 1);
    assert!(scene.jet > 0.0);
    assert_eq!(scene.volume, 0.5 * MAP_VOLUME);
    v.toggle_pause();
    let (cues, scene) = hear(&mut l, &mut v, Hearing::default(), 1);
    assert!(silent_ship(&scene) && cues.is_empty());
}

#[test]
fn under_warp_only_the_steady_sounds_and_alarms() {
    let mut v = underway(ShipId::Kestrel);
    let mut l = Listener::new();
    hear(&mut l, &mut v, Hearing::default(), 1);
    v.faster();
    v.defence.set_hull(50);
    let clicked = Hearing { clicked: true, ..Hearing::default() };
    let (cues, scene) = hear(&mut l, &mut v, clicked, 1);
    assert!(scene.jet > 0.0 && scene.power == 1.0);
    assert_eq!((scene.thrusters, scene.arrays, scene.refuel), ([0.0; MAX_THRUSTERS], 0.0, 0.0));
    assert!(cues.is_empty(), "{cues:?}");
}

#[test]
fn a_swarm_is_announced_every_ten_seconds_and_every_round_is_heard() {
    let mut v = underway(ShipId::Kestrel);
    let mut l = Listener::new();
    hear(&mut l, &mut v, Hearing::default(), 1);
    assert!(v.practice_alarm());
    let full = v.defence().ammunition();
    let mut alarms = Vec::new();
    let mut rounds = 0;
    let mut frame = 0;
    while v.defence().running() && v.crash().is_none() && frame < 30 * 200 {
        let (cues, _) = hear(&mut l, &mut v, Hearing::default(), 1);
        rounds += count(&cues, |c| *c == Cue::Round);
        if cues.contains(&Cue::Alarm(AlarmKind::Rocks)) {
            // The first announces the swarm; each later one says that a rock is coming.
            assert!(alarms.is_empty() || v.defence().threats().0 > 0, "frame {frame}");
            alarms.push(f64::from(frame) * FRAME);
        }
        // And a rock on its way is never left unannounced for longer than the period.
        if v.defence().threats().0 > 0 {
            let last = alarms.last().copied().unwrap_or(0.0);
            assert!(f64::from(frame) * FRAME - last <= ALARM_PERIOD + 2.0 * FRAME, "frame {frame}");
        }
        frame += 1;
    }
    assert!(alarms[0] < 0.1 && alarms.len() > 1, "{alarms:?}");
    assert!(alarms.windows(2).all(|a| a[1] - a[0] >= ALARM_PERIOD - 1e-6), "{alarms:?}");
    assert!(rounds > 20);
    assert_eq!(rounds as u32, full - v.defence().ammunition());
}

#[test]
fn a_rock_on_the_hull_is_as_loud_as_it_is_large() {
    let mut v = underway(ShipId::Kestrel);
    let mut l = Listener::new();
    hear(&mut l, &mut v, Hearing::default(), 1);
    let mut forces = Vec::new();
    let mut hull = 100;
    for lost in [6, 18, 45] {
        hull -= lost;
        v.defence.set_hull(hull);
        let (cues, _) = hear(&mut l, &mut v, Hearing::default(), 1);
        let [Cue::Strike { force }] = cues[..] else { panic!("{cues:?}") };
        forces.push(force);
    }
    assert!(forces[0] < forces[1] && forces[1] < forces[2] && forces[2] == 1.0, "{forces:?}");
    // Repairs are silent.
    v.defence.set_hull(100);
    assert!(hear(&mut l, &mut v, Hearing::default(), 1).0.is_empty());
}

#[test]
fn a_loaded_voyage_rings_no_old_bells() {
    let mut v = docked();
    v.defence.set_hull(40);
    let mut l = Listener::new();
    let (cues, scene) = hear(&mut l, &mut v, Hearing::default(), 3);
    assert!(cues.is_empty(), "{cues:?}");
    assert_eq!(scene.power, 1.0);
    // Loading: the same docked ship again, after one in flight.
    let mut other = underway(ShipId::Kestrel);
    let mut l = Listener::new();
    hear(&mut l, &mut other, Hearing::default(), 1);
    l.forget();
    let mut loaded = Voyage::from_json(&v.to_save().unwrap()).unwrap();
    let heard = l.listen(&loaded, &Hearing::default(), FRAME);
    assert!(heard.reset && heard.cues.is_empty(), "{heard:?}");
    let (cues, _) = hear(&mut l, &mut loaded, Hearing::default(), 3);
    assert!(cues.is_empty(), "{cues:?}");
}

#[test]
fn clamps_open_and_close() {
    let mut v = docked();
    let mut l = Listener::new();
    hear(&mut l, &mut v, Hearing::default(), 1);
    v.toggle_docking();
    let (cues, _) = hear(&mut l, &mut v, Hearing::default(), 300);
    assert_eq!(count(&cues, |c| *c == Cue::Undock), 1, "{cues:?}");
    assert_eq!(count(&cues, |c| *c == Cue::Latch), 0);
    assert!(!v.docked());
    v.toggle_docking();
    v.toggle_docking();
    v.toggle_program();
    let mut cues = Vec::new();
    for _ in 0..100_000 {
        cues.extend(hear(&mut l, &mut v, Hearing::default(), 1).0);
        if v.vessel().secured() {
            break;
        }
    }
    assert!(v.docked());
    assert_eq!(count(&cues, |c| *c == Cue::Latch), 1, "{cues:?}");
}

#[test]
fn fuel_is_heard_while_it_flows() {
    let mut v = docked();
    v.toggle_docking();
    let mut l = Listener::new();
    hear(&mut l, &mut v, Hearing::default(), 900);
    v.toggle_docking();
    let mut v = trial::dock(v).unwrap();
    // Just enough that it is done at once.
    let mut l = Listener::new();
    let (_, scene) = hear(&mut l, &mut v, Hearing::default(), 2);
    assert_eq!(scene.refuel, 0.0);
    v.serve(0);
    assert!(v.vessel().refuelling(), "{:?}", v.hint());
    let (_, scene) = hear(&mut l, &mut v, Hearing::default(), 1);
    assert_eq!(scene.refuel, 1.0);
    v.serve(0);
    let (_, scene) = hear(&mut l, &mut v, Hearing::default(), 30);
    assert_eq!(scene.refuel, 1.0, "at least two seconds");
    let (_, scene) = hear(&mut l, &mut v, Hearing::default(), 60);
    assert_eq!(scene.refuel, 0.0);
}

#[test]
fn the_end_is_one_blow_and_a_new_journey_starts_afresh() {
    let mut v = underway(ShipId::Kestrel);
    let mut l = Listener::new();
    hear(&mut l, &mut v, Hearing::default(), 1);
    wreck(&mut v);
    let (cues, scene) = hear(&mut l, &mut v, Hearing::default(), 30);
    assert_eq!(cues, [Cue::Explosion]);
    assert!(silent_ship(&scene));
    v.restart();
    assert!(v.crash().is_none());
    let heard = l.listen(&v, &Hearing::default(), FRAME);
    assert!(heard.reset && heard.cues.is_empty(), "{heard:?}");
    assert_eq!(heard.scene.power, 1.0);
}

#[test]
fn a_dark_board_is_silent_until_the_emergency_power() {
    let mut v = Voyage::with_ship(flight(), ShipId::Kestrel);
    v.start_outage();
    v.set_systems(Some(Systems::default()));
    let dark = Hearing { board_power: false, ..Hearing::default() };
    let mut l = Listener::new();
    let (cues, scene) = hear(&mut l, &mut v, dark, 5);
    assert!(scene.power == 0.0 && cues.is_empty());
    let (_, scene) = hear(&mut l, &mut v, Hearing::default(), 1);
    assert_eq!(scene.power, 1.0);
}

#[test]
fn a_low_battery_warns_and_an_empty_one_is_silent() {
    let mut v = underway(ShipId::Kestrel);
    let mut l = Listener::new();
    hear(&mut l, &mut v, Hearing::default(), 1);
    let capacity = design(v.ship_id()).battery.capacity;
    v.choose_coast();
    v.power.energy = 0.1 * capacity;
    let (cues, _) = hear(&mut l, &mut v, Hearing::default(), 450);
    assert_eq!(cues, [Cue::Alarm(AlarmKind::Battery); 2]);
    v.power.energy = 0.0;
    v.power.open = false;
    let (cues, scene) = hear(&mut l, &mut v, Hearing::default(), 450);
    assert_eq!(scene.power, 0.0, "{}", v.power().charge());
    assert!(cues.is_empty(), "{cues:?}");
}

#[test]
fn a_window_without_focus_follows_the_setting() {
    let mut v = underway(ShipId::Kestrel);
    assert!(v.practice_alarm());
    let away = |background| Hearing { focused: false, background, ..Hearing::default() };
    let (cues, scene) = hear(&mut Listener::new(), &mut v, away(Background::Alarms), 60);
    assert!(silent_ship(&scene) && scene.volume == 1.0);
    assert_eq!(cues, [Cue::Alarm(AlarmKind::Rocks)]);
    let (cues, scene) = hear(&mut Listener::new(), &mut v, away(Background::Off), 60);
    assert!(silent_ship(&scene) && scene.volume == 0.0 && cues.is_empty());
    let (cues, scene) = hear(&mut Listener::new(), &mut v, away(Background::On), 60);
    assert!(scene.jet > 0.0 && cues.contains(&Cue::Alarm(AlarmKind::Rocks)), "{cues:?}");
    assert_eq!(scene.power, 1.0);
}

#[test]
fn a_word_of_the_story_chimes_once() {
    let mut v = docked();
    let mut l = Listener::new();
    hear(&mut l, &mut v, Hearing::default(), 1);
    v.story.tell(crate::story::Message::Container);
    v.story.tell(crate::story::Message::CheapOre);
    let (cues, _) = hear(&mut l, &mut v, Hearing::default(), 10);
    assert_eq!(count(&cues, |c| *c == Cue::Message), 1, "{cues:?}");
    v.dismiss_story();
    let (cues, _) = hear(&mut l, &mut v, Hearing::default(), 10);
    assert!(cues.is_empty(), "{cues:?}");
}

#[test]
fn the_beam_hums_by_its_pull() {
    let mut v = docked();
    v.toggle_docking();
    let mut l = Listener::new();
    hear(&mut l, &mut v, Hearing::default(), 900);
    v.toggle_docking();
    assert!(v.start_beam_trial(1, Arc::new(crate::mining::Builtin)));
    let mut loudest = 0.0_f32;
    for _ in 0..600 {
        let (_, scene) = hear(&mut l, &mut v, Hearing::default(), 1);
        loudest = loudest.max(scene.beam);
        assert_eq!(scene.beam > 0.0, v.beam_pull().is_some());
    }
    assert!(loudest > 0.5, "{loudest}");
}

#[test]
fn listening_changes_nothing() {
    let run = |listen: bool| {
        let mut v = underway(ShipId::Kestrel);
        assert!(v.practice_alarm());
        let mut l = Listener::new();
        for _ in 0..600 {
            v.advance(FRAME);
            if listen {
                l.listen(&v, &Hearing::default(), FRAME);
            }
        }
        (v.to_save().unwrap().to_string(), v.take_defence_events())
    };
    assert_eq!(run(true), run(false));
}

#[test]
fn a_reset_fades_and_everything_stays_in_range() {
    let mut deck = Deck::new();
    deck.apply(Command::Scene(Scene { jet: 1.0, power: 1.0, ..Scene::default() }));
    let mut out = vec![[0.0; 2]; 48_000];
    deck.render(&mut out);
    let before = out.clone();
    let mut last = out[out.len() - 1][0];
    deck.apply(Command::Reset);
    deck.apply(Command::Reset);
    deck.render(&mut out);
    let step = before.windows(2).map(|w| (w[1][0] - w[0][0]).abs()).fold(0.0, f32::max);
    for sample in &out[..2000] {
        assert!((sample[0] - last).abs() < 3.0 * step, "{} {last} {step}", sample[0]);
        last = sample[0];
    }
    assert!(out[1000..].iter().all(|s| *s == [0.0; 2]));
}

#[test]
fn the_music_does_not_change_the_flight_and_ends_with_the_ship() {
    let (mut a, mut b) = (underway(ShipId::Kestrel), underway(ShipId::Kestrel));
    let mut l = Listener::with_music(Library::of(|_| true));
    assert!(a.practice_alarm() && b.practice_alarm());
    let hearing = Hearing::default();
    let mut heard = Heard::default();
    for _ in 0..600 {
        a.advance(FRAME);
        b.advance(FRAME);
        heard = l.listen(&b, &hearing, FRAME);
    }
    assert_eq!(a.to_json(), b.to_json());
    // Full volume less the headroom of the music.
    assert!(heard.music.iter().any(|o| o.gains[4] > 0.45), "{:?}", heard.music);
    wreck(&mut b);
    let heard = l.listen(&b, &hearing, FRAME);
    assert!(heard.cues.contains(&Cue::Explosion));
    assert!(heard.music.iter().all(|o| o.piece.is_none() && o.gains == [0.0; 5]));
    // Loading or a new start brings it back.
    b.restart();
    l.forget();
    let heard = l.listen(&b, &hearing, FRAME);
    assert!(heard.music.iter().any(|o| o.piece.is_some()));
}
