//! A change of ship (a new journey, a loaded save): takes away everything built for the old one
//! and builds it for the new one. The model of the old ship is dropped with it, so only the model
//! of the ship flown stays in memory. The same way brings the ship back after the saving map has
//! freed it (`saving`).

use crate::{
    Game,
    guns::{self, GunModel},
    rocks::{self, MuzzleLight},
    saving::Saving,
    ship_model::Status,
    ship_view::{self, ShipRoot},
    traffic::TrafficModels,
};
use bevy::prelude::*;
use mission::fleet::design;

/// Looks every frame whether the voyage has another ship than the one in the picture.
#[allow(clippy::too_many_arguments)]
#[allow(clippy::type_complexity)]
pub fn refit(
    mut commands: Commands,
    mut game: ResMut<Game>,
    saving: Res<Saving>,
    built: Query<&ShipRoot>,
    old: Query<Entity, Or<(With<ShipRoot>, With<MuzzleLight>, With<Status>)>>,
    guns: Option<Res<GunModel>>,
    assets: Res<AssetServer>,
    traffic: Option<Res<TrafficModels>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    // The first ship is built at `Startup`; a save may be loaded right after.
    let id = game.voyage().ship_id();
    let there = !built.is_empty() && built.iter().all(|root| root.0 == id);
    // Another ship may hold the same file: its materials must go first.
    let held = traffic.is_some_and(|t| t.holds(design(id).model));
    if there || saving.0.freed() || held {
        return;
    }
    // Plumes, puffs, lamps, model and guns are children of the root and go with it.
    for entity in &old {
        commands.entity(entity).despawn();
    }
    let root = ship_view::spawn_ship(&mut commands, &mut meshes, &mut materials, &assets, id);
    match guns {
        Some(guns) => guns::mount(&mut commands, &guns, root, id),
        None => guns::load(&mut commands, &assets, root, id),
    }
    rocks::muzzle_lights(&mut commands, id);
}
