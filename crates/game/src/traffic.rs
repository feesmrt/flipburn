//! The other ships in the ship view, and their radio. Where they are is `mission::traffic`; here
//! the ships within [`MODEL_RANGE`] get their model (at most [`MODELS`] at once, freed again when
//! they are gone), further out a light with a short streak along the jet stands for them.
//!
//! [`update`] and [`radio`] run in the frame chain of `main` after the stations. The module owns
//! [`TrafficModels`]; the saving map removes it with the other models (`saving`).

use crate::{
    Game,
    glb::Loader,
    plume::{self, PlumeMaterial},
    saving::Saving,
    screenshot::Shot,
    ship_model::{GLOW, REFLECTANCE, ShipModel},
    ship_view::{FOV_Y, Frame, NO_SHADOWS, mesh, quat, vec3},
    ui::UiRoot,
};
use bevy::{
    light::NotShadowCaster, prelude::*, text::FontSize, world_serialization::WorldInstanceReady,
};
use mission::{
    arrays::{Part, pose},
    fleet::design,
    model,
    scene::{apparent, quat_to_scene, to_scene},
    screen::pixel_angle,
    traffic::{SHIPS, Sail},
};
use sim::ShipId;
use std::collections::HashMap;

/// A ship within this distance gets its model, m; it keeps it up to a fifth further.
const MODEL_RANGE: f64 = 50e3;
/// Most models of other ships at once.
const MODELS: usize = 2;
/// Up to this distance a ship is a light in the picture, m.
const LIGHT_RANGE: f64 = 2e7;
/// Size of the light and length of the streak, in pixels.
const LIGHT_PIXELS: f64 = 1.6;
const STREAK_PIXELS: f64 = 14.0;
/// Radius of the sphere standing for the ship when it is brought closer, m.
const POINT: f64 = 50.0;

/// The loaded models by file. A file the player's ship uses needs no loader of its own.
#[derive(Resource, Default)]
pub struct TrafficModels {
    loaders: HashMap<&'static str, Loader>,
}

impl TrafficModels {
    /// Whether the file is loaded for another ship: its materials are adjusted already.
    pub fn holds(&self, file: &str) -> bool {
        self.loaders.contains_key(file)
    }
}

/// Another ship with its model, and which kind it was built for.
#[derive(Component)]
pub struct Root(usize, ShipId);
/// The scene below it.
#[derive(Component)]
pub struct Model(ShipId);
/// A jet of it.
#[derive(Component)]
pub struct Jet(usize);
/// The light that stands for a ship far away.
#[derive(Component)]
pub struct Dot(usize);
/// The streak of its jet.
#[derive(Component)]
pub struct Streak(usize);
/// The greeting on the radio.
#[derive(Component)]
pub struct Radio;

/// The meshes and materials of lights.
#[derive(Resource)]
pub struct Lamps {
    sphere: Handle<Mesh>,
    tube: Handle<Mesh>,
    white: Handle<StandardMaterial>,
    jet: Handle<StandardMaterial>,
    red: Handle<StandardMaterial>,
    green: Handle<StandardMaterial>,
}

/// Registers the setup and the observer; the systems are part of the frame chain of `main`.
pub struct TrafficPlugin;

impl Plugin for TrafficPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, setup).add_observer(ready);
    }
}

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let mut glow = |r: f32, g: f32, b: f32| {
        materials.add(StandardMaterial {
            base_color: Color::linear_rgb(r, g, b),
            unlit: true,
            ..default()
        })
    };
    commands.insert_resource(Lamps {
        sphere: meshes.add(Sphere::new(1.0).mesh().ico(2).expect("two subdivisions")),
        tube: meshes.add(mesh(model::plume_tube())),
        white: glow(3.0, 3.0, 3.0),
        jet: glow(1.4, 2.4, 5.0),
        red: glow(4.0, 0.1, 0.05),
        green: glow(0.05, 3.0, 0.3),
    });
    let line = Node {
        position_type: PositionType::Absolute,
        top: Val::Percent(25.0),
        width: Val::Percent(100.0),
        justify_content: JustifyContent::Center,
        ..default()
    };
    let line = commands.spawn((line, Visibility::Hidden, UiRoot, crate::ui::BELOW_HUD)).id();
    commands.spawn((
        Text::new(""),
        TextFont { font_size: FontSize::Px(13.0), ..default() },
        TextColor(Color::srgb(0.74, 0.80, 0.94)),
        TextShadow { offset: Vec2::splat(1.0), color: Color::BLACK },
        TextLayout::justify(Justify::Center),
        Node {
            max_width: Val::Percent(80.0),
            padding: UiRect::axes(Val::Px(10.0), Val::Px(5.0)),
            ..default()
        },
        BackgroundColor(Color::srgba(0.02, 0.035, 0.06, 0.85)),
        Radio,
        ChildOf(line),
    ));
}

/// Shows the greeting of a ship near by.
pub fn radio(
    mut game: ResMut<Game>,
    text: Single<(&mut Text, &ChildOf), With<Radio>>,
    mut lines: Query<&mut Visibility>,
) {
    let (mut text, parent) = text.into_inner();
    let greeting = game.voyage().greeting();
    if let Ok(mut visibility) = lines.get_mut(parent.parent()) {
        let shown = if greeting.is_some() { Visibility::Inherited } else { Visibility::Hidden };
        visibility.set_if_neq(shown);
    }
    if let Some(greeting) = greeting {
        let wanted = greeting.text();
        if text.0 != wanted {
            text.0 = wanted;
        }
    }
}

/// Observer, when a scene is instantiated: adjusts a model of its own file and stows the arrays.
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
    models: Option<ResMut<TrafficModels>>,
) {
    let Ok(&Model(id)) = sites.get(scene.entity) else { return };
    if let Some(mut models) = models
        && let Some(loader) = models.loaders.get_mut(design(id).model)
        && loader.loading()
    {
        loader.collect(
            scene.entity,
            &children,
            &handles,
            &mut materials,
            &mut images,
            true,
            |material| {
                material.emissive *= GLOW;
                material.reflectance = REFLECTANCE;
            },
        );
    }
    for entity in children.iter_descendants(scene.entity) {
        let part = names.get(entity).ok().and_then(|n| Part::of(id, n.as_str()));
        // Other ships cast no shadows: it is hardly seen and two docked ones cost twice as much
        // with them.
        if handles.contains(entity) {
            commands.entity(entity).insert(NotShadowCaster);
        }
        if let Some((array, part)) = part {
            let pose = pose(id, array, part, 0.0, 0.0);
            let stowed = Transform {
                translation: vec3(pose.at),
                rotation: quat(pose.turn),
                scale: vec3(pose.scale),
            };
            commands.entity(entity).insert(stowed);
        }
    }
}

/// Spawns the parts of a ship that has come near.
fn build(
    commands: &mut Commands,
    assets: &AssetServer,
    models: &mut TrafficModels,
    lamps: &Lamps,
    materials: &mut Assets<PlumeMaterial>,
    sail: &Sail,
    own: &str,
) {
    let (k, id) = (sail.ship, sail.kind());
    let ship = design(id);
    // The player's model is loaded already: the same asset again.
    let scene = if ship.model == own {
        Loader::new(assets, ship.model, "Ship model").scene()
    } else {
        let loader = models.loaders.entry(ship.model);
        loader.or_insert_with(|| Loader::new(assets, ship.model, "Other ship model")).scene()
    };
    let root = commands.spawn((Transform::default(), Visibility::Hidden, Root(k, id))).id();
    commands.spawn((WorldAssetRoot(scene), Model(id), ChildOf(root)));
    for (i, _) in ship.nozzles.iter().enumerate() {
        commands.spawn((
            Mesh3d(lamps.tube.clone()),
            MeshMaterial3d(materials.add(PlumeMaterial::default())),
            Transform::default(),
            Visibility::Hidden,
            Jet(i),
            NO_SHADOWS,
            ChildOf(root),
        ));
    }
    // Navigation lights: red to port, green to starboard, white astern.
    let side = ship.half_width;
    for (at, material) in [
        (sim::Vec3::new(0.0, side, 0.0), &lamps.red),
        (sim::Vec3::new(0.0, -side, 0.0), &lamps.green),
        (sim::Vec3::new(ship.tail_x, 0.0, 0.3 * side), &lamps.white),
    ] {
        commands.spawn((
            Mesh3d(lamps.sphere.clone()),
            MeshMaterial3d(material.clone()),
            Transform::from_translation(vec3(to_scene(at)))
                .with_scale(Vec3::splat(0.012 * side as f32 + 0.05)),
            NO_SHADOWS,
            ChildOf(root),
        ));
    }
}

/// Places the other ships in the picture, loads and frees their models.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn update(
    mut commands: Commands,
    (assets, mut images, mut materials): (
        Res<AssetServer>,
        ResMut<Assets<Image>>,
        ResMut<Assets<StandardMaterial>>,
    ),
    mut plume_materials: ResMut<Assets<PlumeMaterial>>,
    mut game: ResMut<Game>,
    frame: Res<Frame>,
    saving: Res<Saving>,
    window: Single<&Window>,
    (lamps, own_model, shot): (Res<Lamps>, Option<Res<ShipModel>>, Option<Res<Shot>>),
    models: Option<ResMut<TrafficModels>>,
    mut roots: Query<(Entity, &Root, &mut Transform, &mut Visibility)>,
    mut jets: Query<
        (&Jet, &ChildOf, &MeshMaterial3d<PlumeMaterial>, &mut Transform, &mut Visibility),
        Without<Root>,
    >,
    mut dots: Query<(&Dot, &mut Transform, &mut Visibility), (Without<Root>, Without<Jet>)>,
    mut streaks: Query<
        (&Streak, &mut Transform, &mut Visibility),
        (Without<Root>, Without<Jet>, Without<Dot>),
    >,
    time: Res<Time<Real>>,
) {
    // The saving map has freed everything; nothing is to be loaded again.
    if saving.0.freed() {
        return;
    }
    let Some(mut models) = models else {
        commands.init_resource::<TrafficModels>();
        return;
    };
    let voyage = game.voyage();
    let own = design(voyage.ship_id()).model;
    // The player changes to a ship that another one flies: everything goes, so that the player's
    // loader starts with the file untouched (`refit` waits for that).
    if models.holds(own) {
        for (entity, ..) in &roots {
            commands.entity(entity).despawn();
        }
        models.loaders.clear();
        return;
    }
    let settled = own_model.is_some_and(|m| m.settled());
    // Before the player's own ship is there nothing is shown. In the map the cameras do not see
    // these things, but models are still freed once their ships are gone.
    let sails = if settled { voyage.sails_from(frame.ship) } else { Vec::new() };
    let distance = |s: &Sail| (s.pos - frame.ship.pos).length();
    let held = |k: usize| roots.iter().any(|r| r.1.0 == k);
    let mut near: Vec<&Sail> = sails
        .iter()
        .filter(|s| distance(s) <= MODEL_RANGE * if held(s.ship) { 1.2 } else { 1.0 })
        .collect();
    near.sort_by(|a, b| distance(a).total_cmp(&distance(b)));
    near.truncate(MODELS);
    let mut wanted: Vec<&Sail> = near.clone();
    // Free what is no longer wanted; the same asset must not outlive its loader's adjustments.
    for (entity, &Root(k, id), ..) in &roots {
        match wanted.iter().position(|s| s.ship == k && s.kind() == id) {
            Some(i) => {
                wanted.remove(i);
            }
            None => commands.entity(entity).despawn(),
        }
    }
    if settled {
        let used = |file: &str| near.iter().any(|s| design(s.kind()).model == file);
        models.loaders.retain(|&file, _| used(file));
        for sail in wanted {
            let materials = &mut plume_materials;
            build(&mut commands, &assets, &mut models, &lamps, materials, sail, own);
        }
    }
    for loader in models.loaders.values_mut() {
        loader.advance(&assets, &mut images, &mut materials, |path| {
            format!("Ship model not loaded: {path}")
        });
    }
    let ready = |id: ShipId| {
        let file = design(id).model;
        models.loaders.get(file).map_or(file == own && settled, Loader::ready)
    };
    let clock = if shot.is_some() { 0.0 } else { time.elapsed_secs() % 600.0 };
    let (eye, _) = frame.pose;
    for (_, &Root(k, id), mut transform, mut visibility) in &mut roots {
        let Some(sail) = sails.iter().find(|s| s.ship == k).filter(|_| ready(id)) else {
            visibility.set_if_neq(Visibility::Hidden);
            continue;
        };
        visibility.set_if_neq(Visibility::Inherited);
        let new = Transform {
            translation: vec3(to_scene(sail.pos - frame.ship.pos)),
            rotation: quat(quat_to_scene(sail.attitude)),
            scale: Vec3::ONE,
        };
        transform.set_if_neq(new);
    }
    // The jets, as strong as the acceleration asks for.
    for (&Jet(i), parent, material, mut transform, mut visibility) in &mut jets {
        let found = roots.get(parent.parent()).ok();
        let sail = found.and_then(|r| sails.iter().find(|s| s.ship == r.1.0));
        let shape = sail.and_then(|s| {
            let power = power(s)?;
            let nozzle = design(s.kind()).nozzles.get(i)?;
            Some((s, power, model::plume_shape(nozzle, power)?))
        });
        let Some((sail, power, (root, length, radius))) = shape else {
            visibility.set_if_neq(Visibility::Hidden);
            continue;
        };
        visibility.set_if_neq(Visibility::Inherited);
        let (root, length, radius) = (vec3(to_scene(root)), length as f32, radius as f32);
        let wide = radius * model::PLUME_TUBE as f32;
        transform.translation = root;
        transform.scale = Vec3::new(length, wide, wide);
        if let Some(mut material) = plume_materials.get_mut(&material.0) {
            let origin = vec3(to_scene(sail.pos - frame.ship.pos));
            let turn = quat(quat_to_scene(sail.attitude));
            let phase = clock + 3.7 * i as f32 + sail.ship as f32;
            let values = Vec4::new(length, radius, power as f32, phase);
            *material = plume::jet(origin, turn, root, values);
        }
    }
    // The lights far away.
    if dots.is_empty() && settled {
        for k in 0..SHIPS {
            let body = |m: &Handle<StandardMaterial>| {
                let hidden = (Transform::default(), Visibility::Hidden);
                (Mesh3d(lamps.sphere.clone()), MeshMaterial3d(m.clone()), hidden, NO_SHADOWS)
            };
            commands.spawn((body(&lamps.white), Dot(k)));
            commands.spawn((body(&lamps.jet), Streak(k)));
        }
        return;
    }
    let pixel = pixel_angle(FOV_Y, f64::from(window.height()));
    // A ship with its model in the picture needs no light.
    let modelled: Vec<usize> = roots.iter().filter(|r| ready(r.1.1)).map(|r| r.1.0).collect();
    let place = |k: usize| {
        let sail = sails.iter().find(|s| s.ship == k)?;
        let relative = to_scene(sail.pos - frame.ship.pos);
        let away = (relative - eye).length();
        (away <= LIGHT_RANGE && !modelled.contains(&k)).then(|| {
            let placed = apparent(relative, POINT, eye);
            let far = (placed.position - eye).length();
            (sail, placed.position, far * pixel)
        })
    };
    for (&Dot(k), mut transform, mut visibility) in &mut dots {
        let Some((_, at, size)) = place(k) else {
            visibility.set_if_neq(Visibility::Hidden);
            continue;
        };
        visibility.set_if_neq(Visibility::Inherited);
        let radius = (LIGHT_PIXELS * size) as f32;
        transform.set_if_neq(Transform::from_translation(vec3(at)).with_scale(Vec3::splat(radius)));
    }
    for (&Streak(k), mut transform, mut visibility) in &mut streaks {
        let found = place(k).filter(|(sail, ..)| sail.thrust != sim::Vec3::ZERO);
        let Some((sail, at, size)) = found else {
            visibility.set_if_neq(Visibility::Hidden);
            continue;
        };
        visibility.set_if_neq(Visibility::Inherited);
        // The jet points against the thrust.
        let back = vec3(to_scene(sail.thrust)).normalize_or_zero() * -1.0;
        let length = (STREAK_PIXELS * size) as f32;
        let thick = (0.7 * size) as f32;
        let new = Transform {
            translation: vec3(at) + back * 0.5 * length,
            rotation: Quat::from_rotation_arc(Vec3::X, back),
            scale: Vec3::new(0.5 * length, thick, thick),
        };
        transform.set_if_neq(new);
    }
}

/// How strong the jet of a ship looks, 0 to 1; `None` while its engine is off.
fn power(sail: &Sail) -> Option<f64> {
    let g = sail.thrust.length() / sim::G0;
    (g > 0.0).then(|| (0.4 + 2.0 * g).min(1.0))
}
