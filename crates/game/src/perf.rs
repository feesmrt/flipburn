//! Performance display at the top right (F3, or 3 because F3 often needs fn on a Mac). [`setup`]
//! spawns it at `Startup`, [`update`] runs in `Update` after the camera switch and owns [`Perf`];
//! evaluation and text are in `mission::perf`.
//!
//! Three values are missing on purpose, Bevy 0.19.1 does not measure them on the Mac:
//!
//! - GPU time: `RenderDiagnosticsPlugin` delivers only zeros on Metal and can lose the device while
//!   creating the timestamps.
//! - CPU and memory: `SystemInformationDiagnosticsPlugin` reports 0, because Bevy builds `sysinfo`
//!   with `apple-app-store` (without process data).

use crate::{menu::Options, outage::Outage, ui::UiRoot};
use bevy::{prelude::*, render::renderer::RenderAdapterInfo, text::FontSize, window::PresentMode};
use mission::perf::{COLUMNS, FrameTimes, Info, text};

/// Font size in logical pixels before zoom.
const SIZE: f32 = 14.0;
/// Seconds between two new texts.
const INTERVAL: f32 = 0.25;
/// Frames after switching on that do not count: they stutter because of the switch.
const SKIP: u8 = 5;

/// The panel node; the HUD moves its target block below it.
#[derive(Component)]
pub struct PerfPanel;

/// State of the display.
#[derive(Resource, Default)]
pub struct Perf {
    /// Whether it is shown; follows the `performance` setting.
    pub visible: bool,
    /// Recent frame times in ms.
    times: FrameTimes,
    /// Seconds until the next text.
    wait: f32,
    /// Frames still to ignore.
    skip: u8,
}

impl Perf {
    /// Starts a fresh measurement.
    fn restart(&mut self) {
        self.times.clear();
        self.wait = 0.0;
        self.skip = SKIP;
    }
}

/// Panel width for a font size: fixed number of columns plus padding.
fn width(size: f32) -> Val {
    Val::Px(0.6 * size * COLUMNS as f32 + 12.0)
}

/// Spawns the hidden panel.
pub fn setup(mut commands: Commands) {
    commands.spawn((
        Text::new(""),
        TextFont { font_size: FontSize::Px(SIZE), ..default() },
        TextColor(Color::srgb(0.85, 0.85, 0.85)),
        Node {
            position_type: PositionType::Absolute,
            top: Val::Px(10.0),
            right: Val::Px(10.0),
            // Fixed width (Fira Mono: 0.6 per character) so that nothing jitters.
            width: width(SIZE),
            padding: UiRect::all(Val::Px(6.0)),
            ..default()
        },
        BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.6)),
        Visibility::Hidden,
        PerfPanel,
        UiRoot,
    ));
}

/// Toggles with F3 or 3 (with Shift: toggles vsync while visible) and refreshes the text. In the
/// learning mode the 3 key reveals hints instead.
#[allow(clippy::too_many_arguments)]
pub fn update(
    keys: Res<ButtonInput<KeyCode>>,
    time: Res<Time<Real>>,
    adapter: Res<RenderAdapterInfo>,
    cameras: Query<&Camera>,
    window: Single<&Window>,
    mut perf: ResMut<Perf>,
    mut options: ResMut<Options>,
    outage: Option<Res<Outage>>,
    panel: Single<(&mut Text, &mut TextFont, &mut Node, &mut Visibility), With<PerfPanel>>,
) {
    let shift = keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight);
    // On a Mac F3 often arrives only with fn, hence 3 as well.
    let pressed = keys.just_pressed(KeyCode::F3)
        // In the learning mode 3 reveals the next hint.
        || outage.is_none() && keys.just_pressed(KeyCode::Digit3);
    // The setting rules, including the one from the menu; it is applied there.
    if pressed && shift && perf.visible {
        options.change(|s| s.vsync = !s.vsync);
        perf.restart();
    } else if pressed && !shift {
        options.change(|s| s.performance = !s.performance);
    }
    if perf.visible != options.settings.performance {
        perf.visible = options.settings.performance;
        perf.restart();
    }

    let (mut label, mut font, mut node, mut visibility) = panel.into_inner();
    let size = SIZE * options.zoom([window.width(), window.height()]);
    if font.font_size != FontSize::Px(size) {
        font.font_size = FontSize::Px(size);
        node.width = width(size);
    }
    let wanted = if perf.visible { Visibility::Inherited } else { Visibility::Hidden };
    visibility.set_if_neq(wanted);
    if !perf.visible {
        return;
    }
    if perf.skip > 0 {
        perf.skip -= 1;
    } else {
        perf.times.push(1e3 * time.delta_secs_f64());
    }
    perf.wait -= time.delta_secs();
    if perf.wait > 0.0 {
        return;
    }
    perf.wait = INTERVAL;
    let size = cameras.iter().find(|c| c.is_active).and_then(Camera::physical_target_size);
    let info = Info {
        size: size.unwrap_or_else(|| window.physical_size()).into(),
        gpu: &adapter.0.name,
        vsync: window.present_mode != PresentMode::AutoNoVsync,
    };
    label.0 = text(perf.times.stats(), &info);
}
