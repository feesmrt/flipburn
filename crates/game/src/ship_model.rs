//! The model of the ship (its [`Design`](mission::fleet::Design)) in `assets`: load it (through [`glb`](crate::glb)), then show it.
//! [`spawn`] is called from `ship_view::setup`; [`progress`] runs in `Update`; [`lights`] is added
//! by the learning mode. The module owns [`ShipModel`].

use crate::{ScreenState, glb::Loader, instruments::Power, saving::Saving, ui::UiRoot};
use bevy::{prelude::*, text::FontSize, world_serialization::WorldInstanceReady};
use lang::t;
use mission::screen::ViewKind;

/// Factor on the emissive strength of the file, so that bloom takes hold.
pub(crate) const GLOW: f32 = 1.5;
/// Reflectance of non-metallic surfaces (Bevy's default 0.5, i.e. 4 % specular). With the default
/// the matt black ceramic of the radiators looks grey in sunlight.
pub(crate) const REFLECTANCE: f32 = 0.15;
/// Loading state and materials of the ship.
#[derive(Resource)]
pub struct ShipModel {
    loader: Loader,
    /// Emission per material at full power, in the order of the materials.
    glow: Vec<LinearRgba>,
    /// Share of it currently applied.
    lit: f32,
}

impl ShipModel {
    /// Loaded, or failed for good.
    pub fn settled(&self) -> bool {
        self.loader.settled()
    }

    /// Materials of the hull.
    pub fn materials(&self) -> &[AssetId<StandardMaterial>] {
        self.loader.materials()
    }
}

/// Root of the model; invisible until everything is ready.
#[derive(Component)]
pub struct Model;
/// Text that reports loading or failure.
#[derive(Component)]
pub struct Status;

/// Attaches the model under `ship`, starts loading and adds the status text.
pub fn spawn(commands: &mut Commands, assets: &AssetServer, ship: Entity, file: &'static str) {
    let loader = Loader::new(assets, file, "Ship model");
    commands
        .spawn((WorldAssetRoot(loader.scene()), Visibility::Hidden, Model, ChildOf(ship)))
        .observe(ready);
    commands.insert_resource(ShipModel { loader, glow: Vec::new(), lit: 1.0 });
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

/// Observer, when the scene is instantiated: adjusts the materials and hands the textures to the
/// workers.
fn ready(
    scene: On<WorldInstanceReady>,
    children: Query<&Children>,
    handles: Query<&MeshMaterial3d<StandardMaterial>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    mut model: ResMut<ShipModel>,
) {
    let model = &mut *model;
    let glow = &mut model.glow;
    model.loader.collect(
        scene.entity,
        &children,
        &handles,
        &mut materials,
        &mut images,
        true,
        |material| {
            material.emissive *= GLOW;
            material.reflectance = REFLECTANCE;
            glow.push(material.emissive);
        },
    );
}

/// Status while loading.
fn loading_text() -> &'static str {
    t!("Schiffsmodell wird geladen ...", "Loading the ship model ...")
}

/// Status while the ship view comes back from the saving map.
fn waiting_text() -> &'static str {
    t!(
        "Schiffsansicht wird geladen, die Uhr steht so lange ...",
        "Loading the ship view, the clock stands until then ..."
    )
}

/// Status after a failed load of the file at `path`.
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

/// Drives the loading: report errors, install mipmaps, show the model.
pub fn progress(
    mut model: ResMut<ShipModel>,
    assets: Res<AssetServer>,
    (screen, saving): (Res<ScreenState>, Res<Saving>),
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut root: Single<&mut Visibility, (With<Model>, Without<Status>)>,
    status: Single<(&mut Text, &mut Visibility), With<Status>>,
) {
    let (mut text, mut visibility) = status.into_inner();
    if model.loader.advance(&assets, &mut images, &mut materials, failed_text) {
        **root = Visibility::Inherited;
    }
    // The texts follow the language.
    let wanted = match model.loader.failed() {
        Some(path) => failed_text(path),
        None if saving.0.waiting() => waiting_text().into(),
        None => loading_text().into(),
    };
    if text.0 != wanted {
        text.0 = wanted;
    }
    let shown = screen.0.view == ViewKind::Ship && (saving.0.waiting() || !model.loader.ready());
    visibility.set_if_neq(if shown { Visibility::Inherited } else { Visibility::Hidden });
}

/// Windows, lamps and glow follow the board power; only in the learning mode.
pub fn lights(
    power: Res<Power>,
    mut model: ResMut<ShipModel>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    if model.glow.is_empty() || model.lit == power.lights {
        return;
    }
    model.lit = power.lights;
    for (&id, &glow) in model.loader.materials().iter().zip(&model.glow) {
        if let Some(mut material) = materials.get_mut(id) {
            material.emissive = glow * power.lights;
        }
    }
}
