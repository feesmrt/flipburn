//! The jets of the main engines. `mission::model` says where they are and how large, the shader
//! `plume.wgsl` draws the glowing gas inside a tube around each.
//!
//! [`ship_view::spawn_ship`](crate::ship_view::spawn_ship) only places one [`Plume`] per engine;
//! [`draw`] gives it its tube and material and follows the thrust.

use crate::{
    Game,
    screenshot::Shot,
    ship_view::{Frame, NO_SHADOWS, mesh, quat, vec3},
};
use bevy::{
    asset::embedded_asset,
    mesh::MeshVertexBufferLayoutRef,
    pbr::{MaterialPipeline, MaterialPipelineKey},
    prelude::*,
    render::render_resource::{
        AsBindGroup, Face, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError,
    },
    shader::ShaderRef,
};
use mission::{
    fleet::design,
    model,
    scene::{quat_to_scene, to_scene},
};

const SHADER: &str = "embedded://game/plume.wgsl";
/// The streaks repeat after this many s, before `f32` gets coarse.
const TIME_WRAP: f32 = 600.0;

/// Exhaust jet of the main engine at this index in [`mission::fleet::Design::nozzles`].
#[derive(Component)]
pub struct Plume(pub usize);

/// Values of one jet; same layout as in `plume.wgsl`.
#[derive(ShaderType, Clone, Default)]
struct Uniforms {
    local_from_world: Mat4,
    /// Length and radius in m, power, time in s.
    shape: Vec4,
    /// Radius of the tube in jet radii.
    tube: Vec4,
}

/// Material of one jet.
#[derive(Asset, TypePath, AsBindGroup, Clone, Default)]
pub struct PlumeMaterial {
    #[uniform(0)]
    data: Uniforms,
}

impl Material for PlumeMaterial {
    fn fragment_shader() -> ShaderRef {
        SHADER.into()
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

/// Embeds the shader and registers the material.
pub struct PlumePlugin;

impl Plugin for PlumePlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "plume.wgsl");
        app.add_plugins(MaterialPlugin::<PlumeMaterial>::default());
    }
}

/// The material of a jet of a ship that stands at `origin` in the scene, turned by `turn`; its
/// mouth `root` is in the scene axes of the ship, the rest as [`model::plume_shape`] gives it.
pub fn jet(origin: Vec3, turn: Quat, root: Vec3, shape: Vec4) -> PlumeMaterial {
    let world_from_jet = Mat4::from_rotation_translation(turn, origin + turn * root);
    PlumeMaterial {
        data: Uniforms {
            local_from_world: world_from_jet.inverse(),
            shape,
            tube: Vec4::new(model::PLUME_TUBE as f32, 0.0, 0.0, 0.0),
        },
    }
}

/// Gives new jets their tube and shows all with length, width and brightness from the thrust.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn draw(
    mut commands: Commands,
    mut game: ResMut<Game>,
    frame: Res<Frame>,
    time: Res<Time<Real>>,
    shot: Option<Res<Shot>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<PlumeMaterial>>,
    mut tube: Local<Option<Handle<Mesh>>>,
    mut clock: Local<f32>,
    fresh: Query<Entity, (With<Plume>, Without<MeshMaterial3d<PlumeMaterial>>)>,
    mut plumes: Query<(&Plume, &MeshMaterial3d<PlumeMaterial>, &mut Transform, &mut Visibility)>,
) {
    for entity in &fresh {
        let tube = tube.get_or_insert_with(|| meshes.add(mesh(model::plume_tube())));
        let material = materials.add(PlumeMaterial::default());
        commands.entity(entity).insert((
            Mesh3d(tube.clone()),
            MeshMaterial3d(material),
            NO_SHADOWS,
        ));
    }
    let voyage = game.voyage();
    // Pictures always show the same moment, so that they can be compared, or the one asked for.
    if shot.is_some() {
        let moment = std::env::var("FLIPBURN_JET").ok().and_then(|s| s.parse().ok());
        *clock = moment.unwrap_or(0.0);
    } else if !voyage.clock().is_paused() {
        *clock = (*clock + time.delta_secs()) % TIME_WRAP;
    }
    let (nozzles, power) = (design(voyage.ship_id()).nozzles, voyage.jet());
    let turn = quat(quat_to_scene(frame.attitude));
    for (&Plume(index), material, mut transform, mut visibility) in &mut plumes {
        let shape = nozzles.get(index).and_then(|n| model::plume_shape(n, power));
        let Some((root, length, radius)) = shape else {
            visibility.set_if_neq(Visibility::Hidden);
            continue;
        };
        visibility.set_if_neq(Visibility::Inherited);
        let (root, length, radius) = (vec3(to_scene(root)), length as f32, radius as f32);
        let wide = radius * model::PLUME_TUBE as f32;
        transform.translation = root;
        transform.scale = Vec3::new(length, wide, wide);
        if let Some(mut material) = materials.get_mut(&material.0) {
            material.data = Uniforms {
                local_from_world: Mat4::from_rotation_translation(turn, turn * root).inverse(),
                // Every jet flows a little differently.
                shape: Vec4::new(length, radius, power as f32, *clock + 3.7 * index as f32),
                tube: Vec4::new(model::PLUME_TUBE as f32, 0.0, 0.0, 0.0),
            };
        }
    }
}
