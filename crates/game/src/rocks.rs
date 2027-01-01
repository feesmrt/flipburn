//! A swarm in the ship view: the rocks, their splinters and dust, tracers, muzzle flashes, sparks
//! and the small lights of the guns. What they look like comes from `mission::defence::shapes` and
//! `mission::defence::effects`; here only meshes and lights are kept up to date.
//!
//! [`feed`] runs while the menu is closed, after the clock and before the ship camera, which adds
//! the jolt of a hit; [`draw`] runs after the ship camera. Everything is relative to the ship
//! (the scene origin) and on render layer 0, so the map shows nothing of it.

use crate::{
    Game,
    ship_view::{FOV_Y, Frame, mesh, quat, vec3},
};
use bevy::{
    camera::visibility::NoFrustumCulling,
    light::{NotShadowCaster, NotShadowReceiver},
    prelude::*,
};
use mission::{
    defence::{
        effects::{Effects, drawn_radius, shape_of, tumble},
        shapes::{SHAPES, rock_mesh},
    },
    fleet::design,
    scene::{self, to_scene},
    screen::pixel_angle,
};
use sim::ShipId;
use sim::debris::{MAX_ROCKS, TICK};

/// Rocks further away than this are not drawn, m.
const SEEN: f64 = 12_000.0;
/// Most splinters and leaving rocks drawn at once.
const PIECES: usize = 160;
/// Lumens of a muzzle flash: a warm glint on the hull next to the gun.
const MUZZLE_LIGHT: f32 = 2.5e5;

/// The effects of the swarm.
#[derive(Resource, Default)]
pub struct Fx(pub Effects);

/// The entity that shows the rock with this place in the list.
#[derive(Component)]
pub struct RockSlot(usize);

/// The entity that shows a splinter.
#[derive(Component)]
pub struct PieceSlot(usize);

/// The mesh of everything that glows, and the one of the dust.
#[derive(Component, Clone, Copy, PartialEq)]
pub enum Cloud {
    Glow,
    Dust,
}

/// The light of one muzzle.
#[derive(Component)]
pub struct MuzzleLight(usize);

/// The rock meshes by shape and the two meshes that are rebuilt every frame.
#[derive(Resource)]
pub struct Meshes {
    rocks: Vec<Handle<Mesh>>,
    glow: Handle<Mesh>,
    dust: Handle<Mesh>,
}

/// Registers setup and resources; the two systems are part of the frame chain of `main`.
pub struct RocksPlugin;

impl Plugin for RocksPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Fx>().add_systems(Startup, setup);
    }
}

/// Makes the meshes, a pool of hidden entities and the muzzle lights.
fn setup(
    game: Res<Game>,
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let rocks: Vec<Handle<Mesh>> = (0..SHAPES).map(|s| meshes.add(mesh(rock_mesh(s)))).collect();
    let stone = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        perceptual_roughness: 0.94,
        reflectance: 0.12,
        ..default()
    });
    let hidden = (Visibility::Hidden, Transform::default(), NotShadowCaster);
    for i in 0..MAX_ROCKS {
        let body = (Mesh3d(rocks[0].clone()), MeshMaterial3d(stone.clone()));
        commands.spawn((body, hidden.clone(), RockSlot(i)));
    }
    for i in 0..PIECES {
        let body = (Mesh3d(rocks[0].clone()), MeshMaterial3d(stone.clone()));
        commands.spawn((body, hidden.clone(), PieceSlot(i)));
    }
    let empty = || {
        mesh(mission::model::MeshData {
            positions: vec![[0.0; 3]; 3],
            normals: vec![[0.0, 1.0, 0.0]; 3],
            colors: vec![[0.0; 4]; 3],
            indices: vec![0, 1, 2],
            ..default()
        })
    };
    let (glow, dust) = (meshes.add(empty()), meshes.add(empty()));
    for (cloud, shape, alpha_mode) in
        [(Cloud::Glow, &glow, AlphaMode::Add), (Cloud::Dust, &dust, AlphaMode::Blend)]
    {
        let material = materials.add(StandardMaterial {
            base_color: Color::WHITE,
            unlit: true,
            alpha_mode,
            cull_mode: None,
            ..default()
        });
        commands.spawn((
            Mesh3d(shape.clone()),
            MeshMaterial3d(material),
            hidden.clone(),
            cloud,
            NotShadowReceiver,
            NoFrustumCulling,
        ));
    }
    muzzle_lights(&mut commands, game.ship_id());
    commands.insert_resource(Meshes { rocks, glow, dust });
}

/// One light for the muzzle of every gun of `id`.
pub fn muzzle_lights(commands: &mut Commands, id: ShipId) {
    for (gun, mount) in design(id).mounts.iter().enumerate() {
        commands.spawn((
            PointLight {
                color: Color::linear_rgb(1.0, 0.55, 0.2),
                range: 45.0 * mount.scale as f32,
                radius: 0.4,
                intensity: 0.0,
                shadow_maps_enabled: false,
                ..default()
            },
            Transform::default(),
            Visibility::Hidden,
            MuzzleLight(gun),
        ));
    }
}

/// Takes what has happened from the voyage and lets the effects age.
pub fn feed(
    time: Res<Time<Real>>,
    mut game: ResMut<Game>,
    mut fx: ResMut<Fx>,
    mut journey: Local<u64>,
) {
    let voyage = game.voyage();
    if voyage.journey() != *journey {
        *journey = voyage.journey();
        fx.0.clear();
        voyage.take_defence_events();
    }
    let paused = voyage.clock().is_paused();
    fx.0.advance(if paused { 0.0 } else { time.delta_secs_f64() });
    let attitude = voyage.render_state().1;
    for event in voyage.take_defence_events() {
        fx.0.add(event, attitude);
    }
    // The rocks of a field break and spark the same way.
    for event in voyage.take_field_events() {
        fx.0.add(crate::mining::effect(event), attitude);
    }
    let destroyed = voyage.crash().is_some();
    fx.0.watch(voyage.defence().rocks());
    if !destroyed {
        fx.0.ship = voyage.ship_id();
        fx.0.guns(voyage.defence().turrets());
    }
}

/// Places rocks and splinters and rebuilds the two meshes and the lights.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn draw(
    window: Single<&Window>,
    frame: Res<Frame>,
    fx: Res<Fx>,
    parts: Res<Meshes>,
    mut game: ResMut<Game>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut bodies: Query<
        (&mut Transform, &mut Visibility, &mut Mesh3d, Option<&RockSlot>, Option<&PieceSlot>),
        Without<Cloud>,
    >,
    mut clouds: Query<(&Cloud, &mut Visibility), Without<MuzzleLight>>,
    mut lights: Query<
        (&MuzzleLight, &mut PointLight, &mut Transform, &mut Visibility),
        (Without<Cloud>, Without<Mesh3d>),
    >,
    mut busy: Local<bool>,
) {
    let voyage = game.voyage();
    let crash = voyage.crash().map(|c| c.since);
    // The part of the tick not yet flown; after the end of the ship the rocks drift on.
    let ahead = match crash {
        Some(since) => since,
        None => voyage.clock().snapshot().remainder * TICK,
    };
    let field = voyage.field_view().map(|v| v.rounds).unwrap_or_default();
    let defence = voyage.defence();
    let rocks = defence.rocks();
    let rounds = match defence.rounds() {
        _ if crash.is_some() => &[][..],
        [] => &field[..],
        swarm => swarm,
    };
    let active = !rocks.is_empty() || !rounds.is_empty() || !fx.0.quiet();
    // Nothing to do, and already tidied up.
    if !active && !*busy {
        return;
    }
    *busy = active;
    let pieces = fx.0.pieces();
    let eye = frame.pose.0;
    let pixel = pixel_angle(FOV_Y, f64::from(window.height()));
    let time = voyage.clock().elapsed() + ahead;
    for (mut transform, mut visibility, mut shape, rock, piece) in &mut bodies {
        let shown = if let Some(&RockSlot(i)) = rock {
            rocks.get(i).and_then(|r| {
                let at = to_scene(r.pos + r.vel * ahead);
                (at.length() < SEEN).then(|| {
                    let turn = tumble(u64::from(r.id), r.spin, time);
                    let radius = drawn_radius(r.size.radius(), (at - eye).length(), pixel);
                    (at, turn, radius, shape_of(r.id))
                })
            })
        } else if let Some(&PieceSlot(i)) = piece {
            pieces.get(i).map(|p| (p.position, p.rotation, p.radius, p.shape))
        } else {
            continue;
        };
        let Some((at, turn, radius, kind)) = shown else {
            visibility.set_if_neq(Visibility::Hidden);
            continue;
        };
        visibility.set_if_neq(Visibility::Inherited);
        *transform = Transform {
            translation: vec3(at),
            rotation: quat(turn),
            scale: Vec3::splat(radius as f32),
        };
        if shape.0 != parts.rocks[kind] {
            shape.0 = parts.rocks[kind].clone();
        }
    }

    let turrets = defence.turrets();
    let glow = fx.0.glow(rounds, ahead.min(TICK), turrets, frame.attitude, eye, pixel);
    let dust = fx.0.dust(eye, scene::render_light(frame.ship.pos), pixel);
    for (&cloud, mut visibility) in &mut clouds {
        let (data, handle) = match cloud {
            Cloud::Glow => (&glow, &parts.glow),
            Cloud::Dust => (&dust, &parts.dust),
        };
        if data.positions.is_empty() {
            visibility.set_if_neq(Visibility::Hidden);
        } else if let Some(mut target) = meshes.get_mut(handle) {
            *target = mesh(data.clone());
            visibility.set_if_neq(Visibility::Inherited);
        }
    }
    for (&MuzzleLight(gun), mut light, mut transform, mut visibility) in &mut lights {
        let strength = if crash.is_some() { 0.0 } else { fx.0.muzzle_flash(gun) };
        if strength <= 0.0 {
            visibility.set_if_neq(Visibility::Hidden);
            continue;
        }
        visibility.set_if_neq(Visibility::Inherited);
        light.intensity = MUZZLE_LIGHT * strength as f32;
        let Some(mount) = design(fx.0.ship).mounts.get(gun) else { continue };
        let muzzle = mount.pivot() + turrets[gun].direction(mount) * (mount.muzzle() + 0.5);
        transform.translation = vec3(to_scene(frame.attitude.rotate(muzzle)));
    }
}
