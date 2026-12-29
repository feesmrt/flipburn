//! Kamerawechsel und die Marken der Schiffsansicht.
//!
//! Immer ist genau eine Kamera aktiv. Bevys Standardkamera für UI wäre die mit
//! der höchsten `order`, auch wenn sie ruht; deshalb bekommt jeder UI-Knoten
//! die aktive Kamera ausdrücklich.

use crate::{
    Game, ScreenState,
    instruments::{self, Instrument, Occupied, Power},
    map::{MapCamera, MapScene},
    menu::Options,
    outage::Outage,
    ship_view::{FOV_Y, Frame, ShipCamera},
};
use bevy::{prelude::*, text::FontSize};
use bord::System;
use lang::t;
use mission::{
    hud,
    map::chart::HARBOR,
    scene::{self, from_scene, project_marker, to_scene},
    screen::{
        LARGE_DISC, Rect, ViewKind, edge_arrow, hidden, min_pixels, ndc_to_pixel, pixel_angle,
        place_mark, place_name,
    },
    station,
};
use sim::{Aim, Body};

/// UI-Knoten ohne Eltern.
#[derive(Component)]
pub struct UiRoot;

#[derive(Component)]
pub struct MarkIcon(Mark);

#[derive(Component, Clone, Copy, PartialEq)]
pub enum Mark {
    Prograde,
    Retrograde,
    Target,
    Name(Body),
    Harbor,
}

const MARK_SIZE: f32 = 14.0;
/// Zeichenbreite je Punkt Schriftgröße; Fira Mono hat feste Breite.
const CHAR_WIDTH: f64 = 0.6;
/// Kante des Zeichens vor dem Namen einer Richtungsmarke.
const ICON: f32 = 18.0;
/// Platz dafür im Text.
const ICON_SPACE: &str = "   ";

/// Für Marken und Kästen, die unter den weichen Hinterlegungen des HUD liegen.
/// Ohne Angabe entschiede der Zufall der Entity-Vergabe, wer über wem liegt.
pub const BELOW_HUD: GlobalZIndex = GlobalZIndex(-1);

fn absolute() -> Node {
    Node {
        position_type: PositionType::Absolute,
        top: Val::Px(10.0),
        left: Val::Px(10.0),
        ..default()
    }
}

pub fn setup(mut commands: Commands, mut materials: ResMut<Assets<Instrument>>) {
    let marks = [Mark::Prograde, Mark::Retrograde, Mark::Target, Mark::Harbor];
    for mark in marks.into_iter().chain(Body::ALL.map(Mark::Name)) {
        commands.spawn((
            Text::new(""),
            TextFont { font_size: FontSize::Px(MARK_SIZE), ..default() },
            TextColor(Color::WHITE),
            absolute(),
            Visibility::Hidden,
            TextShadow { offset: Vec2::splat(1.0), color: Color::BLACK },
            mark,
            UiRoot,
            BELOW_HUD,
        ));
    }
    // Zeichen der Richtungsmarken; ein Textknoten darf keine Kinder haben.
    for (mark, aim) in [
        (Mark::Prograde, Aim::Prograde),
        (Mark::Retrograde, Aim::Retrograde),
        (Mark::Target, Aim::Target),
    ] {
        let node = Node {
            position_type: PositionType::Absolute,
            width: Val::Px(ICON),
            height: Val::Px(ICON),
            ..default()
        };
        let icon = instruments::symbol(&mut materials, aim, 1.0);
        commands.spawn((icon, node, Visibility::Hidden, MarkIcon(mark), BELOW_HUD, UiRoot));
    }
}

/// Schaltet die Kameras um und hängt die UI an die aktive.
#[allow(clippy::type_complexity)]
pub fn cameras(
    mut commands: Commands,
    screen: Res<ScreenState>,
    ship: Single<(Entity, &mut Camera), (With<ShipCamera>, Without<MapCamera>, Without<MapScene>)>,
    map: Single<(Entity, &mut Camera), (With<MapCamera>, Without<ShipCamera>, Without<MapScene>)>,
    mut scene: Single<&mut Camera, (With<MapScene>, Without<ShipCamera>, Without<MapCamera>)>,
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
    scene.is_active = view == ViewKind::Map;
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
        &'static mut TextFont,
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
    zoom: f32,
    place: impl FnOnce([f64; 2]) -> Option<[f64; 2]>,
) -> Option<Rect> {
    let (_, mut node, mut text, mut font, mut color, mut visibility) =
        marks.iter_mut().find(|m| *m.0 == wanted)?;
    let points = MARK_SIZE * zoom;
    if font.font_size != FontSize::Px(points) {
        font.font_size = FontSize::Px(points);
    }
    let width = CHAR_WIDTH * f64::from(points) * label.chars().count() as f64;
    let size = [width, f64::from(points) * 1.2];
    let min = place(size)?;
    text.0 = label;
    color.0 = Color::srgb(rgb[0], rgb[1], rgb[2]);
    node.left = Val::Px(min[0] as f32);
    node.top = Val::Px(min[1] as f32);
    *visibility = Visibility::Inherited;
    Some(Rect { min, size })
}

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn markers(
    camera: Single<&Camera, With<ShipCamera>>,
    screen: Res<ScreenState>,
    frame: Res<Frame>,
    mut game: ResMut<Game>,
    (occupied, power, options): (Res<Occupied>, Res<Power>, Res<Options>),
    mut marks: Marks,
    outage: Option<ResMut<Outage>>,
    mut icons: Query<(&MarkIcon, &mut Node, &mut Visibility), Without<Mark>>,
) {
    for (.., mut visibility) in &mut marks {
        *visibility = Visibility::Hidden;
    }
    for (.., mut visibility) in &mut icons {
        *visibility = Visibility::Hidden;
    }
    if screen.0.view != ViewKind::Ship || !power.on {
        return;
    }
    let Some(window) = camera.logical_viewport_size() else { return };
    let size = [f64::from(window.x), f64::from(window.y)];
    let zoom = options.zoom([window.x, window.y]);
    let icon_size = ICON * zoom;
    let voyage = game.voyage();
    if voyage.crash().is_some() {
        return;
    }
    let destination = voyage.flight().config.destination;
    // Dieselben Richtungen wie in der Kurslinse.
    let directions = voyage.marks();
    let (ship, pose) = (frame.ship, frame.pose);
    let eye = from_scene(pose.0) + ship.pos;
    let project = |direction| project_marker(direction, pose, FOV_Y, size[0] / size[1].max(1.0));

    // Das HUD bleibt frei.
    let mut blocked = occupied.0.clone();

    let target = hud::body_name(destination).to_string();
    let target_direction = scene::target_direction(ship, destination, pose.0);
    let along = |aim| directions.iter().find(|m| m.aim == aim && m.visible);
    for (mark, aim, label) in [
        (Mark::Target, Aim::Target, target),
        (Mark::Prograde, Aim::Prograde, t!("prograd", "prograde").into()),
        (Mark::Retrograde, Aim::Retrograde, t!("retrograd", "retrograde").into()),
    ] {
        let Some(found) = along(aim) else { continue };
        // Die Zielmarke zeigt von der Kamera aus auf den Körper.
        let direction =
            if mark == Mark::Target { target_direction } else { to_scene(found.direction) };
        let marker = project(direction);
        let label =
            format!("{ICON_SPACE}{}", format!("{} {label}", edge_arrow(marker)).trim_start());
        // Am Rand gedämpft.
        let dim = if marker.on_screen { 1.0 } else { 0.75 };
        let rgb = instruments::color(aim).to_srgba();
        let rgb = [rgb.red * dim, rgb.green * dim, rgb.blue * dim];
        let placed = show(&mut marks, mark, label, rgb, zoom, |extent| {
            let [x, y] = ndc_to_pixel(marker.ndc, size);
            // Im Bild liegt das Zeichen auf der Richtung.
            let anchor =
                if marker.on_screen { 0.5 * f64::from(icon_size) } else { 0.5 * extent[0] };
            Some(place_mark([x - anchor, y - 0.5 * extent[1]], extent, size, &blocked))
        });
        for (icon, mut node, mut visibility) in &mut icons {
            if let Some(r) = placed.filter(|_| icon.0 == mark) {
                node.left = Val::Px(r.min[0] as f32);
                node.top = Val::Px(r.min[1] as f32 + 0.6 * MARK_SIZE * zoom - 0.5 * icon_size);
                (node.width, node.height) = (Val::Px(icon_size), Val::Px(icon_size));
                *visibility = Visibility::Inherited;
            }
        }
        blocked.extend(placed);
    }

    let angle = pixel_angle(FOV_Y, size[1]);
    let harbor = voyage.station().state(ship.t).pos;
    let distance = (harbor - ship.pos).length();
    if distance <= station::MARK_RANGE {
        let to = harbor - eye;
        let marker = project(to_scene(to));
        let scan = outage.is_none_or(|mut o| o.state().session.is_done(System::Scanner));
        let behind = Body::ALL.into_iter().any(|b| {
            station::behind(
                eye - ship.pos,
                harbor - ship.pos,
                b.position(ship.t) - ship.pos,
                b.radius(),
            )
        });
        let label = station::mark_label(distance, scan);
        let [r, g, b, _] = HARBOR;
        let placed = if marker.on_screen && !behind {
            let center = ndc_to_pixel(marker.ndc, size);
            let seen = (station::RADIUS / to.length()).min(1.0).asin() / angle;
            let radius = seen.max(4.0);
            show(&mut marks, Mark::Harbor, label, [r, g, b], zoom, |extent| {
                // Groß im Bild: über den Umriss, sonst verdeckte sie ihn.
                if seen > 24.0 {
                    let above = [center[0] - 0.5 * extent[0], center[1] - seen - extent[1]];
                    return Some(place_mark(above, extent, size, &blocked));
                }
                // Liegt sie unter dem HUD, weicht die Marke aus wie die der
                // Richtungen.
                place_name(center, radius, extent, size, &blocked).or_else(|| {
                    let wanted = [center[0] - 0.5 * extent[0], center[1] - 0.5 * extent[1]];
                    Some(place_mark(wanted, extent, size, &blocked))
                })
            })
        } else if !marker.on_screen && distance <= station::ARROW_RANGE {
            let label = format!("{} {label}", edge_arrow(marker));
            show(&mut marks, Mark::Harbor, label, [r, g, b], zoom, |extent| {
                let [x, y] = ndc_to_pixel(marker.ndc, size);
                let wanted = [x - 0.5 * extent[0], y - 0.5 * extent[1]];
                Some(place_mark(wanted, extent, size, &blocked))
            })
        } else {
            None
        };
        blocked.extend(placed);
    }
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
        let name = Mark::Name(body);
        let placed = show(&mut marks, name, label, [0.75, 0.75, 0.8], zoom, |extent| {
            place_name(center, radius, extent, size, &blocked)
        });
        blocked.extend(placed);
    }
}
