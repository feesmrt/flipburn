//! Außenansicht des Schiffs. Das Schiff steht im Ursprung; alle Rechnungen
//! liegen in `mission`, hier wird nur nach `f32` gewandelt.

use crate::{Game, ShipView, map};
use bevy::{
    asset::RenderAssetUsages,
    core_pipeline::tonemapping::Tonemapping,
    mesh::{Indices, PrimitiveTopology},
    post_process::bloom::Bloom,
    prelude::*,
};
use mission::{
    model::{self, Finish, MeshData},
    scene::{self, apparent, quat_to_scene, to_scene},
    screen::{min_radius, pixel_angle},
};
use sim::{Body, Quat as DQuat, State, Vec3 as DVec3};

pub const FOV_Y: f64 = 0.9;
/// Die Sterne liegen hinter allem Sichtbaren.
const STAR_DISTANCE: f64 = 2e7;
const STARS: usize = 6000;
const SEED: u64 = 1;
/// Beleuchtungsstärke bei 1 AE in Lux, passend zur Standardbelichtung.
const SUNLIGHT: f64 = 10_000.0;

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

#[derive(Component)]
pub struct ShipCamera;
#[derive(Component)]
pub struct ShipRoot;
#[derive(Component)]
pub struct Plume;
#[derive(Component)]
pub struct BodyView(Body);
#[derive(Component)]
pub struct Sky;
#[derive(Component)]
pub struct Sunlight;

fn vec3(v: DVec3) -> Vec3 {
    Vec3::new(v.x as f32, v.y as f32, v.z as f32)
}

fn quat(q: DQuat) -> Quat {
    Quat::from_xyzw(q.x as f32, q.y as f32, q.z as f32, q.w as f32)
}

fn mesh(data: MeshData) -> Mesh {
    let usage = RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD;
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, usage)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, data.positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, data.normals)
        .with_inserted_indices(Indices::U32(data.indices));
    if !data.colors.is_empty() {
        mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, data.colors);
    }
    mesh
}

/// Farbe kommt aus dem Netz, unabhängig vom Licht.
fn glowing(base_color: Color) -> StandardMaterial {
    StandardMaterial { base_color, unlit: true, ..default() }
}

/// Wenig metallisch: Ohne Spiegelumgebung wirkten Metalle fast schwarz.
fn finish(finish: Finish) -> StandardMaterial {
    let (rgb, metallic, roughness) = match finish {
        Finish::Hull => ([0.62, 0.64, 0.68], 0.2, 0.45),
        Finish::Dark => ([0.22, 0.22, 0.24], 0.3, 0.55),
        Finish::Tank => ([0.75, 0.62, 0.42], 0.3, 0.35),
        Finish::Radiator => ([0.28, 0.12, 0.1], 0.1, 0.8),
        Finish::Window => return glowing(Color::srgb(1.0, 1.0, 1.0)),
    };
    let [r, g, b] = rgb;
    StandardMaterial {
        base_color: Color::srgb(r, g, b),
        metallic,
        perceptual_roughness: roughness,
        ..default()
    }
}

/// Schwaches Umgebungslicht, damit die Schattenseite erkennbar bleibt.
pub fn ambient() -> GlobalAmbientLight {
    GlobalAmbientLight { color: Color::srgb(0.6, 0.7, 1.0), brightness: 400.0, ..default() }
}

pub fn setup(
    mut commands: Commands,
    window: Single<&Window>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    commands.spawn((
        Camera3d::default(),
        Projection::Perspective(PerspectiveProjection {
            fov: FOV_Y as f32,
            near: 0.5,
            // Die Tiefe reicht unendlich weit, `far` begrenzt nur das Culling.
            far: 1e9,
            ..default()
        }),
        Tonemapping::TonyMcMapface,
        Bloom::NATURAL,
        Transform::default(),
        ShipCamera,
    ));

    let parts: Vec<_> = model::ship_parts()
        .into_iter()
        .map(|(f, data)| (meshes.add(mesh(data)), materials.add(finish(f))))
        .collect();
    let plume = (meshes.add(mesh(model::plume())), materials.add(glowing(Color::WHITE)));
    commands.spawn((Transform::default(), Visibility::default(), ShipRoot)).with_children(|ship| {
        for (mesh, material) in parts {
            ship.spawn((Mesh3d(mesh), MeshMaterial3d(material), Transform::default()));
        }
        ship.spawn((
            Mesh3d(plume.0),
            MeshMaterial3d(plume.1),
            Transform::default(),
            Visibility::Hidden,
            Plume,
        ));
    });

    let planet = meshes.add(mesh(model::shaded_sphere()));
    let sun = meshes.add(mesh(model::sun_sphere()));
    for body in Body::ALL {
        let (shape, material) = if body == Body::Sun {
            (sun.clone(), glowing(Color::WHITE))
        } else {
            let [r, g, b] = map::rgb(body);
            (planet.clone(), glowing(Color::srgb(r, g, b)))
        };
        commands.spawn((
            Mesh3d(shape),
            MeshMaterial3d(materials.add(material)),
            Transform::default(),
            BodyView(body),
        ));
    }

    // Die Sterngröße richtet sich nach dem Fenster beim Start.
    let angle = pixel_angle(FOV_Y, f64::from(window.height()));
    let sky = model::star_mesh(&scene::stars(STARS, SEED), STAR_DISTANCE, angle);
    commands.spawn((
        Mesh3d(meshes.add(mesh(sky))),
        MeshMaterial3d(materials.add(glowing(Color::WHITE))),
        Transform::default(),
        Sky,
    ));
    commands.spawn((
        DirectionalLight { shadow_maps_enabled: false, ..default() },
        Transform::default(),
        Sunlight,
    ));
}

pub fn camera(
    mut game: ResMut<Game>,
    view: Res<ShipView>,
    mut frame: ResMut<Frame>,
    mut camera: Single<&mut Transform, With<ShipCamera>>,
) {
    let (ship, attitude) = game.voyage().render_state();
    let pose = view.mode.pose(&view.orbit, attitude);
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

pub fn bodies(
    frame: Res<Frame>,
    window: Single<&Window>,
    mut bodies: Query<(&BodyView, &mut Transform)>,
) {
    let eye = frame.pose.0;
    let angle = pixel_angle(FOV_Y, f64::from(window.height()));
    for (&BodyView(body), mut transform) in &mut bodies {
        let position = body.position(frame.ship.t);
        let placed = apparent(to_scene(position - frame.ship.pos), body.radius(), eye);
        // Mindestens 1 Pixel Radius, die Sonne 3: kein Planet verschwindet.
        let pixels = if body == Body::Sun { 3.0 } else { 1.0 };
        let radius = min_radius(placed.radius, (placed.position - eye).length(), angle, pixels);
        transform.translation = vec3(placed.position);
        transform.scale = Vec3::splat(radius as f32);
        if body != Body::Sun {
            transform.rotation = quat(model::sun_facing(position));
        }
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
