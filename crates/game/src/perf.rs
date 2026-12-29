//! Leistungsanzeige oben rechts (F3 oder 3). Auswertung und Text liegen in
//! `mission::perf`.
//!
//! Drei Werte fehlen absichtlich, Bevy 0.19.1 misst sie auf dem Mac nicht:
//! - GPU-Zeit: `RenderDiagnosticsPlugin` liefert auf Metal nur Nullen und kann
//!   beim Anlegen der Zeitstempel das Gerät verlieren.
//! - CPU und Arbeitsspeicher: `SystemInformationDiagnosticsPlugin` meldet 0,
//!   weil Bevy `sysinfo` mit `apple-app-store` baut (ohne Prozessdaten).

use crate::{menu::Options, outage::Outage, ui::UiRoot};
use bevy::{prelude::*, render::renderer::RenderAdapterInfo, text::FontSize, window::PresentMode};
use mission::perf::{COLUMNS, FrameTimes, Info, text};

const SIZE: f32 = 14.0;
/// Sekunden zwischen zwei neuen Texten.
const INTERVAL: f32 = 0.25;
/// Bilder nach dem Umschalten, die nicht zählen: Sie ruckeln durch den Wechsel.
const SKIP: u8 = 5;

#[derive(Component)]
pub struct PerfPanel;

#[derive(Resource, Default)]
pub struct Perf {
    pub visible: bool,
    times: FrameTimes,
    /// Sekunden bis zum nächsten Text.
    wait: f32,
    skip: u8,
}

impl Perf {
    fn restart(&mut self) {
        self.times.clear();
        self.wait = 0.0;
        self.skip = SKIP;
    }
}

fn width(size: f32) -> Val {
    Val::Px(0.6 * size * COLUMNS as f32 + 12.0)
}

pub fn setup(mut commands: Commands) {
    commands.spawn((
        Text::new(""),
        TextFont { font_size: FontSize::Px(SIZE), ..default() },
        TextColor(Color::srgb(0.85, 0.85, 0.85)),
        Node {
            position_type: PositionType::Absolute,
            top: Val::Px(10.0),
            right: Val::Px(10.0),
            // Feste Breite (Fira Mono: 0,6 je Zeichen), damit nichts zappelt.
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
    // Auf dem Mac kommt F3 oft nur mit fn an, daher auch 3.
    let pressed = keys.just_pressed(KeyCode::F3)
        // Im Systemausfall deckt die 3 den nächsten Tipp auf.
        || outage.is_none() && keys.just_pressed(KeyCode::Digit3);
    // Die Einstellung gilt, auch die aus dem Menü; angewendet wird sie dort.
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
