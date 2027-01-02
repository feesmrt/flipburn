//! The player's settings, kept in a JSON file: values, their limits, how the menu steps through
//! them, loading and saving.

use crate::{defence::Frequency, menu::text};
use lang::{Lang, t};
use serde_json::{Value, json};
use sim::ShipId;
use std::{
    fs, io,
    path::{Path, PathBuf},
};

/// Limits (min, max) and step of the values in percent.
const UI_SCALE: (u16, u16, u16) = (80, 140, 10);
const CODE_SCALE: (u16, u16, u16) = (80, 160, 10);
const MOUSE: (u16, u16, u16) = (50, 200, 25);
const VOLUME: (u16, u16, u16) = (0, 100, 10);
/// Samples per pixel; 1 = off.
const SAMPLES: [u8; 3] = [1, 2, 4];

/// How much of the looks of space is drawn: lens flare, dust, nebulae, stronger bloom and the
/// cool tint (see [`crate::space`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Effects {
    /// None of them.
    Off,
    /// Restrained.
    Low,
    /// All of it.
    #[default]
    High,
}

impl Effects {
    /// In the order the menu steps through them.
    pub const ALL: [Self; 3] = [Self::Off, Self::Low, Self::High];

    /// The name in the settings file and the environment.
    pub fn code(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Low => "low",
            Self::High => "high",
        }
    }

    /// The setting of a code.
    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|e| e.code() == code)
    }

    /// The name in the current language.
    pub fn label(self) -> &'static str {
        match self {
            Self::Off => text::OFF,
            Self::Low => text::LOW,
            Self::High => text::HIGH,
        }
        .get()
    }
}

/// What is heard while the window is not in front.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Background {
    /// Everything, as in front.
    On,
    /// Only the alarms.
    #[default]
    Alarms,
    /// Nothing.
    Off,
}

impl Background {
    /// In the order the menu steps through them.
    pub const ALL: [Self; 3] = [Self::On, Self::Alarms, Self::Off];

    /// The name in the settings file.
    pub fn code(self) -> &'static str {
        match self {
            Self::On => "on",
            Self::Alarms => "alarms",
            Self::Off => "off",
        }
    }

    /// The setting of a code.
    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|b| b.code() == code)
    }

    /// The name in the current language.
    pub fn label(self) -> &'static str {
        match self {
            Self::On => text::ON,
            Self::Alarms => text::ALARMS_ONLY,
            Self::Off => text::OFF,
        }
        .get()
    }
}

/// The settings as chosen by the player.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    /// Language of the game.
    pub language: Lang,
    /// Full screen instead of a window.
    pub fullscreen: bool,
    /// Tie the frame rate to the screen's refresh.
    pub vsync: bool,
    /// Draw shadows.
    pub shadows: bool,
    /// Anti-aliasing samples per pixel: 1 (off), 2 or 4.
    pub antialiasing: u8,
    /// The looks of space in the ship view.
    pub effects: Effects,
    /// Size of the displays in percent, 80 to 140.
    pub ui_scale: u16,
    /// Size of the text in the terminal in percent, 80 to 160.
    pub code_scale: u16,
    /// Mouse sensitivity in percent, 50 to 200.
    pub mouse: u16,
    /// Show the performance panel.
    pub performance: bool,
    /// Show the arrows at the ship while docking; `Shift`+`G` switches them.
    pub arrows: bool,
    /// The map draws little, slowly while it rests, and frees the memory of the ship view.
    pub saving_map: bool,
    /// How often swarms of asteroids come.
    pub asteroids: Frequency,
    /// The ship chosen last; the next start flies it.
    pub ship: ShipId,
    /// Volume of everything in percent, 0 to 100.
    pub sound_total: u16,
    /// Volume of the sounds of the ship in percent, 0 to 100.
    pub sound_effects: u16,
    /// Volume of the music in percent, 0 to 100.
    pub sound_music: u16,
    /// What is heard while the window is not in front.
    pub sound_background: Background,
}

/// Looks like having no settings.
impl Default for Settings {
    fn default() -> Self {
        Self {
            language: Lang::German,
            fullscreen: false,
            vsync: true,
            shadows: true,
            antialiasing: 4,
            effects: Effects::High,
            ui_scale: 100,
            code_scale: 100,
            mouse: 100,
            performance: false,
            arrows: true,
            saving_map: true,
            asteroids: Frequency::Rare,
            ship: ShipId::Kestrel,
            sound_total: 80,
            sound_effects: 100,
            sound_music: 70,
            sound_background: Background::Alarms,
        }
    }
}

/// One line in the menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Entry {
    /// [`Settings::language`].
    Language,
    /// [`Settings::fullscreen`].
    Fullscreen,
    /// [`Settings::vsync`].
    Vsync,
    /// [`Settings::shadows`].
    Shadows,
    /// [`Settings::antialiasing`].
    Antialiasing,
    /// [`Settings::effects`].
    Effects,
    /// [`Settings::ui_scale`].
    UiScale,
    /// [`Settings::code_scale`].
    CodeScale,
    /// [`Settings::mouse`].
    Mouse,
    /// [`Settings::performance`].
    Performance,
    /// [`Settings::saving_map`].
    SavingMap,
    /// [`Settings::asteroids`].
    Asteroids,
    /// [`Settings::sound_total`], on the page for sound.
    SoundTotal,
    /// [`Settings::sound_effects`], on the page for sound.
    SoundEffects,
    /// [`Settings::sound_music`], on the page for sound.
    SoundMusic,
    /// [`Settings::sound_background`], on the page for sound.
    SoundBackground,
}

impl Entry {
    /// The lines of the page for sound, in the order of the menu.
    pub const SOUND: [Self; 4] =
        [Self::SoundTotal, Self::SoundEffects, Self::SoundMusic, Self::SoundBackground];

    /// The lines of the settings in the order of the menu.
    pub const ALL: [Self; 12] = [
        Self::Language,
        Self::Fullscreen,
        Self::Vsync,
        Self::Shadows,
        Self::Antialiasing,
        Self::Effects,
        Self::UiScale,
        Self::CodeScale,
        Self::Mouse,
        Self::Performance,
        Self::SavingMap,
        Self::Asteroids,
    ];

    /// The name of the line in the current language.
    pub fn label(self) -> &'static str {
        match self {
            Self::Language => text::LANGUAGE,
            Self::Fullscreen => text::FULLSCREEN.get(),
            Self::Vsync => text::VSYNC.get(),
            Self::Shadows => text::SHADOWS.get(),
            Self::Antialiasing => text::ANTIALIASING.get(),
            Self::Effects => text::EFFECTS.get(),
            Self::UiScale => text::UI_SCALE.get(),
            Self::CodeScale => text::CODE_SCALE.get(),
            Self::Mouse => text::MOUSE.get(),
            Self::Performance => text::PERFORMANCE.get(),
            Self::SavingMap => text::SAVING_MAP.get(),
            Self::Asteroids => text::ASTEROIDS.get(),
            Self::SoundTotal => text::SOUND_TOTAL.get(),
            Self::SoundEffects => text::SOUND_EFFECTS.get(),
            Self::SoundMusic => text::SOUND_MUSIC.get(),
            Self::SoundBackground => text::SOUND_BACKGROUND.get(),
        }
    }
}

fn switch(on: bool) -> String {
    if on { text::ON } else { text::OFF }.get().into()
}

/// One step, stopping at the limits.
fn stepped(value: u16, forward: bool, (min, max, step): (u16, u16, u16)) -> u16 {
    let next = if forward { value.saturating_add(step) } else { value.saturating_sub(step) };
    next.clamp(min, max)
}

impl Settings {
    /// The value as shown in the menu.
    pub fn value(&self, entry: Entry) -> String {
        let percent = |n: u16| t!(format!("{n} %"), format!("{n}%"));
        match entry {
            Entry::Language => self.language.name().into(),
            Entry::Fullscreen => switch(self.fullscreen),
            Entry::Vsync => switch(self.vsync),
            Entry::Shadows => switch(self.shadows),
            Entry::Antialiasing if self.antialiasing <= 1 => switch(false),
            Entry::Antialiasing => format!("{}x", self.antialiasing),
            Entry::Effects => self.effects.label().into(),
            Entry::UiScale => percent(self.ui_scale),
            Entry::CodeScale => percent(self.code_scale),
            Entry::Mouse => percent(self.mouse),
            Entry::Performance => switch(self.performance),
            Entry::SavingMap => switch(self.saving_map),
            Entry::Asteroids => self.asteroids.label().into(),
            Entry::SoundTotal => percent(self.sound_total),
            Entry::SoundEffects => percent(self.sound_effects),
            Entry::SoundMusic => percent(self.sound_music),
            Entry::SoundBackground => self.sound_background.label().into(),
        }
    }

    /// One further or back. Switches and anti-aliasing go round, percentages stop at the limits.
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
            Entry::Effects => {
                let all = Effects::ALL;
                let at = all.iter().position(|&e| e == self.effects).unwrap_or(0);
                let shift = if forward { 1 } else { all.len() - 1 };
                self.effects = all[(at + shift) % all.len()];
            }
            Entry::UiScale => self.ui_scale = stepped(self.ui_scale, forward, UI_SCALE),
            Entry::CodeScale => self.code_scale = stepped(self.code_scale, forward, CODE_SCALE),
            Entry::Mouse => self.mouse = stepped(self.mouse, forward, MOUSE),
            Entry::Performance => self.performance = !self.performance,
            Entry::SavingMap => self.saving_map = !self.saving_map,
            Entry::Asteroids => {
                let all = Frequency::ALL;
                let at = all.iter().position(|&f| f == self.asteroids).unwrap_or(0);
                let shift = if forward { 1 } else { all.len() - 1 };
                self.asteroids = all[(at + shift) % all.len()];
            }
            Entry::SoundTotal => self.sound_total = stepped(self.sound_total, forward, VOLUME),
            Entry::SoundEffects => {
                self.sound_effects = stepped(self.sound_effects, forward, VOLUME);
            }
            Entry::SoundMusic => self.sound_music = stepped(self.sound_music, forward, VOLUME),
            Entry::SoundBackground => {
                let all = Background::ALL;
                let at = all.iter().position(|&b| b == self.sound_background).unwrap_or(0);
                let shift = if forward { 1 } else { all.len() - 1 };
                self.sound_background = all[(at + shift) % all.len()];
            }
        }
    }

    /// What is missing or unusable gets the default; numbers are limited.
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
            effects: json["effects"]
                .as_str()
                .and_then(Effects::from_code)
                .unwrap_or(default.effects),
            ui_scale: percent("ui_scale", default.ui_scale, UI_SCALE),
            code_scale: percent("code_scale", default.code_scale, CODE_SCALE),
            mouse: percent("mouse", default.mouse, MOUSE),
            performance: flag("performance", default.performance),
            arrows: flag("arrows", default.arrows),
            saving_map: flag("saving_map", default.saving_map),
            asteroids: json["asteroids"]
                .as_str()
                .and_then(Frequency::from_code)
                .unwrap_or(default.asteroids),
            ship: json["ship"].as_str().and_then(ShipId::from_code).unwrap_or(default.ship),
            sound_total: percent("sound_total", default.sound_total, VOLUME),
            sound_effects: percent("sound_effects", default.sound_effects, VOLUME),
            sound_music: percent("sound_music", default.sound_music, VOLUME),
            sound_background: json["sound_background"]
                .as_str()
                .and_then(Background::from_code)
                .unwrap_or(default.sound_background),
        }
    }

    /// Through a temporary file and renaming: never half written.
    pub fn save(&self, path: &Path) -> io::Result<()> {
        let json = json!({
            "language": self.language.code(),
            "fullscreen": self.fullscreen,
            "vsync": self.vsync,
            "shadows": self.shadows,
            "antialiasing": self.antialiasing,
            "effects": self.effects.code(),
            "ui_scale": self.ui_scale,
            "code_scale": self.code_scale,
            "mouse": self.mouse,
            "performance": self.performance,
            "arrows": self.arrows,
            "saving_map": self.saving_map,
            "asteroids": self.asteroids.code(),
            "ship": self.ship.code(),
            "sound_total": self.sound_total,
            "sound_effects": self.sound_effects,
            "sound_music": self.sound_music,
            "sound_background": self.sound_background.code(),
        });
        // A link stays a link.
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
            let name = format!("flipburn-settings-test-{name}-{}", std::process::id());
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
        let dir = Folder::new("round-trip");
        let path = dir.0.join("neu/einstellungen.json");
        let settings = Settings {
            language: Lang::English,
            fullscreen: true,
            vsync: false,
            shadows: false,
            antialiasing: 1,
            effects: Effects::Low,
            ui_scale: 120,
            code_scale: 160,
            mouse: 75,
            performance: true,
            arrows: false,
            saving_map: false,
            asteroids: Frequency::Often,
            ship: ShipId::Heron,
            sound_total: 30,
            sound_effects: 0,
            sound_music: 40,
            sound_background: Background::Off,
        };
        settings.save(&path).unwrap();
        assert_eq!(Settings::load(&path), settings);
        assert_eq!(fs::read_dir(path.parent().unwrap()).unwrap().count(), 1);
    }

    #[test]
    fn what_is_missing_or_useless_gets_the_default() {
        let dir = Folder::new("nonsense");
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
    fn a_file_from_before_the_arrows_has_them_on() {
        let dir = Folder::new("old");
        let path = dir.0.join("e.json");
        fs::write(&path, r#"{"language":"en","performance":true}"#).unwrap();
        let loaded = Settings::load(&path);
        assert!(loaded.arrows && loaded.performance && loaded.saving_map);
        assert_eq!(loaded.asteroids, Frequency::Rare);
        assert_eq!(loaded.ship, ShipId::Kestrel);
        assert_eq!(loaded.effects, Effects::High);
        assert_eq!((loaded.sound_total, loaded.sound_effects), (80, 100));
        assert_eq!(loaded.sound_music, 70);
        assert_eq!(loaded.sound_background, Background::Alarms);
    }

    #[test]
    fn the_volumes_go_from_nothing_to_full_in_tens() {
        let mut s = Settings::default();
        let seen: Vec<String> = Entry::SOUND.iter().map(|&e| s.value(e)).collect();
        assert_eq!(seen, ["80 %", "100 %", "70 %", "nur Alarme"]);
        s.step(Entry::SoundTotal, false);
        assert_eq!(s.sound_total, 70);
        (0..20).for_each(|_| s.step(Entry::SoundEffects, false));
        assert_eq!(s.sound_effects, 0);
        (0..20).for_each(|_| s.step(Entry::SoundEffects, true));
        assert_eq!(s.sound_effects, 100);
        (0..20).for_each(|_| s.step(Entry::SoundMusic, false));
        assert_eq!(s.sound_music, 0);
        s.step(Entry::SoundBackground, true);
        assert_eq!(s.sound_background, Background::Off);
        s.step(Entry::SoundBackground, true);
        assert_eq!(s.sound_background, Background::On);
        s.step(Entry::SoundBackground, false);
        assert_eq!(s.sound_background, Background::Off);
    }

    #[test]
    fn swarms_step_through_off_rare_and_often() {
        let mut s = Settings::default();
        let seen: Vec<String> = (0..3)
            .map(|_| {
                s.step(Entry::Asteroids, true);
                s.value(Entry::Asteroids)
            })
            .collect();
        assert_eq!(seen, ["oft", "aus", "selten"]);
        s.step(Entry::Asteroids, false);
        assert_eq!(s.asteroids, Frequency::Off);
    }

    #[test]
    fn effects_step_through_off_low_and_high() {
        let mut s = Settings::default();
        let seen: Vec<String> = (0..3)
            .map(|_| {
                s.step(Entry::Effects, true);
                s.value(Entry::Effects)
            })
            .collect();
        assert_eq!(seen, ["aus", "niedrig", "hoch"]);
        s.step(Entry::Effects, false);
        assert_eq!(s.effects, Effects::Low);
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
        assert_eq!(
            shown,
            [
                "Deutsch", "aus", "an", "an", "4x", "hoch", "100 %", "100 %", "100 %", "aus", "an",
                "selten"
            ]
        );
    }
}
