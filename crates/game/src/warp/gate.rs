//! Draws the two warp gates: the rings of `mission::warp::rings` with their lights, faint copies of
//! the lights behind the turning rings (motion blur), and the arcs that reach towards the middle.

use super::Warp;
use crate::ship_view::{Frame, mesh, quat, vec3};
use bevy::{
    asset::RenderAssetUsages,
    camera::visibility::NoFrustumCulling,
    light::{NotShadowCaster, NotShadowReceiver},
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
};
use mission::{
    scene::to_scene,
    warp::{self, rings},
};
use sim::{Quat as DQuat, Vec3 as DVec3};
use std::f64::consts::TAU;

/// Copies of the lights behind a turning ring.
const GHOSTS: usize = 5;
/// Time between two copies, s.
const GHOST_TIME: f64 = 0.0065;
/// Arcs towards the middle.
const ARCS: usize = 9;
/// Pieces of an arc.
const PIECES: usize = 40;
/// Gates further away than this are not drawn, m.
const FAR: f64 = 5e4;

/// The root of gate `0` or `1`.
#[derive(Component)]
struct Root(usize);
/// Ring `ring` of a gate; `ghost` counts the copies, 0 is the ring itself.
#[derive(Component)]
struct Turning {
    ring: usize,
    ghost: usize,
}
/// The materials of a gate.
#[derive(Component)]
struct Paint {
    hull: Handle<StandardMaterial>,
    lights: Handle<StandardMaterial>,
    ghosts: [Handle<StandardMaterial>; GHOSTS],
}
/// The arcs of a gate.
#[derive(Component)]
struct Arcs(Handle<Mesh>);

/// Registers the gates.
pub struct GatePlugin;

impl Plugin for GatePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, setup).add_systems(Update, draw.after(super::stage));
    }
}

const NO_SHADOWS: (NotShadowCaster, NotShadowReceiver) = (NotShadowCaster, NotShadowReceiver);

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let built = [0, 1, 2].map(rings::ring);
    let shapes = built.map(|r| (meshes.add(mesh(r.hull)), meshes.add(mesh(r.lights))));
    for gate in 0..2 {
        let glow = |alpha_mode| StandardMaterial { unlit: true, alpha_mode, ..default() };
        let paint = Paint {
            hull: materials.add(StandardMaterial {
                perceptual_roughness: 0.5,
                metallic: 0.25,
                reflectance: 0.2,
                // A little of the own colour, so that the shaded side does not vanish.
                emissive: LinearRgba::rgb(0.0, 0.0, 0.0),
                ..default()
            }),
            lights: materials.add(glow(AlphaMode::Opaque)),
            ghosts: std::array::from_fn(|_| materials.add(glow(AlphaMode::Add))),
        };
        let empty = meshes.add(ribbons(&[], DVec3::ZERO, 0.0));
        let root = commands
            .spawn((Transform::default(), Visibility::Hidden, Root(gate), Arcs(empty.clone())))
            .id();
        for (ring, (hull, lights)) in shapes.iter().enumerate() {
            let turning = |ghost| (Turning { ring, ghost }, Transform::default(), ChildOf(root));
            commands.spawn((turning(0), Visibility::default())).with_children(|c| {
                c.spawn((Mesh3d(hull.clone()), MeshMaterial3d(paint.hull.clone()), NO_SHADOWS));
                c.spawn((Mesh3d(lights.clone()), MeshMaterial3d(paint.lights.clone()), NO_SHADOWS));
            });
            for (k, material) in paint.ghosts.iter().enumerate() {
                commands.spawn((
                    turning(k + 1),
                    Mesh3d(lights.clone()),
                    MeshMaterial3d(material.clone()),
                    NO_SHADOWS,
                ));
            }
        }
        commands.spawn((
            Mesh3d(empty),
            MeshMaterial3d(materials.add(StandardMaterial {
                unlit: true,
                alpha_mode: AlphaMode::Add,
                cull_mode: None,
                ..default()
            })),
            Transform::default(),
            // Its bounds change every frame.
            NoFrustumCulling,
            NO_SHADOWS,
            ChildOf(root),
        ));
        commands.entity(root).insert(paint);
    }
}

/// A smooth pseudo noise from -1 to 1.
fn wave(x: f64) -> f64 {
    (x.sin() + (x * 2.31 + 1.7).sin() * 0.6 + (x * 4.13 + 0.4).sin() * 0.3) / 1.9
}

/// One filament: its points, width in m and brightness.
struct Line {
    points: Vec<DVec3>,
    width: f64,
    light: f64,
}

/// The filaments at time `t`: from the inner ring towards the shell around `middle`, each with a
/// fork.
fn paths(t: f64, angle: f64, middle: DVec3) -> Vec<Line> {
    let turn = DQuat::from_axis_angle(warp::RING_AXES[0], angle);
    let mut lines = Vec::new();
    for i in 0..ARCS {
        let phase = i as f64 * 2.399;
        // Creeping along the ring, so that they stay calm.
        let a = TAU * i as f64 / ARCS as f64 + 0.22 * t + 0.5 * wave(t * 0.7 + phase);
        // The ring turns; the foot of the arc sits on it where it is now.
        let foot = turn.rotate(DVec3::new(0.0, a.cos(), a.sin())) * (rings::RADII[0] - 8.0);
        let out = (foot - middle).normalize();
        let end = middle + out * (30.0 + 14.0 * wave(phase * 3.0 + t * 0.4));
        let side = out.cross(DVec3::new(1.0, 0.3, 0.2)).normalize();
        let other = out.cross(side);
        // Each swells and fades on its own, slowly.
        let light = (0.55 + 0.45 * wave(t * 2.0 + phase * 5.0)).max(0.0);
        let at = |s: f64, offset: f64| {
            let envelope = (s * std::f64::consts::PI).sin();
            let jagged = side
                * (wave(s * 11.0 - t * 2.2 + phase) * 7.0
                    + wave(s * 37.0 - t * 3.1 + offset) * 2.2)
                + other
                    * (wave(s * 13.0 - t * 1.9 + phase * 1.7) * 7.0
                        + wave(s * 43.0 - t * 2.7 + offset) * 2.2);
            foot + (end - foot) * s + jagged * envelope + side * (30.0 * s * s * envelope)
        };
        let points: Vec<DVec3> =
            (0..=PIECES).map(|k| at(k as f64 / PIECES as f64, phase)).collect();
        // A fork from a third of the way.
        let start = points[PIECES / 3];
        let tip = at(0.72, phase) + other * (22.0 * wave(phase * 7.0));
        let fork = (0..=8)
            .map(|k| {
                let s = f64::from(k) / 8.0;
                start
                    + (tip - start) * s
                    + side * (wave(s * 17.0 + t * 2.0 + phase) * 3.0 * (s * 3.0).min(1.0))
            })
            .collect();
        lines.push(Line { points, width: 1.25, light });
        lines.push(Line { points: fork, width: 0.6, light: 0.5 * light });
    }
    lines
}

/// Ribbons facing the eye along the lines: a white core and a blue glow.
fn ribbons(lines: &[Line], eye: DVec3, strength: f64) -> Mesh {
    let (mut positions, mut colors, mut indices) = (Vec::new(), Vec::new(), Vec::new());
    for line in lines {
        for (k, pair) in line.points.windows(2).enumerate() {
            let along = pair[1] - pair[0];
            let side = along.cross(eye - pair[0]);
            if side.length() < 1e-9 {
                continue;
            }
            let side = side.normalize();
            for (spread, core) in [(1.0, [1.1, 2.6, 4.2]), (5.0, [0.02, 0.09, 0.28])] {
                let base = positions.len() as u32;
                for (end, p) in pair.iter().enumerate() {
                    let s = (k + end) as f64 / (line.points.len() - 1) as f64;
                    let light = strength * line.light * (0.2 + 0.8 * s) * (1.0 - s.powi(6));
                    let core = core.map(|c: f64| (c * light) as f32);
                    for (offset, share) in [(-1.0, 0.0), (0.0, 1.0), (1.0, 0.0)] {
                        let at = *p + side * (offset * spread * line.width * (1.0 - 0.6 * s));
                        positions.push(vec3(at).to_array());
                        colors.push([core[0] * share, core[1] * share, core[2] * share, 1.0]);
                    }
                }
                for j in 0..2 {
                    let (a, b) = (base + j, base + 3 + j);
                    indices.extend([a, b, a + 1, a + 1, b, b + 1]);
                }
            }
        }
    }
    if positions.is_empty() {
        positions = vec![[0.0; 3]; 3];
        colors = vec![[0.0, 0.0, 0.0, 1.0]; 3];
        indices = vec![0, 1, 2];
    }
    let normals = vec![[0.0, 1.0, 0.0]; positions.len()];
    let usage = RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD;
    Mesh::new(PrimitiveTopology::TriangleList, usage)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
        .with_inserted_indices(Indices::U32(indices))
}

/// Places gates and rings as the moment says.
#[allow(clippy::type_complexity)]
fn draw(
    warp: Option<Res<Warp>>,
    frame: Res<Frame>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut roots: Query<(&Root, &Paint, &Arcs, &Children, &mut Transform, &mut Visibility)>,
    mut turning: Query<(&Turning, &mut Transform), Without<Root>>,
) {
    let Some(warp) = warp else { return };
    let t = frame.ship.t;
    for (&Root(index), paint, arcs, children, mut transform, mut visibility) in &mut roots {
        let gate = warp.gates[index];
        let relative = gate.orbit.state(t).pos - frame.ship.pos;
        // The gate left behind flies apart and goes out.
        let leaving = warp.run.as_ref().is_some_and(|r| r.jump.legs[0] == index);
        let dissolved = warp.moment.filter(|_| leaving).map_or(0.0, |m| m.dissolved);
        if relative.length() > FAR || dissolved > 0.999 {
            visibility.set_if_neq(Visibility::Hidden);
            continue;
        }
        visibility.set_if_neq(Visibility::Inherited);
        let into = gate.scene_rotation();
        *transform = Transform {
            translation: vec3(to_scene(relative)),
            rotation: quat(into),
            scale: Vec3::splat(rings::dissolved_scale(dissolved) as f32),
        };
        let (angles, rates, power, arc) = match warp.moment {
            Some(m) => (m.rings, m.rates, m.power, m.arcs),
            None => (warp::PARK, [0.0; 3], 0.25, 0.0),
        };
        let keep = (1.0 - dissolved) as f32;

        if let Some(mut hull) = materials.get_mut(&paint.hull) {
            hull.base_color = Color::linear_rgba(1.0, 1.0, 1.0, keep);
            hull.alpha_mode = if keep < 1.0 { AlphaMode::Blend } else { AlphaMode::Opaque };
        }
        let level = power as f32 * keep;
        if let Some(mut lights) = materials.get_mut(&paint.lights) {
            // Flying apart they become transparent, not black.
            lights.base_color = Color::linear_rgba(level, level, level, keep);
            lights.alpha_mode = if keep < 1.0 { AlphaMode::Blend } else { AlphaMode::Opaque };
        }
        let fastest = rates.iter().fold(0.0_f64, |a, r| a.max(r.abs()));
        let blur = (fastest / 9.0).clamp(0.0, 1.0) as f32;
        for (k, handle) in paint.ghosts.iter().enumerate() {
            if let Some(mut ghost) = materials.get_mut(handle) {
                let share = level * blur * 0.34 * 0.66_f32.powi(k as i32);
                ghost.base_color = Color::linear_rgb(share, share, share);
            }
        }
        for child in children {
            let Ok((&Turning { ring, ghost }, mut place)) = turning.get_mut(*child) else {
                continue;
            };
            let angle = angles[ring] - rates[ring] * GHOST_TIME * ghost as f64;
            place.rotation = quat(DQuat::from_axis_angle(warp::RING_AXES[ring], angle));
        }
        if let Some(mut shape) = meshes.get_mut(&arcs.0) {
            // Eye and middle in the frame of the gate.
            let eye = into.inverse().rotate(frame.pose.0 - to_scene(relative));
            let arrived = warp.moment.is_some_and(|m| m.arrived);
            let middle = if arrived { DVec3::ZERO } else { warp::HOLE };
            let t = warp.run.as_ref().map_or(0.0, |r| r.time);
            let lines = if arc > 0.001 { paths(t, angles[0], middle) } else { Vec::new() };
            *shape = ribbons(&lines, eye, arc * f64::from(keep));
        }
    }
}
