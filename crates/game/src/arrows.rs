//! The arrows at the ship while docking and in fine control, one per thruster key, from
//! `mission::docking::keys`: where the key pushes, bright if that leads towards the dock (in fine
//! control all are), teal while it is held. Gizmo lines drawn over the hull, only in the outside
//! view; [`draw`] hands the places of the key letters on to `ui::markers`, which runs after it.

use crate::{
    Game, ScreenState, ShipView, input,
    instruments::{DIM, Power, TEAL},
    menu::Options,
    ship_view::{FOV_Y, Frame, ShipCamera, vec3},
};
use bevy::prelude::*;
use mission::{
    docking::keys::{self, ThrusterKey},
    scene::CameraMode,
    screen::ViewKind,
};

/// Width of the lines in pixels.
const WIDTH: f32 = 3.0;
/// Width of the dark edge under the lines: the hull can be as bright as an arrow.
const EDGE: f32 = 6.0;
/// An arrow that leads nowhere: muted, so that the bright ones stand out.
const FAINT: Color = Color::srgba(0.30, 0.38, 0.45, 0.9);
/// The dark edge.
const DARK: Color = Color::srgba(0.0, 0.0, 0.0, 0.85);

/// The gizmo group of the arrows.
#[derive(Default, Reflect, GizmoConfigGroup)]
pub struct Arrows;

/// The gizmo group of the dark edges under the arrows.
#[derive(Default, Reflect, GizmoConfigGroup)]
pub struct Edges;

/// One key letter of this frame.
#[derive(Clone, Copy)]
pub struct Letter {
    /// The key.
    pub key: ThrusterKey,
    /// Middle of the letter in logical pixels.
    pub at: [f64; 2],
    /// The colour of its arrow.
    pub color: Color,
}

/// The letters of the arrows drawn in this frame.
#[derive(Resource, Default)]
pub struct Letters(pub Vec<Letter>);

/// Registers the gizmo group and the letters.
pub struct ArrowsPlugin;

impl Plugin for ArrowsPlugin {
    fn build(&self, app: &mut App) {
        let line = GizmoLineConfig { width: WIDTH, ..default() };
        // In front of everything, so that the hull does not hide them.
        let config = GizmoConfig { line, depth_bias: -1.0, ..default() };
        app.insert_gizmo_config(Arrows, config).init_resource::<Letters>();
        // Just behind the arrows.
        let line = GizmoLineConfig { width: EDGE, ..default() };
        let config = GizmoConfig { line, depth_bias: -0.999, ..default() };
        app.insert_gizmo_config(Edges, config);
    }
}

/// Draws the arrows of this frame; nothing unless on the way into a dock or in fine control, seen
/// from outside.
#[allow(clippy::too_many_arguments)]
pub fn draw(
    camera: Single<&Camera, With<ShipCamera>>,
    frame: Res<Frame>,
    screen: Res<ScreenState>,
    mut game: ResMut<Game>,
    view: Res<ShipView>,
    (power, options, pressed): (Res<Power>, Res<Options>, Res<ButtonInput<KeyCode>>),
    mut letters: ResMut<Letters>,
    mut gizmos: Gizmos<Arrows>,
    mut edges: Gizmos<Edges>,
) {
    letters.0.clear();
    let shown = options.settings.arrows && view.mode == CameraMode::Orbit;
    if screen.0.view != ViewKind::Ship || !shown || !power.on {
        return;
    }
    let Some(window) = camera.logical_viewport_size() else { return };
    let size = [f64::from(window.x), f64::from(window.y)];
    let zoom = options.zoom([window.x, window.y]);
    let Some(mut arrows) = keys::arrows(game.voyage(), input::thrusters(&pressed)) else { return };
    // The bright ones last, so that they lie on top.
    arrows.sort_by_key(|a| (a.held, a.lit));
    for arrow in arrows {
        let Some(shaft) =
            keys::shaft(arrow.direction, frame.attitude, frame.pose, FOV_Y, size, f64::from(zoom))
        else {
            continue;
        };
        let color = match (arrow.held, arrow.lit) {
            (true, _) => TEAL,
            (false, true) => Color::WHITE,
            (false, false) => FAINT,
        };
        let tip = vec3(shaft.tip);
        let strokes =
            [(vec3(shaft.from), tip), (tip, vec3(shaft.barbs[0])), (tip, vec3(shaft.barbs[1]))];
        for (from, to) in strokes {
            edges.line(from, to, DARK);
            gizmos.line(from, to, color);
        }
        // The letter of a muted arrow stays readable.
        let color = if arrow.lit || arrow.held { color } else { DIM };
        letters.0.push(Letter { key: arrow.key, at: shaft.letter, color });
    }
}
