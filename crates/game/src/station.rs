//! Harbor 1 in the ship view. Position, attitude and ring angle are computed by `sim::station` and
//! `mission::station`; here the model is only loaded and placed.
//!
//! In `Update`: [`load`] then [`progress`] run after the sun light, [`place`] inside the main
//! chain. [`StationModel`] holds the loader, [`StationShadow`] tells `ship_view::shadows` whether
//! the station needs its own cascade.

use crate::{
    Game,
    glb::Loader,
    ship_model::{REFLECTANCE, ShipModel},
    ship_view::{FOV_Y, Frame, quat, vec3},
};
use bevy::{prelude::*, world_serialization::WorldInstanceReady};
use lang::t;
use mission::{
    scene::{quat_to_scene, to_scene},
    screen::pixel_angle,
    station::{self, RADIUS, RingSpin},
};

/// Model file in `assets`.
const FILE: &str = "hafen1.glb";
/// Factor on the emissive strength of the file, so that bloom takes hold.
const GLOW: f32 = 1.5;
/// Name of the node that rotates.
const RING: &str = "hub.ring";

/// Loading state of the station model; exists once loading has started.
#[derive(Resource)]
pub struct StationModel(Loader);

/// Depth of the centre along the view and bounding radius in m, while the station needs shadows.
#[derive(Resource, Default)]
pub struct StationShadow(pub Option<(f64, f64)>);

impl StationModel {
    /// Loaded, or failed for good.
    pub fn settled(&self) -> bool {
        self.0.settled()
    }
}

/// Carries position, attitude and scale; invisible while too small to see.
#[derive(Component)]
pub struct Harbor;
/// The scene below it; invisible until everything is ready.
#[derive(Component)]
pub struct Model;
/// The rotating node of the model.
#[derive(Component)]
pub struct Ring;

/// Starts loading only after the ship, so that the start does not take longer.
pub fn load(
    mut commands: Commands,
    assets: Res<AssetServer>,
    ship: Res<ShipModel>,
    model: Option<Res<StationModel>>,
) {
    if model.is_some() || !ship.settled() {
        return;
    }
    let loader = Loader::new(&assets, FILE, "Station model");
    let root = commands.spawn((Transform::default(), Visibility::Hidden, Harbor)).id();
    commands
        .spawn((WorldAssetRoot(loader.scene()), Visibility::Hidden, Model, ChildOf(root)))
        .observe(ready);
    commands.insert_resource(StationModel(loader));
}

/// Observer, when the scene is instantiated: adjusts materials, starts the texture work and marks
/// the ring node.
#[allow(clippy::too_many_arguments)]
fn ready(
    scene: On<WorldInstanceReady>,
    mut commands: Commands,
    children: Query<&Children>,
    names: Query<&Name>,
    handles: Query<&MeshMaterial3d<StandardMaterial>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    mut model: ResMut<StationModel>,
) {
    model.0.collect(
        scene.entity,
        &children,
        &handles,
        &mut materials,
        &mut images,
        false,
        |material| {
            material.emissive *= GLOW;
            // As for the ship, otherwise matt black surfaces look grey.
            material.reflectance = REFLECTANCE;
        },
    );
    let ring = children
        .iter_descendants(scene.entity)
        .find(|&e| names.get(e).is_ok_and(|n| n.as_str() == RING));
    match ring {
        Some(ring) => {
            commands.entity(ring).insert(Ring);
        }
        None => warn!("Station model without node {RING}"),
    }
}

/// Log text after a failed load of the file at `path`.
fn failed_text(path: &str) -> String {
    t!(
        format!(
            "Stationsmodell nicht geladen: {path}\nDie Datei fehlt oder ist beschädigt \
             (neu erzeugen: tools/station). Das Spiel läuft ohne Station weiter."
        ),
        format!(
            "Station model not loaded: {path}\nThe file is missing or damaged \
             (to rebuild it: tools/station). The game runs on without the station."
        )
    )
}

/// Drives the loading and shows the model once ready.
pub fn progress(
    model: Option<ResMut<StationModel>>,
    assets: Res<AssetServer>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut scene: Query<&mut Visibility, With<Model>>,
) {
    let Some(mut model) = model else { return };
    if model.0.advance(&assets, &mut images, &mut materials, failed_text) {
        scene.iter_mut().for_each(|mut v| *v = Visibility::Inherited);
    }
}

/// Puts the station into the picture at the same instant as the ship, spins the ring and decides
/// about shadows.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn place(
    time: Res<Time<Real>>,
    frame: Res<Frame>,
    window: Single<&Window>,
    mut game: ResMut<Game>,
    mut shadow: ResMut<StationShadow>,
    mut root: Query<(&mut Transform, &mut Visibility), (With<Harbor>, Without<Ring>)>,
    mut ring: Query<&mut Transform, (With<Ring>, Without<Harbor>)>,
    mut spin: Local<RingSpin>,
) {
    shadow.0 = None;
    let harbor = game.voyage().station();
    let t = frame.ship.t;
    let angle = spin.show(t, harbor.ring_angle(t), time.delta_secs_f64());
    for mut transform in &mut ring {
        transform.rotation = Quat::from_rotation_x(angle as f32);
    }
    let Ok((mut transform, mut visibility)) = root.single_mut() else { return };
    // First the difference in `f64`, then everything else.
    let relative = to_scene(harbor.state(t).pos - frame.ship.pos);
    let (eye, rotation) = frame.pose;
    let pixel = pixel_angle(FOV_Y, f64::from(window.height()));
    let Some(placed) = station::placement(relative, RADIUS, eye, pixel) else {
        visibility.set_if_neq(Visibility::Hidden);
        return;
    };
    visibility.set_if_neq(Visibility::Inherited);
    *transform = Transform {
        translation: vec3(placed.position),
        rotation: quat(quat_to_scene(harbor.attitude(t))),
        scale: Vec3::splat((placed.radius / RADIUS) as f32),
    };
    if station::casts_shadows((relative - eye).length(), pixel) {
        let forward = rotation.rotate(sim::Vec3::new(0.0, 0.0, -1.0));
        shadow.0 = Some(((relative - eye).dot(forward), RADIUS));
    }
}
