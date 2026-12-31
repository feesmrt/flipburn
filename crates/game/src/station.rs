//! The stations in the ship view. Position, attitude and ring angle are computed by `sim::station`
//! and `mission::station`; here the models are only loaded and placed.
//!
//! Each model is loaded the first time the ship comes near its station
//! ([`station::wants_model`]), so that a flight never pays for one it does not see.
//!
//! In `Update`: [`load`] then [`progress`] run after the sun light, [`place`] inside the main
//! chain. [`StationModels`] holds the loaders, [`StationShadow`] tells `ship_view::shadows` whether
//! a station needs its own cascade.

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
    station::{self, RingSpin, Site},
};

/// Factor on the emissive strength of the files, so that bloom takes hold.
const GLOW: f32 = 1.5;
/// Name of the node that rotates, in the station that has a ring.
const RING: &str = "hub.ring";

/// Loading state of the station models, by place in [`Site::ALL`]; `None`: not asked for yet.
#[derive(Resource, Default)]
pub struct StationModels([Option<Loader>; Site::ALL.len()]);

/// Depth of the centre along the view and bounding radius in m, while a station needs shadows.
#[derive(Resource, Default)]
pub struct StationShadow(pub Option<(f64, f64)>);

impl StationModels {
    /// Every model asked for is loaded, or failed for good.
    pub fn settled(&self) -> bool {
        self.0.iter().flatten().all(Loader::settled)
    }

    fn loader(&mut self, site: Site) -> Option<&mut Loader> {
        self.0.get_mut(slot(site))?.as_mut()
    }
}

/// Place of a station in [`Site::ALL`].
fn slot(site: Site) -> usize {
    Site::ALL.iter().position(|&s| s == site).unwrap_or_default()
}

/// Carries position, attitude and scale of a station; invisible while too small to see.
#[derive(Component)]
pub struct Root(Site);
/// The scene below it; invisible until everything is ready.
#[derive(Component)]
pub struct Model(Site);
/// The rotating node of a model.
#[derive(Component)]
pub struct Ring;

/// Starts loading what the ship has come near, only after its own model, so that the start does
/// not take longer.
pub fn load(
    mut commands: Commands,
    assets: Res<AssetServer>,
    ship: Res<ShipModel>,
    frame: Res<Frame>,
    mut game: ResMut<Game>,
    models: Option<ResMut<StationModels>>,
    // The warp mode needs both stations before a jump arrives.
    warp: Option<Res<crate::warp::Warp>>,
) {
    if !ship.settled() {
        return;
    }
    let Some(mut models) = models else {
        commands.init_resource::<StationModels>();
        return;
    };
    for site in Site::ALL {
        let slot = slot(site);
        let there = game.voyage().station(site).state(frame.ship.t).pos;
        let wanted = warp.is_some() || station::wants_model((there - frame.ship.pos).length());
        if models.0[slot].is_some() || !wanted {
            continue;
        }
        let what = match site {
            Site::Harbor1 => "Harbor 1 model",
            Site::Depot2 => "Depot 2 model",
        };
        let loader = Loader::new(&assets, site.file(), what);
        let root = commands.spawn((Transform::default(), Visibility::Hidden, Root(site))).id();
        commands
            .spawn((WorldAssetRoot(loader.scene()), Visibility::Hidden, Model(site), ChildOf(root)))
            .observe(ready);
        models.0[slot] = Some(loader);
    }
}

/// Observer, when a scene is instantiated: adjusts materials, starts the texture work and marks
/// the ring node.
#[allow(clippy::too_many_arguments)]
fn ready(
    scene: On<WorldInstanceReady>,
    mut commands: Commands,
    sites: Query<&Model>,
    children: Query<&Children>,
    names: Query<&Name>,
    handles: Query<&MeshMaterial3d<StandardMaterial>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    mut models: ResMut<StationModels>,
) {
    let Ok(&Model(site)) = sites.get(scene.entity) else { return };
    let Some(loader) = models.loader(site) else { return };
    loader.collect(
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
    if site.ring().is_none() {
        return;
    }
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
             (neu erzeugen: tools/station). Das Spiel läuft ohne diese Station weiter."
        ),
        format!(
            "Station model not loaded: {path}\nThe file is missing or damaged \
             (to rebuild it: tools/station). The game runs on without this station."
        )
    )
}

/// Drives the loading and shows each model once ready.
pub fn progress(
    models: Option<ResMut<StationModels>>,
    assets: Res<AssetServer>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut scenes: Query<(&Model, &mut Visibility)>,
) {
    let Some(mut models) = models else { return };
    for site in Site::ALL {
        let Some(loader) = models.loader(site) else { continue };
        if loader.advance(&assets, &mut images, &mut materials, failed_text) {
            for (model, mut visibility) in &mut scenes {
                if model.0 == site {
                    *visibility = Visibility::Inherited;
                }
            }
        }
    }
}

/// Puts the stations into the picture at the same instant as the ship, spins the ring and decides
/// about shadows.
#[allow(clippy::too_many_arguments)]
pub fn place(
    time: Res<Time<Real>>,
    frame: Res<Frame>,
    window: Single<&Window>,
    mut game: ResMut<Game>,
    mut shadow: ResMut<StationShadow>,
    mut roots: Query<(&Root, &mut Transform, &mut Visibility), Without<Ring>>,
    mut ring: Query<&mut Transform, (With<Ring>, Without<Root>)>,
    mut spin: Local<RingSpin>,
) {
    shadow.0 = None;
    let t = frame.ship.t;
    let harbor = game.voyage().station(Site::Harbor1);
    let angle = spin.show(t, harbor.ring_angle(t), time.delta_secs_f64());
    for mut transform in &mut ring {
        transform.rotation = Quat::from_rotation_x(angle as f32);
    }
    let (eye, rotation) = frame.pose;
    let pixel = pixel_angle(FOV_Y, f64::from(window.height()));
    for (&Root(site), mut transform, mut visibility) in &mut roots {
        let station = game.voyage().station(site);
        let radius = site.radius();
        // First the difference in `f64`, then everything else.
        let relative = to_scene(station.state(t).pos - frame.ship.pos);
        let Some(placed) = station::placement(relative, radius, eye, pixel) else {
            visibility.set_if_neq(Visibility::Hidden);
            continue;
        };
        visibility.set_if_neq(Visibility::Inherited);
        *transform = Transform {
            translation: vec3(placed.position),
            rotation: quat(quat_to_scene(station.attitude(t))),
            scale: Vec3::splat((placed.radius / radius) as f32),
        };
        // Only one station is ever near enough for shadows.
        if station::casts_shadows((relative - eye).length(), radius, pixel) {
            let forward = rotation.rotate(sim::Vec3::new(0.0, 0.0, -1.0));
            shadow.0 = Some(((relative - eye).dot(forward), radius));
        }
    }
}
