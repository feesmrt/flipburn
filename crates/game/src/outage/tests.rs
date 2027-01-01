//! The whole way through the chapters: real files, real `rustc`, real ship,
//! without a window.

use super::*;
use crate::{View, keymap::tests::print_count};
use bevy::input::{
    ButtonState, InputPlugin,
    keyboard::{Key, KeyboardInput},
};
use mission::{Destination, Flight, FlightConfig, map::MapCam};
use sim::{Body, Mode, time::from_date};
use std::{
    fs,
    time::{Duration, Instant},
};

struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let path =
            std::env::temp_dir().join(format!("flipburn-ausfall-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        Self(path)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn voyage() -> Voyage {
    let config = FlightConfig {
        date: from_date(2035, 9, 10),
        g: 0.3,
        destination: Destination::usual(Body::Mars),
    };
    let mut v = Voyage::new(Flight::new(config).unwrap());
    v.start_outage();
    v.set_systems(Some(Systems::default()));
    v
}

/// Runs until all unlocked programs are compiled and in the ship.
fn settle(state: &mut State, v: &mut Voyage) {
    let start = Instant::now();
    loop {
        state.connect(v);
        let busy = System::ALL.into_iter().filter(|&s| state.session.is_unlocked(s)).any(|s| {
            let station = state.station(s);
            let computer = station.computer.as_ref().unwrap();
            computer.status() == RunState::Compiled || station.generation != computer.generation()
        });
        if !busy {
            return;
        }
        assert!(start.elapsed() < Duration::from_secs(120), "not compiled");
        thread::sleep(Duration::from_millis(10));
    }
}

/// Writes a system's file and waits until it takes effect.
fn save(state: &mut State, v: &mut Voyage, system: System, source: &str) {
    settle(state, v);
    let station = state.station(system);
    let (old, file) = (station.generation, station.file.clone());
    fs::write(file, source).unwrap();
    let start = Instant::now();
    while state.station(system).generation == old {
        assert!(start.elapsed() < Duration::from_secs(120), "not reloaded: {source}");
        thread::sleep(Duration::from_millis(10));
        state.connect(v);
    }
    settle(state, v);
}

fn with_body(source: &str, name: &str, body: &str) -> String {
    let start = source.find(&format!("pub fn {name}(")).unwrap();
    let open = start + source[start..].find("{\n").unwrap() + 2;
    let close = open + source[open..].find("\n}").unwrap();
    format!("{}    {body}{}", &source[..open], &source[close..])
}

fn hint(system: System, task: usize) -> &'static str {
    let tip = system.chapter().tasks[task].tips[2].get();
    tip.split_once("durch: ").map_or(tip, |(_, code)| code)
}

fn open_tasks(state: &State) -> [Option<usize>; 8] {
    System::ALL.map(|s| state.session.open_task(s))
}

/// The beam with the last hints, and the trial that ends the chapter.
fn chapter_eight(state: &mut State, v: &mut Voyage) {
    let beam = System::Tractor;
    let mut source = beam.chapter().template.get().to_string();
    source = source.replacen("    None\n}", &format!("    {}\n}}", hint(beam, 0)), 1);
    save(state, v, beam, &source);
    assert_eq!(open_tasks(state)[7], Some(1));
    source = source.replacen("    1.0\n}", &format!("    {}\n}}", hint(beam, 1)), 1);
    save(state, v, beam, &source);
    assert_eq!(open_tasks(state)[7], Some(1), "only after the trial");
    state.toggle_trial(v);
    assert!(v.trying_beam());
    // A second time ends it.
    state.toggle_trial(v);
    assert!(!v.trying_beam());
    state.toggle_trial(v);
    for _ in 0..4000 {
        state.connect(v);
        v.advance(0.1);
        state.check(v);
        if !v.trying_beam() {
            break;
        }
    }
    assert_eq!(open_tasks(state)[7], Some(2));
    let wrong =
        "    let nearly_full = hold.load < 10.0;\n    !nearly_full || p.value() < 80.0 * p.mass";
    assert!(source.contains(wrong), "{source}");
    source = source.replacen(wrong, &format!("    {}", hint(beam, 2)), 1);
    save(state, v, beam, &source);
    assert_eq!(open_tasks(state)[7], None);
}

/// Chapter 4 with the last hints, ignited as with the comma key.
fn chapter_four(state: &mut State, v: &mut Voyage) {
    let works = System::Engine;
    let mut source = works.chapter().template.to_string();
    state.press(v, "Z", 2.0);
    assert_eq!(
        (open_tasks(state)[3], v.throttle()),
        (Some(0), 0.0),
        "die Vorlage gibt keinen Schub"
    );
    state.press(v, "Z", 0.0);
    source = with_body(&source, "thrust", hint(works, 0));
    save(state, v, works, &source);
    state.press(v, "Z", 30.0);
    assert_eq!(open_tasks(state)[3], Some(1), "{:?}", v.engine());
    // Task 1 does not cut off by itself: wait until it is cold again.
    state.press(v, "X", 60.0);
    // The bug hunt needs no flight.
    source = with_body(&source, "mean", hint(works, 1));
    save(state, v, works, &source);
    assert_eq!(open_tasks(state)[3], Some(2));
    source = with_body(&source, "thrust", hint(works, 2));
    save(state, v, works, &source);
    state.press(v, "Z", 100.0);
    assert_eq!(open_tasks(state)[3], None, "{:?}", v.engine());
    state.press(v, "X", 60.0);
    assert_eq!(v.throttle(), 0.0);
}

/// The prologue is over: the same ship flies on, and Harbor 1 has reported in.
fn opened_up(state: &mut State, v: &mut Voyage) {
    let before = (v.clock().time(), v.vessel().ship().propellant);
    state.connect(v);
    assert_eq!(v.stage(), Stage::Open);
    assert_eq!((v.clock().time(), v.vessel().ship().propellant), before);
    assert_eq!(v.autopilot_limit(), Some(0.1));
    let sheet = state.session.sheet(&Readout::default(), 900.0, f64::INFINITY, 12.0, 1.0);
    let text = sheet.lines.iter().map(|z| z.text.as_str()).collect::<Vec<_>>().join(" ");
    assert!(!text.contains("Triebwerksflamme"), "{text}");
    assert_eq!(v.story_message(), Some(mission::story::Message::Harbor));
    let line = state.session.projects(200).join(" ");
    assert_eq!(
        line,
        "Projekte: Scanner 0/3 · Abwehr 0/3 · Solarzellen 0/3 · Traktorstrahl 0/3 · Punkt: Terminal"
    );
    // Scanner, defence and arrays are all there to be solved.
    assert!(System::ALL.into_iter().all(|s| state.session.is_unlocked(s)));
}

/// A program that fails is taken off the guns.
fn a_crashed_gunner_gives_back_the_guns(state: &mut State, v: &mut Voyage) {
    let guns = System::Defence;
    let good = fs::read_to_string(&state.station(guns).file).unwrap();
    assert!(v.defence().automatic());
    let bad = with_body(&good, "most_urgent", "panic!(\"broken\")");
    save(state, v, guns, &bad);
    state.connect(v);
    assert!(!v.defence().automatic() && state.session.notice_up());
    save(state, v, guns, &good);
}

/// Chapter 5 with the last hints, then the panel shows the sky.
fn chapter_five(state: &mut State, v: &mut Voyage) {
    let scan = System::Scanner;
    let mut source = scan.chapter().template.to_string();
    for (task, name) in ["count", "nearby", "nearest"].into_iter().enumerate() {
        source = with_body(&source, name, hint(scan, task));
        save(state, v, scan, &source);
        assert_eq!(open_tasks(state)[4], (task < 2).then_some(task + 1));
    }
    let board = |state: &State| {
        let panel = Readout { system: scan, ..Readout::default() };
        let panel = Readout { status: Some(&RunState::Running), ..panel };
        let sheet = state.session.sheet(&panel, 900.0, f64::INFINITY, 12.0, 1.0);
        sheet.lines.iter().map(|z| z.text.clone()).collect::<Vec<_>>().join(" ")
    };
    state.scan(SCAN, v);
    let text = board(state);
    // In Earth orbit: Earth and Moon are near, the Earth is nearest.
    assert!(text.contains("count: 14") && text.contains("nearby: 2"), "{text}");
    assert!(text.contains("nearest: Erde") && text.contains("Mond 0.3"), "{text}");
    // It is not asked more than once per second.
    state.scan(0.5, v);
    assert_eq!(state.since_scan, 0.5);
}

/// Chapter 6 with the last hints: `Shift`+`B`, fly until the practice is over.
fn chapter_six(state: &mut State, v: &mut Voyage) {
    let guns = System::Defence;
    let urgent = "let mut best = None;\n    let mut soonest = f64::INFINITY;\n    \
                  for index in 0..rocks.len() {\n        let r = &rocks[index];\n        \
                  if on_course(r) && r.time < soonest {\n            best = Some(index);\n            \
                  soonest = r.time;\n        }\n    }\n    best";
    let aim = "let t = r.distance / SHOT_SPEED;\n    r.position + r.velocity * t";
    assert!(systems(&state.session).drill && !systems(&state.session).guns && !v.defended());
    let mut source = guns.chapter().template.to_string();
    for (task, (name, body)) in
        [("on_course", hint(guns, 0)), ("most_urgent", urgent), ("aim", aim)]
            .into_iter()
            .enumerate()
    {
        source = with_body(&source, name, body);
        save(state, v, guns, &source);
        // The last task also needs a practice.
        assert_eq!(open_tasks(state)[5], Some((task + 1).min(2)));
    }
    state.toggle_drill(v);
    assert!(v.defence().drilling());
    // A second time ends it.
    state.toggle_drill(v);
    assert!(!v.defence().drilling());
    state.toggle_drill(v);
    for _ in 0..2000 {
        state.connect(v);
        v.advance(0.1);
        state.check(v);
        if !v.defence().drilling() {
            break;
        }
    }
    assert_eq!(open_tasks(state)[5], None);
    state.connect(v);
    assert!(state.retry.is_none() && systems(&state.session).guns && v.defended());
}

fn chapter_seven(state: &mut State, v: &mut Voyage) {
    let solar = System::Solar;
    // The chapter is reached: the arrays obey the template, which says no.
    state.connect(v);
    assert!(v.arrays_running());
    state.press(v, "ok", 20.0);
    assert_eq!(v.arrays_shown().0, 0.0, "the template keeps them in");
    let lines = state.battery(v).map(|l| l.0);
    assert_eq!(lines[1], "Solar: eingeklappt", "{lines:?}");
    assert!(lines[0].starts_with("BATTERIE 3"), "{lines:?}");

    let mut source = solar.chapter().template.get().to_string();
    let place = "    false\n}";
    source = source.replacen(place, &format!("    {}\n}}", hint(solar, 0)), 1);
    save(state, v, solar, &source);
    assert_eq!(open_tasks(state)[6], Some(1));
    state.press(v, "ok", 20.0);
    assert_eq!(v.arrays_shown().0, 1.0);
    assert_eq!(state.battery(v)[1].0, "Solar ? kW");

    source = source.replacen("        0.0\n", &format!("{}\n", hint(solar, 1)), 1);
    save(state, v, solar, &source);
    assert_eq!(open_tasks(state)[6], Some(2));
    assert_ne!(state.battery(v)[1].0, "Solar ? kW");

    let comment = "    // Hier kommt deine Schleife hin.\n";
    source = source.replacen(comment, &format!("{}\n", hint(solar, 2)), 1);
    save(state, v, solar, &source);
    assert_eq!(open_tasks(state)[6], Some(2), "only after the exercise");
    state.toggle_exercise(v);
    assert!(v.exercise().is_some());
    // A second time ends it, and the ship lies as before.
    state.toggle_exercise(v);
    assert!(v.exercise().is_none());
    state.toggle_exercise(v);
    for _ in 0..2000 {
        state.connect(v);
        v.advance(0.1);
        state.check(v);
        if v.exercise().is_none() {
            break;
        }
    }
    assert_eq!(open_tasks(state)[6], None);
}

#[test]
fn releases_follow_the_tasks() {
    let at = |not: usize, hand: usize| {
        let mut progress = Progress::default();
        progress[0].iter_mut().take(not).for_each(|g| *g = true);
        progress[1].iter_mut().take(hand).for_each(|g| *g = true);
        let s = systems(&Session::with_progress(progress));
        [s.yaw, s.thrusters, s.hold, s.throttle, s.boost, s.aim]
    };
    let (j, n) = (true, false);
    for not in 0..3 {
        assert_eq!(at(not, 0), [n; 6], "chapter 1");
    }
    assert_eq!(at(3, 0), [j, n, n, n, n, n]);
    assert_eq!(at(3, 1), [j, j, j, n, n, n]);
    assert_eq!(at(3, 2), [j, j, j, j, n, n]);
    assert_eq!(at(3, 3), [j; 6]);
    let mut progress = Progress::default();
    progress[0] = [true; 3];
    progress[1] = [true; 3];
    progress[2] = [true, true, false];
    assert!(!systems(&Session::with_progress(progress)).engine);
    progress[2] = [true; 3];
    assert!(systems(&Session::with_progress(progress)).engine);
}

#[test]
fn a_beginner_gets_through_all_eight_chapters_from_fresh_templates() {
    let dir = Folder::new("weg");
    let mut outage = Outage::in_folder(dir.0.clone());
    let state = outage.state();
    let mut v = voyage();
    settle(state, &mut v);
    for system in System::ALL {
        let chapter = system.chapter();
        assert_eq!(fs::read_to_string(dir.0.join(chapter.file)).unwrap(), chapter.template.get());
    }
    assert_eq!(open_tasks(state), [Some(0); 8]);
    assert!(!state.electricity(1.0).on);

    let not = System::EmergencyPower;
    let mut source = not.chapter().template.to_string();
    for (task, name) in ["main_switch", "time_left", "warning"].into_iter().enumerate() {
        source = with_body(&source, name, hint(not, task));
        save(state, &mut v, not, &source);
        assert_eq!(open_tasks(state)[0], (task < 2).then_some(task + 1));
        let lines = state.battery(&v).map(|l| l.0);
        assert_eq!(lines[2], if task == 0 { "Reicht: ? h" } else { "Reicht: 1,5 h" });
        assert_eq!(lines[3], if task < 2 { "" } else { "WARNUNG: knapp!" });
    }
    // Light and readouts come up gradually, then the reactor charges.
    state.power = None;
    let first = state.electricity(0.0);
    assert!(!first.on && first.lights == 0.0);
    for _ in 0..120 {
        state.electricity(1.0 / 60.0);
    }
    let lit = state.electricity(0.0);
    assert!(lit.on && lit.lights == 1.0);
    for _ in 0..100 {
        state.electricity(1.0);
    }
    assert_eq!(state.battery(&v).map(|l| l.0)[2..], ["Reicht: 12,0 h".to_string(), String::new()]);

    let hand = System::ManualControl;
    let mut source = hand.chapter().template.to_string();
    state.press(&mut v, "A", 1.0);
    assert_eq!(v.vessel().rates(), DVec3::ZERO, "the template does not turn");

    source = with_body(&source, "turn", hint(hand, 0));
    save(state, &mut v, hand, &source);
    assert_eq!(open_tasks(state)[1], Some(1));
    source = with_body(&source, "hold", hint(hand, 1));
    save(state, &mut v, hand, &source);
    assert_eq!(open_tasks(state)[1], Some(1), "only in flight");
    // As on the panel: A for one second, then H.
    state.press(&mut v, "A", 1.0);
    assert!(v.vessel().rates().length().to_degrees() >= 1.0);
    state.press(&mut v, "H", 6.0);
    assert_eq!(open_tasks(state)[1], Some(2), "{:?}", v.vessel().rates());
    source = with_body(&source, "throttle", hint(hand, 2));
    save(state, &mut v, hand, &source);
    assert_eq!(open_tasks(state)[1], None);
    state.press(&mut v, "V", 1.0);
    assert!((v.throttle() - 0.5).abs() < 0.07, "{}", v.throttle());
    state.press(&mut v, "B", 0.5);
    assert_eq!(v.throttle(), 1.0);
    state.press(&mut v, "X", 0.5);
    assert_eq!(v.throttle(), 0.0);

    let attitude = System::Attitude;
    let body = |code: &str| with_body(attitude.chapter().template.get(), "align", code);
    save(state, &mut v, attitude, &body("0.3"));
    // A fixed value also turns the right way at some point.
    state.press(&mut v, "6", 60.0);
    assert_eq!(open_tasks(state)[2], Some(1));
    let fixed = with_body(&body("0.3"), "shortest_way", hint(attitude, 1));
    save(state, &mut v, attitude, &fixed);
    assert_eq!(open_tasks(state)[2], Some(2), "the bug hunt needs no flight");
    save(state, &mut v, attitude, &with_body(&fixed, "align", hint(attitude, 2)));
    state.press(&mut v, "6", 60.0);
    assert_eq!(open_tasks(state)[..3], [None; 3]);
    chapter_four(state, &mut v);
    opened_up(state, &mut v);
    chapter_five(state, &mut v);
    chapter_six(state, &mut v);
    a_crashed_gunner_gives_back_the_guns(state, &mut v);
    chapter_seven(state, &mut v);
    chapter_eight(state, &mut v);
    assert_eq!(open_tasks(state), [None; 8]);

    // At the next start everything is still there.
    state.save();
    let mut again = Outage::in_folder(dir.0.clone());
    assert_eq!(open_tasks(again.state()), [None; 8]);
    assert_eq!(fs::read_to_string(dir.0.join("manual_control.rs")).unwrap(), source);
}

#[test]
fn the_old_prototype_file_stays_and_a_chosen_chapter_saves_nothing() {
    let dir = Folder::new("kapitel");
    fs::create_dir_all(&dir.0).unwrap();
    fs::write(dir.0.join("lageregelung.rs"), "// meins\n").unwrap();
    let mut outage = Outage::with_chapter(dir.0.clone(), Some(3));
    let state = outage.state();
    assert_eq!(state.session.current(), System::Attitude);
    assert_eq!(state.active, System::Attitude);
    // The new function has been added at the bottom, the old version lies beside it.
    let text = state.tab().document.editor.text();
    assert!(text.starts_with("// meins\n") && text.contains("fn shortest_way("), "{text}");
    assert!(state.electricity(0.0).on);
    state.session.reveal_tip(System::Attitude);
    state.save();
    assert!(!dir.0.join(bord::PROGRESS_FILE).exists());
    assert_eq!(fs::read_to_string(dir.0.join("attitude.rs")).unwrap(), text);
    let before = dir.0.join("lageregelung.rs.vorher");
    assert_eq!(fs::read_to_string(before).unwrap(), "// meins\n");
}

#[test]
fn old_files_reopen_the_bug_hunt_and_a_chosen_chapter_saves_no_progress_of_its_own() {
    let done = "{\"notstrom\":[true,true,true],\"handsteuerung\":[true,true,true],\
                \"lageregelung\":[true,true,true]}";
    for chapter in [None, Some(5)] {
        let dir = Folder::new("umzug");
        fs::create_dir_all(&dir.0).unwrap();
        fs::write(dir.0.join(bord::PROGRESS_FILE), done).unwrap();
        let old = "pub fn ausrichten(s: &Sensoren) -> f64 {\n    s.winkel\n}\n";
        fs::write(dir.0.join("lageregelung.rs"), old).unwrap();
        let mut outage = Outage::with_chapter(dir.0.clone(), chapter);
        let state = outage.state();
        let system = System::Attitude;
        assert_eq!(state.session.open_task(system), chapter.is_none().then_some(1));
        assert_eq!(state.session.is_unlocked(System::Engine), chapter.is_some());
        state.save();
        // Only what is really open again is saved.
        let saved = bord::load_progress(&dir.0);
        assert_eq!(saved[system.number()], [true, false, true]);
        assert_eq!(saved[System::Engine.number()], [false; 3]);
        assert!(fs::read_to_string(dir.0.join("attitude.rs")).unwrap().contains("s.angle"));
    }
}

/// The keys as in the game, through Bevy's input.
struct Play {
    app: App,
    _dir: Folder,
}

impl Play {
    fn new(name: &str, chapter: usize) -> Self {
        let dir = Folder::new(name);
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, InputPlugin))
            .insert_resource(Game(Mutex::new(voyage())))
            .insert_resource(View::new(MapCam::new(Default::default(), None)))
            .insert_resource(crate::ShipView::default())
            .insert_resource(ScreenState::default())
            .insert_resource(Outage::with_chapter(dir.0.clone(), Some(chapter)));
        terminal::add_input(&mut app);
        app.add_systems(Update, (input::keys, input::steering, connect, input::advance).chain());
        app.update();
        Self { app, _dir: dir }
    }

    fn key(&mut self, code: KeyCode, pressed: bool) {
        let mut event = print_count(code, Key::Shift, None);
        if !pressed {
            event.state = ButtonState::Released;
        }
        self.app.world_mut().write_message::<KeyboardInput>(event);
        self.app.update();
    }

    fn tap(&mut self, code: KeyCode) -> (Mode, Option<&'static str>) {
        {
            let mut game = self.app.world_mut().resource_mut::<Game>();
            game.voyage().coast();
            // The old hint runs out.
            for _ in 0..16 {
                game.voyage().advance(0.25);
            }
        }
        self.key(code, true);
        let mut game = self.app.world_mut().resource_mut::<Game>();
        let seen = (game.voyage().mode(), game.voyage().hint().map(lang::Text::get));
        self.key(code, false);
        seen
    }
}

#[test]
fn every_key_is_locked_until_its_chapter() {
    use KeyCode as K;
    let manual = [K::KeyP, K::KeyA, K::KeyD, K::KeyW, K::KeyS, K::KeyQ, K::KeyE, K::KeyH];
    let more = [K::KeyI, K::KeyJ, K::KeyK, K::KeyL, K::KeyU, K::KeyO, K::KeyV, K::KeyC, K::KeyB];
    let aims = [K::Digit5, K::Digit6, K::Digit7, K::Digit8, K::Digit9];
    let auto = [K::Digit4];
    let works = [K::Comma];
    // Chapter 1: nothing works.
    let mut s = Play::new("zu", 1);
    for key in manual.into_iter().chain(more).chain(aims).chain(auto).chain(works) {
        let (mode, hint) = s.tap(key);
        assert_eq!(mode, Mode::Coast, "{key:?}");
        assert!(hint.is_some_and(|h| h.ends_with("ausgefallen")), "{key:?} {hint:?}");
    }
    assert_eq!(s.tap(K::KeyX), (Mode::Coast, None));
    assert_eq!(s.tap(K::KeyN), (Mode::Coast, None));
    // Without power the map stays dark.
    s.key(K::KeyM, true);
    s.key(K::KeyM, false);
    assert_eq!(s.app.world().resource::<ScreenState>().0.view, ViewKind::Ship);

    // Chapter 2, first task: P, A, D.
    let mut s = Play::new("turn", 2);
    for key in manual.into_iter().chain(more).chain(aims).chain(auto).chain(works) {
        let open = [K::KeyP, K::KeyA, K::KeyD].contains(&key);
        assert_eq!(s.tap(key).0 == Mode::Manual, open, "{key:?}");
    }

    // Chapter 3: everything by hand, pointing yes, autopilot and orbit never.
    let mut s = Play::new("lage", 3);
    for key in manual.into_iter().chain(more).chain(aims) {
        assert_eq!(s.tap(key), (Mode::Manual, None), "{key:?}");
    }
    for key in auto {
        assert_eq!(s.tap(key), (Mode::Coast, Some("Autopilot ausgefallen")), "{key:?}");
    }
    assert_eq!(s.tap(K::Comma), (Mode::Coast, Some("Triebwerk ausgefallen")));

    // Chapter 4: comma ignites.
    let mut s = Play::new("werk", 4);
    assert_eq!(s.tap(K::Comma), (Mode::Manual, None));
}

#[test]
fn comma_ignites_and_aborts_and_the_hand_takes_over() {
    use KeyCode as K;
    let mut s = Play::new("zuenden", 4);
    let burning = |s: &mut Play| {
        let mut game = s.app.world_mut().resource_mut::<Game>();
        game.voyage().engine().burning().is_some()
    };
    let press = |s: &mut Play, key| {
        s.key(key, true);
        s.key(key, false);
    };
    press(&mut s, K::Comma);
    assert!(burning(&mut s));
    press(&mut s, K::Comma);
    assert!(!burning(&mut s), "comma again aborts");
    for key in [K::KeyX, K::KeyV, K::KeyC, K::KeyB, K::KeyN, K::KeyP, K::KeyR] {
        press(&mut s, K::Comma);
        assert!(burning(&mut s), "{key:?}");
        press(&mut s, key);
        assert!(!burning(&mut s), "{key:?}");
    }
    // Pointing and turning let the program keep running.
    press(&mut s, K::Comma);
    for key in [K::Digit5, K::KeyA, K::KeyH, K::KeyM, K::Digit4] {
        press(&mut s, key);
        assert!(burning(&mut s), "{key:?}");
    }
    // In the terminal the comma is only text.
    press(&mut s, K::Comma);
    press(&mut s, K::Period);
    press(&mut s, K::Comma);
    assert!(!burning(&mut s));
}

#[test]
fn quitting_keeps_what_was_typed_a_moment_ago() {
    let mut s = Play::new("ende", 1);
    s.app.add_systems(Last, flush);
    let mut outage = s.app.world_mut().resource_mut::<Outage>();
    let station = outage.state().tab_mut();
    let backup = station.file.with_extension("rs.sicherung");
    // Only just checked: the throttled backup is not due yet.
    station.document.poll();
    station.document.editor.type_text("// eben");
    s.app.world_mut().write_message(AppExit::Success);
    s.app.update();
    assert!(fs::read_to_string(backup).unwrap().contains("// eben"));
}

#[test]
fn the_learning_mode_is_asked_for_by_outage_and_by_its_old_name() {
    assert!(is_outage_argument("outage"));
    assert!(is_outage_argument("systemausfall"));
    assert!(!is_outage_argument("new"));
}

#[test]
fn the_game_is_the_story_unless_the_free_flight_is_asked_for() {
    let asked = |arguments: &[&str], environment, picture| {
        let arguments: Vec<String> = arguments.iter().map(|a| a.to_string()).collect();
        story_asked(&arguments, environment, picture)
    };
    assert!(asked(&[], None, false));
    assert!(!asked(&["free"], None, false) && !asked(&["frei"], Some("1"), false));
    assert!(!asked(&[], Some("0"), false));
    assert!(asked(&["outage"], Some("0"), false) && asked(&[], Some("1"), true));
    // Picture runs stay free unless asked.
    assert!(!asked(&[], None, true) && asked(&["outage"], None, true));
}

#[test]
fn a_fresh_start_is_asked_for_by_new_and_by_its_old_name() {
    assert!(is_new_argument("new"));
    assert!(is_new_argument("neu"));
    assert!(!is_new_argument("outage"));
}
