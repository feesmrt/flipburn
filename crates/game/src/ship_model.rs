//! Das Schiffsmodell `assets/kestrel.glb`: laden, Mipmaps im Hintergrund
//! rechnen, dann zeigen. Bevy sucht `assets` über `BEVY_ASSET_ROOT`, unter
//! cargo im Paketordner, sonst neben der Programmdatei.

use crate::{ScreenState, instruments::Power, textures, ui::UiRoot};
use bevy::{
    asset::{
        LoadState, RecursiveDependencyLoadState, RenderAssetUsages, io::file::FileAssetReader,
    },
    gltf::GltfLoaderSettings,
    prelude::*,
    tasks::{AsyncComputeTaskPool, Task, futures::check_ready},
    text::FontSize,
    world_serialization::{WorldAsset, WorldInstanceReady},
};
use lang::t;
use mission::{
    screen::ViewKind,
    texture::{TextureKind, mip_chain, polish_metal},
};
use std::{
    collections::{HashMap, HashSet},
    time::Instant,
};

const FILE: &str = "kestrel.glb";
/// Faktor auf die Leuchtstärke der Datei, damit der Bloom greift.
const GLOW: f32 = 1.5;
/// Glanz nichtmetallischer Flächen (Bevys Vorgabe 0,5, also 4 % Spiegelung).
/// Mit ihr wirkt die mattschwarze Keramik der Radiatoren in der Sonne grau.
const REFLECTANCE: f32 = 0.15;
/// Bilder Abstand, bis die neuen Texturen sicher auf der GPU liegen. Bevy
/// bereitet Material und Textur ohne feste Reihenfolge vor.
const UPLOAD_FRAMES: u32 = 2;

type Chain = (AssetId<Image>, Vec<u8>, u32);

enum Stage {
    Loading,
    Filtering {
        tasks: Vec<Task<Chain>>,
        done: Vec<Chain>,
    },
    Uploading {
        frames: u32,
    },
    Ready,
    /// Mit dem Pfad der Datei.
    Failed(String),
}

#[derive(Resource)]
pub struct ShipModel {
    scene: Handle<WorldAsset>,
    materials: Vec<AssetId<StandardMaterial>>,
    /// Leuchten je Material bei vollem Strom und der Anteil, der gerade gilt.
    glow: Vec<LinearRgba>,
    lit: f32,
    stage: Stage,
    started: Instant,
}

impl ShipModel {
    /// Fertig geladen oder endgültig gescheitert.
    pub fn settled(&self) -> bool {
        matches!(self.stage, Stage::Ready | Stage::Failed(_))
    }

    /// Die Materialien der Außenhaut.
    pub fn materials(&self) -> &[AssetId<StandardMaterial>] {
        &self.materials
    }
}

/// Die Wurzel des Modells; unsichtbar, bis alles bereit ist.
#[derive(Component)]
pub struct Model;
#[derive(Component)]
pub struct Status;

/// Hängt das Modell unter `ship`.
pub fn spawn(commands: &mut Commands, assets: &AssetServer, ship: Entity) {
    // Die Texturen bleiben zunächst im Arbeitsspeicher: Auf die GPU geht erst
    // die Fassung mit Mipmaps, sonst läge jede kurz dreifach vor.
    let scene: Handle<WorldAsset> = assets
        .load_builder()
        .with_settings(|settings: &mut GltfLoaderSettings| {
            settings.load_materials = RenderAssetUsages::MAIN_WORLD;
        })
        .load(GltfAssetLabel::Scene(0).from_asset(FILE));
    commands
        .spawn((WorldAssetRoot(scene.clone()), Visibility::Hidden, Model, ChildOf(ship)))
        .observe(ready);
    commands.insert_resource(ShipModel {
        scene,
        materials: Vec::new(),
        glow: Vec::new(),
        lit: 1.0,
        stage: Stage::Loading,
        started: Instant::now(),
    });
    commands.spawn((
        Text::new(loading_text()),
        TextFont { font_size: FontSize::Px(14.0), ..default() },
        TextColor(Color::srgb(1.0, 0.75, 0.3)),
        Node {
            position_type: PositionType::Absolute,
            bottom: Val::Px(10.0),
            left: Val::Px(10.0),
            right: Val::Px(10.0),
            ..default()
        },
        Status,
        UiRoot,
    ));
}

/// Die Szene steht: Materialien merken, Texturen an die Arbeiter geben.
fn ready(
    scene: On<WorldInstanceReady>,
    children: Query<&Children>,
    handles: Query<&MeshMaterial3d<StandardMaterial>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    mut model: ResMut<ShipModel>,
) {
    let mut textures = HashMap::new();
    // Metall-Rauheit-Karten; die werden zuerst poliert.
    let mut orm = HashSet::new();
    for entity in children.iter_descendants(scene.entity) {
        let Ok(handle) = handles.get(entity) else { continue };
        if model.materials.contains(&handle.id()) {
            continue;
        }
        let Some(mut material) = materials.get_mut(handle.id()) else { continue };
        material.emissive *= GLOW;
        material.reflectance = REFLECTANCE;
        model.materials.push(handle.id());
        model.glow.push(material.emissive);
        orm.extend(material.metallic_roughness_texture.as_ref().map(Handle::id));
        for (texture, kind) in [
            (&material.base_color_texture, TextureKind::Color),
            (&material.emissive_texture, TextureKind::Color),
            (&material.normal_map_texture, TextureKind::Normal),
            (&material.metallic_roughness_texture, TextureKind::Linear),
            (&material.occlusion_texture, TextureKind::Linear),
        ] {
            if let Some(texture) = texture {
                textures.insert(texture.id(), kind);
            }
        }
    }

    let pool = AsyncComputeTaskPool::get();
    let tasks = textures
        .into_iter()
        .filter_map(|(id, kind)| {
            if !images.get(id).is_some_and(textures::needs_mips) {
                if let Some(image) = images.get_mut(id) {
                    warn!("Schiffstextur ohne Mipmaps: {:?}", image.texture_descriptor.format);
                    // Trotzdem hochladen, sonst fehlt das Material.
                    image.into_inner().asset_usage = RenderAssetUsages::RENDER_WORLD;
                }
                return None;
            }
            // Ohne Änderungsmeldung: Die Daten kommen gleich zurück.
            let image = images.get_mut_untracked(id)?;
            let (width, height) = (image.width(), image.height());
            let mut data = image.data.take()?;
            let polish = orm.contains(&id);
            Some(pool.spawn(async move {
                if polish {
                    polish_metal(&mut data);
                }
                // Passt die Größe nicht, gehen die Daten ohne Mipmaps zurück.
                match mip_chain(&data, width, height, kind) {
                    Some((chain, levels)) => (id, chain, levels),
                    None => (id, data, 1),
                }
            }))
        })
        .collect();
    info!("Schiffsmodell gelesen nach {:.2} s", model.started.elapsed().as_secs_f64());
    model.stage = Stage::Filtering { tasks, done: Vec::new() };
}

fn loading_text() -> &'static str {
    t!("Schiffsmodell wird geladen ...", "Loading the ship model ...")
}

fn failed_text(path: &str) -> String {
    t!(
        format!(
            "Schiffsmodell nicht geladen: {path}\nDie Datei fehlt oder ist beschädigt. \
             Der Ordner assets muss neben dem Programm liegen\n(neu erzeugen: \
             siehe README, tools/ship). Das Spiel läuft ohne Schiff weiter."
        ),
        format!(
            "Ship model not loaded: {path}\nThe file is missing or damaged. \
             The assets folder must be next to the program\n(to rebuild it: \
             see README, tools/ship). The game runs on without a ship."
        )
    )
}

/// Bringt das Laden voran: Fehler melden, Mipmaps einsetzen, Modell zeigen.
pub fn progress(
    mut model: ResMut<ShipModel>,
    assets: Res<AssetServer>,
    screen: Res<ScreenState>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut root: Single<&mut Visibility, (With<Model>, Without<Status>)>,
    status: Single<(&mut Text, &mut Visibility), With<Status>>,
) {
    let (mut text, mut visibility) = status.into_inner();
    let model = &mut *model;
    match &mut model.stage {
        Stage::Loading => {
            let error = match assets.get_load_states(&model.scene) {
                Some((LoadState::Failed(e), ..))
                | Some((_, _, RecursiveDependencyLoadState::Failed(e))) => Some(e),
                _ => None,
            };
            if let Some(error) = error {
                let path = FileAssetReader::get_base_path().join("assets").join(FILE);
                let path = path.display().to_string();
                let german = lang::with(lang::Lang::German, || failed_text(&path));
                eprintln!("Fehler: {german}\nUrsache: {error}");
                model.stage = Stage::Failed(path);
            }
        }
        Stage::Filtering { tasks, done } => {
            tasks.retain_mut(|task| match check_ready(task) {
                Some(chain) => {
                    done.push(chain);
                    false
                }
                None => true,
            });
            if tasks.is_empty() {
                for (id, data, levels) in done.drain(..) {
                    if let Some(image) = images.get_mut(id) {
                        textures::apply(image.into_inner(), data, levels);
                    }
                }
                info!("Mipmaps fertig nach {:.2} s", model.started.elapsed().as_secs_f64());
                model.stage = Stage::Uploading { frames: UPLOAD_FRAMES };
            }
        }
        Stage::Uploading { frames: 0 } => {
            for &id in &model.materials {
                // Neu binden, sonst zeigt das Material auf die alte Textur.
                if let Some(material) = materials.get_mut(id) {
                    material.into_inner();
                }
            }
            **root = Visibility::Inherited;
            model.stage = Stage::Ready;
        }
        Stage::Uploading { frames } => *frames -= 1,
        Stage::Ready | Stage::Failed(_) => {}
    }
    // Die Texte folgen der Sprache.
    let wanted = match &model.stage {
        Stage::Failed(path) => failed_text(path),
        _ => loading_text().into(),
    };
    if text.0 != wanted {
        text.0 = wanted;
    }
    let shown = screen.0.view == ViewKind::Ship && !matches!(model.stage, Stage::Ready);
    visibility.set_if_neq(if shown { Visibility::Inherited } else { Visibility::Hidden });
}

/// Fenster, Scheinwerfer und Glühen nach dem Bordstrom; nur beim Systemausfall.
pub fn lights(
    power: Res<Power>,
    mut model: ResMut<ShipModel>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    if model.glow.is_empty() || model.lit == power.lights {
        return;
    }
    model.lit = power.lights;
    for (&id, &glow) in model.materials.iter().zip(&model.glow) {
        if let Some(mut material) = materials.get_mut(id) {
            material.emissive = glow * power.lights;
        }
    }
}
