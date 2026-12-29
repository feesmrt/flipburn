//! Himmelskörper der Schiffsansicht: eigenes Material, Karten im Hintergrund
//! laden, Lage und Licht je Bild. Netze, Aussehen und Ladeschwellen liegen in
//! `mission::globe`, die Drehlage in `sim`.

use crate::{
    Game, ScreenState,
    map::{MapFrame, SCENE_LAYER},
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
    scene::{apparent, quat_to_scene, to_scene},
    screen::{ViewKind, min_pixels, min_radius, pixel_angle},
    texture::{TextureKind, keep_channels, mip_chain},
};
use sim::{Body, Vec3 as DVec3};

const SHADER: &str = "embedded://game/planet.wgsl";
/// Feinheit der Kugeln: Längen- und Breitenstreifen.
const SECTORS: u32 = 192;
const STACKS: u32 = 128;
const RING_SEGMENTS: u32 = 512;
/// So viel größer ist das Netz der Oberfläche als der Körper: Seine Facetten
/// liegen um bis zu 2·10⁻⁴ innen. Den Boden schneidet der Shader selbst.
const HULL: f64 = 1.0005;
/// Sekunden, in denen eine geladene Karte einblendet.
const FADE: f32 = 0.6;
/// Unter diesem Bildradius in Pixeln lohnt kein Saum.
const AIR_PIXELS: f64 = 3.0;

/// Welche Fläche ein Netz ist; bestimmt Mischung und Seiten im Shader.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Part {
    Surface,
    Air,
    Ring,
}

#[derive(Clone, Copy, Default, ShaderType)]
struct Uniforms {
    /// Mitte in der Szene, gezeichneter Radius.
    center: Vec4,
    /// Richtung zur Sonne, Helligkeit der Nachtseite.
    sun: Vec4,
    /// Nordpol in der Szene, Einblendung der Karte.
    pole: Vec4,
    /// Farbe ohne Karte.
    flat_color: Vec4,
    /// Lufthülle, siehe `globe::Air`: Rayleigh-Tiefe und Skalenhöhe.
    rayleigh: Vec4,
    /// Dunststreuung und seine Skalenhöhe.
    haze: Vec4,
    /// Dunstabsorption und Oberkante (0: keine Luft).
    absorb: Vec4,
    /// Vorwärtsstreuung je Farbe, Sonnenlicht.
    phase: Vec4,
    /// Ozontiefe je Farbe und Unterkante der Schicht.
    ozone: Vec4,
    /// Hof um die Sonne, je Farbe.
    aureole: Vec4,
    /// Sättigung, Helligkeit, Randverdunklung, Oberkante des Ozons.
    params: Vec4,
    /// Art (0 Planet, 1 Erde, 2 Sonne, 3 Saturn), Ringradien, `Air::fill`.
    extra: Vec4,
    /// Auge vom Mittelpunkt aus: Richtung und Höhe in Körperradien.
    eye: Vec4,
    /// Körperfeste x- und z-Achse der Karte in der Szene (y ist `pole`).
    axis_x: Vec4,
    axis_z: Vec4,
}

#[derive(Asset, TypePath, AsBindGroup, Clone)]
#[bind_group_data(Part)]
pub struct PlanetMaterial {
    #[uniform(0)]
    data: Uniforms,
    #[texture(1)]
    #[sampler(2)]
    map: Option<Handle<Image>>,
    #[texture(3)]
    night: Option<Handle<Image>>,
    #[texture(4)]
    clouds: Option<Handle<Image>>,
    #[texture(5)]
    water: Option<Handle<Image>>,
    #[texture(6)]
    normals: Option<Handle<Image>>,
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
            // Der Rand entsteht erst im Shader und wird so geglättet.
            Part::Surface => AlphaMode::AlphaToCoverage,
            Part::Air => AlphaMode::Add,
            Part::Ring => AlphaMode::Premultiplied,
        }
    }

    /// Der Ring kommt nach dem Saum seines Planeten.
    fn depth_bias(&self) -> f32 {
        if self.part == Part::Ring { 100.0 } else { 0.0 }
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
        key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        let (def, cull) = match key.bind_group_data {
            // Die Rückseite der Hülle: auch knapp über dem Boden zu sehen.
            Part::Surface => ("SURFACE", Some(Face::Front)),
            // Nur die Rückseite: Vor dem Planeten verdeckt er sie, übrig bleibt
            // der Saum, auch von innen.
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

pub struct PlanetPlugin;

impl Plugin for PlanetPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "planet.wgsl");
        app.add_plugins(MaterialPlugin::<PlanetMaterial>::default()).add_systems(Update, load);
    }
}

/// Karten eines Körpers in der Reihenfolge der Texturen im Material.
struct Set {
    images: [Option<Handle<Image>>; 6],
}

type Decoded = Result<Vec<(usize, Image)>, String>;

#[derive(Default)]
enum Stage {
    #[default]
    Flat,
    Loading(Task<Decoded>),
    Ready(Set),
    Failed,
}

#[derive(Default)]
struct Map {
    demand: Demand,
    stage: Stage,
    fade: f32,
    /// Bildradius in Pixeln im letzten Bild der Schiffsansicht.
    pixels: f64,
}

/// Ladezustand je Körper, in der Reihenfolge von `Body::ALL`.
#[derive(Resource, Default)]
pub struct Maps([Map; Body::ALL.len()]);

impl Maps {
    /// Nichts lädt mehr und alles ist eingeblendet.
    pub fn settled(&self) -> bool {
        self.0.iter().all(|m| match m.stage {
            Stage::Loading(_) => false,
            Stage::Ready(_) => m.fade >= 1.0,
            Stage::Flat => m.pixels <= 8.0,
            Stage::Failed => true,
        })
    }
}

/// Dateien eines Körpers: Platz im Material, Name, Inhalt.
fn files(body: Body) -> Vec<(usize, &'static str, TextureKind)> {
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

/// Format für die Plätze, von denen `planet.wgsl` nur einen Teil liest:
/// Wolken und Wasser nur `.r`, die Normalen nur `.xy`. Sonst alle vier Kanäle.
fn narrow(slot: usize) -> Option<(TextureFormat, usize)> {
    match slot {
        2 | 3 => Some((TextureFormat::R8Unorm, 1)),
        4 => Some((TextureFormat::Rg8Unorm, 2)),
        _ => None,
    }
}

/// Liest, dekodiert und filtert eine Karte; läuft im Hintergrund.
fn read(slot: usize, name: &str, kind: TextureKind) -> Result<Image, String> {
    let path = FileAssetReader::get_base_path().join("assets/planets").join(name);
    let fail = |e: String| format!("{}: {e}", path.display());
    let bytes = std::fs::read(&path).map_err(|e| fail(e.to_string()))?;
    let extension = name.rsplit('.').next().unwrap_or_default();
    // Der Ring darf am Rand nicht umlaufen, die Kugelkarten in der Länge schon.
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
        return Err(fail("keine Karte mit 8 Bit je Kanal".into()));
    }
    let (width, height) = (image.width(), image.height());
    let data = image.data.take().ok_or_else(|| fail("leer".into()))?;
    let (mut chain, levels) =
        mip_chain(&data, width, height, kind).ok_or_else(|| fail("unpassende Größe".into()))?;
    if let Some((format, channels)) = narrow(slot) {
        keep_channels(&mut chain, channels);
        image.texture_descriptor.format = format;
    }
    textures::apply(&mut image, chain, levels);
    Ok(image)
}

/// Lädt Karten, wenn ein Körper groß genug ist, und gibt sie wieder frei.
fn load(time: Res<Time<Real>>, mut maps: ResMut<Maps>, mut images: ResMut<Assets<Image>>) {
    let dt = time.delta_secs_f64();
    for (body, map) in Body::ALL.into_iter().zip(&mut maps.0) {
        let wanted = map.demand.update(map.pixels, dt);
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
                        "Planetenkarte nicht geladen: {e}\nDer Ordner assets/planets muss neben \
                         dem Programm liegen. Der Körper bleibt einfarbig."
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

#[derive(Component, Clone, Copy)]
pub struct BodyView {
    body: Body,
    part: Part,
}

/// Dasselbe für die Karte, mit eigenem Material.
#[derive(Component, Clone, Copy)]
pub struct MapBody {
    body: Body,
    part: Part,
}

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
    let (inner, outer) = globe::ring_radii();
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
        let mut spawn = |part, shape: &Handle<Mesh>| {
            let mut entity = || {
                let material = PlanetMaterial {
                    data: uniforms(body, &look),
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
        spawn(Part::Surface, &sphere);
        if globe::air(body).is_some() {
            spawn(Part::Air, &sphere);
        }
        if body == Body::Saturn {
            spawn(Part::Ring, &ring);
        }
    }
}

/// Wo und wie groß ein Körper gezeichnet wird.
struct Shown {
    position: DVec3,
    radius: f64,
    /// Auge der Kamera in der Szene.
    eye: DVec3,
}

/// Netz, Drehung, Licht und Karten eines Körpers.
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
        // Etwas größer als die Oberkante, das Netz liegt innen an.
        Part::Air => radius * (1.002 + f64::from(globe::air(body).map_or(0.0, |a| a.top()))),
        Part::Surface => radius * HULL,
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
    // In `f64`: In `f32` ginge eine Höhe von 100 m über 6400 km verloren.
    let (up, height) = globe::eye_above(eye - placed, radius);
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

fn index(body: Body) -> usize {
    Body::ALL.iter().position(|&b| b == body).unwrap_or_default()
}

/// Ort, Drehung, Licht und Karten aller Körper in diesem Bild. Alles folgt
/// allein aus der Zeit und dem Ort des Schiffs.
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
    // In der Karte ruht die Schiffsansicht.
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
            Part::Surface => true,
            Part::Air => real > AIR_PIXELS,
            Part::Ring => matches!(map.stage, Stage::Ready(_)),
        };
        visibility.set_if_neq(if shown { Visibility::Inherited } else { Visibility::Hidden });
        let shown = Shown { position: placed.position, radius, eye };
        place(body, part, shown, t, map, &mut transform, materials.get_mut(&handle.0));
    }
}

/// Die Körper der Karte, von ihrer Kamera im Ursprung aus. Winzige zeigt die
/// Karte als Punkt.
pub fn update_map(
    frame: Res<MapFrame>,
    screen: Res<ScreenState>,
    mut game: ResMut<Game>,
    mut maps: ResMut<Maps>,
    mut materials: ResMut<Assets<PlanetMaterial>>,
    mut bodies: Query<(&MapBody, &MeshMaterial3d<PlanetMaterial>, &mut Transform, &mut Visibility)>,
) {
    let Some(eye) = frame.eye.filter(|_| screen.0.view == ViewKind::Map) else { return };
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
        // Nur was im Bild ist, braucht Karten.
        map.pixels = if seen { real } else { 0.0 };
        let shown = match part {
            Part::Surface => real > 1.5,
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
