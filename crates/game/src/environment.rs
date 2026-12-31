//! Sky behind everything and its reflection in the ship. The cube map with Milky Way and nebulae is
//! computed in its own threads at start; until then the sky is black. Bevy's `Skybox` draws it:
//! only after the opaque surfaces and only where there is none, before stars, plume, atmosphere
//! rims and rings, and only in the ship view camera.
//!
//! [`light`] is called from `ship_view::setup` and creates the [`Surroundings`] resource;
//! [`update`] runs in `Update` after the sun light; [`FilterPlugin`] keeps the reflection from
//! being re-filtered every frame. Colours are linear, luminance in cd/m².

use crate::ship_view::{Frame, ShipCamera};
use bevy::{
    asset::RenderAssetUsages,
    camera::Exposure,
    light::{GeneratedEnvironmentMapLight, Skybox},
    pbr::generate::{
        GeneratorBindGroups, RenderEnvironmentMap,
        prepare_generated_environment_map_intermediate_textures,
    },
    prelude::*,
    render::{
        Extract, ExtractSchedule, Render, RenderApp, RenderSystems,
        render_resource::{
            Extent3d, PipelineCache, TextureDimension, TextureFormat, TextureViewDescriptor,
            TextureViewDimension,
        },
    },
};
use mission::{
    perf::Refresh,
    scene::to_scene,
    sky::{SEED, Sky},
    sky_map,
};
use std::{
    thread::{self, JoinHandle},
    time::Instant,
};

/// Edge length of one sky face: at 1440 lines about 1.5 pixels per texel, 96 MB.
const SKY_SIZE: u32 = 2048;
/// Edge length of the reflection environment, must be a power of two.
const SIZE: u32 = 128;
/// Luminance in cd/m² for the value 1 of the reflection environment.
const INTENSITY: f32 = 3200.0;
/// Seconds over which the finished sky fades in.
const FADE: f32 = 1.5;

/// Finished computation: cube map bytes and a coarse version for the reflection.
type Rendered = (Vec<u8>, Vec<[f64; 3]>);

/// State of sky and reflection.
#[derive(Resource)]
pub struct Surroundings {
    /// Thread computing the sky, until taken over.
    task: Option<JoinHandle<Rendered>>,
    /// The reflection environment.
    map: Handle<Image>,
    /// Coarse sky from which the reflection is built.
    base: Vec<[f64; 3]>,
    /// Sun direction step for which the environment holds.
    sun: Option<[i32; 3]>,
    /// Fade-in of the sky, 0 to 1.
    fade: f32,
    /// Counts the versions of the environment.
    revision: u64,
}

impl Surroundings {
    /// Nothing is computing any more and the sky is faded in.
    pub fn settled(&self) -> bool {
        self.task.is_none() && self.fade >= 1.0
    }

    /// Computes the sky again in the background.
    pub fn compute(&mut self) {
        self.task = Some(thread::spawn(render));
    }
}

/// Drops the sky (`skies`: the cameras that show it); [`Surroundings::compute`] brings it back. The
/// small reflection environment stays.
pub fn free(
    commands: &mut Commands,
    state: &mut Surroundings,
    skies: impl Iterator<Item = Entity>,
) {
    for camera in skies {
        commands.entity(camera).remove::<Skybox>();
    }
    (state.task, state.fade) = (None, 0.0);
}

/// [`Surroundings::revision`] in the render world.
#[derive(Resource, Default)]
struct Revision(u64);

/// Bevy filters the reflection environment anew every frame although it only changes on a sun step.
/// That costs GPU time without visible effect.
pub struct FilterPlugin;

impl Plugin for FilterPlugin {
    fn build(&self, app: &mut App) {
        if let Some(render) = app.get_sub_app_mut(RenderApp) {
            render.init_resource::<Revision>().add_systems(ExtractSchedule, revision).add_systems(
                Render,
                filter_once
                    .in_set(RenderSystems::PrepareResources)
                    .before(prepare_generated_environment_map_intermediate_textures),
            );
        }
    }
}

/// Extract step: copies the revision into the render world.
fn revision(state: Extract<Option<Res<Surroundings>>>, mut revision: ResMut<Revision>) {
    revision.0 = state.as_ref().map_or(0, |s| s.revision);
}

/// Removes the filter marker unless a run is due. Without the component Bevy's filter passes rest;
/// the result stays.
fn filter_once(
    mut commands: Commands,
    revision: Res<Revision>,
    pipelines: Res<PipelineCache>,
    maps: Query<(Entity, Has<GeneratorBindGroups>), With<RenderEnvironmentMap>>,
    mut refresh: Local<Refresh>,
) {
    let compiling = pipelines.waiting_pipelines().next().is_some();
    for (entity, bound) in &maps {
        if !refresh.due(revision.0, compiling || !bound) {
            commands.entity(entity).remove::<RenderEnvironmentMap>();
        }
    }
}

/// Cube map image from six faces of `data`.
pub fn cube(size: u32, data: Vec<u8>, format: TextureFormat) -> Image {
    let extent = Extent3d { width: size, height: size, depth_or_array_layers: 6 };
    let mut image =
        Image::new(extent, TextureDimension::D2, data, format, RenderAssetUsages::RENDER_WORLD);
    image.texture_view_descriptor =
        Some(TextureViewDescriptor { dimension: Some(TextureViewDimension::Cube), ..default() });
    image
}

/// Reflection environment for the sun direction step `sun`.
fn surroundings(base: &[[f64; 3]], sun: [i32; 3]) -> Image {
    cube(SIZE, sky_map::cubemap(SIZE, base, sun), TextureFormat::Rgba8UnormSrgb)
}

/// Computes the sky; runs in a thread.
fn render() -> Rendered {
    let start = Instant::now();
    // Two cores stay free for the running game.
    let threads = thread::available_parallelism().map_or(1, |n| n.get().saturating_sub(2).max(1));
    let sky = Sky::new(SEED);
    let cubemap = sky.cubemap(SKY_SIZE, threads);
    let base = sky_map::base(&sky, SIZE);
    info!("Sky computed in {:.2} s on {threads} threads", start.elapsed().as_secs_f64());
    (cubemap, base)
}

/// Component for the ship view camera; also starts the computation.
pub fn light(commands: &mut Commands, images: &mut Assets<Image>) -> GeneratedEnvironmentMapLight {
    let map = images.add(surroundings(&[], [1, 0, 0]));
    commands.insert_resource(Surroundings {
        task: Some(thread::spawn(render)),
        map: map.clone(),
        base: Vec::new(),
        sun: None,
        fade: 0.0,
        revision: 0,
    });
    GeneratedEnvironmentMapLight { environment_map: map, intensity: INTENSITY, ..default() }
}

/// Takes over the finished sky, fades it in and keeps the sunny side of the reflection pointing at
/// the Sun.
pub fn update(
    mut commands: Commands,
    frame: Res<Frame>,
    time: Res<Time<Real>>,
    mut state: ResMut<Surroundings>,
    mut images: ResMut<Assets<Image>>,
    camera: Single<(Entity, Option<&mut Skybox>), With<ShipCamera>>,
) {
    let (entity, skybox) = camera.into_inner();
    if state.task.as_ref().is_some_and(JoinHandle::is_finished) {
        match state.task.take().map(JoinHandle::join) {
            Some(Ok((data, base))) => {
                let image = images.add(cube(SKY_SIZE, data, TextureFormat::Rgb9e5Ufloat));
                let skybox = Skybox { image: Some(image), brightness: 0.0, ..default() };
                commands.entity(entity).insert(skybox);
                state.base = base;
                state.sun = None;
            }
            _ => {
                error!("Sky not computed; it stays black.");
                state.fade = 1.0;
            }
        }
    }
    if let Some(mut skybox) = skybox {
        state.fade = (state.fade + time.delta_secs() / FADE).min(1.0);
        let fade = state.fade * state.fade * (3.0 - 2.0 * state.fade);
        // The map holds finished linear values before tonemapping, so the exposure is undone.
        skybox.brightness = fade / Exposure::default().exposure();
    }
    let sun = sky_map::sun_step(to_scene(-frame.ship.pos));
    if state.sun != Some(sun) {
        state.sun = Some(sun);
        state.revision += 1;
        if let Err(e) = images.insert(state.map.id(), surroundings(&state.base, sun)) {
            error!("Reflection environment not renewed: {e}");
        }
    }
}
