//! Ein Modell aus `assets`: laden, Mipmaps im Hintergrund rechnen, dann ist es
//! bereit. Schiff und Station nutzen das; Bevy sucht `assets` über
//! `BEVY_ASSET_ROOT`, unter cargo im Paketordner, sonst neben der Programmdatei.

use crate::textures;
use bevy::{
    asset::{
        LoadState, RecursiveDependencyLoadState, RenderAssetUsages, io::file::FileAssetReader,
    },
    gltf::GltfLoaderSettings,
    prelude::*,
    tasks::{AsyncComputeTaskPool, Task, futures::check_ready},
    world_serialization::WorldAsset,
};
use mission::texture::{TextureKind, mip_chain, polish_metal};
use std::{
    collections::{HashMap, HashSet},
    time::Instant,
};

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

pub struct Loader {
    file: &'static str,
    /// Für die Meldungen, z. B. „Schiffsmodell“.
    what: &'static str,
    scene: Handle<WorldAsset>,
    materials: Vec<AssetId<StandardMaterial>>,
    stage: Stage,
    started: Instant,
}

impl Loader {
    /// Beginnt zu laden; die Szene spawnt der Aufrufer.
    pub fn new(assets: &AssetServer, file: &'static str, what: &'static str) -> Self {
        // Die Texturen bleiben zunächst im Arbeitsspeicher: Auf die GPU geht
        // erst die Fassung mit Mipmaps, sonst läge jede kurz dreifach vor.
        let scene: Handle<WorldAsset> = assets
            .load_builder()
            .with_settings(|settings: &mut GltfLoaderSettings| {
                settings.load_materials = RenderAssetUsages::MAIN_WORLD;
            })
            .load(GltfAssetLabel::Scene(0).from_asset(file));
        let materials = Vec::new();
        Self { file, what, scene, materials, stage: Stage::Loading, started: Instant::now() }
    }

    pub fn scene(&self) -> Handle<WorldAsset> {
        self.scene.clone()
    }

    pub fn materials(&self) -> &[AssetId<StandardMaterial>] {
        &self.materials
    }

    pub fn ready(&self) -> bool {
        matches!(self.stage, Stage::Ready)
    }

    /// Fertig geladen oder endgültig gescheitert.
    pub fn settled(&self) -> bool {
        matches!(self.stage, Stage::Ready | Stage::Failed(_))
    }

    /// Der Pfad, falls das Laden gescheitert ist.
    pub fn failed(&self) -> Option<&str> {
        match &self.stage {
            Stage::Failed(path) => Some(path),
            _ => None,
        }
    }

    /// Die Szene steht: Materialien merken, mit `adjust` anpassen und die
    /// Texturen an die Arbeiter geben. `polish`: blankes Metall glätten.
    #[allow(clippy::too_many_arguments)]
    pub fn collect(
        &mut self,
        scene: Entity,
        children: &Query<&Children>,
        handles: &Query<&MeshMaterial3d<StandardMaterial>>,
        materials: &mut Assets<StandardMaterial>,
        images: &mut Assets<Image>,
        polish: bool,
        mut adjust: impl FnMut(&mut StandardMaterial),
    ) {
        let mut textures = HashMap::new();
        // Metall-Rauheit-Karten; die werden zuerst poliert.
        let mut orm = HashSet::new();
        for entity in children.iter_descendants(scene) {
            let Ok(handle) = handles.get(entity) else { continue };
            if self.materials.contains(&handle.id()) {
                continue;
            }
            let Some(mut material) = materials.get_mut(handle.id()) else { continue };
            adjust(&mut material);
            self.materials.push(handle.id());
            if polish {
                orm.extend(material.metallic_roughness_texture.as_ref().map(Handle::id));
            }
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
                        let format = image.texture_descriptor.format;
                        warn!("{}: Textur ohne Mipmaps: {format:?}", self.what);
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
                    // Passt die Größe nicht, gehen die Daten ohne Mipmaps
                    // zurück.
                    match mip_chain(&data, width, height, kind) {
                        Some((chain, levels)) => (id, chain, levels),
                        None => (id, data, 1),
                    }
                }))
            })
            .collect();
        info!("{} gelesen nach {:.2} s", self.what, self.started.elapsed().as_secs_f64());
        self.stage = Stage::Filtering { tasks, done: Vec::new() };
    }

    /// Bringt das Laden voran: Fehler melden (`failed` liefert den Text),
    /// Mipmaps einsetzen. `true` genau in dem Bild, in dem alles bereit ist.
    pub fn advance(
        &mut self,
        assets: &AssetServer,
        images: &mut Assets<Image>,
        materials: &mut Assets<StandardMaterial>,
        failed: impl FnOnce(&str) -> String,
    ) -> bool {
        match &mut self.stage {
            Stage::Loading => {
                let error = match assets.get_load_states(&self.scene) {
                    Some((LoadState::Failed(e), ..))
                    | Some((_, _, RecursiveDependencyLoadState::Failed(e))) => Some(e),
                    _ => None,
                };
                if let Some(error) = error {
                    let path = FileAssetReader::get_base_path().join("assets").join(self.file);
                    let path = path.display().to_string();
                    let german = lang::with(lang::Lang::German, || failed(&path));
                    eprintln!("Fehler: {german}\nUrsache: {error}");
                    self.stage = Stage::Failed(path);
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
                    let seconds = self.started.elapsed().as_secs_f64();
                    info!("{}: Mipmaps fertig nach {seconds:.2} s", self.what);
                    self.stage = Stage::Uploading { frames: UPLOAD_FRAMES };
                }
            }
            Stage::Uploading { frames: 0 } => {
                for &id in &self.materials {
                    // Neu binden, sonst zeigt das Material auf die alte Textur.
                    if let Some(material) = materials.get_mut(id) {
                        material.into_inner();
                    }
                }
                self.stage = Stage::Ready;
                return true;
            }
            Stage::Uploading { frames } => *frames -= 1,
            Stage::Ready | Stage::Failed(_) => {}
        }
        false
    }
}
