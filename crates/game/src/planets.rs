//! Celestial bodies of both views: own material (`planet.wgsl`), maps loaded in the background,
//! place, orientation and light every frame. Meshes, looks and loading thresholds are in
//! `mission::globe`, the orientation in `sim`.
//!
//! Every body has one entity per part (surface, atmosphere shell, Saturn's ring) for the ship view
//! (render layer 0) and a second set for the map (`map::SCENE_LAYER`), because each needs its own
//! material uniforms. Each body has its own sun direction; a shared lamp would give wrong phases.
//!
//! [`PlanetPlugin`] registers the material and the `load` system; [`setup`] runs at `Startup`,
//! [`update`] (ship view) and [`update_map`] (map) in the `Update` chain of `main`. The module owns
//! [`Maps`].
//!
//! Positions are computed in `f64` relative to the ship (or map eye) and pulled closer by
//! `mission::scene::apparent` when far; scene lengths in m, body-relative shader values in body
//! radii.

use crate::{
    Game, ScreenState,
    map::{MapFrame, SCENE_LAYER},
    saving::Saving,
    ship_view::{FOV_Y, Frame, mesh, quat, vec3},
    textures,
};
use bevy::{
    asset::{RenderAssetUsages, embedded_asset, io::file::FileAssetReader},
    camera::visibility::RenderLayers,
    image::{
        CompressedImageFormats, ImageAddressMode, ImageSampler, ImageSamplerDescriptor, ImageType,
    },
    light::{NotShadowCaster, NotShadowReceiver},
    mesh::MeshVertexBufferLayoutRef,
    pbr::{MaterialPipeline, MaterialPipelineKey},
    prelude::*,
    render::render_resource::{
        AsBindGroup, Face, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError,
        TextureFormat,
    },
    shader::ShaderRef,
    tasks::{AsyncComputeTaskPool, Task, futures::check_ready},
};
use mission::{
    air,
    globe::{self, Demand, Look},
    map::chart::body_color,
    model::NIGHT,
    rock,
    scene::{apparent, quat_to_scene, to_scene},
    screen::{ViewKind, min_pixels, min_radius, pixel_angle},
    texture::{TextureKind, keep_channels, mip_chain},
};
use sim::{Body, Vec3 as DVec3};

/// Embedded shader of the material.
const SHADER: &str = "embedded://game/planet.wgsl";
/// Fineness of the spheres: longitude segments.
const SECTORS: u32 = 192;
/// Fineness of the spheres: latitude segments.
const STACKS: u32 = 128;
/// Segments of the ring mesh.
const RING_SEGMENTS: u32 = 512;
/// The surface mesh is this much larger than the body: its facets lie up to 2·10⁻⁴ inside. The
/// shader cuts the ground itself.
const HULL: f64 = 1.0005;
/// Seconds over which a loaded map fades in.
const FADE: f32 = 0.6;
/// Below this screen radius in pixels an atmosphere rim is not worth it.
const AIR_PIXELS: f64 = 3.0;

/// Which surface a mesh is; decides blending and culled side in the shader.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Part {
    /// The ground (or cloud tops of a gas planet, or the Sun).
    Surface,
    /// The ground of an asteroid, of its own shape.
    Rock,
    /// The atmosphere rim around the disc.
    Air,
    /// Saturn's ring.
    Ring,
}

/// Uniform block of `planet.wgsl` (struct `Planet` there); lengths of the atmosphere in body radii.
#[derive(Clone, Copy, Default, ShaderType)]
struct Uniforms {
    /// Centre in the scene (m), drawn radius (m).
    center: Vec4,
    /// Direction to the Sun, brightness of the night side.
    sun: Vec4,
    /// North pole in the scene, fade-in of the map.
    pole: Vec4,
    /// Colour without a map (linear).
    flat_color: Vec4,
    /// Atmosphere, see `globe::Air`: Rayleigh optical depth per colour and scale height.
    rayleigh: Vec4,
    /// Haze scattering per colour and its scale height.
    haze: Vec4,
    /// Haze absorption per colour and top of the atmosphere (0: no air).
    absorb: Vec4,
    /// Forward scattering per colour, sunlight strength.
    phase: Vec4,
    /// Ozone optical depth per colour and bottom of the layer.
    ozone: Vec4,
    /// Halo around the Sun, per colour.
    aureole: Vec4,
    /// Saturation, brightness, limb darkening, top of the ozone layer.
    params: Vec4,
    /// Kind (0 planet, 1 Earth, 2 Sun, 3 Saturn), ring inner and outer radius, `Air::fill`.
    extra: Vec4,
    /// Eye seen from the centre: direction and height above the surface in body radii.
    eye: Vec4,
    /// Body-fixed x axis of the map in the scene (y is `pole`).
    axis_x: Vec4,
    /// Body-fixed z axis of the map in the scene.
    axis_z: Vec4,
}

/// Uniform block of the asteroids (struct `Rock` in `planet.wgsl`), see [`rock::RockData`]; all
/// zero for the other bodies, whose shaders do not read it.
#[derive(Clone, Copy, Default, ShaderType)]
struct RockUniforms {
    axes: Vec4,
    bounds: Vec4,
    features: [Vec4; 2 * rock::FEATURES],
    tint: Vec4,
    craters: Vec4,
    extra: Vec4,
    marks: [Vec4; 2 * rock::MARKS],
}

impl From<rock::RockData> for RockUniforms {
    fn from(r: rock::RockData) -> Self {
        Self {
            axes: r.axes.into(),
            bounds: r.bounds.into(),
            features: r.features.map(Vec4::from),
            tint: r.tint.into(),
            craters: r.craters.into(),
            extra: r.extra.into(),
            marks: r.marks.map(Vec4::from),
        }
    }
}

/// Material of one part of one body; textures are `None` until loaded.
#[derive(Asset, TypePath, AsBindGroup, Clone)]
#[bind_group_data(Part)]
pub struct PlanetMaterial {
    #[uniform(0)]
    data: Uniforms,
    /// Shape and looks of an asteroid.
    #[uniform(9)]
    rock: RockUniforms,
    /// Colour map (binding 1).
    #[texture(1)]
    #[sampler(2)]
    map: Option<Handle<Image>>,
    /// City lights of the Earth.
    #[texture(3)]
    night: Option<Handle<Image>>,
    /// Cloud cover of the Earth.
    #[texture(4)]
    clouds: Option<Handle<Image>>,
    /// Water mask of the Earth.
    #[texture(5)]
    water: Option<Handle<Image>>,
    /// Relief normals of the Earth.
    #[texture(6)]
    normals: Option<Handle<Image>>,
    /// Radial profile of Saturn's ring.
    #[texture(7)]
    #[sampler(8)]
    ring: Option<Handle<Image>>,
    part: Part,
}

impl From<&PlanetMaterial> for Part {
    fn from(material: &PlanetMaterial) -> Self {
        material.part
    }
}

impl Material for PlanetMaterial {
    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        match self.part {
            // The edge only arises in the shader and is smoothed this way.
            Part::Surface | Part::Rock => AlphaMode::AlphaToCoverage,
            Part::Air => AlphaMode::Add,
            Part::Ring => AlphaMode::Premultiplied,
        }
    }

    /// The ring comes after the rim of its planet.
    fn depth_bias(&self) -> f32 {
        if self.part == Part::Ring { 100.0 } else { 0.0 }
    }

    fn enable_prepass() -> bool {
        false
    }

    fn enable_shadows() -> bool {
        false
    }

    /// Selects the fragment shader variant (`SURFACE`, `ROCK`, `AIR`, `RING`) and culling for the part.
    fn specialize(
        _: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _: &MeshVertexBufferLayoutRef,
        key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        let (def, cull) = match key.bind_group_data {
            // The back side of the hull: also visible just above the ground.
            Part::Surface => ("SURFACE", Some(Face::Front)),
            Part::Rock => ("ROCK", Some(Face::Front)),
            // Only the back side: in front of the planet it is hidden by it, leaving the rim, also
            // seen from inside.
            Part::Air => ("AIR", Some(Face::Front)),
            Part::Ring => ("RING", None),
        };
        descriptor.primitive.cull_mode = cull;
        if let Some(fragment) = &mut descriptor.fragment {
            fragment.shader_defs.push(def.into());
        }
        Ok(())
    }
}

/// Embeds the shader, registers the material and the map loading system.
pub struct PlanetPlugin;

impl Plugin for PlanetPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "planet.wgsl");
        app.add_plugins(MaterialPlugin::<PlanetMaterial>::default()).add_systems(Update, load);
    }
}

/// Maps of a body in the order of the textures in the material.
struct Set {
    images: [Option<Handle<Image>>; 6],
}

/// Result of the loading task: (material slot, image) pairs or an error message.
type Decoded = Result<Vec<(usize, Image)>, String>;

/// Where the maps of a body are.
#[derive(Default)]
enum Stage {
    /// Not loaded, the body is drawn in one colour.
    #[default]
    Flat,
    /// Reading, decoding and filtering in the background.
    Loading(Task<Decoded>),
    /// Loaded.
    Ready(Set),
    /// Loading failed; not tried again.
    Failed,
}

/// Loading state of one body.
#[derive(Default)]
struct Map {
    /// Decides with hysteresis whether the maps are wanted.
    demand: Demand,
    /// Loading stage.
    stage: Stage,
    /// Fade-in, 0 to 1.
    fade: f32,
    /// Screen radius in pixels in the last frame.
    pixels: f64,
    /// Kept loaded whatever its size.
    held: bool,
}

/// Loading state per body, in the order of `Body::ALL`.
#[derive(Resource, Default)]
pub struct Maps([Map; Body::ALL.len()]);

impl Maps {
    /// Loads the maps of `body` and keeps them, however small it is.
    pub fn hold(&mut self, body: Body) {
        self.0[index(body)].held = true;
    }

    /// A loaded map of `body`, by its slot in the material.
    pub fn image(&self, body: Body, slot: usize) -> Option<Handle<Image>> {
        match &self.0[index(body)].stage {
            Stage::Ready(set) => set.images.get(slot)?.clone(),
            _ => None,
        }
    }

    /// Nothing is loading and everything is faded in.
    pub fn settled(&self) -> bool {
        self.0.iter().all(|m| match m.stage {
            Stage::Loading(_) => false,
            Stage::Ready(_) => m.fade >= 1.0,
            Stage::Flat => m.pixels <= 8.0,
            Stage::Failed => true,
        })
    }
}

/// Files of a body: slot in the material, name, content kind.
fn files(body: Body) -> Vec<(usize, &'static str, TextureKind)> {
    // The surface of an asteroid is computed, it has no maps.
    if body.is_small() {
        return Vec::new();
    }
    let mut files = vec![(0, globe::look(body).map, TextureKind::Color)];
    match body {
        Body::Earth => files.extend([
            (1, "earth_night.jpg", TextureKind::Color),
            (2, "earth_clouds.jpg", TextureKind::Linear),
            (3, "earth_specular.png", TextureKind::Linear),
            (4, "earth_normal.png", TextureKind::Normal),
        ]),
        Body::Saturn => files.push((5, "saturn_ring.png", TextureKind::Color)),
        _ => {}
    }
    files
}

/// Format for the slots of which `planet.wgsl` reads only a part: clouds and water only `.r`,
/// normals only `.xy`. Otherwise all four channels.
fn narrow(slot: usize) -> Option<(TextureFormat, usize)> {
    match slot {
        2 | 3 => Some((TextureFormat::R8Unorm, 1)),
        4 => Some((TextureFormat::Rg8Unorm, 2)),
        _ => None,
    }
}

/// Reads, decodes and filters one map; runs in the background.
fn read(slot: usize, name: &str, kind: TextureKind) -> Result<Image, String> {
    let path = FileAssetReader::get_base_path().join("assets/planets").join(name);
    let fail = |e: String| format!("{}: {e}", path.display());
    let bytes = std::fs::read(&path).map_err(|e| fail(e.to_string()))?;
    let extension = name.rsplit('.').next().unwrap_or_default();
    // The ring must not wrap at its edge; the sphere maps wrap in longitude.
    let u = if slot == 5 { ImageAddressMode::ClampToEdge } else { ImageAddressMode::Repeat };
    let sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: u,
        ..ImageSamplerDescriptor::linear()
    });
    let mut image = Image::from_buffer(
        &bytes,
        ImageType::Extension(extension),
        CompressedImageFormats::NONE,
        kind == TextureKind::Color,
        sampler,
        RenderAssetUsages::RENDER_WORLD,
    )
    .map_err(|e| fail(e.to_string()))?;
    if !textures::needs_mips(&image) {
        return Err(fail("not a map with 8 bits per channel".into()));
    }
    let (width, height) = (image.width(), image.height());
    let data = image.data.take().ok_or_else(|| fail("empty".into()))?;
    let (mut chain, levels) =
        mip_chain(&data, width, height, kind).ok_or_else(|| fail("unsuitable size".into()))?;
    if let Some((format, channels)) = narrow(slot) {
        keep_channels(&mut chain, channels);
        image.texture_descriptor.format = format;
    }
    textures::apply(&mut image, chain, levels);
    Ok(image)
}

/// Loads maps when a body is large enough and releases them again.
fn load(time: Res<Time<Real>>, mut maps: ResMut<Maps>, mut images: ResMut<Assets<Image>>) {
    let dt = time.delta_secs_f64();
    for (body, map) in Body::ALL.into_iter().zip(&mut maps.0) {
        let wanted = map.demand.update(map.pixels, dt) || map.held;
        match &mut map.stage {
            Stage::Flat if wanted => {
                map.stage = Stage::Loading(AsyncComputeTaskPool::get().spawn(async move {
                    files(body)
                        .into_iter()
                        .map(|(slot, name, kind)| Ok((slot, read(slot, name, kind)?)))
                        .collect()
                }));
            }
            Stage::Loading(task) => match check_ready(task) {
                Some(Ok(decoded)) => {
                    let mut set = Set { images: Default::default() };
                    for (slot, image) in decoded {
                        set.images[slot] = Some(images.add(image));
                    }
                    map.stage = Stage::Ready(set);
                    map.fade = 0.0;
                }
                Some(Err(e)) => {
                    error!(
                        "Planet map not loaded: {e}\nThe folder assets/planets must be next to \
                         the program. The body stays single-coloured."
                    );
                    map.stage = Stage::Failed;
                }
                None => {}
            },
            Stage::Ready(_) if !wanted => {
                map.stage = Stage::Flat;
                map.fade = 0.0;
            }
            Stage::Ready(_) => map.fade = (map.fade + time.delta_secs() / FADE).min(1.0),
            _ => {}
        }
    }
}

/// Drops the maps of all bodies, also those of the materials that still hold them. They load again
/// as soon as a body is large enough in the picture.
pub fn free(maps: &mut Maps, materials: &mut Assets<PlanetMaterial>) {
    for map in &mut maps.0 {
        *map = Map { held: map.held, ..Map::default() };
    }
    for (_, material) in materials.iter_mut() {
        (material.map, material.night, material.clouds) = (None, None, None);
        (material.water, material.normals, material.ring) = (None, None, None);
    }
}

/// Entity of a body part in the ship view.
#[derive(Component, Clone, Copy)]
pub struct BodyView {
    body: Body,
    part: Part,
}

/// The same for the map, with its own material.
#[derive(Component, Clone, Copy)]
pub struct MapBody {
    body: Body,
    part: Part,
}

/// Uniform values that do not change per frame: colour, atmosphere and look of a body.
fn uniforms(body: Body, look: &Look) -> Uniforms {
    let flat_color = if body == Body::Sun {
        Vec3::from(globe::SUN_GLOW)
    } else {
        let [r, g, b] = body_color(body);
        Color::srgb(r, g, b).to_linear().to_vec3()
    };
    let vec4 = |v: [f32; 3], w| Vec3::from(v).extend(w);
    let [rayleigh, haze, absorb, phase] = match globe::air(body) {
        Some(a) => [
            vec4(a.rayleigh, a.scale),
            vec4(a.haze, a.haze_scale),
            vec4(a.absorb, a.top()),
            vec4(a.g, air::SUNLIGHT as f32),
        ],
        None => [Vec4::ZERO; 4],
    };
    let (ozone, ozone_top, fill) = globe::air(body).map_or((Vec4::ZERO, 0.0, 1.0), |a| {
        (vec4(a.ozone, a.ozone_layer[0]), a.ozone_layer[1], a.fill)
    });
    let aureole = globe::air(body).map_or(Vec4::ZERO, |a| vec4(a.aureole, 0.0));
    let kind = match body {
        Body::Earth => 1.0,
        Body::Sun => 2.0,
        Body::Saturn => 3.0,
        _ => 0.0,
    };
    // For an asteroid instead of the rings: the number its craters are sown from.
    let (inner, outer) = if body.is_small() {
        (Body::SMALL.iter().position(|&b| b == body).unwrap_or_default() as f64, 0.0)
    } else {
        globe::ring_radii()
    };
    Uniforms {
        flat_color: flat_color.extend(1.0),
        rayleigh,
        haze,
        absorb,
        phase,
        ozone,
        aureole,
        params: Vec4::new(look.saturation, look.brightness, look.limb, ozone_top),
        extra: Vec4::new(kind, inner as f32, outer as f32, fill),
        ..default()
    }
}

/// Spawns for every body its parts twice (ship view and map).
pub fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<PlanetMaterial>>,
) {
    commands.init_resource::<Maps>();
    let sphere = meshes.add(mesh(globe::globe(SECTORS, STACKS)));
    let (inner, outer) = globe::ring_radii();
    let ring = meshes.add(mesh(globe::ring(inner, outer, RING_SEGMENTS)));
    for body in Body::ALL {
        let look = globe::look(body);
        let ground = rock::data(body).map(RockUniforms::from).unwrap_or_default();
        let mut spawn = |part, shape: &Handle<Mesh>| {
            let mut entity = || {
                let material = PlanetMaterial {
                    data: uniforms(body, &look),
                    rock: ground,
                    map: None,
                    night: None,
                    clouds: None,
                    water: None,
                    normals: None,
                    ring: None,
                    part,
                };
                commands
                    .spawn((
                        Mesh3d(shape.clone()),
                        MeshMaterial3d(materials.add(material)),
                        Transform::default(),
                        Visibility::default(),
                        NotShadowCaster,
                        NotShadowReceiver,
                    ))
                    .id()
            };
            let (ship, chart) = (entity(), entity());
            commands.entity(ship).insert(BodyView { body, part });
            commands
                .entity(chart)
                .insert((MapBody { body, part }, RenderLayers::layer(SCENE_LAYER)));
        };
        spawn(if body.is_small() { Part::Rock } else { Part::Surface }, &sphere);
        if globe::air(body).is_some() {
            spawn(Part::Air, &sphere);
        }
        if body == Body::Saturn {
            spawn(Part::Ring, &ring);
        }
    }
}

/// Where and how large a body is drawn.
struct Shown {
    /// Centre in the scene.
    position: DVec3,
    /// Drawn radius in m.
    radius: f64,
    /// Camera eye in the scene.
    eye: DVec3,
}

/// Mesh, rotation, light and maps of one part of a body.
fn place(
    body: Body,
    part: Part,
    shown: Shown,
    t: f64,
    map: &Map,
    transform: &mut Transform,
    material: Option<bevy::asset::AssetMut<'_, PlanetMaterial>>,
) {
    let Shown { position: placed, radius, eye } = shown;
    let rotation = quat(quat_to_scene(body.orientation(t)));
    let scale = match part {
        // Slightly larger than the top of the atmosphere, the mesh lies inside.
        Part::Air => radius * (1.002 + f64::from(globe::air(body).map_or(0.0, |a| a.top()))),
        Part::Surface => radius * HULL,
        // The hull holds the highest ground.
        Part::Rock => radius * HULL * body.max_radius() / body.radius(),
        Part::Ring => radius,
    };
    *transform =
        Transform { translation: vec3(placed), rotation, scale: Vec3::splat(scale as f32) };

    let Some(mut material) = material else { return };
    let sun = if body == Body::Sun {
        DVec3::new(0.0, 1.0, 0.0)
    } else {
        to_scene(-body.position(t)).normalize()
    };
    let pole = rotation * Vec3::Y;
    material.data.center = vec3(placed).extend(radius as f32);
    material.data.sun = vec3(sun).extend(NIGHT);
    material.data.pole = pole.extend(map.fade);
    // In `f64`: in `f32` a height of 100 m on top of 6400 km would be lost.
    let (up, height) = if part == Part::Rock {
        // Ground of an asteroid lies below its mean radius too, and so may the eye.
        let off = eye - placed;
        (off.normalize(), off.length() / radius - 1.0)
    } else {
        globe::eye_above(eye - placed, radius)
    };
    material.data.eye = vec3(up).extend(height as f32);
    material.data.axis_x = (rotation * Vec3::X).extend(0.0);
    material.data.axis_z = (rotation * Vec3::Z).extend(0.0);
    let images: [Option<Handle<Image>>; 6] = match &map.stage {
        Stage::Ready(set) => set.images.clone(),
        _ => Default::default(),
    };
    let [base, night, clouds, water, normals, ring] = images;
    material.map = base;
    material.night = night;
    material.clouds = clouds;
    material.water = water;
    material.normals = normals;
    material.ring = ring;
}

/// Position of a body in `Body::ALL`.
fn index(body: Body) -> usize {
    Body::ALL.iter().position(|&b| b == body).unwrap_or_default()
}

/// Place, rotation, light and maps of all bodies of the ship view in this frame. Everything follows
/// from the time and the place of the ship alone.
pub fn update(
    frame: Res<Frame>,
    screen: Res<ScreenState>,
    window: Single<&Window>,
    mut maps: ResMut<Maps>,
    mut materials: ResMut<Assets<PlanetMaterial>>,
    mut bodies: Query<(
        &BodyView,
        &MeshMaterial3d<PlanetMaterial>,
        &mut Transform,
        &mut Visibility,
    )>,
) {
    // In the map the ship view rests.
    if screen.0.view != ViewKind::Ship {
        return;
    }
    let eye = frame.pose.0;
    let angle = pixel_angle(FOV_Y, f64::from(window.height()));
    let t = frame.ship.t;
    for (&BodyView { body, part }, handle, mut transform, mut visibility) in &mut bodies {
        let position = body.position(t);
        let placed = apparent(to_scene(position - frame.ship.pos), body.radius(), eye);
        let distance = (placed.position - eye).length();
        let radius = min_radius(placed.radius, distance, angle, min_pixels(body));
        let real = (placed.radius / distance).min(1.0).asin() / angle;
        let map = &mut maps.0[index(body)];
        map.pixels = real;
        let shown = match part {
            Part::Surface | Part::Rock => true,
            Part::Air => real > AIR_PIXELS,
            Part::Ring => matches!(map.stage, Stage::Ready(_)),
        };
        visibility.set_if_neq(if shown { Visibility::Inherited } else { Visibility::Hidden });
        let shown = Shown { position: placed.position, radius, eye };
        place(body, part, shown, t, map, &mut transform, materials.get_mut(&handle.0));
    }
}

/// The bodies of the map, seen from its camera at the origin. Tiny ones the map shows as a dot; the
/// saving map draws all of them itself, and the textures loaded for the ship view stay as they are.
pub fn update_map(
    frame: Res<MapFrame>,
    (screen, saving): (Res<ScreenState>, Res<Saving>),
    mut game: ResMut<Game>,
    mut maps: ResMut<Maps>,
    mut materials: ResMut<Assets<PlanetMaterial>>,
    mut bodies: Query<(&MapBody, &MeshMaterial3d<PlanetMaterial>, &mut Transform, &mut Visibility)>,
) {
    let Some(eye) = frame.eye.filter(|_| screen.0.view == ViewKind::Map) else { return };
    if saving.0.plain() {
        for (.., mut visibility) in &mut bodies {
            visibility.set_if_neq(Visibility::Hidden);
        }
        return;
    }
    let t = game.voyage().clock().time();
    for (&MapBody { body, part }, handle, mut transform, mut visibility) in &mut bodies {
        let relative = to_scene(body.position(t) - eye.pos);
        let placed = apparent(relative, body.radius(), DVec3::ZERO);
        let real = eye.radius(body.position(t), body.radius());
        let [w, h] = eye.window;
        let seen = eye.project(body.position(t)).is_some_and(|[x, y]| {
            let margin = 2.5 * real;
            x > -margin && y > -margin && x < w + margin && y < h + margin
        });
        let map = &mut maps.0[index(body)];
        // Only what is in the picture needs maps.
        map.pixels = if seen { real } else { 0.0 };
        let shown = match part {
            Part::Surface | Part::Rock => real > 1.5,
            Part::Air => real > AIR_PIXELS,
            Part::Ring => real > 1.5 && matches!(map.stage, Stage::Ready(_)),
        };
        visibility.set_if_neq(if shown { Visibility::Inherited } else { Visibility::Hidden });
        if shown {
            let shown =
                Shown { position: placed.position, radius: placed.radius, eye: DVec3::ZERO };
            place(body, part, shown, t, map, &mut transform, materials.get_mut(&handle.0));
        }
    }
}
