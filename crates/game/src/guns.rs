//! The guns on the hull: `assets/pdc.glb` once per mounting place of the ship, in its size, its
//! nodes `Turret`, `Cradle` and `Barrels` driven by `mission::defence::Turret`. They hang on the
//! ship root, so they turn, shade and vanish with the ship, and their materials are treated like
//! those of the hull.
//!
//! The defence moves in ticks of 1/64 s. The guns are drawn one tick behind and between the last
//! two states, so that they turn evenly whatever the frame rate; the barrels turn slower than in
//! the simulation, because six of them at full speed would seem to stand still or turn backwards.

use crate::{
    Game, glb::Loader, instruments::Power, ship_model, ship_view::ShipRoot, ship_view::quat,
    ship_view::vec3,
};
use bevy::{prelude::*, world_serialization::WorldInstanceReady};
use mission::{
    fleet::design,
    scene::{quat_to_scene, to_scene},
};
use sim::{ShipId, debris::TICK};
use std::f64::consts::{PI, TAU};

/// Model file in `assets`.
const FILE: &str = "pdc.glb";
/// Turns of the drawn barrels at full speed, rad/s.
const BARRELS: f64 = 2.3 * TAU;

/// Loading state of the gun model.
#[derive(Resource)]
pub struct GunModel {
    loader: Loader,
    /// Emission per material at full power, in the order of the materials.
    glow: Vec<LinearRgba>,
    lit: f32,
}

impl GunModel {
    /// Loaded, or failed for good.
    pub fn settled(&self) -> bool {
        self.loader.settled()
    }

    /// Materials of the guns.
    pub fn materials(&self) -> &[AssetId<StandardMaterial>] {
        self.loader.materials()
    }
}

/// Root of one gun, index into [`mission::fleet::Design::mounts`].
#[derive(Component)]
pub struct Gun(usize);

/// A moving node of one gun.
#[derive(Component, Clone, Copy)]
pub struct Joint {
    gun: usize,
    part: Moves,
}

#[derive(Clone, Copy)]
enum Moves {
    Yaw,
    Elevation,
    Barrels,
}

/// Registers loading and driving. The driving needs no order with the camera: the guns are
/// children of the ship root.
pub struct GunsPlugin;

impl Plugin for GunsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(PostStartup, setup)
            .add_systems(Update, (progress, lights, drive).run_if(resource_exists::<GunModel>));
    }
}

/// Puts the guns on the first ship.
fn setup(
    mut commands: Commands,
    assets: Res<AssetServer>,
    ship: Single<Entity, With<ShipRoot>>,
    game: Res<Game>,
) {
    load(&mut commands, &assets, *ship, game.ship_id());
}

/// Loads the gun model and puts the guns on `ship`.
pub fn load(commands: &mut Commands, assets: &AssetServer, ship: Entity, id: ShipId) {
    let model =
        GunModel { loader: Loader::new(assets, FILE, "Gun model"), glow: Vec::new(), lit: 1.0 };
    mount(commands, &model, ship, id);
    commands.insert_resource(model);
}

/// Puts one gun at every mounting place of `id` below `ship`; also after a change of ship, with
/// the model that is loaded already.
pub fn mount(commands: &mut Commands, model: &GunModel, ship: Entity, id: ShipId) {
    // Guns added later do not wait for the loading.
    let shown = if model.loader.ready() { Visibility::Inherited } else { Visibility::Hidden };
    for (index, mount) in design(id).mounts.iter().enumerate() {
        let place = Transform::from_translation(vec3(to_scene(mount.position)))
            .with_rotation(quat(quat_to_scene(mount.frame())))
            .with_scale(Vec3::splat(mount.scale as f32));
        commands
            .spawn((WorldAssetRoot(model.loader.scene()), place, shown, Gun(index), ChildOf(ship)))
            .observe(ready);
    }
}

/// Observer, when one gun is instantiated: marks its moving nodes; the first also adjusts the
/// materials, which all four share.
#[allow(clippy::too_many_arguments)]
fn ready(
    scene: On<WorldInstanceReady>,
    mut commands: Commands,
    guns: Query<&Gun>,
    children: Query<&Children>,
    names: Query<&Name>,
    handles: Query<&MeshMaterial3d<StandardMaterial>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    mut model: ResMut<GunModel>,
) {
    let Ok(&Gun(gun)) = guns.get(scene.entity) else { return };
    for entity in children.iter_descendants(scene.entity) {
        let part = match names.get(entity).map(Name::as_str) {
            Ok("Turret") => Moves::Yaw,
            Ok("Cradle") => Moves::Elevation,
            Ok("Barrels") => Moves::Barrels,
            _ => continue,
        };
        commands.entity(entity).insert(Joint { gun, part });
    }
    let model = &mut *model;
    if !model.loader.materials().is_empty() {
        return;
    }
    let glow = &mut model.glow;
    model.loader.collect(
        scene.entity,
        &children,
        &handles,
        &mut materials,
        &mut images,
        true,
        |material| {
            material.emissive *= ship_model::GLOW;
            material.reflectance = ship_model::REFLECTANCE;
            glow.push(material.emissive);
        },
    );
}

/// Drives the loading and shows the guns when it is done.
fn progress(
    mut model: ResMut<GunModel>,
    assets: Res<AssetServer>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut guns: Query<&mut Visibility, With<Gun>>,
) {
    let failed = |path: &str| {
        format!("Gun model not loaded: {path}. The game runs on without guns on the ship.")
    };
    if model.loader.advance(&assets, &mut images, &mut materials, failed) {
        guns.iter_mut().for_each(|mut v| *v = Visibility::Inherited);
    }
}

/// The lamps of the guns follow the board power, as those of the ship (learning mode).
fn lights(
    power: Res<Power>,
    mut model: ResMut<GunModel>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    if model.glow.is_empty() || model.lit == power.lights {
        return;
    }
    model.lit = power.lights;
    for (&id, &glow) in model.loader.materials().iter().zip(&model.glow) {
        if let Some(mut material) = materials.get_mut(id) {
            material.emissive = glow * power.lights;
        }
    }
}

/// Yaw and elevation of the guns at one tick.
#[derive(Clone, Default)]
struct Pose {
    tick: f64,
    angles: Vec<(f64, f64)>,
}

/// The last two states seen and the drawn turn of the barrels.
#[derive(Default)]
struct History {
    before: Pose,
    now: Pose,
    barrels: Vec<f64>,
    /// Clock of the last frame in ticks.
    seen: f64,
}

/// Turns the moving nodes.
fn drive(
    mut game: ResMut<Game>,
    mut history: Local<History>,
    mut joints: Query<(&Joint, &mut Transform)>,
) {
    let voyage = game.voyage();
    let clock = voyage.clock().snapshot();
    let tick = clock.ticks as f64;
    let at = tick + clock.remainder;
    let turrets = voyage.defence().turrets();
    let angles: Vec<(f64, f64)> = turrets.iter().map(|t| (t.yaw, t.elevation)).collect();
    let h = &mut *history;
    if tick != h.now.tick {
        // After a load or a long jump there is nothing to move from.
        let jump = !(0.0..=16.0).contains(&(tick - h.now.tick));
        h.before =
            if jump { Pose { tick: tick - 1.0, angles: angles.clone() } } else { h.now.clone() };
        h.now = Pose { tick, angles };
    } else {
        h.now.angles = angles;
    }
    // A first frame at tick 0, or another ship with other guns: nothing to move from.
    if h.before.angles.len() != h.now.angles.len() {
        h.before = Pose { tick: h.now.tick - 1.0, angles: h.now.angles.clone() };
    }
    let span = (h.now.tick - h.before.tick).max(1.0);
    let share = ((at - 1.0 - h.before.tick) / span).clamp(0.0, 1.0);
    let flown = (at - h.seen).clamp(0.0, 8.0) * TICK;
    h.seen = at;
    h.barrels.resize(turrets.len(), 0.0);
    for (angle, turret) in h.barrels.iter_mut().zip(turrets) {
        *angle = (*angle + turret.spin * BARRELS * flown) % TAU;
    }
    for (&Joint { gun, part }, mut transform) in &mut joints {
        // After a change of ship the old guns are still there for one frame.
        let (Some(&before), Some(&now)) = (h.before.angles.get(gun), h.now.angles.get(gun)) else {
            continue;
        };
        let turn = match part {
            Moves::Yaw => {
                // The shorter way round.
                let by = (now.0 - before.0 + PI).rem_euclid(TAU) - PI;
                Quat::from_rotation_y((before.0 + by * share) as f32)
            }
            Moves::Elevation => {
                Quat::from_rotation_z((before.1 + (now.1 - before.1) * share) as f32)
            }
            Moves::Barrels => Quat::from_rotation_x(h.barrels[gun] as f32),
        };
        if transform.rotation != turn {
            transform.rotation = turn;
        }
    }
}
