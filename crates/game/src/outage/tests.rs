//! Der ganze Weg durch die Kapitel: echte Dateien, echter `rustc`, echtes
//! Schiff, ohne Fenster.

use super::*;
use crate::{View, keymap::tests::print_count};
use bevy::input::{
    ButtonState, InputPlugin,
    keyboard::{Key, KeyboardInput},
};
use mission::{Flight, FlightConfig, MapView};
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
    let config = FlightConfig { date: from_date(2035, 9, 10), g: 0.3, destination: Body::Mars };
    let mut v = Voyage::new(Flight::new(config).unwrap());
    v.start_outage();
    v.set_systems(Some(Systems::default()));
    v
}

/// Lässt laufen, bis alle freien Programme übersetzt und im Schiff sind.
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
        assert!(start.elapsed() < Duration::from_secs(120), "nicht übersetzt");
        thread::sleep(Duration::from_millis(10));
    }
}

/// Schreibt die Datei eines Systems und wartet, bis sie gilt.
fn save(state: &mut State, v: &mut Voyage, system: System, source: &str) {
    settle(state, v);
    let station = state.station(system);
    let (old, file) = (station.generation, station.file.clone());
    fs::write(file, source).unwrap();
    let start = Instant::now();
    while state.station(system).generation == old {
        assert!(start.elapsed() < Duration::from_secs(120), "nicht neu geladen: {source}");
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

fn open_tasks(state: &State) -> [Option<usize>; 5] {
    System::ALL.map(|s| state.session.open_task(s))
}

/// Kapitel 4 mit den letzten Tipps, gezündet wie mit der Taste Komma.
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
    // Aufgabe 1 schaltet nicht selbst ab: warten, bis es wieder kalt ist.
    state.press(v, "X", 60.0);
    // Die Fehlersuche braucht keinen Flug.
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

/// Kapitel 5 mit den letzten Tipps, dann zeigt die Tafel den Himmel.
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
    // Im Erdorbit: Erde und Mond sind nah, die Erde ist am nächsten.
    assert!(text.contains("count: 10") && text.contains("nearby: 2"), "{text}");
    assert!(text.contains("nearest: Erde") && text.contains("Mond 0.3"), "{text}");
    // Öfter als einmal je Sekunde wird nicht neu gefragt.
    state.scan(0.5, v);
    assert_eq!(state.since_scan, 0.5);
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
        assert_eq!(at(not, 0), [n; 6], "Kapitel 1");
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
fn a_beginner_gets_through_all_five_chapters_from_fresh_templates() {
    let dir = Folder::new("weg");
    let mut outage = Outage::in_folder(dir.0.clone());
    let state = outage.state();
    let mut v = voyage();
    settle(state, &mut v);
    for system in System::ALL {
        let chapter = system.chapter();
        assert_eq!(fs::read_to_string(dir.0.join(chapter.file)).unwrap(), chapter.template.get());
    }
    assert_eq!(open_tasks(state), [Some(0); 5]);
    assert!(!state.electricity(1.0).on);

    let not = System::EmergencyPower;
    let mut source = not.chapter().template.to_string();
    for (task, name) in ["main_switch", "time_left", "warning"].into_iter().enumerate() {
        source = with_body(&source, name, hint(not, task));
        save(state, &mut v, not, &source);
        assert_eq!(open_tasks(state)[0], (task < 2).then_some(task + 1));
        let lines = state.battery().map(|l| l.0);
        assert_eq!(lines[2], if task == 0 { "Reicht: ? h" } else { "Reicht: 1,5 h" });
        assert_eq!(lines[3], if task < 2 { "" } else { "WARNUNG: knapp!" });
    }
    // Licht und Anzeige kommen nach und nach, dann lädt der Reaktor.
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
    assert_eq!(state.battery().map(|l| l.0)[2..], ["Reicht: 12,0 h".to_string(), String::new()]);

    let hand = System::ManualControl;
    let mut source = hand.chapter().template.to_string();
    state.press(&mut v, "A", 1.0);
    assert_eq!(v.vessel().rates(), DVec3::ZERO, "die Vorlage dreht nicht");

    source = with_body(&source, "turn", hint(hand, 0));
    save(state, &mut v, hand, &source);
    assert_eq!(open_tasks(state)[1], Some(1));
    source = with_body(&source, "hold", hint(hand, 1));
    save(state, &mut v, hand, &source);
    assert_eq!(open_tasks(state)[1], Some(1), "erst im Flug");
    // Wie auf der Tafel: A eine Sekunde, dann H.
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
    // Ein fester Wert dreht irgendwann auch in die richtige Richtung.
    state.press(&mut v, "6", 60.0);
    assert_eq!(open_tasks(state)[2], Some(1));
    let fixed = with_body(&body("0.3"), "shortest_way", hint(attitude, 1));
    save(state, &mut v, attitude, &fixed);
    assert_eq!(open_tasks(state)[2], Some(2), "die Fehlersuche braucht keinen Flug");
    save(state, &mut v, attitude, &with_body(&fixed, "align", hint(attitude, 2)));
    state.press(&mut v, "6", 60.0);
    assert_eq!(open_tasks(state)[..3], [None; 3]);
    chapter_four(state, &mut v);
    chapter_five(state, &mut v);
    assert_eq!(open_tasks(state), [None; 5]);

    // Beim nächsten Start ist alles noch da.
    state.save();
    let mut again = Outage::in_folder(dir.0.clone());
    assert_eq!(open_tasks(again.state()), [None; 5]);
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
    // Unten ist die neue Funktion dazugekommen, der alte Stand liegt daneben.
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
        // Gespeichert ist nur, was wirklich wieder offen ist.
        let saved = bord::load_progress(&dir.0);
        assert_eq!(saved[system.number()], [true, false, true]);
        assert_eq!(saved[System::Engine.number()], [false; 3]);
        assert!(fs::read_to_string(dir.0.join("attitude.rs")).unwrap().contains("s.angle"));
    }
}

/// Die Tasten wie im Spiel, durch Bevys Eingabe.
struct Play {
    app: App,
    _dir: Folder,
}

impl Play {
    fn new(name: &str, chapter: usize) -> Self {
        let dir = Folder::new(name);
        let map = MapView { center: DVec3::ZERO, metres_per_pixel: 1.0 };
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, InputPlugin))
            .insert_resource(Game(Mutex::new(voyage())))
            .insert_resource(View { map, focus: None, drag: None })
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
            // Der alte Hinweis läuft ab.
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
    let manual = [K::KeyM, K::KeyA, K::KeyD, K::KeyW, K::KeyS, K::KeyQ, K::KeyE, K::KeyH];
    let more = [K::KeyI, K::KeyJ, K::KeyK, K::KeyL, K::KeyU, K::KeyO, K::KeyV, K::KeyC, K::KeyB];
    let aims = [K::Digit5, K::Digit6, K::Digit7, K::Digit8, K::Digit9];
    let auto = [K::KeyP, K::Digit4];
    let works = [K::Comma];
    // Kapitel 1: Nichts geht.
    let mut s = Play::new("zu", 1);
    for key in manual.into_iter().chain(more).chain(aims).chain(auto).chain(works) {
        let (mode, hint) = s.tap(key);
        assert_eq!(mode, Mode::Coast, "{key:?}");
        assert!(hint.is_some_and(|h| h.ends_with("ausgefallen")), "{key:?} {hint:?}");
    }
    assert_eq!(s.tap(K::KeyX), (Mode::Coast, None));
    assert_eq!(s.tap(K::KeyN), (Mode::Coast, None));
    // Die Karte bleibt ohne Strom dunkel.
    s.key(K::KeyT, true);
    s.key(K::KeyT, false);
    assert_eq!(s.app.world().resource::<ScreenState>().0.view, ViewKind::Ship);

    // Kapitel 2, erste Aufgabe: M, A, D.
    let mut s = Play::new("turn", 2);
    for key in manual.into_iter().chain(more).chain(aims).chain(auto).chain(works) {
        let open = [K::KeyM, K::KeyA, K::KeyD].contains(&key);
        assert_eq!(s.tap(key).0 == Mode::Manual, open, "{key:?}");
    }

    // Kapitel 3: Von Hand alles, ausrichten ja, Autopilot und Orbit nie.
    let mut s = Play::new("lage", 3);
    for key in manual.into_iter().chain(more).chain(aims) {
        assert_eq!(s.tap(key), (Mode::Manual, None), "{key:?}");
    }
    for key in auto {
        assert_eq!(s.tap(key), (Mode::Coast, Some("Autopilot ausgefallen")), "{key:?}");
    }
    assert_eq!(s.tap(K::Comma), (Mode::Coast, Some("Triebwerk ausgefallen")));

    // Kapitel 4: Komma zündet.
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
    assert!(!burning(&mut s), "nochmal Komma bricht ab");
    for key in [K::KeyX, K::KeyV, K::KeyC, K::KeyB, K::KeyN, K::KeyM, K::KeyR] {
        press(&mut s, K::Comma);
        assert!(burning(&mut s), "{key:?}");
        press(&mut s, key);
        assert!(!burning(&mut s), "{key:?}");
    }
    // Ausrichten und Drehen lassen das Programm weiterlaufen.
    press(&mut s, K::Comma);
    for key in [K::Digit5, K::KeyA, K::KeyH, K::KeyP, K::Digit4] {
        press(&mut s, key);
        assert!(burning(&mut s), "{key:?}");
    }
    // Im Terminal ist das Komma nur Text.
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
    // Gerade erst geprüft: Die gedrosselte Sicherung ist noch nicht dran.
    station.document.poll();
    station.document.editor.type_text("// eben");
    s.app.world_mut().write_message(AppExit::Success);
    s.app.update();
    assert!(fs::read_to_string(backup).unwrap().contains("// eben"));
}
