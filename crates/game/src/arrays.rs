//! The solar arrays of the ship model: finds their nodes once the model is there and sets their
//! transforms from `mission::arrays`, at the fold share and turns of
//! [`Voyage::arrays_shown`](mission::Voyage::arrays_shown). Their meshes belong to the model, so
//! they shade and vanish with it. Nothing is written while nothing moves.

use crate::{Game, ship_model::Model, ship_view::Frame, ship_view::quat, ship_view::vec3};
use bevy::{prelude::*, world_serialization::WorldInstanceReady};
use mission::arrays::{Part, pose};
use sim::solar;

/// A node of one array.
#[derive(Component, Clone, Copy)]
pub struct Node {
    array: usize,
    part: Part,
}

/// Forced state for the picture helper: fold share 0 to 1 and, if given, the turn of all arrays
/// in radians; without it they face the Sun once fully out.
#[derive(Resource, Clone, Copy)]
pub struct Forced {
    /// Fold share.
    pub share: f64,
    /// Turn of every array.
    pub turn: Option<f64>,
}

/// Registers the marking of the nodes and the driving.
pub struct ArraysPlugin;

impl Plugin for ArraysPlugin {
    fn build(&self, app: &mut App) {
        app.add_observer(mark).add_systems(Update, drive.after(crate::ship_view::camera));
    }
}

/// Observer, when the ship model is instantiated: marks the nodes of the arrays.
fn mark(
    scene: On<WorldInstanceReady>,
    mut commands: Commands,
    models: Query<(), With<Model>>,
    children: Query<&Children>,
    names: Query<&Name>,
    game: Res<Game>,
) {
    if !models.contains(scene.entity) {
        return;
    }
    for entity in children.iter_descendants(scene.entity) {
        if let Some((array, part)) =
            names.get(entity).ok().and_then(|n| Part::of(game.ship_id(), n.as_str()))
        {
            commands.entity(entity).insert(Node { array, part });
        }
    }
}

/// Sets the transforms when share or turns have changed.
fn drive(
    mut game: ResMut<Game>,
    forced: Option<Res<Forced>>,
    frame: Res<Frame>,
    added: Query<(), Added<Node>>,
    mut last: Local<Option<(f64, Vec<f64>)>>,
    mut nodes: Query<(&Node, &mut Transform)>,
) {
    let now = match forced.as_deref() {
        Some(&Forced { share, turn }) => {
            let sun = frame.attitude.inverse().rotate((-frame.ship.pos).normalize());
            let turns = game
                .ship_id()
                .spec()
                .arrays
                .iter()
                .map(|array| {
                    let tracked = solar::best_turn(array.azimuth, sun).filter(|_| share >= 1.0);
                    turn.or(tracked).unwrap_or(0.0)
                })
                .collect();
            (share, turns)
        }
        None => game.voyage().arrays_shown(),
    };
    if last.as_ref() == Some(&now) && added.is_empty() {
        return;
    }
    let (share, turns) = last.insert(now);
    let (share, ship) = (*share, game.ship_id());
    for (&Node { array, part }, mut transform) in &mut nodes {
        // After a change of ship the nodes of the old one are still there for one frame.
        let Some(&turn) = turns.get(array) else { continue };
        let pose = pose(ship, array, part, share, turn);
        let new = Transform {
            translation: vec3(pose.at),
            rotation: quat(pose.turn),
            scale: vec3(pose.scale),
        };
        transform.set_if_neq(new);
    }
}
