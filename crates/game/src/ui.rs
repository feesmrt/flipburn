//! Kamerawechsel, Text oben links und die Marken der Schiffsansicht.
//!
//! Immer ist genau eine Kamera aktiv. Bevys Standardkamera für UI wäre die mit
//! der höchsten `order`, auch wenn sie ruht; deshalb bekommt jeder UI-Knoten
//! die aktive Kamera ausdrücklich.

use crate::{
    Game, ScreenState,
    perf::PerfPanel,
    ship_view::{FOV_Y, Frame, ShipCamera},
};
use bevy::{prelude::*, text::FontSize};
use mission::{
    hud,
    scene::{self, from_scene, project_marker, to_scene},
    screen::{
        LARGE_DISC, Rect, ViewKind, edge_arrow, hidden, min_pixels, ndc_to_pixel, pixel_angle,
        place_mark, place_name,
    },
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
/// Zeichenbreite je Punkt Schriftgröße; Fira Mono hat feste Breite.
const CHAR_WIDTH: f64 = 0.6;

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

type Marks<'w, 's> = Query<
    'w,
    's,
    (
        &'static Mark,
        &'static mut Node,
        &'static mut Text,
        &'static mut TextColor,
        &'static mut Visibility,
    ),
>;

/// Zeigt eine Marke an der Stelle, die `place` für ihre Größe findet, und
/// liefert die belegte Fläche.
fn show(
    marks: &mut Marks,
    wanted: Mark,
    label: String,
    rgb: [f32; 3],
    place: impl FnOnce([f64; 2]) -> Option<[f64; 2]>,
) -> Option<Rect> {
    let (_, mut node, mut text, mut color, mut visibility) =
        marks.iter_mut().find(|m| *m.0 == wanted)?;
    let width = CHAR_WIDTH * f64::from(MARK_SIZE) * label.chars().count() as f64;
    let size = [width, f64::from(MARK_SIZE) * 1.2];
    let min = place(size)?;
    text.0 = label;
    color.0 = Color::srgb(rgb[0], rgb[1], rgb[2]);
    node.left = Val::Px(min[0] as f32);
    node.top = Val::Px(min[1] as f32);
    *visibility = Visibility::Inherited;
    Some(Rect { min, size })
}

#[allow(clippy::type_complexity)]
pub fn markers(
    window: Single<&Window>,
    screen: Res<ScreenState>,
    frame: Res<Frame>,
    mut game: ResMut<Game>,
    panel: Single<&ComputedNode, With<Hud>>,
    perf: Single<(&ComputedNode, &Visibility), (With<PerfPanel>, Without<Mark>)>,
    mut marks: Marks,
) {
    for (.., mut visibility) in &mut marks {
        *visibility = Visibility::Hidden;
    }
    if screen.0.view != ViewKind::Ship {
        return;
    }
    let size = [f64::from(window.width()), f64::from(window.height())];
    let destination = game.voyage().flight().config.destination;
    let (ship, pose) = (frame.ship, frame.pose);
    let eye = from_scene(pose.0) + ship.pos;
    let project = |direction| project_marker(direction, pose, FOV_Y, size[0] / size[1].max(1.0));

    // Der Text oben links bleibt frei.
    let text_size = panel.size * panel.inverse_scale_factor;
    let mut blocked =
        vec![Rect { min: [10.0, 10.0], size: [f64::from(text_size.x), f64::from(text_size.y)] }];
    // Ebenso die Leistungsanzeige oben rechts.
    let (node, shown) = *perf;
    if *shown != Visibility::Hidden {
        let [width, height] = (node.size * node.inverse_scale_factor).to_array().map(f64::from);
        blocked.push(Rect { min: [size[0] - 10.0 - width, 10.0], size: [width, height] });
    }

    let (_, prograde) = scene::prograde(ship);
    let target = format!("[ ] {}", hud::body_name(destination));
    let directions = [
        (Mark::Target, scene::target_direction(ship, destination, pose.0), target, [1.0, 0.4, 0.9]),
        (Mark::Prograde, prograde, "(+) prograd".into(), [0.6, 1.0, 0.3]),
        (Mark::Retrograde, -prograde, "(x) retrograd".into(), [1.0, 0.7, 0.2]),
    ];
    for (mark, direction, label, rgb) in directions {
        let marker = project(direction);
        let label = format!("{} {label}", edge_arrow(marker)).trim_start().to_string();
        // Am Rand gedämpft.
        let dim = if marker.on_screen { 1.0 } else { 0.6 };
        let placed = show(&mut marks, mark, label, rgb.map(|c: f32| c * dim), |extent| {
            let [x, y] = ndc_to_pixel(marker.ndc, size);
            // Im Bild liegt das Symbol (3 Zeichen) auf der Richtung.
            let anchor = if marker.on_screen {
                1.5 * CHAR_WIDTH * f64::from(MARK_SIZE)
            } else {
                0.5 * extent[0]
            };
            Some(place_mark([x - anchor, y - 0.5 * extent[1]], extent, size, &blocked))
        });
        blocked.extend(placed);
    }

    let angle = pixel_angle(FOV_Y, size[1]);
    let mut visible: Vec<_> = Body::ALL
        .into_iter()
        .filter_map(|body| {
            let to = body.position(ship.t) - eye;
            let marker = project(to_scene(to));
            (marker.on_screen && !hidden(body, eye, ship.t)).then(|| {
                let seen = (body.radius() / to.length()).min(1.0).asin() / angle;
                (body, ndc_to_pixel(marker.ndc, size), seen.max(min_pixels(body)))
            })
        })
        .collect();
    blocked.extend(
        visible
            .iter()
            .filter(|v| v.2 <= LARGE_DISC)
            .map(|&(_, [x, y], r)| Rect { min: [x - r, y - r], size: [2.0 * r, 2.0 * r] }),
    );
    // Der Mond weicht der Erde.
    visible.sort_by_key(|v| v.0 == Body::Moon);
    // Das Ziel trägt schon seine eigene Marke.
    for (body, center, radius) in visible.into_iter().filter(|v| v.0 != destination) {
        let label = hud::body_name(body).to_string();
        let placed = show(&mut marks, Mark::Name(body), label, [0.75, 0.75, 0.8], |extent| {
            place_name(center, radius, extent, size, &blocked)
        });
        blocked.extend(placed);
    }
}

pub fn hud(
    mut game: ResMut<Game>,
    screen: Res<ScreenState>,
    mut text: Single<&mut Text, With<Hud>>,
) {
    text.0 = hud::panel(game.voyage(), screen.0);
}
