//! Kamerawechsel, Text oben links und die Marken der Schiffsansicht.
//!
//! Immer ist genau eine Kamera aktiv. Bevys Standardkamera für UI wäre die mit
//! der höchsten `order`, auch wenn sie ruht; deshalb bekommt jeder UI-Knoten
//! die aktive Kamera ausdrücklich.

use crate::{
    Game, ScreenState,
    ship_view::{FOV_Y, Frame, ShipCamera},
};
use bevy::{prelude::*, text::FontSize};
use mission::{
    hud,
    scene::{self, from_scene, project_marker, to_scene},
    screen::{ViewKind, edge_arrow, hidden, label_position},
};
use sim::Body;

#[derive(Component)]
pub struct MapCamera;
#[derive(Component)]
pub struct Hud;
/// UI-Knoten ohne Eltern.
#[derive(Component)]
pub struct UiRoot;

#[derive(Component, Clone, Copy, PartialEq)]
pub enum Mark {
    Prograde,
    Retrograde,
    Target,
    Name(Body),
}

const HUD_SIZE: f32 = 16.0;
const MARK_SIZE: f32 = 14.0;
/// Mittlere Zeichenbreite der Standardschrift je Punkt Schriftgröße, geschätzt.
const CHAR_WIDTH: f64 = 0.55;

fn absolute() -> Node {
    Node {
        position_type: PositionType::Absolute,
        top: Val::Px(10.0),
        left: Val::Px(10.0),
        ..default()
    }
}

pub fn setup(mut commands: Commands) {
    commands.spawn((
        Text::new(""),
        TextFont { font_size: FontSize::Px(HUD_SIZE), ..default() },
        TextColor(Color::srgb(0.85, 0.85, 0.85)),
        absolute(),
        Hud,
        UiRoot,
    ));
    let marks = [Mark::Prograde, Mark::Retrograde, Mark::Target];
    for mark in marks.into_iter().chain(Body::ALL.map(Mark::Name)) {
        commands.spawn((
            Text::new(""),
            TextFont { font_size: FontSize::Px(MARK_SIZE), ..default() },
            TextColor(Color::WHITE),
            absolute(),
            Visibility::Hidden,
            mark,
            UiRoot,
        ));
    }
}

/// Schaltet die Kameras um und hängt die UI an die aktive.
#[allow(clippy::type_complexity)]
pub fn cameras(
    mut commands: Commands,
    screen: Res<ScreenState>,
    ship: Single<(Entity, &mut Camera), (With<ShipCamera>, Without<MapCamera>)>,
    map: Single<(Entity, &mut Camera), (With<MapCamera>, Without<ShipCamera>)>,
    roots: Query<Entity, With<UiRoot>>,
    mut shown: Local<Option<ViewKind>>,
) {
    let view = screen.0.view;
    if *shown == Some(view) {
        return;
    }
    *shown = Some(view);
    let (ship_entity, mut ship) = ship.into_inner();
    let (map_entity, mut map) = map.into_inner();
    ship.is_active = view == ViewKind::Ship;
    map.is_active = view == ViewKind::Map;
    let active = if view == ViewKind::Ship { ship_entity } else { map_entity };
    for root in &roots {
        commands.entity(root).insert(UiTargetCamera(active));
    }
}

pub fn markers(
    window: Single<&Window>,
    screen: Res<ScreenState>,
    frame: Res<Frame>,
    mut game: ResMut<Game>,
    mut marks: Query<(&Mark, &mut Node, &mut Text, &mut TextColor, &mut Visibility)>,
) {
    let size = [f64::from(window.width()), f64::from(window.height())];
    let destination = game.voyage().flight().config.destination;
    let (ship, pose) = (frame.ship, frame.pose);
    let eye = from_scene(pose.0) + ship.pos;
    let (_, prograde) = scene::prograde(ship);
    for (&mark, mut node, mut text, mut color, mut visibility) in &mut marks {
        let (direction, label, rgb) = match mark {
            Mark::Prograde => (prograde, "(+) prograd", [0.6, 1.0, 0.3]),
            Mark::Retrograde => (-prograde, "(x) retrograd", [1.0, 0.7, 0.2]),
            Mark::Target => (
                scene::target_direction(ship, destination, pose.0),
                hud::body_name(destination),
                [1.0, 0.4, 0.9],
            ),
            Mark::Name(body) => {
                (to_scene(body.position(ship.t) - eye), hud::body_name(body), [0.75, 0.75, 0.8])
            }
        };
        let marker = project_marker(direction, pose, FOV_Y, size[0] / size[1].max(1.0));
        // Namen nur für Sichtbares, das Ziel trägt seine eigene Marke.
        let wanted = match mark {
            Mark::Name(body) => {
                marker.on_screen && body != destination && !hidden(body, eye, ship.t)
            }
            _ => true,
        };
        if screen.0.view != ViewKind::Ship || !wanted {
            *visibility = Visibility::Hidden;
            continue;
        }
        let arrow = edge_arrow(marker);
        let prefix = if mark == Mark::Target { "[ ] " } else { "" };
        text.0 = format!("{arrow} {prefix}{label}").trim_start().into();
        // Am Rand gedämpft.
        let dim = if marker.on_screen { 1.0 } else { 0.6 };
        let [r, g, b] = rgb.map(|c: f32| c * dim);
        color.0 = Color::srgb(r, g, b);
        let width = CHAR_WIDTH * f64::from(MARK_SIZE) * text.0.chars().count() as f64;
        let [x, y] = label_position(marker.ndc, size, [width, f64::from(MARK_SIZE) * 1.2]);
        node.left = Val::Px(x as f32);
        node.top = Val::Px(y as f32);
        *visibility = Visibility::Inherited;
    }
}

pub fn hud(
    mut game: ResMut<Game>,
    screen: Res<ScreenState>,
    mut text: Single<&mut Text, With<Hud>>,
) {
    text.0 = hud::panel(game.voyage(), screen.0);
}
