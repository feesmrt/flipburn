//! The settings: one source for menu, keys and drawing, applied immediately and saved after every
//! change. [`apply`] runs in `Update` whenever [`Options`] changed. `FLIPBURN_SPRACHE=<code>`
//! overrides the language.

use crate::{
    map::{MapCamera, MapScene},
    ship_view::{EngineLamp, ShipCamera},
};
use bevy::{
    prelude::*,
    window::{MonitorSelection, PresentMode, WindowMode},
};
use lang::Lang;
use mission::{layout::Layout, menu::text, settings::Settings};
use std::path::PathBuf;

/// Default settings file.
const FILE: &str = "einstellungen.json";

/// The one place that sets the language of the game. Tests choose it per thread with
/// [`lang::with`], otherwise they would disturb each other.
pub(super) fn speak(language: Lang) {
    if !cfg!(test) {
        lang::set(language);
    }
}

/// Settings of the player and where they are stored.
#[derive(Resource, Default)]
pub struct Options {
    /// Current values.
    pub settings: Settings,
    /// `None`: defaults, and nothing is written (pictures and measurements).
    path: Option<PathBuf>,
    /// The language of the file while `FLIPBURN_SPRACHE` overrides it.
    file_language: Option<Lang>,
}

impl Options {
    /// From `FLIPBURN_EINSTELLUNGEN` or `einstellungen.json`; for pictures and measurements without
    /// that variable the defaults. `FLIPBURN_SPRACHE` takes precedence. Also sets the language
    /// right away.
    pub fn from_env() -> Self {
        let chosen = std::env::var_os("FLIPBURN_EINSTELLUNGEN").map(PathBuf::from);
        let mut options =
            Self::in_file(chosen.or_else(|| (!super::picture()).then(|| FILE.into())));
        let wanted = std::env::var("FLIPBURN_SPRACHE").ok().and_then(|c| Lang::from_code(&c));
        if let Some(language) = wanted {
            options.force(language);
        }
        speak(options.settings.language);
        options
    }

    /// Applies without going into the file until the player changes it.
    pub fn force(&mut self, language: Lang) {
        self.file_language = Some(self.settings.language);
        self.settings.language = language;
    }

    /// Settings from `path`, or the defaults.
    pub fn in_file(path: Option<PathBuf>) -> Self {
        let settings = path.as_deref().map(Settings::load).unwrap_or_default();
        Self { settings, path, file_language: None }
    }

    /// Changes and saves; returns the message if saving failed.
    pub fn change(&mut self, what: impl FnOnce(&mut Settings)) -> Option<String> {
        let before = self.settings.language;
        what(&mut self.settings);
        if self.settings.language != before {
            self.file_language = None;
        }
        let mut file = self.settings.clone();
        if let Some(language) = self.file_language {
            file.language = language;
        }
        let error = file.save(self.path.as_deref()?).err()?;
        // Already in the new language, if that was what changed.
        let message =
            lang::with(self.settings.language, || text::settings_failed(&error.to_string()));
        eprintln!("{message}");
        Some(message)
    }

    /// The HUD layout with the chosen sizes, for a window in logical pixels.
    pub fn layout(&self, window: [f64; 2]) -> Layout {
        let part = |percent: u16| f64::from(percent) / 100.0;
        Layout::scaled(window, part(self.settings.ui_scale), part(self.settings.code_scale))
    }

    /// By this much the HUD is larger than usual in this window; for texts that do not come from
    /// the layout.
    pub fn zoom(&self, [w, h]: [f32; 2]) -> f32 {
        let window = [f64::from(w), f64::from(h)];
        (self.layout(window).scale / Layout::new(window).scale) as f32
    }

    /// Factor for dragging and the mouse wheel.
    pub fn mouse(&self) -> f64 {
        f64::from(self.settings.mouse) / 100.0
    }
}

/// MSAA level of the setting.
fn samples(n: u8) -> Msaa {
    match n {
        1 => Msaa::Off,
        2 => Msaa::Sample2,
        _ => Msaa::Sample4,
    }
}

/// Window mode, vsync, antialiasing and the shadows of the engine lamps. Those of the Sun and
/// planetshine are set by `ship_view::shadows`, the performance display by `perf`.
#[allow(clippy::type_complexity)]
pub fn apply(
    options: Res<Options>,
    window: Option<Single<&mut Window>>,
    cameras: Query<(Entity, &Msaa), Or<(With<ShipCamera>, With<MapCamera>, With<MapScene>)>>,
    mut lamps: Query<&mut SpotLight, With<EngineLamp>>,
    mut commands: Commands,
) {
    if !options.is_changed() {
        return;
    }
    let settings = &options.settings;
    if let Some(mut window) = window {
        if matches!(window.mode, WindowMode::Windowed) == settings.fullscreen {
            window.mode = if settings.fullscreen {
                WindowMode::BorderlessFullscreen(MonitorSelection::Current)
            } else {
                WindowMode::Windowed
            };
        }
        // While measuring the game runs without vsync.
        let measuring = std::env::var_os("FLIPBURN_MESSEN").is_some();
        if !measuring && (window.present_mode != PresentMode::AutoNoVsync) != settings.vsync {
            window.present_mode =
                if settings.vsync { PresentMode::AutoVsync } else { PresentMode::AutoNoVsync };
        }
    }
    let wanted = samples(settings.antialiasing);
    for (camera, &msaa) in &cameras {
        if msaa != wanted {
            commands.entity(camera).insert(wanted);
        }
    }
    for mut lamp in &mut lamps {
        lamp.shadow_maps_enabled = settings.shadows;
    }
}
