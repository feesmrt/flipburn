//! Outside view of the ship: camera, hull, engine plume, thruster puffs, stars and lights. All
//! maths is in `mission` and `sim`; here values are only converted to `f32`. The ship stands at the
//! scene origin (floating origin), scene axes are those of `mission::scene::to_scene` (y = ecliptic
//! north), lengths in m.
//!
//! [`setup`] runs at `Startup`. In the `Update` chain of `main`, after input and camera switch:
//! [`camera`] (computes [`Frame`], which everything later reads), [`ship`], [`plume`], [`puffs`],
//! `planets::update`, [`sky`], [`light()`], [`shine`], [`engine`]; [`shadows`] follows after `light`.
//! The module owns `Frame`; [`Place`] and [`Firing`] are inserted only by the picture helper.

use crate::{
    Game, ShipView,
    blast::Blast,
    environment,
    menu::{self, Menu, Options},
    rocks::Fx,
    ship_model,
    station::StationShadow,
};
use bevy::{
    asset::RenderAssetUsages,
    core_pipeline::tonemapping::Tonemapping,
    light::{CascadeShadowConfig, DirectionalLightShadowMap, NotShadowCaster, NotShadowReceiver},
    mesh::{Indices, PrimitiveTopology},
    post_process::bloom::{Bloom, BloomCompositeMode, BloomPrefilter},
    prelude::*,
};
use mission::{
    blast,
    docking::view as dock_view,
    light,
    model::{self, MeshData},
    scene::{self, CameraMode, quat_to_scene, to_scene},
    screen::pixel_angle,
    thrusters,
};
use sim::{Quat as DQuat, State, Vec3 as DVec3};

/// Vertical field of view of the ship camera in radians.
pub const FOV_Y: f64 = 0.9;
/// The stars lie behind everything visible; in m from the camera.
const STAR_DISTANCE: f64 = 2e7;
/// Depth bias that only matters when sorting transparent things: the stars come before rings and
/// atmosphere rims, otherwise they would shine through. Their mesh is centred on the camera.
const STARS_FIRST: f32 = -4e6;
/// Number of stars.
pub const STARS: usize = 8000;
/// Seed of the star field.
pub const SEED: u64 = 1;
/// Illuminance at 1 AU in lux. At Bevy's default exposure white stays below burning out and matt
/// black stays dark.
const SUNLIGHT: f64 = 7_500.0;
/// Near plane of the ship camera in m,
pub const NEAR: f32 = 0.5;
/// and while it looks out of the hatch.
const HATCH_NEAR: f32 = 0.05;
/// Fill light in cd/m², colourless: just enough that the outline does not vanish.
const AMBIENT: f32 = 6.0;
/// Only from this brightness (after exposure) does light spread: glow, windows, plume, Sun and
/// bright stars, but not the paint in sunlight.
const BLOOM_THRESHOLD: f32 = 1.6;
/// Strength of the bloom.
const BLOOM_INTENSITY: f32 = 0.10;

/// The camera stays at least this high above a surface, in m.
const CLEARANCE: f64 = 30.0;
/// Higher during an explosion, so that one looks into it from above.
const BLAST_CLEARANCE: f64 = 110.0;

/// Camera and ship of this frame, computed by [`camera`].
#[derive(Resource)]
pub struct Frame {
    /// Ship state (heliocentric ecliptic, m and m/s) at the rendered instant.
    pub ship: State,
    /// Body to ecliptic rotation of the ship.
    pub attitude: DQuat,
    /// Position and rotation of the camera in the scene.
    pub pose: (DVec3, DQuat),
}

impl Default for Frame {
    fn default() -> Self {
        let ship = State { t: 0.0, pos: DVec3::ZERO, vel: DVec3::ZERO };
        Self { ship, attitude: DQuat::identity(), pose: (DVec3::ZERO, DQuat::identity()) }
    }
}

/// Replaces place and time of the ship in the picture; only for the picture helper.
#[derive(Resource)]
pub struct Place(pub State);

/// The camera of the ship view (order 0, render layer 0).
#[derive(Component)]
pub struct ShipCamera;
/// Parent of hull, plume, thrusters and engine lamps; carries the attitude.
#[derive(Component)]
pub struct ShipRoot;
/// Exhaust jet of the main engine.
#[derive(Component)]
pub struct Plume;
/// Gas puff of the thruster at this index in [`thrusters::THRUSTERS`].
#[derive(Component)]
pub struct Puff(usize);
/// The star mesh.
#[derive(Component)]
pub struct Sky;
/// Directional light of the Sun.
#[derive(Component)]
pub struct Sunlight;
/// Reflected light of a body, slot 0 or 1 of [`light::planetshine`].
#[derive(Component)]
pub struct Shine(usize);
/// One of the lamps of the exhaust jet.
#[derive(Component)]
pub struct EngineLamp;

/// Narrows a scene vector to `f32`.
pub fn vec3(v: DVec3) -> Vec3 {
    Vec3::new(v.x as f32, v.y as f32, v.z as f32)
}

/// Narrows a rotation to `f32`.
pub fn quat(q: DQuat) -> Quat {
    Quat::from_xyzw(q.x as f32, q.y as f32, q.z as f32, q.w as f32)
}

/// Bevy triangle mesh from mesh data; UVs and colours only if present.
pub fn mesh(data: MeshData) -> Mesh {
    let usage = RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD;
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, usage)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, data.positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, data.normals)
        .with_inserted_indices(Indices::U32(data.indices));
    if !data.uvs.is_empty() {
        mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, data.uvs);
    }
    if !data.colors.is_empty() {
        mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, data.colors);
    }
    mesh
}

/// Unlit material: the colour comes from the mesh, independent of light.
fn glowing(base_color: Color) -> StandardMaterial {
    StandardMaterial { base_color, unlit: true, ..default() }
}

/// Glow that adds to the background: plume and stars.
fn additive() -> StandardMaterial {
    StandardMaterial { alpha_mode: AlphaMode::Add, ..glowing(Color::WHITE) }
}

/// Glowing bodies and the plume do not belong into the shadow map.
const NO_SHADOWS: (NotShadowCaster, NotShadowReceiver) = (NotShadowCaster, NotShadowReceiver);

/// Resolution of the sun shadow map.
pub fn shadow_map() -> DirectionalLightShadowMap {
    DirectionalLightShadowMap { size: 4096 }
}

/// The global ambient light resource.
pub fn ambient() -> GlobalAmbientLight {
    GlobalAmbientLight { color: Color::WHITE, brightness: AMBIENT, ..default() }
}

/// Spreads only bright spots and takes nothing away from the rest.
pub fn bloom() -> Bloom {
    Bloom {
        intensity: BLOOM_INTENSITY,
        prefilter: BloomPrefilter { threshold: BLOOM_THRESHOLD, threshold_softness: 0.3 },
        composite_mode: BloomCompositeMode::Additive,
        ..Bloom::NATURAL
    }
}

/// Spawns camera (with sky environment), ship root with plume, thruster puffs and model, star
/// field, sunlight, two planetshine lights and three engine spot lights.
pub fn setup(
    mut commands: Commands,
    window: Single<&Window>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    assets: Res<AssetServer>,
) {
    let environment = environment::light(&mut commands, &mut images);
    commands.spawn((
        Camera3d::default(),
        Projection::Perspective(PerspectiveProjection {
            fov: FOV_Y as f32,
            near: NEAR,
            // Depth reaches infinitely far (reversed z), `far` only limits culling.
            far: 1e9,
            ..default()
        }),
        // Keeps the hues: TonyMcMapface made the orange-red glow look pale.
        Tonemapping::ReinhardLuminance,
        bloom(),
        Transform::default(),
        environment,
        ShipCamera,
    ));

    // Ship: root, plume and one puff per thruster nozzle, then the model.
    let plume = (meshes.add(mesh(model::plume())), materials.add(additive()));
    let ship = commands.spawn((Transform::default(), Visibility::default(), ShipRoot)).id();
    commands.spawn((
        Mesh3d(plume.0),
        MeshMaterial3d(plume.1),
        Transform::default(),
        Visibility::Hidden,
        Plume,
        NO_SHADOWS,
        ChildOf(ship),
    ));
    let puff = (meshes.add(mesh(model::puff())), materials.add(additive()));
    for (index, thruster) in thrusters::THRUSTERS.iter().enumerate() {
        let along = Quat::from_rotation_arc(Vec3::NEG_X, vec3(to_scene(thruster.exhaust)));
        commands.spawn((
            Mesh3d(puff.0.clone()),
            MeshMaterial3d(puff.1.clone()),
            Transform::from_translation(vec3(to_scene(thruster.pos))).with_rotation(along),
            Visibility::Hidden,
            Puff(index),
            NO_SHADOWS,
            ChildOf(ship),
        ));
    }
    ship_model::spawn(&mut commands, &assets, ship);

    // Star size follows the window at start.
    let angle = pixel_angle(FOV_Y, f64::from(window.height()));
    let sky = model::star_mesh(&scene::stars(STARS, SEED), STAR_DISTANCE, angle);
    commands.spawn((
        Mesh3d(meshes.add(mesh(sky))),
        MeshMaterial3d(materials.add(StandardMaterial { depth_bias: STARS_FIRST, ..additive() })),
        Transform::default(),
        Sky,
        NO_SHADOWS,
    ));
    commands.spawn((
        DirectionalLight::default(),
        CascadeShadowConfig::default(),
        Transform::default(),
        Sunlight,
    ));
    // Planetshine, hidden until a body is near.
    for slot in 0..2 {
        commands.spawn((
            DirectionalLight::default(),
            CascadeShadowConfig::default(),
            Transform::default(),
            Visibility::Hidden,
            Shine(slot),
        ));
    }
    // Lamps of the exhaust: without them the jet lights nothing.
    for index in 0..3 {
        let position = vec3(light::engine_position(index));
        commands.spawn((
            SpotLight {
                color: linear(light::ENGINE_COLOR),
                range: light::ENGINE_RANGE as f32,
                radius: 1.0,
                intensity: 0.0,
                // Without shadows the jet would shine through shield and tanks.
                shadow_maps_enabled: true,
                outer_angle: light::ENGINE_ANGLE as f32,
                inner_angle: 0.6 * light::ENGINE_ANGLE as f32,
                ..default()
            },
            Transform::from_translation(position).looking_at(vec3(light::ENGINE_AIM), Vec3::X),
            Visibility::Hidden,
            EngineLamp,
            ChildOf(ship),
        ));
    }
}

/// Linear RGB colour.
fn linear([r, g, b]: [f32; 3]) -> Color {
    Color::linear_rgb(r, g, b)
}

/// Takes the state to draw from the voyage, poses the camera (orbit or other mode, kept above the
/// ground), adds pull-back and shake of an explosion, and stores [`Frame`].
#[allow(clippy::too_many_arguments)]
pub fn camera(
    mut game: ResMut<Game>,
    mut view: ResMut<ShipView>,
    place: Option<Res<Place>>,
    explosion: Option<Res<Blast>>,
    fx: Res<Fx>,
    mut frame: ResMut<Frame>,
    camera: Single<(&mut Transform, &mut Projection), With<ShipCamera>>,
    time: Res<Time<Real>>,
    // Camera distance at the moment of impact.
    mut start: Local<Option<f64>>,
    // The journey shown, to see a new one.
    mut journey: Local<u64>,
) {
    // Docked, crashed, out of docking mode: back outside.
    let mode = dock_view::allowed(view.mode, game.voyage());
    if mode != view.mode {
        view.mode = mode;
    }
    let (mut camera, mut projection) = camera.into_inner();
    let (mut ship, attitude) = game.voyage().render_state();
    if let Some(place) = place {
        ship = place.0;
    }
    let since = explosion.as_ref().map(|b| b.since).filter(|s| s.is_finite());
    let mut orbit = view.orbit;
    // A rock that strikes the hull shakes the view; the explosion has its own way.
    let (mut eased, mut shake) = (0.0, fx.0.jolt());
    match since {
        Some(t) => {
            // Pull back by a factor, so that the mouse keeps zooming.
            let back = (blast::PULL_DISTANCE / *start.get_or_insert(orbit.distance)).max(1.0);
            eased = blast::pull(t);
            orbit.distance *= 1.0 + (back - 1.0) * eased;
            shake = blast::shake(t);
        }
        None => *start = None,
    }
    // A crash and a new journey go there at once, so an explosion is seen by the free camera.
    let voyage = game.voyage();
    let jump = voyage.crash().is_some() || voyage.journey() != *journey;
    *journey = voyage.journey();
    view.dock.step(voyage.dock_site().is_some(), jump, time.delta_secs_f64());
    let mut pose = match (view.mode, voyage.approach()) {
        (CameraMode::Hatch, Some((_, r))) => {
            scene::hatch_pose(attitude, dock_view::hatch_eye(r.along))
        }
        (CameraMode::Orbit, _) => view.dock.pose(view.mode.pose(&orbit, attitude), attitude),
        (mode, _) => mode.pose(&orbit, attitude),
    };
    // At the hatch the port comes closer than the usual near plane.
    let near = if view.mode == CameraMode::Hatch { HATCH_NEAR } else { NEAR };
    if let Projection::Perspective(lens) = projection.as_mut()
        && lens.near != near
    {
        lens.near = near;
    }
    if view.mode == CameraMode::Orbit {
        let body = scene::nearest_body(ship.pos, ship.t);
        let center = to_scene(body.position(ship.t) - ship.pos);
        let margin = CLEARANCE + (BLAST_CLEARANCE - CLEARANCE) * eased;
        pose = scene::above_ground(pose, center, body.radius(), margin);
        // On the ground the horizon is level during the impact.
        if explosion.is_some_and(|b| b.normal.length() > 0.0) {
            pose.1 = scene::level(pose.1, -center, eased);
        }
    }
    let [yaw, pitch] = shake;
    pose.1 = pose.1
        * DQuat::from_axis_angle(DVec3::new(0.0, 1.0, 0.0), yaw)
        * DQuat::from_axis_angle(DVec3::new(1.0, 0.0, 0.0), pitch);
    *frame = Frame { ship, attitude, pose };
    camera.translation = vec3(pose.0);
    camera.rotation = quat(pose.1);
}

/// Turns the ship root to the attitude.
pub fn ship(frame: Res<Frame>, mut root: Single<&mut Transform, With<ShipRoot>>) {
    root.rotation = quat(quat_to_scene(frame.attitude));
}

/// Shows the exhaust jet with length and width from the engine output.
pub fn plume(
    mut game: ResMut<Game>,
    mut plume: Single<(&mut Transform, &mut Visibility), With<Plume>>,
) {
    let (transform, visibility) = &mut *plume;
    let Some((root, length, radius)) = model::plume_shape(game.voyage().exhaust()) else {
        **visibility = Visibility::Hidden;
        return;
    };
    **visibility = Visibility::Inherited;
    transform.translation = vec3(root);
    transform.scale = Vec3::new(length as f32, radius as f32, radius as f32);
}

/// Forced thruster levels, only for the picture helper.
#[derive(Resource)]
pub struct Firing(pub [f64; thrusters::COUNT]);

/// Thruster gas puffs, smoothed in real time.
pub fn puffs(
    time: Res<Time<Real>>,
    menu: Option<Res<Menu>>,
    mut game: ResMut<Game>,
    firing: Option<Res<Firing>>,
    mut shown: Local<Option<[f64; thrusters::COUNT]>>,
    mut puffs: Query<(&Puff, &mut Transform, &mut Visibility)>,
) {
    let target = firing.map_or_else(|| game.voyage().thruster_levels(), |f| f.0);
    let shown = shown.get_or_insert([0.0; thrusters::COUNT]);
    // With the menu open there is no afterglow: after loading it would otherwise show the old
    // voyage.
    let dt = if menu::closed(menu) { time.delta_secs_f64() } else { 1e3 };
    thrusters::smooth(shown, &target, dt);
    for (&Puff(index), mut transform, mut visibility) in &mut puffs {
        let Some((length, radius)) = thrusters::puff_shape(shown[index]) else {
            visibility.set_if_neq(Visibility::Hidden);
            continue;
        };
        visibility.set_if_neq(Visibility::Inherited);
        transform.scale = Vec3::new(length as f32, radius as f32, radius as f32);
    }
}

/// The stars travel with the camera and thus stand infinitely far.
pub fn sky(frame: Res<Frame>, mut sky: Single<&mut Transform, With<Sky>>) {
    sky.translation = vec3(frame.pose.0);
}

/// Direction and strength of the sunlight at the ship.
pub fn light(
    frame: Res<Frame>,
    mut light: Single<(&mut Transform, &mut DirectionalLight), With<Sunlight>>,
) {
    let (transform, light) = &mut *light;
    // The light runs away from the Sun.
    let away = to_scene(frame.ship.pos).normalize();
    **transform = Transform::default().looking_to(vec3(away), Vec3::Y);
    light.illuminance = (SUNLIGHT * scene::render_light(frame.ship.pos)) as f32;
}

/// Planetshine from the true positions.
pub fn shine(
    frame: Res<Frame>,
    mut lights: Query<(&Shine, &mut Transform, &mut DirectionalLight, &mut Visibility)>,
) {
    let shine = light::planetshine(frame.ship.pos, frame.ship.t);
    for (&Shine(slot), mut transform, mut lamp, mut visibility) in &mut lights {
        let Some(shine) = shine[slot] else {
            visibility.set_if_neq(Visibility::Hidden);
            continue;
        };
        visibility.set_if_neq(Visibility::Inherited);
        // The light runs away from the body.
        *transform = Transform::default().looking_to(vec3(-shine.toward), Vec3::Y);
        lamp.color = linear(shine.color);
        lamp.illuminance = (SUNLIGHT * shine.strength) as f32;
    }
}

/// Lamps of the exhaust jet, strength according to engine output.
pub fn engine(
    mut game: ResMut<Game>,
    mut lamps: Query<(&mut SpotLight, &mut Visibility), With<EngineLamp>>,
) {
    // Bevy computes with lumens: I = Φ / 4π and E = I / d². The lux value is meant for 20 m
    // distance.
    let lux = SUNLIGHT * light::engine_strength(game.voyage().exhaust());
    let lumen = (lux * 20.0 * 20.0 * 4.0 * std::f64::consts::PI) as f32;
    for (mut lamp, mut visibility) in &mut lamps {
        lamp.intensity = lumen;
        visibility.set_if_neq(if lumen > 0.0 { Visibility::Inherited } else { Visibility::Hidden });
    }
}

/// One shadow cascade tight around the ship per directional light; the Sun additionally gets one
/// for a near station.
pub fn shadows(
    frame: Res<Frame>,
    station: Res<StationShadow>,
    options: Res<Options>,
    mut lights: Query<(&mut DirectionalLight, &mut CascadeShadowConfig, Has<Sunlight>)>,
    mut last: Local<Option<f64>>,
) {
    let distance = frame.pose.0.length();
    // Recompute only when zooming, otherwise the shadow map grid stays calm.
    let held = match *last {
        Some(last) if (last - distance).abs() <= 0.5 => last,
        _ => distance,
    };
    *last = Some(held);
    // The station depth also changes only in steps.
    let station = station.0.map(|(depth, radius)| ((depth / 10.0).round() * 10.0, radius + 10.0));
    let ship = scene::shadow_cascades(held, None);
    let both = scene::shadow_cascades(held, station);
    for (mut light, mut cascades, sun) in &mut lights {
        let wanted = if sun { &both } else { &ship };
        light.shadow_maps_enabled = wanted.is_some() && options.settings.shadows;
        let Some(wanted) = wanted else { continue };
        let new = CascadeShadowConfig {
            bounds: wanted.bounds.iter().map(|&b| b as f32).collect(),
            // Hard boundary: the ship's cascade stays as it would be alone.
            overlap_proportion: 0.0,
            minimum_distance: wanted.near as f32,
        };
        if cascades.bounds != new.bounds || cascades.minimum_distance != new.minimum_distance {
            *cascades = new;
        }
    }
}
