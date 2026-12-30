//! Camera switching and the marks of the ship view: direction marks (prograde, retrograde, target),
//! the stations, the chosen port while docking, and body names. [`setup`] spawns them at `Startup`;
//! [`cameras`] and [`markers`] run in the `Update` chain of `main`, markers last so that the HUD has
//! reported its occupied areas.
//!
//! Exactly one camera is active at a time (the map counts its 3D and 2D camera as one view). Bevy's
//! default UI camera would be the one with the highest `order` even when it is inactive, so every
//! [`UiRoot`] is given the active camera explicitly. UI stacking is otherwise decided by entity
//! order, hence the explicit [`BELOW_HUD`].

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
    station::{self, Site},
};
use sim::{Aim, Body};

/// A UI node without a parent; [`cameras`] attaches each to the active camera.
#[derive(Component)]
pub struct UiRoot;

/// The drawn symbol in front of a direction mark.
#[derive(Component)]
pub struct MarkIcon(Mark);

/// One mark of the ship view.
#[derive(Component, Clone, Copy, PartialEq)]
pub enum Mark {
    /// Direction of motion.
    Prograde,
    /// Against the direction of motion.
    Retrograde,
    /// The destination of the flight.
    Target,
    /// Name label of a body.
    Name(Body),
    /// A station.
    Station(Site),
    /// The chosen port while docking.
    Dock,
}

/// Font size of the marks in logical pixels before zoom.
const MARK_SIZE: f32 = 14.0;
/// Character width per point of font size; Fira Mono is monospaced.
const CHAR_WIDTH: f64 = 0.6;
/// Edge length of the symbol before the name of a direction mark, in logical pixels.
const ICON: f32 = 18.0;
/// Blank room for the symbol inside the label.
const ICON_SPACE: &str = "   ";

/// Stacking level for marks and boxes that lie below the soft backdrops of the HUD. Without it the
/// order of entity allocation would decide who covers whom.
pub const BELOW_HUD: GlobalZIndex = GlobalZIndex(-1);

/// Absolutely positioned node; the position is replaced on first use.
fn absolute() -> Node {
    Node {
        position_type: PositionType::Absolute,
        top: Val::Px(10.0),
        left: Val::Px(10.0),
        ..default()
    }
}

/// Spawns all marks, hidden.
pub fn setup(mut commands: Commands, mut materials: ResMut<Assets<Instrument>>) {
    let marks = [Mark::Prograde, Mark::Retrograde, Mark::Target, Mark::Dock];
    let others = Site::ALL.map(Mark::Station).into_iter().chain(Body::ALL.map(Mark::Name));
    for mark in marks.into_iter().chain(others) {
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
    // Symbols of the direction marks; a text node must not have children, so they are separate
    // nodes.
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

/// When the view changes: activates the matching cameras and attaches all UI roots to the active
/// one. Acts only on a change.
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

/// Components of the mark labels.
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

/// Shows a mark at the position `place` finds for its size (width, height in logical pixels) and
/// returns the covered area. `place` returns `None` to leave it hidden.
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

/// Places all marks of the ship view, every frame. Hidden in the map, without board power and after
/// a crash. Order of priority, each mark avoiding the areas already taken (HUD areas from
/// `Occupied` first): target, prograde, retrograde, the chosen port, the stations, body names.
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
    // The same directions as in the course lens of the HUD.
    let directions = voyage.marks();
    let (ship, pose) = (frame.ship, frame.pose);
    let eye = from_scene(pose.0) + ship.pos;
    let project = |direction| project_marker(direction, pose, FOV_Y, size[0] / size[1].max(1.0));

    // Keep the HUD clear.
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
        // The target mark points from the camera at the body.
        let direction =
            if mark == Mark::Target { target_direction } else { to_scene(found.direction) };
        let marker = project(direction);
        let label =
            format!("{ICON_SPACE}{}", format!("{} {label}", edge_arrow(marker)).trim_start());
        // Dimmed when pinned to the screen edge.
        let dim = if marker.on_screen { 1.0 } else { 0.75 };
        let rgb = instruments::color(aim).to_srgba();
        let rgb = [rgb.red * dim, rgb.green * dim, rgb.blue * dim];
        let placed = show(&mut marks, mark, label, rgb, zoom, |extent| {
            let [x, y] = ndc_to_pixel(marker.ndc, size);
            // On screen, the symbol sits on the direction itself.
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

    // The chosen port, before the station so that its name stays at the port.
    if let Some((port, at)) = voyage.docking().map(|d| d.0).zip(voyage.dock_position()) {
        let marker = project(to_scene(at - eye));
        let label = format!("Dock {}", port + 1);
        let rgb = instruments::TEAL.to_srgba();
        let rgb = [rgb.red, rgb.green, rgb.blue];
        let placed = if marker.on_screen {
            let center = ndc_to_pixel(marker.ndc, size);
            let ring = Rect { min: [center[0] - 4.0, center[1] - 4.0], size: [8.0, 8.0] };
            let label = format!("+ {label}");
            let placed = show(&mut marks, Mark::Dock, label, rgb, zoom, |extent| {
                // The plus sits on the port itself.
                let half = 0.5 * CHAR_WIDTH * f64::from(MARK_SIZE * zoom);
                let wanted = [center[0] - half, center[1] - 0.5 * extent[1]];
                Some(place_mark(wanted, extent, size, &blocked))
            });
            blocked.push(ring);
            placed
        } else {
            let label = format!("{} {label}", edge_arrow(marker));
            show(&mut marks, Mark::Dock, label, rgb, zoom, |extent| {
                let [x, y] = ndc_to_pixel(marker.ndc, size);
                let wanted = [x - 0.5 * extent[0], y - 0.5 * extent[1]];
                Some(place_mark(wanted, extent, size, &blocked))
            })
        };
        blocked.extend(placed);
    }

    let angle = pixel_angle(FOV_Y, size[1]);
    let scan = outage.is_none_or(|mut o| o.state().session.is_done(System::Scanner));
    for site in Site::ALL {
        let there = voyage.station(site).state(ship.t).pos;
        let distance = (there - ship.pos).length();
        if distance > station::MARK_RANGE {
            continue;
        }
        let to = there - eye;
        let marker = project(to_scene(to));
        let behind = Body::ALL.into_iter().any(|b| {
            station::behind(
                eye - ship.pos,
                there - ship.pos,
                b.position(ship.t) - ship.pos,
                b.radius(),
            )
        });
        let label = station::mark_label(site, distance, scan);
        let [r, g, b, _] = HARBOR;
        let mark = Mark::Station(site);
        let placed = if marker.on_screen && !behind {
            let center = ndc_to_pixel(marker.ndc, size);
            let seen = (site.radius() / to.length()).min(1.0).asin() / angle;
            let radius = seen.max(4.0);
            show(&mut marks, mark, label, [r, g, b], zoom, |extent| {
                // Large on screen: above the outline, otherwise the mark would hide it.
                if seen > 24.0 {
                    let above = [center[0] - 0.5 * extent[0], center[1] - seen - extent[1]];
                    return Some(place_mark(above, extent, size, &blocked));
                }
                // If it lies under the HUD, the mark gives way like the direction marks.
                place_name(center, radius, extent, size, &blocked).or_else(|| {
                    let wanted = [center[0] - 0.5 * extent[0], center[1] - 0.5 * extent[1]];
                    Some(place_mark(wanted, extent, size, &blocked))
                })
            })
        } else if !marker.on_screen && distance <= station::ARROW_RANGE {
            let label = format!("{} {label}", edge_arrow(marker));
            show(&mut marks, mark, label, [r, g, b], zoom, |extent| {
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
    // The Moon gives way to the Earth.
    visible.sort_by_key(|v| v.0 == Body::Moon);
    // The destination already has its own mark.
    for (body, center, radius) in visible.into_iter().filter(|v| v.0 != destination) {
        let label = hud::body_name(body).to_string();
        let name = Mark::Name(body);
        let placed = show(&mut marks, name, label, [0.75, 0.75, 0.8], zoom, |extent| {
            place_name(center, radius, extent, size, &blocked)
        });
        blocked.extend(placed);
    }
}
