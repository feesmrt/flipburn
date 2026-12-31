//! A change of ship (a new journey, a loaded save): takes away everything built for the old one
//! and builds it for the new one. The model of the old ship is dropped with it, so only the model
//! of the ship flown stays in memory.

use crate::{
    Game,
    guns::{self, GunModel},
    rocks::{self, MuzzleLight},
    ship_model::Status,
    ship_view::{self, ShipRoot},
};
use bevy::prelude::*;

/// Looks every frame whether the voyage has another ship than the one in the picture.
#[allow(clippy::too_many_arguments)]
#[allow(clippy::type_complexity)]
pub fn refit(
    mut commands: Commands,
    mut game: ResMut<Game>,
    built: Query<&ShipRoot>,
    old: Query<Entity, Or<(With<ShipRoot>, With<MuzzleLight>, With<Status>)>>,
    guns: Option<Res<GunModel>>,
    assets: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    // The first ship is built at `Startup`; a save may be loaded right after.
    let id = game.voyage().ship_id();
    if built.iter().all(|root| root.0 == id) {
        return;
    }
    // Plumes, puffs, lamps, model and guns are children of the root and go with it.
    for entity in &old {
        commands.entity(entity).despawn();
    }
    let root = ship_view::spawn_ship(&mut commands, &mut meshes, &mut materials, &assets, id);
    if let Some(guns) = guns {
        guns::mount(&mut commands, &guns, root, id);
    }
    rocks::muzzle_lights(&mut commands, id);
}
