//! The render pass of the lens (`lens.wgsl`): after the ship view is drawn, before bloom and
//! tonemapping. The uniforms ([`LensUniform`]) sit on the ship camera, the tables and the sky in
//! [`LensImages`]; both are set every frame by the stage of the warp mode. With no hole
//! (`hole.w` = 0) the pass is left out altogether.

use bevy::{
    asset::{RenderAssetUsages, embedded_asset},
    core_pipeline::{Core3d, Core3dSystems, FullscreenShader},
    image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor},
    prelude::*,
    render::{
        Render, RenderApp, RenderStartup, RenderSystems,
        extract_component::{
            ComponentUniforms, DynamicUniformIndex, ExtractComponent, ExtractComponentPlugin,
            UniformComponentPlugin,
        },
        extract_resource::{ExtractResource, ExtractResourcePlugin},
        render_asset::RenderAssets,
        render_resource::{
            BindGroupEntries, BindGroupLayoutDescriptor, BindGroupLayoutEntries,
            CachedRenderPipelineId, ColorTargetState, ColorWrites, Extent3d, FragmentState,
            Operations, PipelineCache, RenderPassColorAttachment, RenderPassDescriptor,
            RenderPipelineDescriptor, Sampler, SamplerBindingType, SamplerDescriptor, ShaderStages,
            ShaderType, TextureDimension, TextureFormat, TextureSampleType,
            binding_types::{
                sampler, texture_2d, texture_cube, texture_depth_2d_multisampled, uniform_buffer,
            },
        },
        renderer::{RenderContext, RenderDevice, ViewQuery},
        texture::{FallbackImage, GpuImage},
        view::{ExtractedView, ViewDepthTexture, ViewTarget},
    },
};
use mission::warp::lens::{ALPHAS, ROW};

/// The shader, built into the program.
const SHADER: &str = "embedded://game/warp/lens.wgsl";

/// One planet painted into the sky, as `Planet` in the shader.
#[derive(Clone, Copy, Default, ShaderType)]
pub struct PlanetUniform {
    /// Direction from the camera and angular radius (0: none).
    pub toward: Vec4,
    /// Direction to the Sun; w = 1 for the Earth with clouds.
    pub sun: Vec4,
    /// Axes of the body in the scene.
    pub axis_x: Vec4,
    /// North pole.
    pub pole: Vec4,
    /// The third axis.
    pub axis_z: Vec4,
}

/// Uniforms of the pass, as `Warp` in the shader; the meaning of each vector is noted there.
#[derive(Component, ExtractComponent, Clone, Copy, Default, ShaderType)]
pub struct LensUniform {
    /// Camera axes in the scene.
    pub right: Vec4,
    /// Camera up.
    pub up: Vec4,
    /// Camera forward.
    pub ahead: Vec4,
    /// tan of half the field of view, aspect, near plane, time.
    pub lens: Vec4,
    /// Direction to the hole and distance in Schwarzschild radii.
    pub hole: Vec4,
    /// Disc normal and brightness.
    pub disc: Vec4,
    /// Radius in m, screen share, beta, flicker.
    pub misc: Vec4,
    /// Window active, opacity, critical angle, l.
    pub window: Vec4,
    /// Front distance, critical angle of the hole, disc radii.
    pub front: Vec4,
    /// From the scene to the own side.
    pub own_x: Vec4,
    /// Second row.
    pub own_y: Vec4,
    /// Third row.
    pub own_z: Vec4,
    /// From the scene to the far side.
    pub far_x: Vec4,
    /// Second row.
    pub far_y: Vec4,
    /// Third row.
    pub far_z: Vec4,
    /// Planet on the own side.
    pub own_planet: PlanetUniform,
    /// Planet on the far side.
    pub far_planet: PlanetUniform,
}

/// The textures of the pass.
#[derive(Resource, ExtractResource, Clone, Default)]
pub struct LensImages {
    /// Rays of the black hole.
    pub hole: Handle<Image>,
    /// Rays of the wormhole.
    pub window: Handle<Image>,
    /// Sky with stars, once computed.
    pub sky: Option<Handle<Image>>,
    /// Map of the own planet.
    pub own_map: Option<Handle<Image>>,
    /// Its clouds.
    pub own_clouds: Option<Handle<Image>>,
    /// Map of the far planet.
    pub far_map: Option<Handle<Image>>,
}

/// An empty table of rays as a texture.
pub fn table_image() -> Image {
    let size = Extent3d { width: ROW as u32, height: ALPHAS as u32, depth_or_array_layers: 1 };
    let mut image = Image::new(
        size,
        TextureDimension::D2,
        vec![0; ROW * ALPHAS * 4],
        TextureFormat::R32Float,
        RenderAssetUsages::default(),
    );
    // Read texel by texel only.
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        mag_filter: ImageFilterMode::Nearest,
        min_filter: ImageFilterMode::Nearest,
        address_mode_u: ImageAddressMode::ClampToEdge,
        ..default()
    });
    image
}

/// Registers the pass.
pub struct LensPlugin;

impl Plugin for LensPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "lens.wgsl");
        app.add_plugins((
            ExtractComponentPlugin::<LensUniform>::default(),
            UniformComponentPlugin::<LensUniform>::default(),
            ExtractResourcePlugin::<LensImages>::default(),
        ));
        let Some(render) = app.get_sub_app_mut(RenderApp) else { return };
        render
            .add_systems(RenderStartup, init)
            .add_systems(Render, prepare.in_set(RenderSystems::Prepare))
            .add_systems(Core3d, draw.in_set(Core3dSystems::EarlyPostProcess));
    }
}

#[derive(Resource)]
struct LensPipeline {
    layout: BindGroupLayoutDescriptor,
    smooth: Sampler,
    maps: Sampler,
    ready: Option<(TextureFormat, CachedRenderPipelineId)>,
}

fn init(mut commands: Commands, device: Res<RenderDevice>) {
    let float = TextureSampleType::Float { filterable: true };
    let table = TextureSampleType::Float { filterable: false };
    let layout = BindGroupLayoutDescriptor::new(
        "warp_lens_layout",
        &BindGroupLayoutEntries::sequential(
            ShaderStages::FRAGMENT,
            (
                texture_2d(float),
                sampler(SamplerBindingType::Filtering),
                texture_depth_2d_multisampled(),
                uniform_buffer::<LensUniform>(true),
                texture_2d(table),
                texture_2d(table),
                texture_cube(float),
                texture_2d(float),
                texture_2d(float),
                texture_2d(float),
                sampler(SamplerBindingType::Filtering),
            ),
        ),
    );
    let linear = SamplerDescriptor {
        mag_filter: ImageFilterMode::Linear.into(),
        min_filter: ImageFilterMode::Linear.into(),
        ..default()
    };
    let maps = SamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat.into(),
        mipmap_filter: ImageFilterMode::Linear.into(),
        ..linear.clone()
    };
    commands.insert_resource(LensPipeline {
        layout,
        smooth: device.create_sampler(&linear),
        maps: device.create_sampler(&maps),
        ready: None,
    });
}

fn prepare(
    mut pipeline: ResMut<LensPipeline>,
    cache: Res<PipelineCache>,
    shader: Res<FullscreenShader>,
    assets: Res<AssetServer>,
    views: Query<&ExtractedView, With<LensUniform>>,
) {
    let Some(view) = views.iter().next() else { return };
    if pipeline.ready.is_some_and(|(format, _)| format == view.target_format) {
        return;
    }
    let id = cache.queue_render_pipeline(RenderPipelineDescriptor {
        label: Some("warp_lens".into()),
        layout: vec![pipeline.layout.clone()],
        vertex: shader.to_vertex_state(),
        fragment: Some(FragmentState {
            shader: assets.load(SHADER),
            targets: vec![Some(ColorTargetState {
                format: view.target_format,
                blend: None,
                write_mask: ColorWrites::ALL,
            })],
            ..default()
        }),
        ..default()
    });
    pipeline.ready = Some((view.target_format, id));
}

#[allow(clippy::too_many_arguments)]
fn draw(
    view: ViewQuery<(
        &ViewTarget,
        &ViewDepthTexture,
        &LensUniform,
        &DynamicUniformIndex<LensUniform>,
    )>,
    pipeline: Res<LensPipeline>,
    cache: Res<PipelineCache>,
    uniforms: Res<ComponentUniforms<LensUniform>>,
    images: Option<Res<LensImages>>,
    gpu: Res<RenderAssets<GpuImage>>,
    fallback: Res<FallbackImage>,
    mut context: RenderContext,
) {
    let (target, depth, lens, index) = view.into_inner();
    let (Some(images), Some((_, id))) = (images, pipeline.ready) else { return };
    let (Some(render), Some(binding)) =
        (cache.get_render_pipeline(id), uniforms.uniforms().binding())
    else {
        return;
    };
    if lens.hole.w <= 0.0 {
        return;
    }
    let (Some(hole), Some(window), Some(sky)) = (
        gpu.get(&images.hole),
        gpu.get(&images.window),
        images.sky.as_ref().and_then(|h| gpu.get(h)),
    ) else {
        return;
    };
    let map = |handle: &Option<Handle<Image>>| {
        handle
            .as_ref()
            .and_then(|h| gpu.get(h))
            .map_or(&fallback.d2.texture_view, |i| &i.texture_view)
    };
    let write = target.post_process_write();
    let group = context.render_device().create_bind_group(
        "warp_lens_bind_group",
        &cache.get_bind_group_layout(&pipeline.layout),
        &BindGroupEntries::sequential((
            write.source,
            &pipeline.smooth,
            depth.view(),
            binding,
            &hole.texture_view,
            &window.texture_view,
            &sky.texture_view,
            map(&images.own_map),
            map(&images.own_clouds),
            map(&images.far_map),
            &pipeline.maps,
        )),
    );
    let mut pass = context.command_encoder().begin_render_pass(&RenderPassDescriptor {
        label: Some("warp_lens_pass"),
        color_attachments: &[Some(RenderPassColorAttachment {
            view: write.destination,
            depth_slice: None,
            resolve_target: None,
            ops: Operations::default(),
        })],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });
    pass.set_pipeline(render);
    pass.set_bind_group(0, &group, &[index.index()]);
    pass.draw(0..3, 0..1);
}
