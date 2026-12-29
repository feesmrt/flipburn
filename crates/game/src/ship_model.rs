//! Das Schiffsmodell `assets/kestrel.glb`: laden (`glb`), dann zeigen.

use crate::{ScreenState, glb::Loader, instruments::Power, ui::UiRoot};
use bevy::{prelude::*, text::FontSize, world_serialization::WorldInstanceReady};
use lang::t;
use mission::screen::ViewKind;

const FILE: &str = "kestrel.glb";
/// Faktor auf die Leuchtstärke der Datei, damit der Bloom greift.
const GLOW: f32 = 1.5;
/// Glanz nichtmetallischer Flächen (Bevys Vorgabe 0,5, also 4 % Spiegelung).
/// Mit ihr wirkt die mattschwarze Keramik der Radiatoren in der Sonne grau.
pub(crate) const REFLECTANCE: f32 = 0.15;
#[derive(Resource)]
pub struct ShipModel {
    loader: Loader,
    /// Leuchten je Material bei vollem Strom und der Anteil, der gerade gilt.
    glow: Vec<LinearRgba>,
    lit: f32,
}

impl ShipModel {
    /// Fertig geladen oder endgültig gescheitert.
    pub fn settled(&self) -> bool {
        self.loader.settled()
    }

    /// Die Materialien der Außenhaut.
    pub fn materials(&self) -> &[AssetId<StandardMaterial>] {
        self.loader.materials()
    }
}

/// Die Wurzel des Modells; unsichtbar, bis alles bereit ist.
#[derive(Component)]
pub struct Model;
#[derive(Component)]
pub struct Status;

/// Hängt das Modell unter `ship`.
pub fn spawn(commands: &mut Commands, assets: &AssetServer, ship: Entity) {
    let loader = Loader::new(assets, FILE, "Schiffsmodell");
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

/// Die Szene steht: Materialien anpassen, Texturen an die Arbeiter geben.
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
    if model.loader.advance(&assets, &mut images, &mut materials, failed_text) {
        **root = Visibility::Inherited;
    }
    // Die Texte folgen der Sprache.
    let wanted = match model.loader.failed() {
        Some(path) => failed_text(path),
        None => loading_text().into(),
    };
    if text.0 != wanted {
        text.0 = wanted;
    }
    let shown = screen.0.view == ViewKind::Ship && !model.loader.ready();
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
    for (&id, &glow) in model.loader.materials().iter().zip(&model.glow) {
        if let Some(mut material) = materials.get_mut(id) {
            material.emissive = glow * power.lights;
        }
    }
}
