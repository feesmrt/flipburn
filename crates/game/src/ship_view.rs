//! Außenansicht des Schiffs. Das Schiff steht im Ursprung; alle Rechnungen
//! liegen in `mission`, hier wird nur nach `f32` gewandelt.

use crate::{
    Game, ShipView,
    blast::Blast,
    environment,
    menu::{self, Menu, Options},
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
    blast, light,
    model::{self, MeshData},
    scene::{self, CameraMode, quat_to_scene, to_scene},
    screen::pixel_angle,
    thrusters,
};
use sim::{Quat as DQuat, State, Vec3 as DVec3};

pub const FOV_Y: f64 = 0.9;
/// Die Sterne liegen hinter allem Sichtbaren.
const STAR_DISTANCE: f64 = 2e7;
/// Zählt nur beim Sortieren des Durchsichtigen: Die Sterne kommen vor Ringen
/// und Säumen, sonst schienen sie durch. Ihr Netz hat die Kamera als Mitte.
const STARS_FIRST: f32 = -4e6;
const STARS: usize = 8000;
const SEED: u64 = 1;
/// Beleuchtungsstärke bei 1 AE in Lux. Bei Bevys Standardbelichtung bleibt
/// Weiß unter dem Ausbrennen und Mattschwarz dunkel.
const SUNLIGHT: f64 = 7_500.0;
/// Fülllicht in cd/m², farblos: nur so viel, dass der Umriss nicht verschwindet.
const AMBIENT: f32 = 6.0;
/// Erst ab dieser Helligkeit (nach der Belichtung) streut etwas: Glühen,
/// Fenster, Strahl, Sonne und helle Sterne, nicht aber der Lack in der Sonne.
const BLOOM_THRESHOLD: f32 = 1.6;
const BLOOM_INTENSITY: f32 = 0.10;

/// So hoch bleibt die Kamera mindestens über einer Oberfläche, in m; bei einer
/// Explosion höher, damit man von oben in sie hineinsieht.
const CLEARANCE: f64 = 30.0;
const BLAST_CLEARANCE: f64 = 110.0;

/// Kamera und Schiff dieses Bildes, von [`camera`] berechnet.
#[derive(Resource)]
pub struct Frame {
    pub ship: State,
    pub attitude: DQuat,
    /// Ort und Drehung der Kamera in der Szene.
    pub pose: (DVec3, DQuat),
}

impl Default for Frame {
    fn default() -> Self {
        let ship = State { t: 0.0, pos: DVec3::ZERO, vel: DVec3::ZERO };
        Self { ship, attitude: DQuat::identity(), pose: (DVec3::ZERO, DQuat::identity()) }
    }
}

/// Ersetzt Ort und Zeit des Schiffs im Bild; nur für die Bildhilfe.
#[derive(Resource)]
pub struct Place(pub State);

#[derive(Component)]
pub struct ShipCamera;
#[derive(Component)]
pub struct ShipRoot;
#[derive(Component)]
pub struct Plume;
/// Gasstoß der Düse mit diesem Platz in [`thrusters::THRUSTERS`].
#[derive(Component)]
pub struct Puff(usize);
#[derive(Component)]
pub struct Sky;
#[derive(Component)]
pub struct Sunlight;
/// Rückstrahlung eines Körpers, Platz 0 oder 1 in [`light::planetshine`].
#[derive(Component)]
pub struct Shine(usize);
/// Eine der Lampen des Abgasstrahls.
#[derive(Component)]
pub struct EngineLamp;

pub fn vec3(v: DVec3) -> Vec3 {
    Vec3::new(v.x as f32, v.y as f32, v.z as f32)
}

pub fn quat(q: DQuat) -> Quat {
    Quat::from_xyzw(q.x as f32, q.y as f32, q.z as f32, q.w as f32)
}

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

/// Farbe kommt aus dem Netz, unabhängig vom Licht.
fn glowing(base_color: Color) -> StandardMaterial {
    StandardMaterial { base_color, unlit: true, ..default() }
}

/// Leuchten, das sich zum Hintergrund addiert: Strahl und Sterne.
fn additive() -> StandardMaterial {
    StandardMaterial { alpha_mode: AlphaMode::Add, ..glowing(Color::WHITE) }
}

/// Leuchtende Körper und der Strahl gehören nicht in die Schattenkarte.
const NO_SHADOWS: (NotShadowCaster, NotShadowReceiver) = (NotShadowCaster, NotShadowReceiver);

pub fn shadow_map() -> DirectionalLightShadowMap {
    DirectionalLightShadowMap { size: 4096 }
}

pub fn ambient() -> GlobalAmbientLight {
    GlobalAmbientLight { color: Color::WHITE, brightness: AMBIENT, ..default() }
}

/// Streut nur helle Stellen und nimmt dem Rest nichts weg.
pub fn bloom() -> Bloom {
    Bloom {
        intensity: BLOOM_INTENSITY,
        prefilter: BloomPrefilter { threshold: BLOOM_THRESHOLD, threshold_softness: 0.3 },
        composite_mode: BloomCompositeMode::Additive,
        ..Bloom::NATURAL
    }
}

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
            near: 0.5,
            // Die Tiefe reicht unendlich weit, `far` begrenzt nur das Culling.
            far: 1e9,
            ..default()
        }),
        // Hält die Farbtöne: TonyMcMapface ließ das orangerote Glühen blass
        // werden.
        Tonemapping::ReinhardLuminance,
        bloom(),
        Transform::default(),
        environment,
        ShipCamera,
    ));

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

    // Die Sterngröße richtet sich nach dem Fenster beim Start.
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
    for slot in 0..2 {
        commands.spawn((
            DirectionalLight::default(),
            CascadeShadowConfig::default(),
            Transform::default(),
            Visibility::Hidden,
            Shine(slot),
        ));
    }
    for index in 0..3 {
        let position = vec3(light::engine_position(index));
        commands.spawn((
            SpotLight {
                color: linear(light::ENGINE_COLOR),
                range: light::ENGINE_RANGE as f32,
                radius: 1.0,
                intensity: 0.0,
                // Ohne Schatten schiene der Strahl durch Schild und Tanks.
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

fn linear([r, g, b]: [f32; 3]) -> Color {
    Color::linear_rgb(r, g, b)
}

pub fn camera(
    mut game: ResMut<Game>,
    view: Res<ShipView>,
    place: Option<Res<Place>>,
    explosion: Option<Res<Blast>>,
    mut frame: ResMut<Frame>,
    mut camera: Single<&mut Transform, With<ShipCamera>>,
    // Kameraabstand beim Aufschlag.
    mut start: Local<Option<f64>>,
) {
    let (mut ship, attitude) = game.voyage().render_state();
    if let Some(place) = place {
        ship = place.0;
    }
    let since = explosion.as_ref().map(|b| b.since).filter(|s| s.is_finite());
    let mut orbit = view.orbit;
    let (mut eased, mut shake) = (0.0, [0.0; 2]);
    match since {
        Some(t) => {
            // Zurück als Faktor, so zoomt die Maus weiter.
            let back = (blast::PULL_DISTANCE / *start.get_or_insert(orbit.distance)).max(1.0);
            eased = blast::pull(t);
            orbit.distance *= 1.0 + (back - 1.0) * eased;
            shake = blast::shake(t);
        }
        None => *start = None,
    }
    let mut pose = view.mode.pose(&orbit, attitude);
    if view.mode == CameraMode::Orbit {
        let body = scene::nearest_body(ship.pos, ship.t);
        let center = to_scene(body.position(ship.t) - ship.pos);
        let margin = CLEARANCE + (BLAST_CLEARANCE - CLEARANCE) * eased;
        pose = scene::above_ground(pose, center, body.radius(), margin);
        // Am Boden liegt beim Aufschlag der Horizont waagrecht.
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

pub fn ship(frame: Res<Frame>, mut root: Single<&mut Transform, With<ShipRoot>>) {
    root.rotation = quat(quat_to_scene(frame.attitude));
}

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

/// Erzwungene Stärken der Steuerdüsen, nur für die Bildhilfe.
#[derive(Resource)]
pub struct Firing(pub [f64; thrusters::COUNT]);

/// Gasstöße der Steuerdüsen, in Echtzeit geglättet.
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
    // Bei offenem Menü gibt es kein Nachleuchten: Nach dem Laden zeigte es
    // sonst die alte Reise.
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

/// Die Sterne wandern mit der Kamera und stehen so unendlich fern.
pub fn sky(frame: Res<Frame>, mut sky: Single<&mut Transform, With<Sky>>) {
    sky.translation = vec3(frame.pose.0);
}

pub fn light(
    frame: Res<Frame>,
    mut light: Single<(&mut Transform, &mut DirectionalLight), With<Sunlight>>,
) {
    let (transform, light) = &mut *light;
    // Das Licht läuft von der Sonne weg.
    let away = to_scene(frame.ship.pos).normalize();
    **transform = Transform::default().looking_to(vec3(away), Vec3::Y);
    light.illuminance = (SUNLIGHT * scene::render_light(frame.ship.pos)) as f32;
}

/// Planetenschein aus den wahren Positionen.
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
        // Das Licht läuft vom Körper weg.
        *transform = Transform::default().looking_to(vec3(-shine.toward), Vec3::Y);
        lamp.color = linear(shine.color);
        lamp.illuminance = (SUNLIGHT * shine.strength) as f32;
    }
}

/// Lampen des Abgasstrahls, Stärke nach der Triebwerksleistung.
pub fn engine(
    mut game: ResMut<Game>,
    mut lamps: Query<(&mut SpotLight, &mut Visibility), With<EngineLamp>>,
) {
    // Bevy rechnet mit Lumen: I = Φ / 4π und E = I / d².
    let lux = SUNLIGHT * light::engine_strength(game.voyage().exhaust());
    let lumen = (lux * 20.0 * 20.0 * 4.0 * std::f64::consts::PI) as f32;
    for (mut lamp, mut visibility) in &mut lamps {
        lamp.intensity = lumen;
        visibility.set_if_neq(if lumen > 0.0 { Visibility::Inherited } else { Visibility::Hidden });
    }
}

/// Eine Schattenkaskade eng um das Schiff je gerichtetem Licht; die Sonne hat
/// dazu welche für eine nahe Station.
pub fn shadows(
    frame: Res<Frame>,
    station: Res<StationShadow>,
    options: Res<Options>,
    mut lights: Query<(&mut DirectionalLight, &mut CascadeShadowConfig, Has<Sunlight>)>,
    mut last: Local<Option<f64>>,
) {
    let distance = frame.pose.0.length();
    // Nur beim Zoomen neu, sonst bleibt das Raster der Karte ruhig.
    let held = match *last {
        Some(last) if (last - distance).abs() <= 0.5 => last,
        _ => distance,
    };
    *last = Some(held);
    // Auch die Tiefe der Station nur in Schritten.
    let station = station.0.map(|(depth, radius)| ((depth / 10.0).round() * 10.0, radius + 10.0));
    let ship = scene::shadow_cascades(held, None);
    let both = scene::shadow_cascades(held, station);
    for (mut light, mut cascades, sun) in &mut lights {
        let wanted = if sun { &both } else { &ship };
        light.shadow_maps_enabled = wanted.is_some() && options.settings.shadows;
        let Some(wanted) = wanted else { continue };
        let new = CascadeShadowConfig {
            bounds: wanted.bounds.iter().map(|&b| b as f32).collect(),
            // Harte Grenze: Die Kaskade des Schiffs bleibt, wie sie allein wäre.
            overlap_proportion: 0.0,
            minimum_distance: wanted.near as f32,
        };
        if cascades.bounds != new.bounds || cascades.minimum_distance != new.minimum_distance {
            *cascades = new;
        }
    }
}
