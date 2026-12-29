//! Echte Tastennachrichten durch Bevys Eingabesysteme, ohne Fenster: Was
//! erreicht das Schiff, was den Text?

use super::*;
use crate::{Game, ShipView, View, input as steuer, keymap::tests::druck, outage::Outage};
use bevy::input::InputPlugin;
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
