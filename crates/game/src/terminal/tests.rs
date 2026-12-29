//! Echte Tastennachrichten durch Bevys Eingabesysteme, ohne Fenster: Was
//! erreicht das Schiff, was den Text?

use super::*;
use crate::{
    Game, ShipView, View, input as control_of, keymap::tests::print_count, outage::Outage,
};
use bevy::input::{InputPlugin, mouse::MouseButtonInput};
use mission::{Flight, FlightConfig, MapView, Voyage};
use sim::{Body, Mode, Vec3, time::from_date};
use std::{
    fs,
    path::PathBuf,
    sync::Mutex,
    thread,
    time::{Duration, Instant},
};

struct Play {
    app: App,
    folder: PathBuf,
}

impl Play {
    fn new(name: &str) -> Self {
        let folder =
            std::env::temp_dir().join(format!("flipburn-terminal-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        let config = FlightConfig { date: from_date(2035, 9, 10), g: 0.3, destination: Body::Mars };
        let mut voyage = Voyage::new(Flight::new(config).unwrap());
        voyage.start_outage();
        let map = MapView { center: Vec3::ZERO, metres_per_pixel: 1.0 };
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, InputPlugin))
            .insert_resource(Game(Mutex::new(voyage)))
            .insert_resource(View { map, focus: None, drag: None })
            .insert_resource(ShipView::default())
            .insert_resource(ScreenState::default())
            .insert_resource(Outage::in_folder(folder.clone()));
        add_input(&mut app);
        app.add_systems(
            Update,
            (control_of::keys, control_of::steering, crate::outage::connect).chain(),
        );
        app.update();
        Self { app, folder }
    }

    fn send_text(&mut self, event: KeyboardInput) {
        self.app.world_mut().write_message(event);
    }

    fn down(&mut self, code: KeyCode, key: Key, text: Option<&str>) {
        self.send_text(print_count(code, key, text));
        self.app.update();
    }

    fn repeated(&mut self, code: KeyCode, c: &str) {
        let mut event = print_count(code, Key::Character(c.into()), Some(c));
        event.repeat = true;
        self.send_text(event);
        self.app.update();
    }

    fn up(&mut self, code: KeyCode) {
        let mut event = print_count(code, Key::Shift, None);
        event.state = ButtonState::Released;
        self.send_text(event);
        self.app.update();
    }

    fn type_text(&mut self, code: KeyCode, c: &str) {
        self.down(code, Key::Character(c.into()), Some(c));
        self.up(code);
    }

    fn esc(&mut self) {
        self.down(KeyCode::Escape, Key::Escape, Some("\u{1b}"));
        self.up(KeyCode::Escape);
    }

    /// Öffnen und an den Anfang des Texts.
    fn open_at_top(&mut self) {
        self.type_text(KeyCode::Period, ".");
        let mut outage = self.app.world_mut().resource_mut::<Outage>();
        outage.state().tab_mut().document.editor.move_cursor(bord::Motion::TextStart, false);
    }

    fn open_task(&self) -> bool {
        self.app.world().resource::<Terminal>().open
    }

    fn text(&mut self) -> String {
        self.app.world_mut().resource_mut::<Outage>().state().tab_mut().document.editor.text()
    }

    /// Alles, was das Schiff oder die Anzeige von Tasten merken würde.
    fn snapshot(&mut self) -> (Mode, bool, ViewKind, bool, bool, bool) {
        let screen = self.app.world().resource::<ScreenState>().0;
        let mut game = self.app.world_mut().resource_mut::<Game>();
        let v = game.voyage();
        (
            v.mode(),
            v.clock().is_paused(),
            screen.view,
            screen.help,
            v.assist().is_some(),
            v.journey() == 0,
        )
    }

    fn pressed_keys(&self) -> usize {
        self.app.world().resource::<ButtonInput<KeyCode>>().get_pressed().count()
    }
}

impl Drop for Play {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.folder);
    }
}

#[test]
fn the_point_opens_without_writing_a_point() {
    let mut s = Play::new("punkt");
    let before_code = s.text();
    s.down(KeyCode::Period, Key::Character(".".into()), Some("."));
    assert!(s.open_task());
    s.repeated(KeyCode::Period, ".");
    s.repeated(KeyCode::Period, ".");
    assert_eq!(s.text(), before_code);
    s.up(KeyCode::Period);
    let mut outage = s.app.world_mut().resource_mut::<Outage>();
    outage.state().tab_mut().document.editor.move_cursor(bord::Motion::TextStart, false);
    // Losgelassen und neu gedrückt ist es ein Punkt wie jeder andere.
    s.type_text(KeyCode::Period, ".");
    s.type_text(KeyCode::KeyR, "r");
    assert_eq!(s.text(), format!(".r{before_code}"));
    s.esc();
    assert!(!s.open_task());
    // Schließen behält den Text, Öffnen auch.
    s.type_text(KeyCode::Period, ".");
    assert_eq!(s.text(), format!(".r{before_code}"));
}

#[test]
fn keys_stay_in_the_terminal() {
    let mut s = Play::new("sperre");
    let quiet = s.snapshot();
    s.open_at_top();
    let before_code = s.text();
    for (code, c) in [
        (KeyCode::KeyM, "m"),
        (KeyCode::Digit0, "0"),
        (KeyCode::Digit2, "2"),
        (KeyCode::KeyT, "t"),
        (KeyCode::Digit5, "5"),
        (KeyCode::KeyH, "h"),
        (KeyCode::KeyR, "r"),
        (KeyCode::KeyW, "w"),
    ] {
        s.type_text(code, c);
        assert_eq!(s.snapshot(), quiet, "{c}");
    }
    s.down(KeyCode::Space, Key::Space, Some(" "));
    assert_eq!((s.snapshot(), s.pressed_keys()), (quiet, 0));
    s.up(KeyCode::Space);
    assert_eq!(s.text(), format!("m02t5hrw {before_code}"));
    // Getippt und im selben Bild geschlossen.
    s.send_text(print_count(KeyCode::KeyM, Key::Character("m".into()), Some("m")));
    s.send_text(print_count(KeyCode::Escape, Key::Escape, None));
    s.app.update();
    assert!(!s.open_task());
    assert_eq!((s.snapshot(), s.pressed_keys()), (quiet, 0));
}

#[test]
fn held_keys_neither_stick_nor_fire_after_closing() {
    let mut s = Play::new("hold");
    let quiet = s.snapshot();
    // Beim Öffnen gehalten.
    s.down(KeyCode::KeyW, Key::Character("w".into()), Some("w"));
    assert_eq!(s.pressed_keys(), 1);
    s.type_text(KeyCode::Period, ".");
    assert_eq!(s.pressed_keys(), 0);
    // Weiter gehalten über das Schließen: erst nach dem Loslassen wieder gültig.
    s.esc();
    for _ in 0..3 {
        s.repeated(KeyCode::KeyW, "w");
        assert_eq!(s.pressed_keys(), 0);
    }
    s.up(KeyCode::KeyW);
    s.down(KeyCode::KeyW, Key::Character("w".into()), Some("w"));
    assert_eq!(s.pressed_keys(), 1);
    s.up(KeyCode::KeyW);

    // Im Terminal gedrückt und beim Schließen noch unten.
    s.type_text(KeyCode::Period, ".");
    s.down(KeyCode::Space, Key::Space, Some(" "));
    s.esc();
    let mut again_at = print_count(KeyCode::Space, Key::Space, Some(" "));
    again_at.repeat = true;
    s.send_text(again_at);
    s.app.update();
    assert_eq!((s.snapshot(), s.pressed_keys()), (quiet, 0));
    s.up(KeyCode::Space);
    s.down(KeyCode::Space, Key::Space, Some(" "));
    assert!(s.snapshot().1, "danach wirkt die Leertaste wieder");
}

#[test]
fn the_save_shortcut_writes_the_file_and_reloads_the_board_computer() {
    let mut s = Play::new("speichern");
    let generation = |s: &mut Play| {
        let mut outage = s.app.world_mut().resource_mut::<Outage>();
        outage.state().tab().computer.as_ref().unwrap().generation()
    };
    let wait_for = |s: &mut Play, expected| {
        let start = Instant::now();
        while generation(s) < expected {
            assert!(start.elapsed() < Duration::from_secs(60), "nicht neu geladen");
            thread::sleep(Duration::from_millis(10));
            s.app.update();
        }
    };
    wait_for(&mut s, 1);
    s.open_at_top();
    for c in ["/", "/", "x"] {
        s.type_text(KeyCode::KeyX, c);
    }
    s.down(KeyCode::Enter, Key::Enter, Some("\r"));
    s.up(KeyCode::Enter);
    let main_part = if cfg!(target_os = "macos") {
        (KeyCode::SuperLeft, Key::Super)
    } else {
        (KeyCode::ControlLeft, Key::Control)
    };
    s.down(main_part.0, main_part.1, None);
    s.down(KeyCode::KeyS, Key::Character("s".into()), None);
    let document = fs::read_to_string(s.folder.join("emergency_power.rs")).unwrap();
    assert!(document.starts_with("//x\n"), "{document}");
    s.up(KeyCode::KeyS);
    s.up(main_part.0);
    wait_for(&mut s, 2);
    assert!(s.open_task());
    assert!(!s.app.world_mut().resource_mut::<Outage>().state().tab().document.is_unsaved());
}

impl Play {
    /// Cmd bzw. Strg und eine Taste.
    fn shortcut(&mut self, code: KeyCode, c: &str) {
        let main_part = if cfg!(target_os = "macos") {
            (KeyCode::SuperLeft, Key::Super)
        } else {
            (KeyCode::ControlLeft, Key::Control)
        };
        self.down(main_part.0, main_part.1, None);
        self.down(code, Key::Character(c.into()), None);
        self.up(code);
        self.up(main_part.0);
    }

    fn key_down(&mut self, code: KeyCode, key: Key) {
        self.down(code, key, None);
        self.up(code);
    }

    fn type_words(&mut self, text: &str) {
        for c in text.chars() {
            if c == ' ' {
                self.key_down(KeyCode::Space, Key::Space);
            } else {
                self.type_text(KeyCode::KeyM, &c.to_string());
            }
        }
    }

    fn terminal(&self) -> &Terminal {
        self.app.world().resource::<Terminal>()
    }

    fn history(&self, system: System) -> String {
        let lines = self.terminal().talk.lines(system, 500);
        lines.into_iter().map(|z| z.text + "\n").collect()
    }
}

#[test]
fn a_question_never_reaches_code_or_ship() {
    let mut s = Play::new("frage");
    let quiet = s.snapshot();
    s.open_at_top();
    let code = s.text();
    assert!(!s.terminal().asking);
    s.shortcut(KeyCode::KeyE, "e");
    assert!(s.terminal().asking);
    // Alles, was außerhalb das Schiff steuert, ist hier nur ein Buchstabe.
    s.type_words("m02t5 hrwq");
    s.key_down(KeyCode::Tab, Key::Tab);
    for (key, name) in [
        (KeyCode::ArrowUp, Key::ArrowUp),
        (KeyCode::ArrowDown, Key::ArrowDown),
        (KeyCode::Home, Key::Home),
        (KeyCode::Delete, Key::Delete),
        (KeyCode::End, Key::End),
        (KeyCode::Backspace, Key::Backspace),
        (KeyCode::ArrowLeft, Key::ArrowLeft),
    ] {
        s.key_down(key, name);
    }
    s.type_words("x");
    for c in ["a", "z", "y", "x"] {
        s.shortcut(KeyCode::KeyA, c);
    }
    assert_eq!(s.terminal().talk.input(), "02t5 hrxw");
    assert_eq!((s.text(), s.snapshot(), s.pressed_keys()), (code.clone(), quiet, 0));

    // Enter fragt und leert die Zeile.
    s.key_down(KeyCode::Enter, Key::Enter);
    assert_eq!(s.terminal().talk.input(), "");
    assert!(s.history(System::EmergencyPower).starts_with("02t5 hrxw\n"));
    assert_eq!((s.text(), s.snapshot()), (code.clone(), quiet));

    // Esc geht erst zum Code, dann erst zu.
    s.esc();
    assert!(s.open_task() && !s.terminal().asking);
    s.type_words("k");
    assert_eq!(s.text(), format!("k{code}"));
    s.shortcut(KeyCode::KeyE, "e");
    s.shortcut(KeyCode::KeyE, "e");
    assert!(!s.terminal().asking);
    s.shortcut(KeyCode::KeyE, "e");
    s.esc();
    s.esc();
    assert!(!s.open_task());
    // Beim Öffnen wieder im Code, der Verlauf ist noch da.
    s.type_text(KeyCode::Period, ".");
    assert!(!s.terminal().asking);
    assert!(s.history(System::EmergencyPower).starts_with("02t5 hrxw\n"));
}

#[test]
fn saving_and_dead_keys_work_from_the_question() {
    let mut s = Play::new("frage-speichern");
    s.open_at_top();
    s.type_words("//y");
    s.key_down(KeyCode::Enter, Key::Enter);
    let code = s.text();
    s.shortcut(KeyCode::KeyE, "e");
    s.app
        .world_mut()
        .write_message(Ime::Commit { window: Entity::PLACEHOLDER, value: "â".into() });
    s.app.update();
    s.shortcut(KeyCode::KeyS, "s");
    let document = fs::read_to_string(s.folder.join("emergency_power.rs")).unwrap();
    assert!(document.starts_with("//y\n"), "{document}");
    assert_eq!((s.text(), s.terminal().talk.input()), (code, "â".into()));
    assert!(s.terminal().asking);
}

#[test]
fn a_pending_question_of_the_terminal_comes_first() {
    let mut s = Play::new("vorrang");
    s.open_at_top();
    s.app.world_mut().resource_mut::<Terminal>().question = true;
    s.shortcut(KeyCode::KeyE, "e");
    assert!(!s.terminal().asking);
    s.esc();
    assert!(s.open_task() && !s.terminal().question);
}

#[test]
fn another_tab_starts_in_the_code_and_keeps_its_own_history() {
    let mut s = Play::new("reiter");
    s.app.insert_resource(Outage::with_chapter(s.folder.clone(), Some(2)));
    s.app.add_systems(Update, pointer);
    s.app.update();
    s.type_text(KeyCode::Period, ".");
    s.shortcut(KeyCode::KeyE, "e");
    s.type_words("mut");
    s.key_down(KeyCode::Enter, Key::Enter);
    let button_of = Knob::TabButton(System::EmergencyPower);
    s.app.world_mut().spawn((Interaction::Pressed, button_of));
    s.app.update();
    assert!(!s.terminal().asking);
    assert_eq!(s.history(System::EmergencyPower), "");
    assert!(s.history(System::ManualControl).starts_with("mut\n"));
}

#[test]
fn a_click_decides_where_to_type() {
    let mut s = Play::new("klick");
    s.app.add_systems(Update, pointer);
    let window_of = s.app.world_mut().spawn(Window::default()).id();
    s.open_at_top();
    let rect = |x: f64| Rect { min: [x, 0.0], size: [200.0, 200.0] };
    let desk = layout::Desk {
        panel: rect(0.0),
        tabs: Vec::new(),
        head: rect(0.0),
        editor: rect(0.0),
        info: rect(0.0),
        buttons: Vec::new(),
        font: 12.0,
        button_font: 11.0,
        text: 1.0,
    };
    let chat = Some(rect(400.0));
    let plan = Plan { desk, text_x: 0.0, cw: 8.0, lh: 16.0, chat, overlay: false };
    s.app.world_mut().resource_mut::<Terminal>().plan = Some(plan);
    let code = s.text();
    let click_at = |s: &mut Play, x: f32| {
        let mut window = s.app.world_mut().get_mut::<Window>(window_of).unwrap();
        window.set_cursor_position(Some(Vec2::new(x, 50.0)));
        for state in [ButtonState::Pressed, ButtonState::Released] {
            let button = MouseButton::Left;
            s.app.world_mut().write_message(MouseButtonInput { button, state, window: window_of });
            s.app.update();
        }
    };
    click_at(&mut s, 500.0);
    assert!(s.terminal().asking);
    click_at(&mut s, 100.0);
    assert!(!s.terminal().asking);
    assert_eq!(s.text(), code);
}

#[test]
fn the_buttons_fit_in_both_languages() {
    use lang::Lang;
    use mission::layout::{Layout, Readouts};
    let folder = std::env::temp_dir().join(format!("flipburn-knoepfe-{}", std::process::id()));
    let mut state = Outage::with_chapter(folder.clone(), Some(5));
    let state = state.state();
    for language in Lang::ALL {
        lang::with(language, || {
            let length = |k| label(k, state, false, false).chars().count();
            let mut foot: Vec<usize> = FOOT.into_iter().map(length).collect();
            foot.push(to_code().len());
            let tabs: Vec<usize> =
                System::ALL.map(Knob::TabButton).into_iter().map(length).collect();
            let actions: Vec<usize> = [Knob::Need, Knob::Explain, Knob::AskTip, Knob::Trick]
                .into_iter()
                .map(length)
                .collect();
            for window in [[1280.0, 720.0], [1920.0, 1080.0], [800.0, 900.0], [640.0, 360.0]] {
                let l = Layout::new(window);
                let desk = l.desk(&foot, &tabs);
                let fits = |n: usize, width: f64, font: f64| 0.6 * font * n as f64 <= width + 0.5;
                for (&n, r) in foot.iter().zip(&desk.buttons) {
                    assert!(fits(n, r.size[0], desk.button_font), "{n} {r:?} {window:?}");
                }
                for (&n, r) in tabs.iter().zip(&desk.tabs) {
                    assert!(fits(n, r.size[0], desk.button_font), "{n} {r:?} {window:?}");
                }
                let area = l.talk(0.0, Readouts::Engine).unwrap_or_else(|| desk.over());
                let t = l.talk_parts(area, &[], &[], &actions);
                for (&n, r) in actions.iter().zip(&t.actions) {
                    assert!(fits(n, r.size[0], t.button_font), "{n} {r:?} {window:?}");
                }
            }
        });
    }
    let _ = fs::remove_dir_all(folder);
}
