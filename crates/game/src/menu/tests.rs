//! The menu with real key messages and the systems of the game, without a
//! window.

use super::{help, *};
use crate::{
    ScreenState, ShipView, View, fresh_voyage, input as control, instruments::Power,
    keymap::tests::print_count, map::MapCamera, outage, picker::Dropdown, ship_view::ShipCamera,
};
use bevy::{input::InputPlugin, time::TimeUpdateStrategy};
use bord::saves::SlotState;
use mission::{
    help::{Click, Tab},
    map::MapCam,
    scene::CameraMode,
    screen::ViewKind,
    settings::{Entry, Settings},
};
use serde_json::{Value, json};
use sim::ShipId;
use std::{fs, path::Path, sync::Mutex, thread};

struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let path =
            std::env::temp_dir().join(format!("flipburn-menue-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

struct Play {
    // Before the folder: something is still written during teardown.
    app: App,
    dir: Folder,
}

fn build(dir: &Path, lessons: bool, chapter: Option<usize>) -> App {
    let look = crate::start_look(&fresh_voyage(lessons, ShipId::Kestrel).unwrap());
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, InputPlugin))
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(100)))
        .insert_resource(Game(Mutex::new(fresh_voyage(lessons, ShipId::Kestrel).unwrap())))
        .insert_resource(View::new(MapCam::new(look.map, look.focus)))
        .insert_resource(ShipView { orbit: look.orbit, ..default() })
        .insert_resource(ScreenState::default())
        .init_resource::<Power>();
    let flight = (control::keys.run_if(closed), control::steering.run_if(closed));
    if lessons {
        app.insert_resource(Outage::with_chapter(dir.join("programme"), chapter));
        terminal::add_input(&mut app);
        app.add_systems(
            Update,
            (flight.0, flight.1, outage::connect, control::advance.run_if(closed), outage::check)
                .chain(),
        );
        app.add_systems(Last, outage::flush.after(ExitSystems));
    } else {
        app.add_systems(Update, (flight.0, flight.1, control::advance.run_if(closed)).chain());
    }
    let store = Store { folder: dir.join("stände"), auto: true };
    add(&mut app, store, Options::in_file(Some(dir.join("einstellungen.json"))));
    app.add_systems(Update, options::apply);
    app.update();
    app
}

impl Play {
    fn new(name: &str, lessons: bool) -> Self {
        let dir = Folder::new(name);
        let app = build(&dir.0, lessons, None);
        Self { app, dir }
    }

    fn event(&mut self, code: KeyCode, key: Key, pressed: bool, repeat: bool) {
        let mut event = print_count(code, key, None);
        if !pressed {
            event.state = ButtonState::Released;
        }
        event.repeat = repeat;
        self.app.world_mut().write_message::<KeyboardInput>(event);
        self.app.update();
    }

    fn down(&mut self, code: KeyCode, key: Key) {
        self.event(code, key, true, false);
    }

    fn up(&mut self, code: KeyCode, key: Key) {
        self.event(code, key, false, false);
    }

    fn tap(&mut self, code: KeyCode, key: Key) {
        self.down(code, key.clone());
        self.up(code, key);
    }

    fn esc(&mut self) {
        self.tap(KeyCode::Escape, Key::Escape);
    }

    fn menu(&self) -> &Menu {
        self.app.world().resource::<Menu>()
    }

    fn open(&self) -> bool {
        self.menu().open
    }

    fn page(&self) -> Page {
        self.menu().pages.page()
    }

    /// A choice as by a click.
    fn choose(&mut self, action: Action) {
        if !self.open() {
            self.esc();
        }
        let settings = self.app.world().resource::<Options>().settings.clone();
        self.app.world_mut().resource_mut::<Menu>().choose(action, &settings);
        self.app.update();
    }

    fn message(&self) -> String {
        self.menu().message().0.to_string()
    }

    /// Until all programs are compiled and in the ship.
    fn compiled(&mut self) {
        let start = Instant::now();
        loop {
            self.app.update();
            let busy = self
                .app
                .world_mut()
                .get_resource_mut::<Outage>()
                .is_some_and(|mut o| o.state().translating());
            if !busy && !self.menu().waiting {
                return;
            }
            assert!(start.elapsed() < Duration::from_secs(60), "rustc does not answer");
            thread::sleep(Duration::from_millis(20));
        }
    }

    fn resume(&mut self) {
        if self.app.world().contains_resource::<Outage>() {
            self.compiled();
        }
        self.choose(Action::Resume);
        assert!(!self.open());
    }

    fn fly(&mut self, frames: usize) {
        for _ in 0..frames {
            self.app.update();
        }
    }

    fn flight(&mut self) -> Value {
        self.app.world_mut().resource_mut::<Game>().voyage().to_json().unwrap()
    }

    fn clock(&mut self) -> f64 {
        self.app.world_mut().resource_mut::<Game>().voyage().clock().time()
    }

    fn paused(&mut self) -> bool {
        self.app.world_mut().resource_mut::<Game>().voyage().clock().is_paused()
    }

    fn learning(&mut self) -> bord::saves::Learning {
        self.app.world_mut().resource_mut::<Outage>().state().collect().unwrap()
    }

    fn typed(&mut self, text: &str) {
        let mut outage = self.app.world_mut().resource_mut::<Outage>();
        outage.state().tab_mut().document.editor.type_text(text);
    }

    fn text(&mut self) -> String {
        self.app.world_mut().resource_mut::<Outage>().state().tab_mut().document.editor.text()
    }

    fn slot(&self, lessons: bool, slot: Slot) -> SlotState {
        let mode = if lessons { saves::Mode::Outage } else { saves::Mode::Free };
        saves::read_slot(&self.dir.0.join("stände"), mode, slot)
    }

    fn program_file(&self) -> PathBuf {
        let mut outage = Outage::with_chapter(self.dir.0.join("programme"), Some(1));
        outage.state().tab_mut().file.clone()
    }
}

fn space(s: &mut Play) {
    s.tap(KeyCode::Space, Key::Space);
}

fn character(c: &str) -> Key {
    Key::Character(c.into())
}

#[test]
fn esc_opens_and_closes_and_does_not_flicker() {
    let mut s = Play::new("esc", false);
    assert!(!s.open());
    s.down(KeyCode::Escape, Key::Escape);
    assert!(s.open());
    for _ in 0..5 {
        s.event(KeyCode::Escape, Key::Escape, true, true);
        assert!(s.open(), "holding does not flutter");
    }
    s.up(KeyCode::Escape, Key::Escape);
    s.esc();
    assert!(!s.open());
}

#[test]
fn esc_goes_back_from_subpages_and_questions() {
    let mut s = Play::new("zurueck", false);
    s.choose(Action::Open(Page::Load));
    assert_eq!(s.page(), Page::Load);
    s.esc();
    assert!(s.open() && s.page() == Page::Main);
    s.choose(Action::Open(Page::Restart));
    // "Cancel" is preselected: Enter deletes nothing.
    s.tap(KeyCode::Enter, Key::Enter);
    assert!(s.open() && s.page() == Page::Main && s.message().is_empty());
}

#[test]
fn esc_in_the_terminal_only_closes_the_terminal() {
    let mut s = Play::new("terminal", true);
    s.tap(KeyCode::Period, character("."));
    assert!(s.app.world().resource::<terminal::Terminal>().open);
    s.down(KeyCode::Escape, Key::Escape);
    assert!(!s.app.world().resource::<terminal::Terminal>().open);
    assert!(!s.open(), "the same press does not open the menu");
    s.event(KeyCode::Escape, Key::Escape, true, true);
    assert!(!s.open());
    s.up(KeyCode::Escape, Key::Escape);
    s.esc();
    assert!(s.open());
}

#[test]
fn nothing_moves_and_no_key_gets_through_while_open() {
    let mut s = Play::new("still", false);
    s.fly(3);
    s.esc();
    let (flight, clock) = (s.flight(), s.clock());
    let screen = s.app.world().resource::<ScreenState>().0;
    space(&mut s);
    for (code, c) in [(KeyCode::KeyP, "p"), (KeyCode::KeyM, "m"), (KeyCode::Digit0, "0")] {
        s.tap(code, character(c));
    }
    s.app.world_mut().resource_mut::<AccumulatedMouseScroll>().delta = Vec2::new(0.0, 3.0);
    s.fly(10);
    assert_eq!(s.flight(), flight);
    assert_eq!(s.clock(), clock);
    assert_eq!(s.app.world().resource::<ScreenState>().0.view, screen.view);
    assert!(s.menu().help().is_none());
    assert!(!s.paused());
    s.esc();
    s.fly(2);
    assert!(s.clock() > clock);
    // The player's pause stays as it was.
    space(&mut s);
    s.esc();
    s.esc();
    assert!(s.paused());
}

fn zero(s: &mut Play) {
    s.tap(KeyCode::Digit0, character("0"));
}

fn tab(s: &Play) -> Option<Tab> {
    s.menu().help().map(|h| h.tab)
}

#[test]
fn zero_and_f1_open_the_help_and_the_flight_rests() {
    let mut s = Play::new("hilfe", false);
    s.fly(3);
    zero(&mut s);
    assert_eq!(tab(&s), Some(Tab::Start));
    let (flight, clock) = (s.flight(), s.clock());
    let view = s.app.world().resource::<ScreenState>().0.view;
    space(&mut s);
    for (code, c) in [(KeyCode::KeyP, "p"), (KeyCode::KeyM, "m"), (KeyCode::Digit2, "2")] {
        s.tap(code, character(c));
    }
    s.down(KeyCode::KeyV, character("v"));
    s.fly(10);
    assert_eq!((s.flight(), s.clock()), (flight, clock));
    assert_eq!(s.app.world().resource::<ScreenState>().0.view, view);
    // Esc closes the help and does not open the menu at the same time.
    s.down(KeyCode::Escape, Key::Escape);
    s.event(KeyCode::Escape, Key::Escape, true, true);
    assert!(!s.open() && tab(&s).is_none());
    s.up(KeyCode::Escape, Key::Escape);
    // The key held while closing works again only after release.
    s.event(KeyCode::KeyV, character("v"), true, true);
    assert!(!s.app.world().resource::<ButtonInput<KeyCode>>().pressed(KeyCode::KeyV));
    s.up(KeyCode::KeyV, character("v"));
    s.fly(3);
    assert!(s.clock() > clock && !s.paused());
    for (code, key) in [(KeyCode::F1, Key::F1), (KeyCode::Digit0, character("0"))] {
        s.tap(code, key.clone());
        assert!(tab(&s).is_some());
        s.tap(code, key);
        assert!(!s.open());
    }
    // A pause stays a pause.
    space(&mut s);
    zero(&mut s);
    zero(&mut s);
    assert!(s.paused());
}

#[test]
fn keys_and_clicks_switch_the_tabs() {
    let mut s = Play::new("reiter", false);
    zero(&mut s);
    s.tap(KeyCode::ArrowRight, Key::ArrowRight);
    assert_eq!(tab(&s), Some(Tab::Fly));
    s.tap(KeyCode::Tab, Key::Tab);
    assert_eq!(tab(&s), Some(Tab::Aim));
    s.down(KeyCode::ShiftLeft, Key::Shift);
    s.tap(KeyCode::Tab, Key::Tab);
    s.up(KeyCode::ShiftLeft, Key::Shift);
    s.tap(KeyCode::ArrowLeft, Key::ArrowLeft);
    s.tap(KeyCode::ArrowLeft, Key::ArrowLeft);
    assert_eq!(tab(&s), Some(Tab::Plan), "all the way round, without the terminal");
    s.app.world_mut().spawn((help::HelpButton(Click::Tab(Tab::Map), false), Interaction::Pressed));
    s.app.update();
    assert_eq!(tab(&s), Some(Tab::Map));
    s.app.world_mut().spawn((help::HelpButton(Click::Close, false), Interaction::Pressed));
    s.app.update();
    assert!(!s.open());
}

#[test]
fn the_help_opens_on_the_fitting_tab() {
    let mut s = Play::new("passend", false);
    s.tap(KeyCode::KeyN, character("n"));
    zero(&mut s);
    assert_eq!(tab(&s), Some(Tab::Fly));
    zero(&mut s);
    s.app.world_mut().resource_mut::<ScreenState>().0.view = ViewKind::Map;
    zero(&mut s);
    assert_eq!(tab(&s), Some(Tab::Map));
    let mut s = Play::new("passend-lernen", true);
    zero(&mut s);
    assert_eq!(tab(&s), Some(Tab::Terminal));
}

#[test]
fn zero_in_the_terminal_is_just_text() {
    let mut s = Play::new("hilfe-terminal", true);
    s.tap(KeyCode::Period, character("."));
    zero(&mut s);
    s.tap(KeyCode::F1, Key::F1);
    assert!(tab(&s).is_none() && !s.open());
}

#[test]
fn from_the_menu_closing_the_help_goes_back_to_the_menu() {
    let mut s = Play::new("hilfe-menue", false);
    for close in 0..2 {
        s.choose(Action::Help);
        assert!(s.open() && s.menu().help().is_some_and(|h| h.from_menu), "{close}");
        match close {
            0 => s.esc(),
            _ => zero(&mut s),
        }
        assert!(s.open() && tab(&s).is_none() && s.page() == Page::Main, "{close}");
    }
    s.esc();
    assert!(!s.open());
}

/// All keys named by the game's sources: `KeyCode::…` and `Key::…`.
fn keys_in_the_sources(folder: &Path, found: &mut HashSet<String>) {
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        if path.is_dir() {
            keys_in_the_sources(&path, found);
            continue;
        }
        // The scripted run only types keys, the editor has its own commands.
        if !name.ends_with(".rs") || ["play.rs", "keymap.rs", "tests.rs"].contains(&name.as_str()) {
            continue;
        }
        let source = fs::read_to_string(&path).unwrap();
        for marker in ["KeyCode::", "Key::"] {
            for (at, _) in source.match_indices(marker) {
                let inner = source[..at].chars().next_back().is_some_and(char::is_alphanumeric);
                let rest = &source[at + marker.len()..];
                let key: String = rest.chars().take_while(|c| c.is_ascii_alphanumeric()).collect();
                if !inner && !key.is_empty() {
                    found.insert(key);
                }
            }
        }
    }
}

#[test]
fn the_help_names_every_key_the_game_reads_and_no_other() {
    let mut read = HashSet::new();
    keys_in_the_sources(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut read);
    // Modifiers that only count in the terminal, and characters instead of keys.
    for modifier in [
        "ShiftRight",
        "ControlLeft",
        "ControlRight",
        "AltLeft",
        "AltRight",
        "SuperLeft",
        "SuperRight",
        "AltGraph",
        "Shift",
        "Super",
        "Character",
        // Second key for deleting in the menu.
        "Backspace",
    ] {
        read.remove(modifier);
    }
    let mut named = HashSet::new();
    for (outage, open) in [(false, false), (true, false), (true, true)] {
        let context = mission::help::Context {
            outage,
            open,
            systems: outage.then(Default::default),
            from_menu: false,
        };
        for &tab in mission::help::tabs(outage, open) {
            let inputs = mission::help::page(tab, context).inputs;
            named.extend(inputs.into_iter().filter_map(mission::help::Input::code));
        }
    }
    let mut missing: Vec<_> = read.difference(&named).collect();
    let mut unknown: Vec<_> = named.difference(&read).collect();
    missing.sort();
    unknown.sort();
    assert!(missing.is_empty(), "missing in the help: {missing:?}");
    assert!(unknown.is_empty(), "the game does not read: {unknown:?}");
}

#[test]
fn the_shortcuts_of_the_terminal_are_real() {
    use crate::keymap::{EditCommand, Mods, compile};
    let mac = cfg!(target_os = "macos");
    let mods = Mods { cmd: mac, ctrl: !mac, ..Mods::default() };
    for (code, c, wanted) in
        [(KeyCode::KeyS, "s", EditCommand::Save), (KeyCode::KeyE, "e", EditCommand::Toggle)]
    {
        assert_eq!(compile(&print_count(code, character(c), Some(c)), mods, mac), Some(wanted));
    }
}

#[test]
fn keys_held_across_the_menu_do_nothing_until_released() {
    let mut s = Play::new("gehalten", false);
    let pressed =
        |s: &Play| s.app.world().resource::<ButtonInput<KeyCode>>().pressed(KeyCode::KeyV);
    s.down(KeyCode::KeyV, character("v"));
    assert!(pressed(&s));
    s.esc();
    assert!(!pressed(&s), "held while opening");
    s.esc();
    s.event(KeyCode::KeyV, character("v"), true, true);
    assert!(!pressed(&s), "still pressed after closing");
    s.up(KeyCode::KeyV, character("v"));
    s.down(KeyCode::KeyV, character("v"));
    assert!(pressed(&s));
    // Without focus the release never arrives.
    s.esc();
    s.app.world_mut().write_message(KeyboardFocusLost);
    s.app.update();
    s.esc();
    s.down(KeyCode::KeyV, character("v"));
    assert!(pressed(&s));
}

/// Chapter 1 solved, the battery half full: a save with progress.
fn advanced_save(s: &mut Play, place: u8) {
    s.choose(Action::Save(place));
    let SlotState::Used(mut game) = s.slot(true, Slot::Number(place)) else { panic!() };
    let learning = game.learning.as_mut().unwrap();
    learning.progress[0] = Default::default();
    learning.progress[0].fill(true);
    learning.charge = 21.5;
    let folder = s.dir.0.join("stände");
    saves::write_slot(&folder, saves::Mode::Outage, Slot::Number(place), &game).unwrap();
}

#[test]
fn saving_and_loading_brings_everything_back() {
    let mut s = Play::new("laden", true);
    advanced_save(&mut s, 3);
    s.choose(Action::Load(3));
    assert!(s.message().starts_with("Geladen"), "{}", s.message());
    s.resume();
    // Fly, switch, type without saving.
    s.app.world_mut().resource_mut::<Game>().voyage().toggle_pause();
    s.app.world_mut().resource_mut::<Game>().voyage().toggle_pause();
    s.typed("// gemerkt\n");
    s.tap(KeyCode::KeyM, character("m"));
    s.fly(20);
    s.esc();
    let (flight, learning, code) = (s.flight(), s.learning(), s.text());
    let view = s.app.world().resource::<ScreenState>().0.view;
    s.choose(Action::Save(1));
    assert!(s.message().starts_with("Gespeichert"), "{}", s.message());

    s.resume();
    s.typed("// spaeter\n");
    let file = s.program_file();
    fs::write(&file, "// anders\n").unwrap();
    s.app.world_mut().resource_mut::<Game>().voyage().toggle_pause();
    s.fly(20);
    s.esc();
    let (later_flight, later_code) = (s.flight(), s.text());
    assert_ne!(later_flight, flight);

    s.choose(Action::Load(1));
    assert!(s.open(), "stays open");
    assert_eq!(s.flight(), flight);
    assert_eq!(s.text(), code);
    assert_eq!(s.learning(), learning);
    assert_eq!(s.app.world().resource::<ScreenState>().0.view, view);
    // It does not go on until everything is compiled.
    s.esc();
    assert!(s.open() && s.menu().waiting);
    s.compiled();
    assert_eq!(s.flight()["systems"], flight["systems"]);

    // What was there before is in the automatic slot.
    s.choose(Action::Load(0));
    assert_eq!(s.flight(), later_flight);
    assert_eq!(s.text(), later_code);
    s.choose(Action::Load(0));
    assert_eq!(s.flight(), flight, "the automatic slot swaps");
    assert_eq!(s.text(), code);
}

#[test]
fn a_fresh_start_erases_the_code_but_keeps_the_saves() {
    let mut s = Play::new("neustart", true);
    let template = s.text();
    s.typed("// mein Code\n");
    fs::write(s.program_file(), "// mein Code\n").unwrap();
    s.fly(5);
    s.esc();
    s.choose(Action::Save(2));
    s.app.world_mut().resource_mut::<Game>().voyage().toggle_pause();
    s.choose(Action::Restart);
    assert!(s.open() && !s.message().is_empty());
    assert_eq!(s.text(), template);
    assert_eq!(fs::read_to_string(s.program_file()).unwrap(), template);
    assert_eq!(s.flight(), fresh_voyage(true, ShipId::Kestrel).unwrap().to_json().unwrap());
    assert!(!s.paused());
    assert!(matches!(s.slot(true, Slot::Number(2)), SlotState::Used(_)));
    assert!(matches!(s.slot(true, Slot::Auto), SlotState::Empty), "no backup along the way");
}

#[test]
fn a_broken_save_changes_nothing() {
    let mut s = Play::new("kaputt", true);
    s.typed("// bleibt\n");
    s.choose(Action::Save(1));
    let SlotState::Used(good) = s.slot(true, Slot::Number(1)) else { panic!() };
    let folder = s.dir.0.join("stände");
    let mut bad = (*good).clone();
    bad.flight = Some(json!({ "version": 1 }));
    saves::write_slot(&folder, saves::Mode::Outage, Slot::Number(2), &bad).unwrap();
    for entry in fs::read_dir(&folder).unwrap() {
        let path = entry.unwrap().path();
        if path.to_string_lossy().ends_with("-1.json") {
            fs::write(path, "{").unwrap();
        }
    }
    let (flight, code) = (s.flight(), s.text());
    for place in [1, 2, 4] {
        s.choose(Action::Load(place));
        assert!(s.message().starts_with("Nicht geladen"), "{place}: {}", s.message());
        assert_eq!(s.flight(), flight, "{place}");
        assert_eq!(s.text(), code, "{place}");
        assert!(matches!(s.slot(true, Slot::Auto), SlotState::Empty), "{place}");
    }
}

#[test]
fn programs_that_cannot_be_read_stop_saving_and_loading() {
    let mut s = Play::new("unlesbar", true);
    s.choose(Action::Save(1));
    let file = s.program_file();
    fs::remove_file(&file).unwrap();
    fs::create_dir(&file).unwrap();
    s.choose(Action::Save(2));
    assert!(s.message().starts_with("Nicht gespeichert"), "{}", s.message());
    assert!(matches!(s.slot(true, Slot::Number(2)), SlotState::Empty));
    let flight = s.flight();
    s.choose(Action::Load(1));
    assert!(s.message().starts_with("Nicht geladen"), "{}", s.message());
    assert_eq!(s.flight(), flight);
    // Quitting then asks.
    s.choose(Action::Open(Page::Main));
    s.choose(Action::Quit);
    assert_eq!(s.page(), Page::QuitFailed);
    assert!(s.app.world().resource::<Messages<AppExit>>().is_empty());
    s.choose(Action::ForceQuit);
    assert!(!s.app.world().resource::<Messages<AppExit>>().is_empty());
}

#[test]
fn closing_the_window_saves_only_what_is_worth_keeping() {
    // Untouched learning mode: nothing.
    let mut s = Play::new("unberuehrt", true);
    s.app.world_mut().write_message(AppExit::Success);
    s.app.update();
    assert!(matches!(s.slot(true, Slot::Auto), SlotState::Empty));
    // With own code.
    let mut s = Play::new("beruehrt", true);
    s.typed("// meins\n");
    s.app.world_mut().write_message(AppExit::Success);
    s.app.update();
    assert!(matches!(s.slot(true, Slot::Auto), SlotState::Used(_)));
    // Free game: only after a minute of flight or a change.
    let mut s = Play::new("frei-neu", false);
    s.app.world_mut().write_message(AppExit::Success);
    s.app.update();
    assert!(matches!(s.slot(false, Slot::Auto), SlotState::Empty));
    let mut s = Play::new("frei", false);
    s.tap(KeyCode::KeyN, character("n"));
    s.choose(Action::Quit);
    assert!(!s.app.world().resource::<Messages<AppExit>>().is_empty());
    assert!(matches!(s.slot(false, Slot::Auto), SlotState::Used(_)));
}

#[test]
fn quitting_without_another_frame_still_saves() {
    // This is how Cmd+Q ends on the Mac: the world is only torn down.
    let mut s = Play::new("cmdq", true);
    s.typed("// meins\n");
    s.app.world_mut().resource_mut::<LastState>().taken = None;
    s.app.update();
    assert!(matches!(s.slot(true, Slot::Auto), SlotState::Empty));
    s.app.world_mut().clear_all();
    assert!(matches!(s.slot(true, Slot::Auto), SlotState::Used(_)));
}

#[test]
fn a_chosen_chapter_never_saves_on_its_own() {
    let dir = Folder::new("kapitel");
    let mut s = Play { app: build(&dir.0, true, Some(2)), dir };
    s.typed("// meins\n");
    s.app.world_mut().write_message(AppExit::Success);
    s.app.update();
    assert!(matches!(s.slot(true, Slot::Auto), SlotState::Empty));
}

#[test]
fn a_destroyed_ship_is_saved_without_a_flight() {
    let mut s = Play::new("frei-laden", false);
    s.fly(10);
    s.esc();
    let flight = s.flight();
    s.choose(Action::Save(1));
    let folder = s.dir.0.join("stände");
    let SlotState::Used(mut game) = s.slot(false, Slot::Number(1)) else { panic!() };
    game.flight = None;
    saves::write_slot(&folder, saves::Mode::Free, Slot::Number(2), &game).unwrap();
    s.app.world_mut().resource_mut::<Game>().voyage().toggle_manual();
    s.choose(Action::Load(1));
    assert_eq!(s.flight(), flight);
    s.choose(Action::Load(2));
    assert_eq!(s.flight(), fresh_voyage(false, ShipId::Kestrel).unwrap().to_json().unwrap());
}

#[test]
fn settings_are_applied_and_saved() {
    let mut s = Play::new("einstellen", false);
    let camera = s.app.world_mut().spawn((ShipCamera, Msaa::Sample4)).id();
    let map = s.app.world_mut().spawn((MapCamera, Msaa::Sample4)).id();
    let window = s.app.world_mut().spawn(Window::default()).id();
    s.choose(Action::Open(Page::Settings));
    for entry in [Entry::Fullscreen, Entry::Vsync, Entry::Antialiasing] {
        s.choose(Action::Step(entry, true));
    }
    s.app.update();
    let settings = s.app.world().resource::<Options>().settings.clone();
    let loaded = mission::settings::Settings::load(&s.dir.0.join("einstellungen.json"));
    assert_eq!(loaded, settings);
    let world = s.app.world();
    let window = world.get::<Window>(window).unwrap();
    assert!(!matches!(window.mode, bevy::window::WindowMode::Windowed));
    assert_eq!(window.present_mode, bevy::window::PresentMode::AutoNoVsync);
    for camera in [camera, map] {
        assert_ne!(*world.get::<Msaa>(camera).unwrap(), Msaa::Sample4);
    }
    assert_eq!(s.app.world().resource::<ScreenState>().0.view, ViewKind::Ship);
}

#[test]
fn code_that_does_not_compile_does_not_lock_the_menu() {
    let mut s = Play::new("fehler", true);
    fs::write(s.program_file(), "das ist kein Rust\n").unwrap();
    s.compiled();
    s.choose(Action::Save(1));
    s.choose(Action::Load(1));
    assert!(s.message().starts_with("Geladen"), "{}", s.message());
    s.compiled();
    s.esc();
    assert!(!s.open());
}

#[test]
fn the_hint_and_the_buttons_work_with_the_mouse() {
    let mut s = Play::new("maus", false);
    s.app.world_mut().spawn((MenuHint, Interaction::Pressed));
    s.app.update();
    assert!(s.open());
    // Row 3 of the main page: settings.
    s.app.world_mut().spawn((Cell(3, 0), Interaction::Pressed));
    s.app.update();
    assert_eq!(s.page(), Page::Settings);
}

#[test]
fn switching_the_language_keeps_progress_and_flight_and_waits_for_the_templates() {
    let dir = Folder::new("sprache");
    let app = build(&dir.0, true, Some(3));
    let mut s = Play { app, dir };
    s.compiled();
    let attitude = bord::System::Attitude.chapter();
    let file = s.dir.0.join("programme").join(attitude.file);
    let own = s.dir.0.join("programme").join(bord::System::ManualControl.chapter().file);
    let mine = format!("{}// meins\n", fs::read_to_string(&own).unwrap());
    fs::write(&own, &mine).unwrap();
    s.fly(10);
    s.compiled();
    s.choose(Action::Open(Page::Settings));
    let (flight, progress) = (s.flight(), s.learning().progress);
    // In tests the language holds per thread; the menu runs in this one.
    lang::with(lang::Lang::English, || s.choose(Action::Step(Entry::Language, true)));
    assert_eq!(fs::read_to_string(&file).unwrap(), attitude.template.en);
    assert_eq!(fs::read_to_string(&own).unwrap(), mine, "own code stays");
    assert!(s.menu().waiting, "compile first, then resume");
    s.choose(Action::Resume);
    assert!(s.open());
    s.compiled();
    assert_eq!(s.learning().progress, progress);
    assert_eq!(s.flight(), flight);
    let saved = fs::read_to_string(s.dir.0.join("einstellungen.json")).unwrap();
    assert!(saved.contains(r#""language":"en""#), "{saved}");
}

#[test]
fn a_forced_language_is_only_saved_once_the_player_switches() {
    let dir = Folder::new("erzwungen");
    let path = dir.0.join("e.json");
    let mut options = Options::in_file(Some(path.clone()));
    options.force(lang::Lang::English);
    assert_eq!(options.settings.language, lang::Lang::English);
    let saved = || mission::settings::Settings::load(&path);
    assert_eq!(options.change(|s| s.vsync = false), None);
    assert_eq!((saved().language, saved().vsync), (lang::Lang::German, false));
    options.change(|s| s.step(Entry::Language, true));
    options.change(|s| s.step(Entry::Language, true));
    assert_eq!(saved().language, lang::Lang::English, "chosen by the player");
}

#[test]
fn shift_g_switches_the_arrows_while_docking() {
    let mut s = Play::new("arrows", false);
    let point = |s: &mut Play| {
        s.down(KeyCode::ShiftLeft, Key::Shift);
        s.tap(KeyCode::KeyG, Key::Character("G".into()));
        s.up(KeyCode::ShiftLeft, Key::Shift);
    };
    let arrows = |s: &Play| s.app.world().resource::<Options>().settings.arrows;
    let file = |s: &Play| Settings::load(&s.dir.0.join("einstellungen.json")).arrows;
    // Outside docking mode the key does nothing.
    point(&mut s);
    assert!(arrows(&s));

    s.tap(KeyCode::KeyG, Key::Character("g".into()));
    let flight = |s: &mut Play| {
        let mut game = s.app.world_mut().resource_mut::<Game>();
        let translate = game.voyage().vessel().input().translate;
        assert!(game.voyage().approach().is_some());
        let view = s.app.world().resource::<ShipView>();
        (translate, view.orbit, view.mode, view.dock)
    };
    let before = flight(&mut s);
    point(&mut s);
    assert!(!arrows(&s) && !file(&s));
    assert_eq!(flight(&mut s), before);
    point(&mut s);
    assert!(arrows(&s) && file(&s));

    // Not behind the menu, in the map or in the hatch view.
    s.esc();
    point(&mut s);
    s.esc();
    s.tap(KeyCode::Digit2, Key::Character("2".into()));
    point(&mut s);
    s.tap(KeyCode::Digit1, Key::Character("1".into()));
    s.tap(KeyCode::Digit1, Key::Character("1".into()));
    assert_eq!(s.app.world().resource::<ShipView>().mode, CameraMode::Hatch);
    point(&mut s);
    assert!(arrows(&s) && file(&s));
}

#[test]
fn esc_closes_the_list_of_destinations_and_only_that() {
    use mission::picker::{Hit, Press};
    let mut s = Play::new("liste", false);
    s.app.insert_resource(Dropdown::default());
    let opened = s.app.world_mut().resource_mut::<Dropdown>().0.press(Hit::Button, ViewKind::Ship);
    assert_eq!(opened, Press::Taken);
    s.esc();
    assert!(!s.app.world().resource::<Dropdown>().0.is_open());
    assert!(!s.open(), "Esc did its work on the list");
    s.esc();
    assert!(s.open());
}
