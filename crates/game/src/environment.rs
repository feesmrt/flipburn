//! Himmel hinter allem und seine Spiegelung im Schiff. Die Würfelkarte mit
//! Milchstraße und Nebeln entsteht beim Start in eigenen Fäden; bis dahin ist
//! der Himmel schwarz. Gezeichnet wird sie mit Bevys `Skybox`: erst nach den
//! deckenden Flächen und nur dort, wo keine ist, vor Sternen, Strahl, Säumen
//! und Ringen, und nur in der Kamera der Schiffsansicht.

use crate::ship_view::{Frame, ShipCamera};
use bevy::{
    asset::RenderAssetUsages,
    camera::Exposure,
    light::{GeneratedEnvironmentMapLight, Skybox},
    prelude::*,
    render::render_resource::{
        Extent3d, TextureDimension, TextureFormat, TextureViewDescriptor, TextureViewDimension,
    },
};
use mission::{
    scene::to_scene,
    sky::{SEED, Sky},
    sky_map,
};
use std::{
    thread::{self, JoinHandle},
    time::Instant,
};

/// Kantenlänge einer Fläche des Himmels: bei 1440 Zeilen etwa 1,5 Pixel je
/// Texel, 96 MB.
const SKY_SIZE: u32 = 2048;
/// Kantenlänge der Spiegelumgebung, muss eine Zweierpotenz sein.
const SIZE: u32 = 128;
/// Leuchtdichte in cd/m² beim Wert 1 der Spiegelumgebung.
const INTENSITY: f32 = 3200.0;
/// Sekunden, in denen der fertige Himmel einblendet.
const FADE: f32 = 1.5;

/// Fertige Rechnung: Würfelkarte und grobe Fassung für die Spiegelung.
type Rendered = (Vec<u8>, Vec<[f64; 3]>);

#[derive(Resource)]
pub struct Surroundings {
    task: Option<JoinHandle<Rendered>>,
    /// Die Spiegelumgebung.
    map: Handle<Image>,
    base: Vec<[f64; 3]>,
    /// Sonnenrichtung, für die die Umgebung gilt.
    sun: Option<[i32; 3]>,
    fade: f32,
}

impl Surroundings {
    /// Nichts rechnet mehr und der Himmel ist eingeblendet.
    pub fn settled(&self) -> bool {
        self.task.is_none() && self.fade >= 1.0
    }
}

fn cube(size: u32, data: Vec<u8>, format: TextureFormat) -> Image {
    let extent = Extent3d { width: size, height: size, depth_or_array_layers: 6 };
    let mut image =
        Image::new(extent, TextureDimension::D2, data, format, RenderAssetUsages::RENDER_WORLD);
    image.texture_view_descriptor =
        Some(TextureViewDescriptor { dimension: Some(TextureViewDimension::Cube), ..default() });
    image
}

fn surroundings(base: &[[f64; 3]], sun: [i32; 3]) -> Image {
    cube(SIZE, sky_map::cubemap(SIZE, base, sun), TextureFormat::Rgba8UnormSrgb)
}

fn render() -> Rendered {
    let start = Instant::now();
    // Zwei Kerne bleiben für das laufende Spiel.
    let threads = thread::available_parallelism().map_or(1, |n| n.get().saturating_sub(2).max(1));
    let sky = Sky::new(SEED);
    let cubemap = sky.cubemap(SKY_SIZE, threads);
    let base = sky_map::base(&sky, SIZE);
    info!("Himmel gerechnet in {:.2} s auf {threads} Fäden", start.elapsed().as_secs_f64());
    (cubemap, base)
}

/// Bauteil für die Kamera der Schiffsansicht; startet auch die Rechnung.
pub fn light(commands: &mut Commands, images: &mut Assets<Image>) -> GeneratedEnvironmentMapLight {
    let map = images.add(surroundings(&[], [1, 0, 0]));
    commands.insert_resource(Surroundings {
        task: Some(thread::spawn(render)),
        map: map.clone(),
        base: Vec::new(),
        sun: None,
        fade: 0.0,
    });
    GeneratedEnvironmentMapLight { environment_map: map, intensity: INTENSITY, ..default() }
}

/// Übernimmt den fertigen Himmel, blendet ihn ein und hält die Sonnenseite
/// der Spiegelung in Richtung Sonne.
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
                error!("Himmel nicht gerechnet; er bleibt schwarz.");
                state.fade = 1.0;
            }
        }
    }
    if let Some(mut skybox) = skybox {
        state.fade = (state.fade + time.delta_secs() / FADE).min(1.0);
        let fade = state.fade * state.fade * (3.0 - 2.0 * state.fade);
        // Die Karte enthält fertige lineare Werte vor dem Tonemapping.
        skybox.brightness = fade / Exposure::default().exposure();
    }
    let sun = sky_map::sun_step(to_scene(-frame.ship.pos));
    if state.sun != Some(sun) {
        state.sun = Some(sun);
        if let Err(e) = images.insert(state.map.id(), surroundings(&state.base, sun)) {
            error!("Spiegelumgebung nicht erneuert: {e}");
        }
    }
}
