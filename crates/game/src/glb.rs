//! A model from `assets`: load it, compute mipmaps in the background, then it is ready. Ship and
//! station use this; Bevy finds `assets` through `BEVY_ASSET_ROOT`, under cargo in the package
//! folder, otherwise next to the executable.
//!
//! The stages of a [`Loader`], in order:
//!
//! 1. Loading: waiting for Bevy to read the file. The caller spawns [`Loader::scene`] and calls
//!    [`Loader::collect`] once the scene is instantiated.
//! 2. Filtering: tasks on the async compute pool build the mip chains (and polish bare metal for
//!    the ship).
//! 3. Uploading: the new images are installed; a few frames pass before the materials are touched
//!    so that they bind to the new textures.
//! 4. Ready, or Failed with the path of the file (from Loading only).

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

/// Frames to wait until the new textures are safely on the GPU. Bevy prepares material and texture
/// in no fixed order.
const UPLOAD_FRAMES: u32 = 2;

/// Result of one mip task: image, pixel data of all levels, number of levels.
type Chain = (AssetId<Image>, Vec<u8>, u32);

/// Progress of a [`Loader`].
enum Stage {
    /// Waiting for the asset server and the scene instance.
    Loading,
    /// Mip tasks running, and their results so far.
    Filtering { tasks: Vec<Task<Chain>>, done: Vec<Chain> },
    /// Waiting this many more frames for the upload.
    Uploading { frames: u32 },
    /// Done.
    Ready,
    /// With the path of the file.
    Failed(String),
}

/// One model file being loaded.
pub struct Loader {
    /// File name in `assets`.
    file: &'static str,
    /// Name for the log messages, e.g. "Ship model".
    what: &'static str,
    /// The scene asset being loaded.
    scene: Handle<WorldAsset>,
    /// Materials found in the scene.
    materials: Vec<AssetId<StandardMaterial>>,
    /// Current loading stage.
    stage: Stage,
    /// When loading began, for the log.
    started: Instant,
}

impl Loader {
    /// Starts loading; the caller spawns the scene.
    pub fn new(assets: &AssetServer, file: &'static str, what: &'static str) -> Self {
        // The textures stay in main memory for now: only the version with mipmaps goes to the GPU,
        // otherwise each would briefly exist three times.
        let scene: Handle<WorldAsset> = assets
            .load_builder()
            .with_settings(|settings: &mut GltfLoaderSettings| {
                settings.load_materials = RenderAssetUsages::MAIN_WORLD;
            })
            .load(GltfAssetLabel::Scene(0).from_asset(file));
        let materials = Vec::new();
        Self { file, what, scene, materials, stage: Stage::Loading, started: Instant::now() }
    }

    /// Handle of the first scene of the file.
    pub fn scene(&self) -> Handle<WorldAsset> {
        self.scene.clone()
    }

    /// Still waiting for the file: `collect` has not been called.
    pub fn loading(&self) -> bool {
        matches!(self.stage, Stage::Loading)
    }

    /// Materials of the model, filled by `collect`.
    pub fn materials(&self) -> &[AssetId<StandardMaterial>] {
        &self.materials
    }

    /// Everything is loaded and filtered.
    pub fn ready(&self) -> bool {
        matches!(self.stage, Stage::Ready)
    }

    /// Loaded, or failed for good.
    pub fn settled(&self) -> bool {
        matches!(self.stage, Stage::Ready | Stage::Failed(_))
    }

    /// The path, if loading failed.
    pub fn failed(&self) -> Option<&str> {
        match &self.stage {
            Stage::Failed(path) => Some(path),
            _ => None,
        }
    }

    /// Called when the scene is instantiated: remembers its materials, adapts them with `adjust`
    /// and hands their textures to the workers. `polish`: smooth bare metal (in the
    /// metallic-roughness maps).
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
        // Metallic-roughness maps; these are polished first.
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

        // One task per texture; the pixel data move into the task.
        let pool = AsyncComputeTaskPool::get();
        let tasks = textures
            .into_iter()
            .filter_map(|(id, kind)| {
                if !images.get(id).is_some_and(textures::needs_mips) {
                    if let Some(image) = images.get_mut(id) {
                        let format = image.texture_descriptor.format;
                        warn!("{}: texture without mipmaps: {format:?}", self.what);
                        // Upload it anyway, otherwise the material is missing.
                        image.into_inner().asset_usage = RenderAssetUsages::RENDER_WORLD;
                    }
                    return None;
                }
                // Without change notification: the data come back shortly.
                let image = images.get_mut_untracked(id)?;
                let (width, height) = (image.width(), image.height());
                let mut data = image.data.take()?;
                let polish = orm.contains(&id);
                Some(pool.spawn(async move {
                    if polish {
                        polish_metal(&mut data);
                    }
                    // If the size does not fit, the data go back without mipmaps.
                    match mip_chain(&data, width, height, kind) {
                        Some((chain, levels)) => (id, chain, levels),
                        None => (id, data, 1),
                    }
                }))
            })
            .collect();
        info!("{} read after {:.2} s", self.what, self.started.elapsed().as_secs_f64());
        self.stage = Stage::Filtering { tasks, done: Vec::new() };
    }

    /// Drives the loading: reports errors (`failed` gives the text), installs mipmaps. Returns
    /// `true` exactly in the frame in which everything is ready.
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
                    let message = lang::with(lang::Lang::English, || failed(&path));
                    eprintln!("Error: {message}\nCause: {error}");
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
                    info!("{}: mipmaps done after {seconds:.2} s", self.what);
                    self.stage = Stage::Uploading { frames: UPLOAD_FRAMES };
                }
            }
            Stage::Uploading { frames: 0 } => {
                for &id in &self.materials {
                    // Rebind, otherwise the material points at the old texture.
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
