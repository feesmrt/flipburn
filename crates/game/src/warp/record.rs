//! Developer help: pictures of a whole jump, one after the other, without a window that has to be
//! seen. `FLIPBURN_WARP_RECORD=<folder>` switches it on; `FLIPBURN_WARP_FPS` (default 30) is the
//! spacing, or `FLIPBURN_WARP_TIMES=1,5.5,…` names the instants. `FLIPBURN_WINDOW=WxH` is the size.
//! Since a picture depends on its time alone, the pictures are exactly those of a smooth run.

use super::{Warp, start};
use crate::{
    Game, ShipView,
    screenshot::{FORMAT, store},
    ship_model::ShipModel,
    ship_view::ShipCamera,
    station::StationModels,
};
use bevy::{
    camera::{ImageRenderTarget, RenderTarget},
    prelude::*,
    render::{
        gpu_readback::{Readback, ReadbackComplete},
        render_resource::TextureUsages,
    },
};
use mission::warp;

/// Frames to let everything settle before the first picture.
const SETTLE: u32 = 120;
/// Frames between setting an instant and reading its picture.
const HOLD: u32 = 2;

/// The recording under way.
#[derive(Resource)]
pub struct Recording {
    folder: String,
    times: Vec<f64>,
    next: usize,
    target: Handle<Image>,
    size: UVec2,
    frames: u32,
    reading: bool,
}

/// Registers the recorder.
pub struct RecordPlugin;

impl Plugin for RecordPlugin {
    fn build(&self, app: &mut App) {
        if std::env::var_os("FLIPBURN_WARP_RECORD").is_none() {
            return;
        }
        app.add_systems(PostStartup, setup.after(super::setup))
            .add_systems(Update, step.before(super::stage));
    }
}

fn setup(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    camera: Single<Entity, With<ShipCamera>>,
) {
    let Ok(folder) = std::env::var("FLIPBURN_WARP_RECORD") else { return };
    let times: Vec<f64> = match std::env::var("FLIPBURN_WARP_TIMES") {
        Ok(list) => list.split(',').filter_map(|x| x.trim().parse().ok()).collect(),
        Err(_) => {
            let fps = std::env::var("FLIPBURN_WARP_FPS")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(30.0);
            (0..=(warp::END * fps) as u32).map(|i| f64::from(i) / fps).collect()
        }
    };
    let size = std::env::var("FLIPBURN_WINDOW")
        .ok()
        .and_then(|s| {
            let (w, h) = s.split_once('x')?;
            Some(UVec2::new(w.parse().ok()?, h.parse().ok()?))
        })
        .unwrap_or(UVec2::new(1280, 720));
    let mut image = Image::new_target_texture(size.x, size.y, FORMAT, None);
    image.texture_descriptor.usage |= TextureUsages::COPY_SRC;
    let target = images.add(image);
    let render = ImageRenderTarget { handle: target.clone(), scale_factor: 1.0 };
    commands.entity(*camera).insert(RenderTarget::Image(render));
    commands.insert_resource(Recording {
        folder,
        times,
        next: 0,
        target,
        size,
        frames: 0,
        reading: false,
    });
}

#[allow(clippy::too_many_arguments)]
fn step(
    mut commands: Commands,
    mut recording: ResMut<Recording>,
    mut warp: ResMut<Warp>,
    mut game: ResMut<Game>,
    view: Res<ShipView>,
    model: Res<ShipModel>,
    stations: Option<Res<StationModels>>,
    maps: Res<crate::planets::Maps>,
    mut exit: MessageWriter<AppExit>,
) {
    if recording.reading {
        return;
    }
    if warp.run.is_none() {
        match start(&mut game, &view, warp.gates) {
            Ok(run) => warp.run = Some(run),
            Err(e) => {
                error!("No jump: {e:?}");
                exit.write(AppExit::error());
                return;
            }
        }
    }
    let loaded = warp.settled()
        && model.settled()
        && maps.settled()
        && stations.is_some_and(|s| s.settled());
    if !loaded {
        return;
    }
    let Some(&time) = recording.times.get(recording.next) else {
        exit.write(AppExit::Success);
        return;
    };
    if let Some(run) = &mut warp.run {
        run.time = time.clamp(0.0, warp::END);
    }
    recording.frames += 1;
    let wait = if recording.next == 0 { SETTLE } else { HOLD };
    if recording.frames >= wait {
        recording.frames = 0;
        recording.reading = true;
        commands.spawn(Readback::texture(recording.target.clone())).observe(save);
    }
}

fn save(
    read: On<ReadbackComplete>,
    mut commands: Commands,
    mut recording: ResMut<Recording>,
    mut exit: MessageWriter<AppExit>,
) {
    if !recording.reading {
        return;
    }
    let name = match std::env::var_os("FLIPBURN_WARP_TIMES") {
        Some(_) => format!("t{:05.2}.png", recording.times[recording.next]),
        None => format!("frame{:04}.png", recording.next),
    };
    let path = format!("{}/{name}", recording.folder);
    if let Err(e) = store(&read.data, recording.size, &path) {
        error!("Picture not saved: {e}");
        exit.write(AppExit::error());
    }
    recording.next += 1;
    recording.reading = false;
    commands.entity(read.entity).despawn();
}
