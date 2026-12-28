//! Zeichnet die Explosion beim Aufschlag. Verlauf, Bahnen und Größen kommen
//! aus `mission::blast`. Ohne [`Blast`] ist alles ausgeblendet und kostet nichts.

use crate::{
    Game, ScreenState,
    ship_model::ShipModel,
    ship_view::{EngineLamp, FOV_Y, Frame, Plume, Puff, ShipCamera, ShipRoot, mesh, quat, vec3},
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
    globe,
    scene::{self, quat_to_scene, to_scene},
    screen::ViewKind,
};
use sim::{Body, Vec3 as DVec3, attitude::NOSE};

/// Der Aufschlag. Wer ihn meldet, setzt die Resource in jedem Bild; wird sie
/// entfernt, ist alles wieder wie zuvor.
#[derive(Resource, Clone, Copy, Debug)]
pub struct Blast {
    /// Echtzeit in s seit der Berührung.
    pub since: f64,
    /// Normale der Oberfläche in Weltachsen (Ekliptik); Null: frei im Raum.
    pub normal: DVec3,
    /// Geschwindigkeit beim Aufschlag relativ zum Körper in m/s (Ekliptik).
    pub velocity: DVec3,
}

/// Meldet den Aufschlag aus dem Flug; nach dem Neustart ist er wieder weg.
pub fn crash(mut commands: Commands, mut game: ResMut<Game>) {
    match game.voyage().crash() {
        Some(c) => commands.insert_resource(Blast {
            since: c.since,
            normal: c.normal,
            velocity: c.velocity,
        }),
        None => commands.remove_resource::<Blast>(),
    }
}

const SHADER: &str = "embedded://game/blast.wgsl";
const SHOW_SHADER: &str = "embedded://game/blast_show.wgsl";
/// Die Wolke zeichnet eine eigene Kamera auf dieser Ebene in ein Bild.
const CLOUD_LAYER: usize = 1;
/// Höchstens dieser Anteil der Bildpunkte des Fensters wird für sie gerechnet,
/// die Bildzeit hängt fast allein davon ab.
const CLOUD_PIXELS: f64 = 0.09;
/// Gröber wird ihr Bild nicht.
const COARSEST: f64 = 0.25;
const NOISE_SIZE: u32 = 64;
const PATTERN_SIZE: u32 = 256;
/// Stufen der Glut der Bruchstücke, je ein Material.
const HEATS: usize = 8;
/// Bilder der Schiffsansicht, in denen alles unsichtbar klein mitgezeichnet
/// wird, damit die Pipelines vor dem ersten Zünden fertig sind.
const WARM_UP: u32 = 90;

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
        // Die Rückseiten: auch von innen zu sehen.
        descriptor.primitive.cull_mode = Some(Face::Front);
        Ok(())
    }
}

/// Setzt das Bild der Wolke in die Szene ein.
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

#[derive(Component)]
pub struct CloudCamera;

#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    /// Die Rechnung in das kleine Bild und dessen Anzeige.
    Cloud,
    Show,
    Flash(usize),
    GroundGlow,
    /// Druckwelle: zur Kamera gewandt oder am Boden.
    Ring(bool),
    Fragment(usize),
    Sparks,
    Light,
}

#[derive(Resource)]
pub struct Parts {
    sparks: Handle<Mesh>,
    heats: Vec<Handle<StandardMaterial>>,
    pattern: Handle<Image>,
    /// Bild der Wolke in Fenstergröße; genutzt wird nur ein Teil davon.
    low: Handle<Image>,
}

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

fn repeating(image: &mut Image) {
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        address_mode_w: ImageAddressMode::Repeat,
        ..ImageSamplerDescriptor::linear()
    });
}

/// Additives Leuchten mit der Farbe aus dem Netz.
fn light_material() -> StandardMaterial {
    StandardMaterial {
        base_color: Color::BLACK,
        unlit: true,
        alpha_mode: AlphaMode::Add,
        cull_mode: None,
        ..default()
    }
}

/// Ein Stern aus einem Strich, nur um das Netz anzulegen.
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
            // Vor der Schiffsansicht, die das Bild braucht.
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
    // Leuchten kommt nach der Wolke, sonst deckte sie es zu.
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
        // Das Netz ändert sich in jedem Bild.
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
            // Sechs Schattenbilder wären zu teuer.
            shadow_maps_enabled: false,
            ..default()
        },
        Part::Light,
        Transform::default(),
        Visibility::Hidden,
    ));
    commands.insert_resource(Parts { sparks, heats, pattern: images.add(pattern), low });
}

/// Stellt die Kamera der Wolke wie die der Schiffsansicht und wählt, wie grob
/// sie rechnet: je größer die Wolke im Bild, desto gröber.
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
    // Radius der Hüllkugel gegen die halbe Bildhöhe.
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

/// Farbe des aufgewirbelten Bodens, linear.
fn dust_color(body: Body) -> Vec3 {
    match body {
        Body::Mars => Vec3::new(0.30, 0.13, 0.06),
        Body::Earth => Vec3::new(0.20, 0.16, 0.12),
        Body::Moon | Body::Mercury => Vec3::new(0.19, 0.18, 0.17),
        Body::Venus => Vec3::new(0.30, 0.21, 0.09),
        _ => Vec3::new(0.24, 0.21, 0.18),
    }
}

/// Was die Außenhaut vor dem Glühen hatte.
type Saved = Vec<(AssetId<StandardMaterial>, StandardMaterial)>;

/// Lässt das Schiff glühen und zittern, blendet es mit dem Blitz aus und stellt
/// ohne Aufschlag alles wieder her.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn ship(
    blast: Option<Res<Blast>>,
    model: Res<ShipModel>,
    parts: Res<Parts>,
    frame: Res<Frame>,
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
        if saved.is_empty() && model.settled() {
            saved.extend(
                model.materials().iter().filter_map(|&id| Some((id, materials.get(id)?.clone()))),
            );
        }
        let [r, g, b] = blast::hull_glow(t);
        let dim = blast::hull_char(t);
        for (index, (id, before)) in saved.iter().enumerate() {
            if let Some(mut material) = materials.get_mut(*id) {
                // Die Teile heizen sich verschieden schnell auf.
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
                // Nicht zum alten Leuchten: Mit dem neuen Bild glühte sonst
                // alles weiß.
                material.emissive = LinearRgba::rgb(r * part, g * part, b * part);
                material.emissive_texture = Some(parts.pattern.clone());
            }
        }
        let axis = to_scene(frame.attitude.rotate(NOSE));
        transform.translation = vec3(blast::jitter(t) + blast::lift(axis, up));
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
    let gone = since.is_some_and(|s| s >= blast::GONE_AT);
    visibility.set_if_neq(if gone { Visibility::Hidden } else { Visibility::Inherited });
    // Triebwerk und Düsen sind aus, sobald das Schiff zerstört ist.
    if since.is_some() {
        off.iter_mut().for_each(|mut v| *v = Visibility::Hidden);
    }
}

/// Die Umstände in Szenenachsen und der getroffene (nächste) Körper.
fn site(blast: &Blast, frame: &Frame) -> (Site, Body) {
    let body = scene::nearest_body(frame.ship.pos, frame.ship.t);
    let axis = quat_to_scene(frame.attitude).rotate(DVec3::new(1.0, 0.0, 0.0));
    let gravity = body.mu() / body.radius().powi(2);
    let site = Site::new(to_scene(blast.normal), to_scene(blast.velocity), axis, gravity);
    (site, body)
}

/// Dreht die Scheibe in der x-z-Ebene zur Kamera.
fn facing(center: DVec3, eye: DVec3) -> Quat {
    Quat::from_rotation_arc(Vec3::Y, vec3((eye - center).normalize()))
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn update(
    blast: Option<Res<Blast>>,
    frame: Res<Frame>,
    screen: Res<ScreenState>,
    parts: Res<Parts>,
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
                // Winzig im Schiff versteckt.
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
    let (site, body) = site(&blast, &frame);
    let eye = frame.pose.0;
    let lobes = blast::lobes(&site, t);
    let flashes = blast::flashes(&site, t);
    let (ground_radius, ground_strength) = blast::ground_glow(t);
    let shock = blast::shock(t);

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
                        // Den Bildausschnitt setzt `lens`.
                        data.screen = material.data.screen;
                        material.data = data;
                    }
                    // Die Hüllkugel ist kantig, daher etwas größer.
                    *transform = Transform::from_translation(vec3(middle))
                        .with_scale(Vec3::splat(1.05 * radius as f32));
                }
            }
            Part::Flash(i) => {
                let Glow { center, radius, strength } = flashes[i];
                shown = strength > 0.005;
                if shown {
                    // Vor die Mitte gezogen, sonst schnitte der Boden den Schein.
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
                // Am Boden läuft die Welle über ihn, frei im Raum ist sie eine
                // Kugelschale, deren Rand ein Kreis ist.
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
                    // Lumen für 7500 lx (Sonne bei 1 AE) in 100 m je Einheit.
                    let lumen = strength * 7_500.0 * 1e4 * 4.0 * std::f64::consts::PI;
                    light.intensity = lumen as f32;
                }
                *transform = Transform::from_translation(vec3(position));
            }
        }
        visibility.set_if_neq(if shown { Visibility::Inherited } else { Visibility::Hidden });
    }
}

/// Alle Systeme in ihrer Reihenfolge.
pub fn systems() -> ScheduleConfigs<ScheduleSystem> {
    (ship, update, lens).chain()
}
