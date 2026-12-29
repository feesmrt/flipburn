//! Einstellungen des Spielers, in einer JSON-Datei.

use crate::menu::text;
use lang::{Lang, t};
use serde_json::{Value, json};
use std::{
    fs, io,
    path::{Path, PathBuf},
};

/// Grenzen und Schritt der Werte in Prozent.
const UI_SCALE: (u16, u16, u16) = (80, 140, 10);
const CODE_SCALE: (u16, u16, u16) = (80, 160, 10);
const MOUSE: (u16, u16, u16) = (50, 200, 25);
/// Proben je Bildpunkt; 1 = aus.
const SAMPLES: [u8; 3] = [1, 2, 4];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    pub language: Lang,
    pub fullscreen: bool,
    pub vsync: bool,
    pub shadows: bool,
    pub antialiasing: u8,
    pub ui_scale: u16,
    pub code_scale: u16,
    pub mouse: u16,
    pub performance: bool,
}

/// Sieht aus wie ohne Einstellungen.
impl Default for Settings {
    fn default() -> Self {
        Self {
            language: Lang::German,
            fullscreen: false,
            vsync: true,
            shadows: true,
            antialiasing: 4,
            ui_scale: 100,
            code_scale: 100,
            mouse: 100,
            performance: false,
        }
    }
}

/// Eine Zeile im Menü.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Entry {
    Language,
    Fullscreen,
    Vsync,
    Shadows,
    Antialiasing,
    UiScale,
    CodeScale,
    Mouse,
    Performance,
}

impl Entry {
    /// In der Reihenfolge des Menüs.
    pub const ALL: [Self; 9] = [
        Self::Language,
        Self::Fullscreen,
        Self::Vsync,
        Self::Shadows,
        Self::Antialiasing,
        Self::UiScale,
        Self::CodeScale,
        Self::Mouse,
        Self::Performance,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Language => text::LANGUAGE,
            Self::Fullscreen => text::FULLSCREEN.get(),
            Self::Vsync => text::VSYNC.get(),
            Self::Shadows => text::SHADOWS.get(),
            Self::Antialiasing => text::ANTIALIASING.get(),
            Self::UiScale => text::UI_SCALE.get(),
            Self::CodeScale => text::CODE_SCALE.get(),
            Self::Mouse => text::MOUSE.get(),
            Self::Performance => text::PERFORMANCE.get(),
        }
    }
}

fn switch(on: bool) -> String {
    if on { text::ON } else { text::OFF }.get().into()
}

/// Ein Schritt, an den Grenzen ist Schluss.
fn stepped(value: u16, forward: bool, (min, max, step): (u16, u16, u16)) -> u16 {
    let next = if forward { value.saturating_add(step) } else { value.saturating_sub(step) };
    next.clamp(min, max)
}

impl Settings {
    /// Der Wert, wie er im Menü steht.
    pub fn value(&self, entry: Entry) -> String {
        let percent = |n: u16| t!(format!("{n} %"), format!("{n}%"));
        match entry {
            Entry::Language => self.language.name().into(),
            Entry::Fullscreen => switch(self.fullscreen),
            Entry::Vsync => switch(self.vsync),
            Entry::Shadows => switch(self.shadows),
            Entry::Antialiasing if self.antialiasing <= 1 => switch(false),
            Entry::Antialiasing => format!("{}x", self.antialiasing),
            Entry::UiScale => percent(self.ui_scale),
            Entry::CodeScale => percent(self.code_scale),
            Entry::Mouse => percent(self.mouse),
            Entry::Performance => switch(self.performance),
        }
    }

    /// Eins weiter oder zurück. Schalter und Kantenglättung laufen im Kreis,
    /// Prozentwerte bleiben an den Grenzen stehen.
    pub fn step(&mut self, entry: Entry, forward: bool) {
        match entry {
            Entry::Language => {
                let at = Lang::ALL.iter().position(|&l| l == self.language).unwrap_or(0);
                let shift = if forward { 1 } else { Lang::ALL.len() - 1 };
                self.language = Lang::ALL[(at + shift) % Lang::ALL.len()];
            }
            Entry::Fullscreen => self.fullscreen = !self.fullscreen,
            Entry::Vsync => self.vsync = !self.vsync,
            Entry::Shadows => self.shadows = !self.shadows,
            Entry::Antialiasing => {
                let at = SAMPLES.iter().position(|&s| s == self.antialiasing).unwrap_or(0);
                let shift = if forward { 1 } else { SAMPLES.len() - 1 };
                self.antialiasing = SAMPLES[(at + shift) % SAMPLES.len()];
            }
            Entry::UiScale => self.ui_scale = stepped(self.ui_scale, forward, UI_SCALE),
            Entry::CodeScale => self.code_scale = stepped(self.code_scale, forward, CODE_SCALE),
            Entry::Mouse => self.mouse = stepped(self.mouse, forward, MOUSE),
            Entry::Performance => self.performance = !self.performance,
        }
    }

    /// Was fehlt oder nicht taugt, bekommt die Vorgabe; Zahlen werden begrenzt.
    pub fn load(path: &Path) -> Self {
        let json: Value = fs::read(path)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or(Value::Null);
        let default = Self::default();
        let flag = |name: &str, default| json[name].as_bool().unwrap_or(default);
        let percent = |name: &str, default, (min, max, _): (u16, u16, u16)| {
            json[name].as_f64().map_or(default, |v| v.round().clamp(min.into(), max.into()) as u16)
        };
        let samples = json["antialiasing"].as_u64().and_then(|n| u8::try_from(n).ok());
        Self {
            language: json["language"].as_str().and_then(Lang::from_code).unwrap_or_default(),
            fullscreen: flag("fullscreen", default.fullscreen),
            vsync: flag("vsync", default.vsync),
            shadows: flag("shadows", default.shadows),
            antialiasing: samples.filter(|n| SAMPLES.contains(n)).unwrap_or(default.antialiasing),
            ui_scale: percent("ui_scale", default.ui_scale, UI_SCALE),
            code_scale: percent("code_scale", default.code_scale, CODE_SCALE),
            mouse: percent("mouse", default.mouse, MOUSE),
            performance: flag("performance", default.performance),
        }
    }

    /// Über eine Temp-Datei und Umbenennen: nie halb geschrieben.
    pub fn save(&self, path: &Path) -> io::Result<()> {
        let json = json!({
            "language": self.language.code(),
            "fullscreen": self.fullscreen,
            "vsync": self.vsync,
            "shadows": self.shadows,
            "antialiasing": self.antialiasing,
            "ui_scale": self.ui_scale,
            "code_scale": self.code_scale,
            "mouse": self.mouse,
            "performance": self.performance,
        });
        // Eine Verknüpfung bleibt eine.
        let target = fs::canonicalize(path).unwrap_or_else(|_| path.into());
        if let Some(folder) = target.parent().filter(|f| !f.as_os_str().is_empty()) {
            fs::create_dir_all(folder)?;
        }
        let mut temp = target.as_os_str().to_owned();
        temp.push(format!(".{}.tmp", std::process::id()));
        let temp = PathBuf::from(temp);
        let result = fs::write(&temp, json.to_string()).and_then(|()| fs::rename(&temp, &target));
        if result.is_err() {
            let _ = fs::remove_file(&temp);
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Self {
            let name = format!("flipburn-einstellungen-{name}-{}", std::process::id());
            let path = std::env::temp_dir().join(name);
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

    #[test]
    fn settings_round_trip_through_a_new_folder() {
        let dir = Folder::new("rundreise");
        let path = dir.0.join("neu/einstellungen.json");
        let settings = Settings {
            language: Lang::English,
            fullscreen: true,
            vsync: false,
            shadows: false,
            antialiasing: 1,
            ui_scale: 120,
            code_scale: 160,
            mouse: 75,
            performance: true,
        };
        settings.save(&path).unwrap();
        assert_eq!(Settings::load(&path), settings);
        assert_eq!(fs::read_dir(path.parent().unwrap()).unwrap().count(), 1);
    }

    #[test]
    fn what_is_missing_or_useless_gets_the_default() {
        let dir = Folder::new("unsinn");
        let path = dir.0.join("e.json");
        assert_eq!(Settings::load(&path), Settings::default());
        for text in ["", "{\"vsync\":", "[1]", "null"] {
            fs::write(&path, text).unwrap();
            assert_eq!(Settings::load(&path), Settings::default(), "{text}");
        }
        fs::write(&path, r#"{"vsync":false,"shadows":"nein","antialiasing":3,"mouse":"x"}"#)
            .unwrap();
        assert_eq!(Settings::load(&path), Settings { vsync: false, ..Settings::default() });
        fs::write(&path, r#"{"ui_scale":-5,"code_scale":1e30,"mouse":110.6,"antialiasing":258}"#)
            .unwrap();
        let loaded = Settings::load(&path);
        assert_eq!((loaded.ui_scale, loaded.code_scale, loaded.mouse), (80, 160, 111));
        assert_eq!(loaded.antialiasing, 4);
    }

    #[test]
    fn stepping_stops_at_the_limits_and_switches_go_round() {
        let mut s = Settings::default();
        for (entry, low, high) in [
            (Entry::UiScale, "80 %", "140 %"),
            (Entry::CodeScale, "80 %", "160 %"),
            (Entry::Mouse, "50 %", "200 %"),
        ] {
            (0..20).for_each(|_| s.step(entry, false));
            assert_eq!(s.value(entry), low);
            (0..20).for_each(|_| s.step(entry, true));
            assert_eq!(s.value(entry), high);
        }
        s = Settings::default();
        s.step(Entry::UiScale, true);
        s.step(Entry::Mouse, false);
        assert_eq!((s.ui_scale, s.mouse), (110, 75));
        let samples: Vec<String> = (0..3)
            .map(|_| {
                s.step(Entry::Antialiasing, true);
                s.value(Entry::Antialiasing)
            })
            .collect();
        assert_eq!(samples, ["aus", "2x", "4x"]);
        s.step(Entry::Antialiasing, false);
        assert_eq!(s.antialiasing, 2);
        for entry in [Entry::Fullscreen, Entry::Vsync, Entry::Shadows, Entry::Performance] {
            let before = s.value(entry);
            s.step(entry, true);
            assert_ne!(s.value(entry), before);
            s.step(entry, false);
            assert_eq!(s.value(entry), before);
        }
    }

    #[test]
    fn the_defaults_look_as_before() {
        let shown: Vec<String> = Entry::ALL.iter().map(|&e| Settings::default().value(e)).collect();
        assert_eq!(shown, ["Deutsch", "aus", "an", "an", "4x", "100 %", "100 %", "100 %", "aus"]);
    }
}
