//! The looks of space in the ship view: lens flare, nebula haze and cool tint (one pass with
//! `space.wgsl`, after the ship view is drawn and before bloom and tonemapping), the dust around
//! the ship (a mesh rebuilt every frame) and the stronger bloom. All numbers come from
//! `mission::space`; the setting "Effects" chooses them, and off leaves the picture as without
//! them. Nothing here touches the flight: it runs on real time and only reads the voyage.
//!
//! [`SpacePlugin`] registers the pass, [`setup`] runs at `Startup`, [`apply`] and [`draw`] in
//! `Update` after the ship camera.

use crate::{
    Game,
    environment::cube,
    menu::{self, Menu, Options},
    screenshot::Shot,
    ship_view::{self, FOV_Y, Frame, NO_SHADOWS, ShipCamera, mesh, vec3},
};
use bevy::{
    asset::embedded_asset,
    camera::visibility::NoFrustumCulling,
    core_pipeline::{Core3d, Core3dSystems},
    post_process::bloom::{Bloom, BloomPrefilter},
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
            CachedRenderPipelineId, ColorTargetState, ColorWrites, FilterMode, FragmentState,
            Operations, PipelineCache, RenderPassColorAttachment, RenderPassDescriptor,
            RenderPipelineDescriptor, Sampler, SamplerBindingType, SamplerDescriptor, ShaderStages,
            ShaderType, TextureFormat, TextureSampleType, VertexState,
            binding_types::{
                sampler, texture_2d, texture_cube, texture_depth_2d, texture_depth_2d_multisampled,
                uniform_buffer,
            },
        },
        renderer::{RenderContext, RenderDevice, ViewQuery},
        texture::GpuImage,
        view::{ExtractedView, Msaa, ViewDepthTexture, ViewTarget},
    },
};
use mission::{
    fleet::design,
    model,
    scene::{quat_to_scene, to_scene},
    screen::pixel_angle,
    settings::Effects,
    space::{
        Style,
        dust::{self, Look},
        flare,
        nebula::{self, Haze},
    },
    voyage::Reference,
};
use sim::{Vec3 as DVec3, attitude::NOSE};
use std::thread::{self, JoinHandle};

/// The shader, built into the program.
const SHADER: &str = "embedded://game/space.wgsl";
/// Real seconds over which newer haze takes over.
const HAZE_FADE: f32 = 0.6;
/// What is drawn farther than this from the camera does not cover the Sun: stations, rocks and
/// the ship are nearer, planets are computed.
const SKY_BEYOND: f32 = 25_000.0;

/// Uniforms of the pass, as `Space` in the shader; present on the ship camera while effects are on.
#[derive(Component, ExtractComponent, Clone, Copy, Default, ShaderType)]
pub struct SpaceUniform {
    right: Vec4,
    up: Vec4,
    ahead: Vec4,
    sun: Vec4,
    jet: Vec4,
    shadow: Vec4,
    light: Vec4,
}

/// The two haze cube maps the pass blends.
#[derive(Resource, ExtractResource, Clone)]
pub struct HazeImages {
    older: Handle<Image>,
    newer: Handle<Image>,
}

/// State of haze and dust in the main world.
#[derive(Resource, Default)]
pub struct Sight {
    /// Haze being rendered, and from where.
    job: Option<(DVec3, JoinHandle<Haze>)>,
    /// From where the newer haze was seen.
    seen: Option<DVec3>,
    /// How far the newer haze has taken over.
    blend: f32,
    /// Offset of the dust box.
    drifted: DVec3,
    /// Strength of the dust, eased towards what the time warp allows.
    warp_fade: Option<f64>,
    /// The mesh of the dust.
    dust: Handle<Mesh>,
}

/// The dust entity.
#[derive(Component)]
pub struct Dust;

fn haze_image(haze: Haze) -> Image {
    let mut image = cube(haze.size, haze.data, TextureFormat::Rgba16Float);
    // Kept, so that it can be replaced.
    image.asset_usage = Default::default();
    image
}

/// Spawns the dust and makes the empty haze maps.
pub fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
) {
    let older = images.add(haze_image(Haze::empty(1)));
    let newer = images.add(haze_image(Haze::empty(1)));
    commands.insert_resource(HazeImages { older, newer });
    let dust = meshes.add(mesh(dust::mesh(&Look {
        offset: DVec3::ZERO,
        drift: DVec3::ZERO,
        camera: DVec3::ZERO,
        pixel_angle: 0.0,
        gas: 0.0,
        gas_color: [0.0; 3],
        strength: 0.0,
    })));
    // Seen from both sides: the kites turn as they like.
    let material =
        StandardMaterial { unlit: true, alpha_mode: AlphaMode::Add, cull_mode: None, ..default() };
    commands.spawn((
        Mesh3d(dust.clone()),
        MeshMaterial3d(materials.add(material)),
        Transform::default(),
        Visibility::Hidden,
        NoFrustumCulling,
        NO_SHADOWS,
        Dust,
    ));
    commands.insert_resource(Sight { dust, ..default() });
}

/// Lets the haze maps shrink to one texel; [`draw`] renders them anew at the next look at the ship.
pub fn free(sight: &mut Sight, haze: &HazeImages, images: &mut Assets<Image>) {
    // A haze still being rendered is dropped when it is done.
    sight.job = None;
    sight.seen = None;
    for handle in [&haze.older, &haze.newer] {
        if let Err(e) = images.insert(handle.id(), haze_image(Haze::empty(1))) {
            error!("Nebula haze not freed: {e}");
        }
    }
}

/// Sets bloom, pass and dust according to the setting.
pub fn apply(
    mut commands: Commands,
    options: Res<Options>,
    camera: Single<(Entity, &mut Bloom, &mut Camera3d), With<ShipCamera>>,
    mut dust: Single<&mut Visibility, With<Dust>>,
    mut last: Local<Option<Effects>>,
) {
    let effects = options.settings.effects;
    if *last == Some(effects) {
        return;
    }
    *last = Some(effects);
    let (entity, mut bloom, mut camera) = camera.into_inner();
    match Style::of(effects) {
        Some(style) => {
            *bloom = Bloom {
                intensity: style.bloom_intensity as f32,
                prefilter: BloomPrefilter {
                    threshold: style.bloom_threshold as f32,
                    threshold_softness: 0.3,
                },
                ..ship_view::bloom()
            };
            // The pass reads the depth.
            camera.depth_texture_usages =
                (bevy::render::render_resource::TextureUsages::from(camera.depth_texture_usages)
                    | bevy::render::render_resource::TextureUsages::TEXTURE_BINDING)
                    .into();
            commands.entity(entity).insert(SpaceUniform::default());
            **dust = Visibility::Inherited;
        }
        None => {
            *bloom = ship_view::bloom();
            commands.entity(entity).remove::<SpaceUniform>();
            **dust = Visibility::Hidden;
        }
    }
}

/// Fills the uniforms of this frame, renders haze when the ship has moved on, and rebuilds the
/// dust.
#[allow(clippy::too_many_arguments)]
pub fn draw(
    mut game: ResMut<Game>,
    frame: Res<Frame>,
    options: Res<Options>,
    time: Res<Time<Real>>,
    menu: Option<Res<Menu>>,
    placed: Option<Res<ship_view::Place>>,
    shot: Option<Res<Shot>>,
    camera: Single<(&Camera, &Projection, Option<&mut SpaceUniform>), With<ShipCamera>>,
    mut sight: ResMut<Sight>,
    mut haze: ResMut<HazeImages>,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    let Some(style) = Style::of(options.settings.effects) else { return };
    let (camera, projection, uniform) = camera.into_inner();
    // On the map there is nothing of this to see and nothing to pay for.
    if !camera.is_active {
        return;
    }
    let (Some(size), Projection::Perspective(lens), Some(mut uniform)) =
        (camera.physical_viewport_size(), projection, uniform)
    else {
        return;
    };
    let ship = frame.ship;
    let (eye, rotation) = frame.pose;
    let aspect = f64::from(size.x) / f64::from(size.y.max(1));
    let tan = (0.5 * FOV_Y).tan();
    let axis = |x, y, z| vec3(rotation.rotate(DVec3::new(x, y, z)));
    let near = lens.near;

    // Haze: rendered in a thread, at once for a picture.
    let fade = time.delta_secs() / HAZE_FADE;
    sight.blend = (sight.blend + fade).min(1.0);
    if sight.job.is_none()
        && sight.blend >= 1.0
        && sight.seen.is_none_or(|seen| Haze::outdated(seen, ship.pos))
    {
        let at = ship.pos;
        // Leaves cores for the game.
        let threads = thread::available_parallelism().map_or(1, |n| (n.get() / 3).clamp(1, 4));
        let size = Haze::size_from(at);
        sight.job = Some((at, thread::spawn(move || Haze::cubemap(at, size, threads))));
    }
    let at_once = shot.is_some() && sight.seen.is_none();
    if sight.job.as_ref().is_some_and(|(_, job)| at_once || job.is_finished())
        && let Some((at, job)) = sight.job.take()
        && let Ok(done) = job.join()
    {
        // The older map is overwritten and becomes the newer one.
        let images_now = &mut *haze;
        std::mem::swap(&mut images_now.older, &mut images_now.newer);
        if let Err(e) = images.insert(images_now.newer.id(), haze_image(done)) {
            error!("Nebula haze not renewed: {e}");
        }
        sight.blend = if sight.seen.is_none() { 1.0 } else { 0.0 };
        sight.seen = Some(at);
    }

    // The Sun, seen from the ship: the camera is next to nothing away.
    let toward_sun = to_scene(-ship.pos).normalize();
    let mut sun = Vec4::ZERO;
    if let Some(ndc) = flare::project(toward_sun, rotation, FOV_Y, aspect) {
        let open = flare::sun_visible(ship.pos, ship.t);
        let strength =
            style.flare * open * flare::edge_fade(ndc) * flare::sun_strength(ship.pos.length());
        sun = Vec4::new(ndc[0] as f32, ndc[1] as f32, strength as f32, near / SKY_BEYOND);
    }

    // The engines, from the middle of their nozzles.
    let voyage = game.voyage();
    let id = voyage.ship_id();
    let power = voyage.jet();
    let roots: Vec<DVec3> = design(id)
        .nozzles
        .iter()
        .filter_map(|n| model::plume_shape(n, power))
        .map(|(root, ..)| root)
        .collect();
    let mut jet = Vec4::ZERO;
    if !roots.is_empty() && voyage.crash().is_none() {
        let sum = roots.iter().fold(DVec3::ZERO, |a, &b| a + b);
        let turn = quat_to_scene(frame.attitude);
        let nozzle = turn.rotate(to_scene(sum * (1.0 / roots.len() as f64)));
        let from_eye = nozzle - eye;
        let aft = to_scene(frame.attitude.rotate(-NOSE));
        let depth = from_eye.dot(rotation.rotate(DVec3::new(0.0, 0.0, -1.0)));
        let ndc = flare::project(from_eye, rotation, FOV_Y, aspect);
        if let Some(ndc) = ndc.filter(|_| depth > 0.0) {
            let strength = style.jet_flare
                * flare::jet_strength(power, aft, -from_eye)
                * flare::edge_fade(ndc)
                * flare::jet_reach(from_eye.length());
            // What is more than a few metres before the nozzle covers it.
            let limit = near / (depth as f32 - 14.0).max(near);
            jet = Vec4::new(ndc[0] as f32, ndc[1] as f32, strength as f32, limit);
        }
    }

    let tint = |c: [f64; 3], w: f64| Vec4::new(c[0] as f32, c[1] as f32, c[2] as f32, w as f32);
    *uniform = SpaceUniform {
        right: axis(1.0, 0.0, 0.0).extend((tan * aspect) as f32),
        up: axis(0.0, 1.0, 0.0).extend(tan as f32),
        ahead: axis(0.0, 0.0, -1.0).extend(aspect as f32),
        sun,
        jet,
        shadow: tint(style.shadow_tint, style.haze),
        light: tint(style.light_tint, f64::from(sight.blend)),
    };

    // Dust: drifts with the speed relative to what the displays measure against.
    let around = match voyage.speed_reference() {
        Reference::Station(site) => voyage.station(site).state(ship.t).vel,
        Reference::Orbit => voyage.reference().state(ship.t).vel,
        Reference::Field(_) => voyage.speed_state().map_or(ship.vel, |s| s.vel),
    };
    // A picture that stands somewhere else has no flight to drift with.
    let drift =
        if placed.is_some() { DVec3::ZERO } else { dust::drift(to_scene(ship.vel - around)) };
    let still = voyage.clock().is_paused() || !menu::closed(menu) || voyage.crash().is_some();
    let dt = if still { 0.0 } else { time.delta_secs_f64().min(0.05) };
    sight.drifted = dust::advance(sight.drifted, drift, dt);
    let wanted = dust::warp_fade(voyage.clock().warp());
    let eased = sight
        .warp_fade
        .map_or(wanted, |now| now + (wanted - now) * (time.delta_secs_f64() * 4.0).min(1.0));
    sight.warp_fade = Some(eased);
    let (gas, gas_color) = nebula::density(ship.pos);
    let data = dust::mesh(&Look {
        offset: sight.drifted,
        drift,
        camera: eye,
        pixel_angle: pixel_angle(FOV_Y, f64::from(size.y)),
        gas,
        gas_color,
        strength: if voyage.crash().is_some() { 0.0 } else { style.dust * eased },
    });
    if let Err(e) = meshes.insert(sight.dust.id(), mesh(data)) {
        error!("Dust not renewed: {e}");
    }
}

/// Embeds the shader and registers the pass.
pub struct SpacePlugin;

impl Plugin for SpacePlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "space.wgsl");
        app.add_plugins((
            ExtractComponentPlugin::<SpaceUniform>::default(),
            UniformComponentPlugin::<SpaceUniform>::default(),
            ExtractResourcePlugin::<HazeImages>::default(),
        ));
        let Some(render) = app.get_sub_app_mut(RenderApp) else { return };
        render
            .add_systems(RenderStartup, init)
            .add_systems(Render, prepare.in_set(RenderSystems::Prepare))
            .add_systems(Core3d, render_pass.in_set(Core3dSystems::EarlyPostProcess));
    }
}

/// Layouts for one and for several samples of depth, and the pipeline in use.
#[derive(Resource)]
struct Pipeline {
    layouts: [BindGroupLayoutDescriptor; 2],
    sampler: Sampler,
    ready: Option<(TextureFormat, bool, CachedRenderPipelineId)>,
}

fn init(mut commands: Commands, device: Res<RenderDevice>) {
    let float = TextureSampleType::Float { filterable: true };
    let layout = |multisampled: bool| {
        let depth = if multisampled { texture_depth_2d_multisampled() } else { texture_depth_2d() };
        BindGroupLayoutDescriptor::new(
            "space_layout",
            &BindGroupLayoutEntries::sequential(
                ShaderStages::VERTEX_FRAGMENT,
                (
                    texture_2d(float),
                    depth,
                    uniform_buffer::<SpaceUniform>(true),
                    texture_cube(float),
                    texture_cube(float),
                    sampler(SamplerBindingType::Filtering),
                ),
            ),
        )
    };
    let sampler = device.create_sampler(&SamplerDescriptor {
        mag_filter: FilterMode::Linear,
        min_filter: FilterMode::Linear,
        ..default()
    });
    commands.insert_resource(Pipeline {
        layouts: [layout(false), layout(true)],
        sampler,
        ready: None,
    });
}

fn prepare(
    mut pipeline: ResMut<Pipeline>,
    cache: Res<PipelineCache>,
    assets: Res<AssetServer>,
    views: Query<(&ExtractedView, &Msaa), With<SpaceUniform>>,
) {
    let Some((view, msaa)) = views.iter().next() else { return };
    let many = msaa.samples() > 1;
    if pipeline.ready.is_some_and(|(format, m, _)| format == view.target_format && m == many) {
        return;
    }
    let shader: Handle<Shader> = assets.load(SHADER);
    let defs = if many { vec!["MULTISAMPLED".into()] } else { Vec::new() };
    let id = cache.queue_render_pipeline(RenderPipelineDescriptor {
        label: Some("space".into()),
        layout: vec![pipeline.layouts[usize::from(many)].clone()],
        vertex: VertexState { shader: shader.clone(), shader_defs: defs.clone(), ..default() },
        fragment: Some(FragmentState {
            shader,
            shader_defs: defs,
            targets: vec![Some(ColorTargetState {
                format: view.target_format,
                blend: None,
                write_mask: ColorWrites::ALL,
            })],
            ..default()
        }),
        ..default()
    });
    pipeline.ready = Some((view.target_format, many, id));
}

fn render_pass(
    view: ViewQuery<(&ViewTarget, &ViewDepthTexture, &DynamicUniformIndex<SpaceUniform>)>,
    pipeline: Res<Pipeline>,
    cache: Res<PipelineCache>,
    uniforms: Res<ComponentUniforms<SpaceUniform>>,
    haze: Option<Res<HazeImages>>,
    gpu: Res<RenderAssets<GpuImage>>,
    mut context: RenderContext,
) {
    let (target, depth, index) = view.into_inner();
    let (Some(haze), Some((_, many, id))) = (haze, pipeline.ready) else { return };
    let (Some(render), Some(binding)) =
        (cache.get_render_pipeline(id), uniforms.uniforms().binding())
    else {
        return;
    };
    let (Some(older), Some(newer)) = (gpu.get(&haze.older), gpu.get(&haze.newer)) else { return };
    let write = target.post_process_write();
    let group = context.render_device().create_bind_group(
        "space_bind_group",
        &cache.get_bind_group_layout(&pipeline.layouts[usize::from(many)]),
        &BindGroupEntries::sequential((
            write.source,
            depth.view(),
            binding,
            &older.texture_view,
            &newer.texture_view,
            &pipeline.sampler,
        )),
    );
    let mut pass = context.command_encoder().begin_render_pass(&RenderPassDescriptor {
        label: Some("space_pass"),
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
