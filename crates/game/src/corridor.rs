//! The rings along the approach axis while docking, from `mission::docking::view::rings`. Drawn as
//! gizmo lines: unlit, so that the station's shadow leaves them alone, and as wide on the screen at
//! any distance. They only exist in the ship view (render layer 0).

use crate::{
    Game, ScreenState,
    instruments::{ICE, TEAL},
    ship_view::{Frame, vec3},
};
use bevy::prelude::*;
use mission::{docking::view, scene::to_scene, screen::ViewKind};

/// Width of the lines in pixels.
const WIDTH: f32 = 2.0;
/// Straight pieces of one ring.
const PIECES: u32 = 96;

/// The gizmo group of the rings.
#[derive(Default, Reflect, GizmoConfigGroup)]
pub struct Corridor;

/// Registers the gizmo group.
pub struct CorridorPlugin;

impl Plugin for CorridorPlugin {
    fn build(&self, app: &mut App) {
        let line = GizmoLineConfig { width: WIDTH, ..default() };
        app.insert_gizmo_config(Corridor, GizmoConfig { line, ..default() });
    }
}

/// Draws the rings of this frame; nothing outside of the way into a dock.
pub fn draw(
    frame: Res<Frame>,
    screen: Res<ScreenState>,
    mut game: ResMut<Game>,
    mut gizmos: Gizmos<Corridor>,
) {
    if screen.0.view != ViewKind::Ship {
        return;
    }
    let Some((_, r)) = game.voyage().approach() else { return };
    let place = |v| vec3(to_scene(frame.attitude.rotate(v)));
    for ring in view::rings(&r) {
        let color = if ring.inside { TEAL } else { ICE };
        let color = color.with_alpha(ring.brightness as f32);
        // The circle of a gizmo lies across its Z axis.
        let across = Quat::from_rotation_arc(Vec3::Z, place(ring.axis).normalize());
        let at = Isometry3d::new(place(ring.center), across);
        gizmos.circle(at, ring.radius as f32, color).resolution(PIECES);
    }
}
