//! Die Einstellungen: eine Quelle für Menü, Tasten und Zeichnen, sofort
//! angewendet und nach jeder Änderung gespeichert.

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

const FILE: &str = "einstellungen.json";

/// Die eine Stelle, die die Sprache des Spiels setzt. Tests wählen sie je
/// Thread mit [`lang::with`], sonst störten sie einander.
pub(super) fn speak(language: Lang) {
    if !cfg!(test) {
        lang::set(language);
    }
}

#[derive(Resource, Default)]
pub struct Options {
    pub settings: Settings,
    /// `None`: Vorgaben, und nichts wird geschrieben (Bilder und Messungen).
    path: Option<PathBuf>,
    /// Die Sprache der Datei, solange `FLIPBURN_SPRACHE` sie übergeht.
    file_language: Option<Lang>,
}

impl Options {
    /// Aus `FLIPBURN_EINSTELLUNGEN` oder `einstellungen.json`; bei Bildern und
    /// Messungen ohne diese Variable die Vorgaben. `FLIPBURN_SPRACHE` geht vor.
    /// Stellt auch gleich die Sprache ein.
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

    /// Gilt, ohne in die Datei zu kommen, bis der Spieler selbst umstellt.
    pub fn force(&mut self, language: Lang) {
        self.file_language = Some(self.settings.language);
        self.settings.language = language;
    }

    pub fn in_file(path: Option<PathBuf>) -> Self {
        let settings = path.as_deref().map(Settings::load).unwrap_or_default();
        Self { settings, path, file_language: None }
    }

    /// Ändert und speichert; liefert die Meldung, falls das nicht ging.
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
        // Schon in der neuen Sprache, falls sie das war.
        let message =
            lang::with(self.settings.language, || text::settings_failed(&error.to_string()));
        eprintln!("{message}");
        Some(message)
    }

    /// Die Aufteilung mit den eingestellten Größen.
    pub fn layout(&self, window: [f64; 2]) -> Layout {
        let part = |percent: u16| f64::from(percent) / 100.0;
        Layout::scaled(window, part(self.settings.ui_scale), part(self.settings.code_scale))
    }

    /// Um so viel größer als üblich ist das HUD in diesem Fenster; für Texte,
    /// die nicht aus der Aufteilung kommen.
    pub fn zoom(&self, [w, h]: [f32; 2]) -> f32 {
        let window = [f64::from(w), f64::from(h)];
        (self.layout(window).scale / Layout::new(window).scale) as f32
    }

    /// Faktor für Ziehen und Mausrad.
    pub fn mouse(&self) -> f64 {
        f64::from(self.settings.mouse) / 100.0
    }
}

fn samples(n: u8) -> Msaa {
    match n {
        1 => Msaa::Off,
        2 => Msaa::Sample2,
        _ => Msaa::Sample4,
    }
}

/// Fenster, Kantenglättung und die Schatten der Scheinwerfer. Die der Sonne und
/// des Planetenscheins setzt `ship_view::shadows`, die Leistungsanzeige `perf`.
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
        // Beim Messen läuft das Spiel ohne Vsync.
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
