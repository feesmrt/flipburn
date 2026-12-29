//! Echte Tastennachrichten durch Bevys Eingabesysteme, ohne Fenster: Was
//! erreicht das Schiff, was den Text?

use super::*;
use crate::{Game, ShipView, View, input as steuer, keymap::tests::druck, outage::Outage};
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

struct Spiel {
    app: App,
    ordner: PathBuf,
}

impl Spiel {
    fn neu(name: &str) -> Self {
        let ordner =
            std::env::temp_dir().join(format!("flipburn-terminal-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&ordner);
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
            .insert_resource(Outage::in_folder(ordner.clone()));
        add_input(&mut app);
        app.add_systems(Update, (steuer::keys, steuer::steering, crate::outage::connect).chain());
        app.update();
        Self { app, ordner }
    }

    fn sende(&mut self, event: KeyboardInput) {
        self.app.world_mut().write_message(event);
    }

    fn runter(&mut self, code: KeyCode, key: Key, text: Option<&str>) {
        self.sende(druck(code, key, text));
        self.app.update();
    }

    fn wiederholt(&mut self, code: KeyCode, c: &str) {
        let mut event = druck(code, Key::Character(c.into()), Some(c));
        event.repeat = true;
        self.sende(event);
        self.app.update();
    }

    fn hoch(&mut self, code: KeyCode) {
        let mut event = druck(code, Key::Shift, None);
        event.state = ButtonState::Released;
        self.sende(event);
        self.app.update();
    }

    fn tippe(&mut self, code: KeyCode, c: &str) {
        self.runter(code, Key::Character(c.into()), Some(c));
        self.hoch(code);
    }

    fn esc(&mut self) {
        self.runter(KeyCode::Escape, Key::Escape, Some("\u{1b}"));
        self.hoch(KeyCode::Escape);
    }

    /// Öffnen und an den Anfang des Texts.
    fn oeffne_oben(&mut self) {
        self.tippe(KeyCode::Period, ".");
        let mut outage = self.app.world_mut().resource_mut::<Outage>();
        outage.state().tab_mut().datei.editor.bewege(bord::Bewegung::Anfang, false);
    }

    fn offen(&self) -> bool {
        self.app.world().resource::<Terminal>().open
    }

    fn text(&mut self) -> String {
        self.app.world_mut().resource_mut::<Outage>().state().tab_mut().datei.editor.text()
    }

    /// Alles, was das Schiff oder die Anzeige von Tasten merken würde.
    fn lage(&mut self) -> (Mode, bool, ViewKind, bool, bool, bool) {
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

    fn gedrueckt(&self) -> usize {
        self.app.world().resource::<ButtonInput<KeyCode>>().get_pressed().count()
    }
}

impl Drop for Spiel {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.ordner);
    }
}

#[test]
fn the_point_opens_without_writing_a_point() {
    let mut s = Spiel::neu("punkt");
    let vorher = s.text();
    s.runter(KeyCode::Period, Key::Character(".".into()), Some("."));
    assert!(s.offen());
    s.wiederholt(KeyCode::Period, ".");
    s.wiederholt(KeyCode::Period, ".");
    assert_eq!(s.text(), vorher);
    s.hoch(KeyCode::Period);
    let mut outage = s.app.world_mut().resource_mut::<Outage>();
    outage.state().tab_mut().datei.editor.bewege(bord::Bewegung::Anfang, false);
    // Losgelassen und neu gedrückt ist es ein Punkt wie jeder andere.
    s.tippe(KeyCode::Period, ".");
    s.tippe(KeyCode::KeyR, "r");
    assert_eq!(s.text(), format!(".r{vorher}"));
    s.esc();
    assert!(!s.offen());
    // Schließen behält den Text, Öffnen auch.
    s.tippe(KeyCode::Period, ".");
    assert_eq!(s.text(), format!(".r{vorher}"));
}

#[test]
fn keys_stay_in_the_terminal() {
    let mut s = Spiel::neu("sperre");
    let ruhe = s.lage();
    s.oeffne_oben();
    let vorher = s.text();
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
        s.tippe(code, c);
        assert_eq!(s.lage(), ruhe, "{c}");
    }
    s.runter(KeyCode::Space, Key::Space, Some(" "));
    assert_eq!((s.lage(), s.gedrueckt()), (ruhe, 0));
    s.hoch(KeyCode::Space);
    assert_eq!(s.text(), format!("m02t5hrw {vorher}"));
    // Getippt und im selben Bild geschlossen.
    s.sende(druck(KeyCode::KeyM, Key::Character("m".into()), Some("m")));
    s.sende(druck(KeyCode::Escape, Key::Escape, None));
    s.app.update();
    assert!(!s.offen());
    assert_eq!((s.lage(), s.gedrueckt()), (ruhe, 0));
}

#[test]
fn held_keys_neither_stick_nor_fire_after_closing() {
    let mut s = Spiel::neu("halten");
    let ruhe = s.lage();
    // Beim Öffnen gehalten.
    s.runter(KeyCode::KeyW, Key::Character("w".into()), Some("w"));
    assert_eq!(s.gedrueckt(), 1);
    s.tippe(KeyCode::Period, ".");
    assert_eq!(s.gedrueckt(), 0);
    // Weiter gehalten über das Schließen: erst nach dem Loslassen wieder gültig.
    s.esc();
    for _ in 0..3 {
        s.wiederholt(KeyCode::KeyW, "w");
        assert_eq!(s.gedrueckt(), 0);
    }
    s.hoch(KeyCode::KeyW);
    s.runter(KeyCode::KeyW, Key::Character("w".into()), Some("w"));
    assert_eq!(s.gedrueckt(), 1);
    s.hoch(KeyCode::KeyW);

    // Im Terminal gedrückt und beim Schließen noch unten.
    s.tippe(KeyCode::Period, ".");
    s.runter(KeyCode::Space, Key::Space, Some(" "));
    s.esc();
    let mut wieder = druck(KeyCode::Space, Key::Space, Some(" "));
    wieder.repeat = true;
    s.sende(wieder);
    s.app.update();
    assert_eq!((s.lage(), s.gedrueckt()), (ruhe, 0));
    s.hoch(KeyCode::Space);
    s.runter(KeyCode::Space, Key::Space, Some(" "));
    assert!(s.lage().1, "danach wirkt die Leertaste wieder");
}

#[test]
fn the_save_shortcut_writes_the_file_and_reloads_the_board_computer() {
    let mut s = Spiel::neu("speichern");
    let generation = |s: &mut Spiel| {
        let mut outage = s.app.world_mut().resource_mut::<Outage>();
        outage.state().tab().computer.as_ref().unwrap().generation()
    };
    let warte = |s: &mut Spiel, soll| {
        let start = Instant::now();
        while generation(s) < soll {
            assert!(start.elapsed() < Duration::from_secs(60), "nicht neu geladen");
            thread::sleep(Duration::from_millis(10));
            s.app.update();
        }
    };
    warte(&mut s, 1);
    s.oeffne_oben();
    for c in ["/", "/", "x"] {
        s.tippe(KeyCode::KeyX, c);
    }
    s.runter(KeyCode::Enter, Key::Enter, Some("\r"));
    s.hoch(KeyCode::Enter);
    let haupt = if cfg!(target_os = "macos") {
        (KeyCode::SuperLeft, Key::Super)
    } else {
        (KeyCode::ControlLeft, Key::Control)
    };
    s.runter(haupt.0, haupt.1, None);
    s.runter(KeyCode::KeyS, Key::Character("s".into()), None);
    let datei = fs::read_to_string(s.ordner.join("notstrom.rs")).unwrap();
    assert!(datei.starts_with("//x\n"), "{datei}");
    s.hoch(KeyCode::KeyS);
    s.hoch(haupt.0);
    warte(&mut s, 2);
    assert!(s.offen());
    assert!(!s.app.world_mut().resource_mut::<Outage>().state().tab().datei.ungespeichert());
}

impl Spiel {
    /// Cmd bzw. Strg und eine Taste.
    fn kuerzel(&mut self, code: KeyCode, c: &str) {
        let haupt = if cfg!(target_os = "macos") {
            (KeyCode::SuperLeft, Key::Super)
        } else {
            (KeyCode::ControlLeft, Key::Control)
        };
        self.runter(haupt.0, haupt.1, None);
        self.runter(code, Key::Character(c.into()), None);
        self.hoch(code);
        self.hoch(haupt.0);
    }

    fn taste(&mut self, code: KeyCode, key: Key) {
        self.runter(code, key, None);
        self.hoch(code);
    }

    fn schreibe(&mut self, text: &str) {
        for c in text.chars() {
            if c == ' ' {
                self.taste(KeyCode::Space, Key::Space);
            } else {
                self.tippe(KeyCode::KeyM, &c.to_string());
            }
        }
    }

    fn terminal(&self) -> &Terminal {
        self.app.world().resource::<Terminal>()
    }

    fn verlauf(&self, system: System) -> String {
        let zeilen = self.terminal().talk.zeilen(system, 500);
        zeilen.into_iter().map(|z| z.text + "\n").collect()
    }
}

#[test]
fn a_question_never_reaches_code_or_ship() {
    let mut s = Spiel::neu("frage");
    let ruhe = s.lage();
    s.oeffne_oben();
    let code = s.text();
    assert!(!s.terminal().fragen);
    s.kuerzel(KeyCode::KeyE, "e");
    assert!(s.terminal().fragen);
    // Alles, was außerhalb das Schiff steuert, ist hier nur ein Buchstabe.
    s.schreibe("m02t5 hrwq");
    s.taste(KeyCode::Tab, Key::Tab);
    for (key, name) in [
        (KeyCode::ArrowUp, Key::ArrowUp),
        (KeyCode::ArrowDown, Key::ArrowDown),
        (KeyCode::Home, Key::Home),
        (KeyCode::Delete, Key::Delete),
        (KeyCode::End, Key::End),
        (KeyCode::Backspace, Key::Backspace),
        (KeyCode::ArrowLeft, Key::ArrowLeft),
    ] {
        s.taste(key, name);
    }
    s.schreibe("x");
    for c in ["a", "z", "y", "x"] {
        s.kuerzel(KeyCode::KeyA, c);
    }
    assert_eq!(s.terminal().talk.eingabe(), "02t5 hrxw");
    assert_eq!((s.text(), s.lage(), s.gedrueckt()), (code.clone(), ruhe, 0));

    // Enter fragt und leert die Zeile.
    s.taste(KeyCode::Enter, Key::Enter);
    assert_eq!(s.terminal().talk.eingabe(), "");
    assert!(s.verlauf(System::Notstrom).starts_with("02t5 hrxw\n"));
    assert_eq!((s.text(), s.lage()), (code.clone(), ruhe));

    // Esc geht erst zum Code, dann erst zu.
    s.esc();
    assert!(s.offen() && !s.terminal().fragen);
    s.schreibe("k");
    assert_eq!(s.text(), format!("k{code}"));
    s.kuerzel(KeyCode::KeyE, "e");
    s.kuerzel(KeyCode::KeyE, "e");
    assert!(!s.terminal().fragen);
    s.kuerzel(KeyCode::KeyE, "e");
    s.esc();
    s.esc();
    assert!(!s.offen());
    // Beim Öffnen wieder im Code, der Verlauf ist noch da.
    s.tippe(KeyCode::Period, ".");
    assert!(!s.terminal().fragen);
    assert!(s.verlauf(System::Notstrom).starts_with("02t5 hrxw\n"));
}

#[test]
fn saving_and_dead_keys_work_from_the_question() {
    let mut s = Spiel::neu("frage-speichern");
    s.oeffne_oben();
    s.schreibe("//y");
    s.taste(KeyCode::Enter, Key::Enter);
    let code = s.text();
    s.kuerzel(KeyCode::KeyE, "e");
    s.app
        .world_mut()
        .write_message(Ime::Commit { window: Entity::PLACEHOLDER, value: "â".into() });
    s.app.update();
    s.kuerzel(KeyCode::KeyS, "s");
    let datei = fs::read_to_string(s.ordner.join("notstrom.rs")).unwrap();
    assert!(datei.starts_with("//y\n"), "{datei}");
    assert_eq!((s.text(), s.terminal().talk.eingabe()), (code, "â".into()));
    assert!(s.terminal().fragen);
}

#[test]
fn a_pending_question_of_the_terminal_comes_first() {
    let mut s = Spiel::neu("vorrang");
    s.oeffne_oben();
    s.app.world_mut().resource_mut::<Terminal>().frage = true;
    s.kuerzel(KeyCode::KeyE, "e");
    assert!(!s.terminal().fragen);
    s.esc();
    assert!(s.offen() && !s.terminal().frage);
}

#[test]
fn another_tab_starts_in_the_code_and_keeps_its_own_history() {
    let mut s = Spiel::neu("reiter");
    s.app.insert_resource(Outage::with_chapter(s.ordner.clone(), Some(2)));
    s.app.add_systems(Update, pointer);
    s.app.update();
    s.tippe(KeyCode::Period, ".");
    s.kuerzel(KeyCode::KeyE, "e");
    s.schreibe("mut");
    s.taste(KeyCode::Enter, Key::Enter);
    let knopf = Knob::Reiter(System::Notstrom);
    s.app.world_mut().spawn((Interaction::Pressed, knopf));
    s.app.update();
    assert!(!s.terminal().fragen);
    assert_eq!(s.verlauf(System::Notstrom), "");
    assert!(s.verlauf(System::Handsteuerung).starts_with("mut\n"));
}

#[test]
fn a_click_decides_where_to_type() {
    let mut s = Spiel::neu("klick");
    s.app.add_systems(Update, pointer);
    let fenster = s.app.world_mut().spawn(Window::default()).id();
    s.oeffne_oben();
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
    };
    let chat = Some(rect(400.0));
    let plan = Plan { desk, text_x: 0.0, cw: 8.0, lh: 16.0, chat, overlay: false };
    s.app.world_mut().resource_mut::<Terminal>().plan = Some(plan);
    let code = s.text();
    let klick = |s: &mut Spiel, x: f32| {
        let mut window = s.app.world_mut().get_mut::<Window>(fenster).unwrap();
        window.set_cursor_position(Some(Vec2::new(x, 50.0)));
        for state in [ButtonState::Pressed, ButtonState::Released] {
            let button = MouseButton::Left;
            s.app.world_mut().write_message(MouseButtonInput { button, state, window: fenster });
            s.app.update();
        }
    };
    klick(&mut s, 500.0);
    assert!(s.terminal().fragen);
    klick(&mut s, 100.0);
    assert!(!s.terminal().fragen);
    assert_eq!(s.text(), code);
}
