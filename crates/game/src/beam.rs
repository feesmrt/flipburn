//! The tractor beam in the ship view. `mission::mining::look` says how thick it is and how it
//! fades and flows; `beam.wgsl` draws the light in a tube from the hatch to the piece, `halo.wgsl`
//! the glow that grips the piece and the source at the hatch, and two weak lamps without shadows
//! let piece and hull catch some of it. Only looks: nothing here reaches the flight or a save.
//!
//! [`BeamPlugin`] spawns everything; [`draw`] runs after `mining::draw`.

use crate::{
    Game,
    screenshot::Shot,
    ship_view::{FOV_Y, Frame, NO_SHADOWS, vec3},
};
use bevy::{
    asset::embedded_asset,
    camera::visibility::NoFrustumCulling,
    mesh::MeshVertexBufferLayoutRef,
    pbr::{MaterialPipeline, MaterialPipelineKey},
    prelude::*,
    render::render_resource::{
        AsBindGroup, Face, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError,
    },
    shader::ShaderRef,
};
use mission::{
    mining::look::{self, Beams, Strand, Target},
    scene::to_scene,
    screen::pixel_angle,
};

const BEAM_SHADER: &str = "embedded://game/beam.wgsl";
const HALO_SHADER: &str = "embedded://game/halo.wgsl";
/// The tube is this much wider than the beam, so that its soft edge has room.
const TUBE: f32 = 1.4;
/// Radius of the ball of the source at the hatch, m.
const SOURCE: f32 = 1.1;
/// Light of the lamps at full strength, lumens.
const LAMP: f32 = 60_000.0;

/// Values of a tube; same layout as in `beam.wgsl`.
#[derive(ShaderType, Clone, Default)]
struct BeamUniforms {
    local_from_world: Mat4,
    shape: Vec4,
    look: Vec4,
}

/// Values of a glow; same layout as in `halo.wgsl`.
#[derive(ShaderType, Clone, Default)]
struct HaloUniforms {
    ball: Vec4,
    look: Vec4,
}

/// Material of the tube of one beam.
#[derive(Asset, TypePath, AsBindGroup, Clone, Default)]
pub struct BeamMaterial {
    #[uniform(0)]
    data: BeamUniforms,
}

/// Material of one glow.
#[derive(Asset, TypePath, AsBindGroup, Clone, Default)]
pub struct HaloMaterial {
    #[uniform(0)]
    data: HaloUniforms,
}

impl Material for BeamMaterial {
    fn fragment_shader() -> ShaderRef {
        BEAM_SHADER.into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Add
    }

    fn enable_prepass() -> bool {
        false
    }

    fn enable_shadows() -> bool {
        false
    }

    fn specialize(
        _: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _: &MeshVertexBufferLayoutRef,
        _: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        // Back faces: also visible from inside.
        descriptor.primitive.cull_mode = Some(Face::Front);
        Ok(())
    }
}

impl Material for HaloMaterial {
    fn fragment_shader() -> ShaderRef {
        HALO_SHADER.into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Add
    }

    fn enable_prepass() -> bool {
        false
    }

    fn enable_shadows() -> bool {
        false
    }
}

/// Which of the two beams an entity shows.
#[derive(Component, Clone, Copy)]
pub enum Part {
    Tube(usize),
    Grip(usize),
    Source,
}

/// A lamp of the beam: at the piece or at the hatch.
#[derive(Component, Clone, Copy, PartialEq)]
pub enum Lamp {
    Piece,
    Hatch,
}

/// Embeds the shaders, registers the materials and spawns the hidden parts.
pub struct BeamPlugin;

impl Plugin for BeamPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "beam.wgsl");
        embedded_asset!(app, "halo.wgsl");
        app.add_plugins((
            MaterialPlugin::<BeamMaterial>::default(),
            MaterialPlugin::<HaloMaterial>::default(),
        ))
        .add_systems(Startup, setup);
    }
}

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut tubes: ResMut<Assets<BeamMaterial>>,
    mut halos: ResMut<Assets<HaloMaterial>>,
) {
    let tube = meshes.add(Cylinder::new(1.0, 1.0).mesh().resolution(16));
    let ball = meshes.add(Sphere::new(1.0).mesh().ico(2).expect("an icosphere of two steps"));
    let hidden = (Visibility::Hidden, Transform::default(), NoFrustumCulling, NO_SHADOWS);
    for i in 0..2 {
        let material = MeshMaterial3d(tubes.add(BeamMaterial::default()));
        commands.spawn((Mesh3d(tube.clone()), material, hidden.clone(), Part::Tube(i)));
        let material = MeshMaterial3d(halos.add(HaloMaterial::default()));
        commands.spawn((Mesh3d(ball.clone()), material, hidden.clone(), Part::Grip(i)));
    }
    let material = MeshMaterial3d(halos.add(HaloMaterial::default()));
    commands.spawn((Mesh3d(ball), material, hidden, Part::Source));
    for lamp in [Lamp::Piece, Lamp::Hatch] {
        let light = PointLight {
            color: Color::linear_rgb(0.3, 0.8, 0.95),
            range: 14.0,
            radius: 0.4,
            intensity: 0.0,
            ..default()
        };
        commands.spawn((light, Transform::default(), Visibility::Hidden, lamp));
    }
}

/// Every frame: follows what the beam holds and places and fills its parts.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn draw(
    window: Single<&Window>,
    frame: Res<Frame>,
    time: Res<Time<Real>>,
    shot: Option<Res<Shot>>,
    mut game: ResMut<Game>,
    mut tubes: ResMut<Assets<BeamMaterial>>,
    mut halos: ResMut<Assets<HaloMaterial>>,
    mut parts: Query<
        (
            &Part,
            &mut Transform,
            &mut Visibility,
            Option<&MeshMaterial3d<BeamMaterial>>,
            Option<&MeshMaterial3d<HaloMaterial>>,
        ),
        Without<Lamp>,
    >,
    mut lamps: Query<(&Lamp, &mut PointLight, &mut Transform, &mut Visibility), Without<Part>>,
    mut beams: Local<Beams>,
) {
    let voyage = game.voyage();
    let view = voyage.field_view();
    let eye = frame.pose.0;
    let pixel = pixel_angle(FOV_Y, f64::from(window.height()));
    let find = |id: u32| {
        let piece = view.as_ref()?.pieces.iter().find(|p| p.id == id)?;
        let at = to_scene(piece.pos);
        let drawn =
            mission::defence::effects::drawn_radius(piece.radius, (at - eye).length(), pixel);
        Some((at, drawn))
    };
    let target = view.as_ref().and_then(|v| {
        let (_, pull) = v.beam?;
        let id = v.pieces.iter().find(|p| p.locked)?.id;
        let (end, radius) = find(id)?;
        Some(Target { id, end, radius, pull })
    });
    // Nothing to do, and already tidied up.
    if target.is_none() && !beams.any() {
        return;
    }
    // The hatch relative to the ship; without a field (just left) the beam is gone at once.
    let Some(hatch) = view.as_ref().map(|v| to_scene(v.hatch)) else {
        *beams = Beams::default();
        for (_, _, mut visibility, ..) in &mut parts {
            visibility.set_if_neq(Visibility::Hidden);
        }
        for (.., mut visibility) in &mut lamps {
            visibility.set_if_neq(Visibility::Hidden);
        }
        return;
    };
    // Pictures always show the same moment, so that they can be compared, or the one asked for.
    if shot.is_some() {
        beams.step(target, find, 10.0, 0.0);
        let moment = std::env::var("FLIPBURN_JET").ok().and_then(|s| s.parse().ok());
        beams.at(moment.unwrap_or(0.0));
    } else {
        let passed = time.delta_secs_f64();
        let flow = if voyage.clock().is_paused() { 0.0 } else { passed };
        beams.step(target, find, passed, flow);
    }

    // Per beam: from the hatch towards the piece, its length, and how strong.
    let shown = |strand: &Option<Strand>| {
        let s = (*strand)?;
        let along = s.target.end - hatch;
        let long = along.length();
        let strength = s.presence * s.presence * (3.0 - 2.0 * s.presence);
        (long > 0.5).then(|| (s, vec3(along * long.recip()), long as f32, strength as f32))
    };
    let clock = beams.time as f32;
    let mouth = vec3(hatch);
    for (&part, mut transform, mut visibility, tube, halo) in &mut parts {
        let strongest =
            || beams.strands.iter().filter_map(shown).max_by(|a, b| a.3.total_cmp(&b.3));
        let drawn = match part {
            Part::Tube(i) => shown(&beams.strands[i]).and_then(|(s, dir, long, strength)| {
                let wide = look::wide(s.target.radius) as f32;
                let mut material = tubes.get_mut(&tube?.0)?;
                let turn = Quat::from_rotation_arc(Vec3::X, dir);
                let bright = strength * look::brightness(s.target.pull) as f32;
                material.data = BeamUniforms {
                    local_from_world: Mat4::from_rotation_translation(turn, mouth).inverse(),
                    shape: Vec4::new(long, look::MOUTH as f32, wide, s.flow as f32),
                    look: Vec4::new(bright, s.target.pull as f32, clock, pixel as f32),
                };
                // Far away a pixel is wider than the beam: the tube grows with it.
                let room = TUBE * wide + 2.0 * (pixel * (s.target.end - eye).length()) as f32;
                Some(Transform {
                    translation: mouth + dir * (0.5 * long),
                    rotation: Quat::from_rotation_arc(Vec3::Y, dir),
                    scale: Vec3::new(room, long, room),
                })
            }),
            Part::Grip(i) => shown(&beams.strands[i]).and_then(|(s, _, _, strength)| {
                let away = (s.target.end - eye).length();
                let piece = s.target.radius as f32;
                let ball = (look::grip(s.target.radius) + 5.0 * pixel * away) as f32;
                let middle = vec3(s.target.end);
                let mut material = halos.get_mut(&halo?.0)?;
                let bright = strength * look::brightness(s.target.pull) as f32;
                material.data = HaloUniforms {
                    ball: middle.extend(ball),
                    look: Vec4::new(piece, bright, clock, pixel as f32),
                };
                Some(Transform::from_translation(middle).with_scale(Vec3::splat(ball)))
            }),
            Part::Source => strongest().and_then(|(s, dir, _, strength)| {
                let middle = mouth + dir * 0.2;
                let mut material = halos.get_mut(&halo?.0)?;
                let bright = strength * look::brightness(s.target.pull) as f32;
                material.data = HaloUniforms {
                    ball: middle.extend(SOURCE),
                    look: Vec4::new(0.0, bright, clock, pixel as f32),
                };
                Some(Transform::from_translation(middle).with_scale(Vec3::splat(SOURCE)))
            }),
        };
        match drawn {
            Some(new) => {
                *transform = new;
                visibility.set_if_neq(Visibility::Inherited);
            }
            None => {
                visibility.set_if_neq(Visibility::Hidden);
            }
        }
    }
    let strongest = beams.strands.iter().filter_map(shown).max_by(|a, b| a.3.total_cmp(&b.3));
    for (&lamp, mut light, mut transform, mut visibility) in &mut lamps {
        let Some((s, dir, long, strength)) = strongest else {
            visibility.set_if_neq(Visibility::Hidden);
            continue;
        };
        visibility.set_if_neq(Visibility::Inherited);
        let radius = s.target.radius as f32;
        transform.translation = match lamp {
            // On the side of the hatch, so that the face the hatch camera sees is lit.
            Lamp::Piece => mouth + dir * (long - (2.0 * radius + 0.8)).max(0.0),
            Lamp::Hatch => mouth + dir * 1.2,
        };
        let share = if lamp == Lamp::Piece { 1.0 } else { 0.5 };
        light.intensity = LAMP * share * strength * look::brightness(s.target.pull) as f32;
    }
}
