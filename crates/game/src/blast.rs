//! Draws the explosion on impact. Course, paths and sizes come from `mission::blast`. Without the
//! [`Blast`] resource everything is hidden and costs nothing.
//!
//! The fireball and smoke are one ray-marched volume (`blast.wgsl`) rendered by its own camera into
//! a smaller image on render layer [`CLOUD_LAYER`], then put into the ship view by a second shader
//! (`blast_show.wgsl`). Flashes, ground glow, shock wave, debris, sparks and the point light are
//! ordinary meshes.
//!
//! [`setup`] runs at `Startup`; [`BlastPlugin`] only registers materials and shaders. In `Update`:
//! [`crash`] (after the clock) turns the voyage's crash into [`Blast`]; [`systems`] ([`ship`],
//! [`update`], [`lens`], chained) run after the engine lamps. Lengths in m in scene axes.

use crate::{
    Game, ScreenState,
    guns::GunModel,
    plume::Plume,
    saving::Saving,
    ship_model::ShipModel,
    ship_view::{EngineLamp, FOV_Y, Frame, Puff, ShipCamera, ShipRoot, mesh, quat, vec3},
};
use bevy::{
    asset::{RenderAssetUsages, embedded_asset},
    camera::{
        ClearColorConfig, Hdr, RenderTarget, Viewport,
        visibility::{NoFrustumCulling, RenderLayers},
    },
    core_pipeline::tonemapping::{DebandDither, Tonemapping},
    ecs::{schedule::ScheduleConfigs, system::ScheduleSystem},
    image::{ImageAddressMode, ImageSampler, ImageSamplerDescriptor},
    light::{NotShadowCaster, NotShadowReceiver},
    mesh::MeshVertexBufferLayoutRef,
    pbr::{MaterialPipeline, MaterialPipelineKey},
    prelude::*,
    render::render_resource::{
        AsBindGroup, Extent3d, Face, RenderPipelineDescriptor, ShaderType,
        SpecializedMeshPipelineError, TextureDimension, TextureFormat,
    },
    shader::ShaderRef,
};
use mission::{
    blast::{self, Glow, Site},
    fleet::design,
    globe,
    scene::{self, quat_to_scene, to_scene},
    screen::ViewKind,
};
use sim::{Body, Vec3 as DVec3, attitude::NOSE};

/// The impact. Whoever reports it sets the resource every frame; when it is removed, everything is
/// as before.
#[derive(Resource, Clone, Copy, Debug)]
pub struct Blast {
    /// Real time in s since contact.
    pub since: f64,
    /// Surface normal in world axes (ecliptic); zero: free in space.
    pub normal: DVec3,
    /// Velocity at impact relative to the body in m/s (ecliptic).
    pub velocity: DVec3,
}

/// Reports the impact from the flight; after a restart it is gone again.
pub fn crash(mut commands: Commands, mut game: ResMut<Game>) {
    let t = game.voyage().clock().time();
    match game.voyage().crash() {
        Some(c) => commands.insert_resource(Blast {
            since: c.since,
            // The debris flies along the ground, which on an asteroid is sloped.
            normal: c.obstacle.body().map_or(c.normal, |body| body.surface_normal(t, c.normal)),
            velocity: c.velocity,
        }),
        None => commands.remove_resource::<Blast>(),
    }
}

/// Embedded ray marching shader.
const SHADER: &str = "embedded://game/blast.wgsl";
/// Embedded compositing shader.
const SHOW_SHADER: &str = "embedded://game/blast_show.wgsl";
/// A separate camera draws the cloud on this layer into an image.
const CLOUD_LAYER: usize = 1;
/// At most this share of the window pixels is computed for it; the frame time depends almost
/// entirely on that.
const CLOUD_PIXELS: f64 = 0.09;
/// Its image does not get coarser than this scale.
const COARSEST: f64 = 0.25;
/// Edge length of the 3D noise texture.
const NOISE_SIZE: u32 = 64;
/// Edge length of the glow pattern of the hull.
const PATTERN_SIZE: u32 = 256;
/// Glow levels of the debris, one material each.
const HEATS: usize = 8;
/// Frames of the ship view in which everything is drawn invisibly small, so that the pipelines are
/// ready before the first blast.
const WARM_UP: u32 = 90;

/// Uniform block of both cloud shaders (struct `Cloud` there). `bounds`: centre and radius of the
/// bounding sphere; `sun`: direction and time since contact; `ground`: normal and 1 if there is
/// ground; `dust`: ground colour; `screen`: used part of the small image (set by [`lens`]);
/// `lobes`: centre and radius; `state`: heat, density, dust share, age.
#[derive(Clone, Copy, Default, ShaderType)]
struct Uniforms {
    bounds: Vec4,
    sun: Vec4,
    ground: Vec4,
    dust: Vec4,
    screen: Vec4,
    lobes: [Vec4; blast::LOBES],
    state: [Vec4; blast::LOBES],
}

/// Ray marched cloud with its noise volume.
#[derive(Asset, TypePath, AsBindGroup, Clone)]
pub struct CloudMaterial {
    #[uniform(0)]
    data: Uniforms,
    #[texture(1, dimension = "3d")]
    #[sampler(2)]
    noise: Handle<Image>,
}

impl Material for CloudMaterial {
    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Premultiplied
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

/// Puts the image of the cloud into the scene.
#[derive(Asset, TypePath, AsBindGroup, Clone)]
pub struct ShowMaterial {
    #[uniform(0)]
    data: Uniforms,
    #[texture(1)]
    #[sampler(2)]
    low: Handle<Image>,
}

impl Material for ShowMaterial {
    fn fragment_shader() -> ShaderRef {
        SHOW_SHADER.into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Premultiplied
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
        descriptor.primitive.cull_mode = Some(Face::Front);
        Ok(())
    }
}

/// The camera that renders the cloud into the small image.
#[derive(Component)]
pub struct CloudCamera;

/// Which piece of the explosion an entity is.
#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    /// The ray marching into the small image.
    Cloud,
    /// Its display in the scene.
    Show,
    /// Flash with this index.
    Flash(usize),
    /// Glow on the ground.
    GroundGlow,
    /// Shock wave: facing the camera (`false`) or lying on the ground (`true`).
    Ring(bool),
    /// Piece of debris with this index.
    Fragment(usize),
    /// All sparks in one mesh, rebuilt every frame.
    Sparks,
    /// The point light of the blast.
    Light,
}

/// Assets the running explosion needs.
#[derive(Resource)]
pub struct Parts {
    /// Mesh of the sparks.
    sparks: Handle<Mesh>,
    /// Debris materials from cold to hot.
    heats: Vec<Handle<StandardMaterial>>,
    /// Emissive pattern for the glowing hull.
    pattern: Handle<Image>,
    /// Image of the cloud in window size; only a part of it is used.
    low: Handle<Image>,
}

/// Embeds the two shaders and registers their materials.
pub struct BlastPlugin;

impl Plugin for BlastPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "blast.wgsl");
        embedded_asset!(app, "blast_show.wgsl");
        app.add_plugins((
            MaterialPlugin::<CloudMaterial>::default(),
            MaterialPlugin::<ShowMaterial>::default(),
        ));
    }
}

/// Sampler that wraps in all directions.
fn repeating(image: &mut Image) {
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        address_mode_w: ImageAddressMode::Repeat,
        ..ImageSamplerDescriptor::linear()
    });
}

/// Additive glow with the colour from the mesh.
fn light_material() -> StandardMaterial {
    StandardMaterial {
        base_color: Color::BLACK,
        unlit: true,
        alpha_mode: AlphaMode::Add,
        cull_mode: None,
        ..default()
    }
}

/// A degenerate streak, only to create the mesh.
fn empty_streaks() -> Mesh {
    let data = mission::model::MeshData {
        positions: vec![[0.0; 3]; 3],
        normals: vec![[0.0, 1.0, 0.0]; 3],
        colors: vec![[0.0; 4]; 3],
        indices: vec![0, 1, 2],
        ..default()
    };
    mesh(data)
}

/// Creates all pieces of the explosion, hidden: noise and pattern textures, cloud and its camera,
/// flashes, glow, shock rings, sparks, debris and light.
pub fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut clouds: ResMut<Assets<CloudMaterial>>,
    mut shows: ResMut<Assets<ShowMaterial>>,
    mut images: ResMut<Assets<Image>>,
) {
    let extent =
        Extent3d { width: NOISE_SIZE, height: NOISE_SIZE, depth_or_array_layers: NOISE_SIZE };
    let mut noise = Image::new(
        extent,
        TextureDimension::D3,
        blast::noise_volume(NOISE_SIZE),
        TextureFormat::Rgba8Unorm,
        RenderAssetUsages::RENDER_WORLD,
    );
    repeating(&mut noise);
    let extent = Extent3d { width: PATTERN_SIZE, height: PATTERN_SIZE, depth_or_array_layers: 1 };
    let mut pattern = Image::new(
        extent,
        TextureDimension::D2,
        blast::hull_pattern(PATTERN_SIZE),
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    );
    repeating(&mut pattern);

    let hidden = (Visibility::Hidden, Transform::default(), NotShadowCaster, NotShadowReceiver);
    let cloud = clouds.add(CloudMaterial { data: Uniforms::default(), noise: images.add(noise) });
    let hull = meshes.add(mesh(globe::globe(24, 16)));
    commands.spawn((
        Mesh3d(hull.clone()),
        MeshMaterial3d(cloud),
        Part::Cloud,
        RenderLayers::layer(CLOUD_LAYER),
        hidden.clone(),
    ));
    let low = images.add(Image::new_target_texture(64, 64, TextureFormat::Rgba16Float, None));
    let show = shows.add(ShowMaterial { data: Uniforms::default(), low: low.clone() });
    commands.spawn((Mesh3d(hull), MeshMaterial3d(show), Part::Show, hidden.clone()));
    commands.spawn((
        Camera3d::default(),
        Camera {
            // Before the ship view, which needs the image.
            order: -1,
            clear_color: ClearColorConfig::Custom(Color::NONE),
            is_active: false,
            ..default()
        },
        RenderTarget::Image(low.clone().into()),
        Hdr,
        Msaa::Off,
        Tonemapping::None,
        DebandDither::Disabled,
        RenderLayers::layer(CLOUD_LAYER),
        CloudCamera,
    ));
    let disc = meshes.add(mesh(blast::glow_disc()));
    let ring = meshes.add(mesh(blast::ring_mesh()));
    let flash = meshes.add(mesh(blast::flash_disc()));
    // Glow comes after the cloud, otherwise the cloud would cover it.
    let mut glow = |part, shape: &Handle<Mesh>| {
        let material = StandardMaterial { depth_bias: 1e4, ..light_material() };
        commands.spawn((
            Mesh3d(shape.clone()),
            MeshMaterial3d(materials.add(material)),
            part,
            hidden.clone(),
        ));
    };
    for i in 0..blast::FLASHES {
        glow(Part::Flash(i), if i == 0 { &flash } else { &disc });
    }
    glow(Part::GroundGlow, &disc);
    glow(Part::Ring(false), &ring);
    glow(Part::Ring(true), &ring);

    let sparks = meshes.add(empty_streaks());
    let material =
        StandardMaterial { depth_bias: 2e4, base_color: Color::WHITE, ..light_material() };
    commands.spawn((
        Mesh3d(sparks.clone()),
        MeshMaterial3d(materials.add(material)),
        Part::Sparks,
        // The mesh changes every frame.
        NoFrustumCulling,
        hidden.clone(),
    ));

    let heats: Vec<_> = (0..HEATS)
        .map(|k| {
            let heat = k as f32 / (HEATS - 1) as f32;
            let glow = 3.0 * heat.powi(3);
            materials.add(StandardMaterial {
                base_color: Color::srgb(0.22, 0.2, 0.19),
                metallic: 0.8,
                perceptual_roughness: 0.55,
                emissive: LinearRgba::rgb(glow, glow * 0.22 * heat, glow * 0.04 * heat),
                ..default()
            })
        })
        .collect();
    let shapes: Vec<_> =
        (0..blast::SHAPES).map(|s| meshes.add(mesh(blast::fragment_mesh(s)))).collect();
    for i in 0..blast::FRAGMENTS {
        commands.spawn((
            Mesh3d(shapes[i % shapes.len()].clone()),
            MeshMaterial3d(heats[i % HEATS].clone()),
            Part::Fragment(i),
            hidden.clone(),
        ));
    }
    commands.spawn((
        PointLight {
            color: Color::linear_rgb(1.0, 0.55, 0.22),
            range: 2500.0,
            radius: 20.0,
            intensity: 0.0,
            // Six shadow maps would be too expensive.
            shadow_maps_enabled: false,
            ..default()
        },
        Part::Light,
        Transform::default(),
        Visibility::Hidden,
    ));
    commands.insert_resource(Parts { sparks, heats, pattern: images.add(pattern), low });
}

/// Sets the cloud camera like the ship camera and chooses how coarsely it computes: the larger the
/// cloud on screen, the coarser.
#[allow(clippy::type_complexity)]
#[allow(clippy::too_many_arguments)]
pub fn lens(
    window: Single<&Window>,
    screen: Res<ScreenState>,
    parts: Res<Parts>,
    mut images: ResMut<Assets<Image>>,
    mut shows: ResMut<Assets<ShowMaterial>>,
    ship: Single<
        (&Transform, &Projection),
        (With<ShipCamera>, Without<CloudCamera>, Without<Part>),
    >,
    camera: Single<
        (&mut Camera, &mut Transform, &mut Projection),
        (With<CloudCamera>, Without<Part>),
    >,
    pieces: Query<(&Part, &Transform, &Visibility, Option<&MeshMaterial3d<ShowMaterial>>)>,
) {
    let (mut camera, mut transform, mut projection) = camera.into_inner();
    let full = window.physical_size().max(UVec2::splat(64));
    let shown = pieces.iter().find(|(part, _, visibility, _)| {
        **part == Part::Show && **visibility != Visibility::Hidden
    });
    let Some((_, bounds, _, Some(material))) = shown.filter(|_| screen.0.view == ViewKind::Ship)
    else {
        if camera.is_active {
            camera.is_active = false;
        }
        return;
    };
    if images.get(&parts.low).is_some_and(|i| i.size() != full)
        && let Some(mut image) = images.get_mut(&parts.low)
    {
        image.resize(Extent3d { width: full.x, height: full.y, depth_or_array_layers: 1 });
    }
    // Radius of the bounding sphere against half the picture height.
    let distance = (bounds.translation - ship.0.translation).length().max(1.0);
    let size = f64::from(bounds.scale.x / distance) / (0.5 * FOV_Y).tan();
    let cover = (0.45 * size * size).min(1.0);
    let scale = (CLOUD_PIXELS / cover.max(1e-6)).sqrt().clamp(COARSEST, 1.0);
    let used = (full.as_vec2() * scale as f32).round().as_uvec2().max(UVec2::ONE);
    camera.is_active = true;
    camera.viewport = Some(Viewport { physical_size: used, ..default() });
    *transform = *ship.0;
    *projection = ship.1.clone();
    if let Some(mut material) = shows.get_mut(&material.0) {
        let part = used.as_vec2() / full.as_vec2();
        let edge = (used.as_vec2() - 0.5) / full.as_vec2();
        material.data.screen = Vec4::new(part.x, part.y, edge.x, edge.y);
    }
}

/// Colour of the whirled up ground, linear.
fn dust_color(body: Body) -> Vec3 {
    match body {
        Body::Mars => Vec3::new(0.30, 0.13, 0.06),
        Body::Earth => Vec3::new(0.20, 0.16, 0.12),
        Body::Moon | Body::Mercury => Vec3::new(0.19, 0.18, 0.17),
        Body::Venus => Vec3::new(0.30, 0.21, 0.09),
        _ => Vec3::new(0.24, 0.21, 0.18),
    }
}

/// What the hull materials were before they glowed.
type Saved = Vec<(AssetId<StandardMaterial>, StandardMaterial)>;

/// Makes the ship glow and shake, blanks it with the flash and restores everything when there is no
/// impact.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn ship(
    blast: Option<Res<Blast>>,
    model: Res<ShipModel>,
    guns: Option<Res<GunModel>>,
    (parts, saving): (Res<Parts>, Res<Saving>),
    frame: Res<Frame>,
    ship: Res<Game>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut root: Single<(&mut Transform, &mut Visibility), With<ShipRoot>>,
    mut off: Query<
        &mut Visibility,
        (Or<(With<Plume>, With<Puff>, With<EngineLamp>)>, Without<ShipRoot>),
    >,
    mut saved: Local<Saved>,
) {
    let up = blast.as_ref().map_or(DVec3::ZERO, |b| to_scene(b.normal));
    let since = blast.map(|b| b.since).filter(|s| s.is_finite());
    let (transform, visibility) = &mut *root;
    let glowing = since.filter(|&s| s < blast::GONE_AT);
    if let Some(t) = glowing {
        let guns = guns.as_ref().filter(|g| g.settled());
        if saved.is_empty() && model.settled() {
            // The guns glow with the hull.
            let all = model.materials().iter().chain(guns.map_or(&[][..], |g| g.materials()));
            saved.extend(all.filter_map(|&id| Some((id, materials.get(id)?.clone()))));
        }
        let [r, g, b] = blast::hull_glow(t);
        let dim = blast::hull_char(t);
        for (index, (id, before)) in saved.iter().enumerate() {
            if let Some(mut material) = materials.get_mut(*id) {
                // The parts heat up at different rates.
                let part = 0.7 + 0.8 * (index % 2) as f32;
                let color = before.base_color.to_linear();
                material.base_color = Color::linear_rgba(
                    color.red * dim,
                    color.green * dim,
                    color.blue * dim,
                    color.alpha,
                );
                material.reflectance = before.reflectance * dim;
                material.metallic = before.metallic * dim;
                // Not added to the old glow: with the new image everything would glow white.
                material.emissive = LinearRgba::rgb(r * part, g * part, b * part);
                material.emissive_texture = Some(parts.pattern.clone());
            }
        }
        let axis = to_scene(frame.attitude.rotate(NOSE));
        transform.translation = vec3(blast::jitter(t) + blast::lift(ship.ship_id(), axis, up));
    } else {
        for (id, before) in saved.drain(..) {
            if let Some(mut material) = materials.get_mut(id) {
                *material = before;
            }
        }
        if transform.translation != Vec3::ZERO {
            transform.translation = Vec3::ZERO;
        }
    }
    // While the models come back from the saving map, guns and jet would float around without a hull.
    let gone = saving.0.waiting() || since.is_some_and(|s| s >= blast::GONE_AT);
    visibility.set_if_neq(if gone { Visibility::Hidden } else { Visibility::Inherited });
    // Engine and thrusters are off as soon as the ship is destroyed.
    if since.is_some() {
        off.iter_mut().for_each(|mut v| *v = Visibility::Hidden);
    }
}

/// The circumstances in scene axes and the body hit (the nearest).
fn site(blast: &Blast, frame: &Frame, size: f64) -> (Site, Body) {
    let body = scene::nearest_body(frame.ship.pos, frame.ship.t);
    let axis = quat_to_scene(frame.attitude).rotate(DVec3::new(1.0, 0.0, 0.0));
    let gravity = body.mu() / body.radius().powi(2);
    let site = Site::new(to_scene(blast.normal), to_scene(blast.velocity), axis, gravity);
    let site = site.sized(size);
    (site, body)
}

/// Turns a disc in the x-z plane towards the camera.
fn facing(center: DVec3, eye: DVec3) -> Quat {
    Quat::from_rotation_arc(Vec3::Y, vec3((eye - center).normalize()))
}

/// Places and colours every piece for the time since contact. Without a [`Blast`] it keeps them
/// hidden, except for the warm-up frames.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn update(
    blast: Option<Res<Blast>>,
    frame: Res<Frame>,
    screen: Res<ScreenState>,
    parts: Res<Parts>,
    game: Res<Game>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut clouds: ResMut<Assets<CloudMaterial>>,
    mut shows: ResMut<Assets<ShowMaterial>>,
    mut query: Query<(
        &Part,
        &mut Transform,
        &mut Visibility,
        Option<&mut MeshMaterial3d<StandardMaterial>>,
        Option<&MeshMaterial3d<CloudMaterial>>,
        Option<&MeshMaterial3d<ShowMaterial>>,
        Option<&mut PointLight>,
    )>,
    mut warm: Local<u32>,
    mut active: Local<bool>,
) {
    let Some(blast) = blast.filter(|b| b.since.is_finite()) else {
        let warming = *warm < WARM_UP;
        if warming && screen.0.view == ViewKind::Ship {
            *warm += 1;
        }
        if warming || *active {
            *active = warming;
            for (part, mut transform, mut visibility, ..) in &mut query {
                // Hidden tiny inside the ship.
                let shown = warming && *part != Part::Light;
                visibility.set_if_neq(if shown {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                });
                *transform = Transform::from_scale(Vec3::splat(1e-3));
            }
        }
        return;
    };
    *active = true;
    let t = blast.since.max(0.0);
    let size = design(game.ship_id()).blast_size;
    let (site, body) = site(&blast, &frame, size);
    let eye = frame.pose.0;
    let lobes = blast::lobes(&site, t);
    let flashes = blast::flashes(&site, t);
    let (ground_radius, ground_strength) = blast::ground_glow(t);
    let ground_radius = ground_radius * size;
    let shock = blast::shock(t).map(|(radius, strength)| (radius * size, strength));

    for (&part, mut transform, mut visibility, mut material, cloud, show, light) in &mut query {
        let mut shown = false;
        let mut paint = |color: [f64; 3]| {
            if let Some(mut m) = material.as_ref().and_then(|h| materials.get_mut(&h.0)) {
                let [r, g, b] = color.map(|x| x as f32);
                m.base_color = Color::linear_rgb(r, g, b);
            }
        };
        match part {
            Part::Cloud | Part::Show => {
                let alive = || lobes.iter().filter(|l| l.density > 0.0);
                let count = alive().count() as f64;
                let middle = alive().fold(DVec3::ZERO, |sum, l| sum + l.center) * (1.0 / count);
                let radius = alive()
                    .map(|l| (l.center - middle).length() + 1.45 * l.radius)
                    .fold(0.0, f64::max);
                shown = count > 0.0;
                if shown {
                    let mut data = Uniforms {
                        bounds: vec3(middle).extend(radius as f32),
                        sun: vec3(to_scene(-frame.ship.pos).normalize()).extend(t as f32),
                        ground: site.up.map_or(Vec4::ZERO, |up| vec3(up).extend(1.0)),
                        dust: dust_color(body).extend(1.0),
                        ..default()
                    };
                    for (i, lobe) in lobes.iter().enumerate() {
                        data.lobes[i] = vec3(lobe.center).extend(lobe.radius as f32);
                        data.state[i] = Vec4::new(
                            lobe.heat as f32,
                            lobe.density as f32,
                            lobe.dust as f32,
                            lobe.age as f32,
                        );
                    }
                    if let Some(mut material) = cloud.and_then(|h| clouds.get_mut(&h.0)) {
                        material.data = data;
                    }
                    if let Some(mut material) = show.and_then(|h| shows.get_mut(&h.0)) {
                        // The image section is set by `lens`.
                        data.screen = material.data.screen;
                        material.data = data;
                    }
                    // The bounding sphere is faceted, hence a bit larger.
                    *transform = Transform::from_translation(vec3(middle))
                        .with_scale(Vec3::splat(1.05 * radius as f32));
                }
            }
            Part::Flash(i) => {
                let Glow { center, radius, strength } = flashes[i];
                shown = strength > 0.005;
                if shown {
                    // Pulled in front of the centre, otherwise the ground would cut the glow.
                    let toward = eye - center;
                    let near = center + toward * (radius / toward.length()).min(0.6);
                    let scale = radius * (near - eye).length() / toward.length();
                    *transform = Transform {
                        translation: vec3(near),
                        rotation: facing(near, eye),
                        scale: Vec3::splat(scale as f32),
                    };
                    paint([1.0, 0.84, 0.62].map(|c| c * strength));
                }
            }
            Part::GroundGlow => {
                shown = site.up.is_some() && ground_strength > 0.002;
                if let (true, Some(up)) = (shown, site.up) {
                    *transform = Transform {
                        translation: vec3(up * 0.6),
                        rotation: Quat::from_rotation_arc(Vec3::Y, vec3(up)),
                        scale: Vec3::splat(ground_radius as f32),
                    };
                    paint([1.0, 0.4, 0.12].map(|c| c * ground_strength));
                }
            }
            Part::Ring(on_ground) => {
                // On the ground the wave runs over it; free in space it is a spherical shell whose
                // outline is a circle.
                if let Some((radius, strength)) = shock.filter(|_| on_ground == site.up.is_some()) {
                    shown = true;
                    let (position, rotation, level) = match site.up {
                        Some(up) => (up * 1.5, Quat::from_rotation_arc(Vec3::Y, vec3(up)), 0.8),
                        None => (DVec3::ZERO, facing(DVec3::ZERO, eye), 0.26),
                    };
                    *transform = Transform {
                        translation: vec3(position),
                        rotation,
                        scale: Vec3::splat(radius as f32),
                    };
                    paint([0.75, 0.72, 0.7].map(|c| c * level * strength));
                }
            }
            Part::Fragment(i) => {
                if let Some(f) = blast::fragment(&site, i, t) {
                    shown = true;
                    *transform = Transform {
                        translation: vec3(f.position),
                        rotation: quat(f.rotation),
                        scale: vec3(f.size),
                    };
                    let level = (f.heat * (HEATS - 1) as f64).round() as usize;
                    let heat = &parts.heats[level.min(HEATS - 1)];
                    if let Some(material) = &mut material
                        && material.0 != *heat
                    {
                        material.0 = heat.clone();
                    }
                }
            }
            Part::Sparks => {
                let data = blast::sparks(&site, eye, t);
                shown = !data.positions.is_empty();
                if shown && let Some(mut target) = meshes.get_mut(&parts.sparks) {
                    *target = mesh(data);
                    *transform = Transform::default();
                }
            }
            Part::Light => {
                let (position, strength) = blast::light(&site, t);
                shown = strength > 0.0;
                if let Some(mut light) = light {
                    // Lumens for 7500 lx (Sun at 1 AU) at 100 m per unit.
                    let lumen = strength * 7_500.0 * 1e4 * 4.0 * std::f64::consts::PI;
                    light.intensity = lumen as f32;
                }
                *transform = Transform::from_translation(vec3(position));
            }
        }
        visibility.set_if_neq(if shown { Visibility::Inherited } else { Visibility::Hidden });
    }
}

/// All systems of the explosion in their order.
pub fn systems() -> ScheduleConfigs<ScheduleSystem> {
    (ship.run_if(resource_exists::<ShipModel>), update, lens).chain()
}
