//! A field in the ship view: its rocks and pieces, the cone of the tractor beam, small marks on
//! the pieces and the panel with rocks, beam and hold. All values come from
//! `mission::mining`; tracers, sparks and dust are drawn with those of a swarm (`rocks`).
//!
//! [`panel`] runs after the panel of the defence, whose place it takes, [`draw`] after its marks.

use crate::{
    Game, ScreenState,
    defence_hud::RockMarks,
    instruments::{AMBER, DIM, GROUND, ICE, Occupied, Power, TEAL},
    menu::Options,
    ship_view::{FOV_Y, Frame, ShipCamera, mesh, quat, vec3},
    ui::{self, BELOW_HUD, UiRoot},
};
use bevy::{
    camera::visibility::NoFrustumCulling,
    light::{NotShadowCaster, NotShadowReceiver},
    prelude::*,
    text::FontSize,
};

use mission::{
    defence::{
        effects::{drawn_radius, shape_of, tumble},
        shapes::{SHAPES, rock_mesh},
    },
    mining::panel::{Ink, lines, piece_label, rock_label},
    scene::{project_marker, to_scene},
    screen::{Rect, ViewKind, ndc_to_pixel, pixel_angle, place_name},
};
use sim::{
    debris::{Event, Size, TICK},
    mining::{self, MAX_BOULDERS, MAX_PIECES},
};

/// Most lines of the panel.
const LINES: usize = 12;
/// Marks on pieces, and one for the rock.
const LABELS: usize = 9;
/// Rocks and pieces further away than this are not drawn, m.
const SEEN: f64 = 12_000.0;

/// The entity that shows the rock or piece with this place in the list.
#[derive(Component, Clone, Copy)]
pub enum Slot {
    Rock(usize),
    Piece(usize),
}

/// The cone of the beam.
#[derive(Component)]
pub struct Beam;

#[derive(Component)]
pub struct Panel;

#[derive(Component)]
pub struct Row(usize);

#[derive(Component)]
pub struct Label(usize);

/// The meshes of the rocks by shape.
#[derive(Resource)]
pub struct Shapes(Vec<Handle<Mesh>>);

/// Registers the setup; the systems are part of the frame chain of `main`.
pub struct MiningPlugin;

impl Plugin for MiningPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, setup);
    }
}

/// An event of a field as one of a swarm, which the effects know how to draw.
pub fn effect(event: mining::Event) -> Event {
    let vel = sim::Vec3::ZERO;
    match event {
        mining::Event::Spark { pos } => Event::Spark { pos, vel },
        mining::Event::Break { pos, radius, .. } => {
            let size = match radius {
                r if r > 14.0 => Size::Large,
                r if r > 8.0 => Size::Medium,
                _ => Size::Small,
            };
            Event::Break { pos, vel, size }
        }
    }
}

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let shapes: Vec<Handle<Mesh>> = (0..SHAPES).map(|s| meshes.add(mesh(rock_mesh(s)))).collect();
    let stone = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        perceptual_roughness: 0.94,
        reflectance: 0.12,
        ..default()
    });
    let hidden = (Visibility::Hidden, Transform::default(), NotShadowCaster);
    let rocks = (0..MAX_BOULDERS).map(Slot::Rock);
    for slot in rocks.chain((0..MAX_PIECES).map(Slot::Piece)) {
        let body = (Mesh3d(shapes[0].clone()), MeshMaterial3d(stone.clone()));
        commands.spawn((body, hidden.clone(), slot));
    }
    // A cone from the hatch (its apex) to the piece (its base), of unit height and radius.
    let cone = meshes.add(Cone::new(1.0, 1.0).mesh().resolution(24));
    let light = materials.add(StandardMaterial {
        base_color: Color::linear_rgba(0.05, 0.45, 0.6, 0.16),
        unlit: true,
        alpha_mode: AlphaMode::Add,
        cull_mode: None,
        ..default()
    });
    commands.spawn((
        Mesh3d(cone),
        MeshMaterial3d(light),
        hidden.clone(),
        Beam,
        NotShadowReceiver,
        NoFrustumCulling,
    ));
    commands.insert_resource(Shapes(shapes));

    let node = Node {
        position_type: PositionType::Absolute,
        flex_direction: FlexDirection::Column,
        padding: UiRect::all(Val::Px(8.0)),
        overflow: Overflow::clip(),
        ..default()
    };
    commands
        .spawn((node, BackgroundColor(GROUND), Visibility::Hidden, Panel, UiRoot, BELOW_HUD))
        .with_children(|panel| {
            for i in 0..LINES {
                panel.spawn((
                    Text::default(),
                    TextFont::default(),
                    TextColor(ICE),
                    Node::default(),
                    Row(i),
                ));
            }
        });
    for i in 0..LABELS {
        let node = Node { position_type: PositionType::Absolute, ..default() };
        commands.spawn((
            Text::default(),
            TextFont::default(),
            TextColor(TEAL),
            node,
            Visibility::Hidden,
            Label(i),
            UiRoot,
            BELOW_HUD,
        ));
    }
}

/// Every frame: fills and places the panel, in the place of the one of the defence.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn panel(
    camera: Single<&Camera, With<ShipCamera>>,
    (power, options): (Res<Power>, Res<Options>),
    mut map: ResMut<crate::map::MapFrame>,
    mut game: ResMut<Game>,
    mut occupied: ResMut<Occupied>,
    perf: Single<(&ComputedNode, &Visibility), (With<crate::perf::PerfPanel>, Without<Panel>)>,
    mut panel: Single<(&mut Node, &mut Visibility), With<Panel>>,
    mut rows: Query<
        (&Row, &mut Node, &mut Text, &mut TextFont, &mut TextColor),
        (Without<Panel>, Without<crate::perf::PerfPanel>),
    >,
) {
    let (node, visibility) = &mut *panel;
    let voyage = game.voyage();
    let quiet = !power.on || voyage.defence().running();
    let text = if quiet { Vec::new() } else { lines(voyage) };
    let Some(window) = camera.logical_viewport_size().filter(|_| !text.is_empty()) else {
        visibility.set_if_neq(Visibility::Hidden);
        return;
    };
    visibility.set_if_neq(Visibility::Inherited);
    let l = options.layout([f64::from(window.x), f64::from(window.y)]);
    let (perf, shown_perf) = *perf;
    let below = if *shown_perf == Visibility::Hidden {
        0.0
    } else {
        10.0 + f64::from(perf.size.y * perf.inverse_scale_factor)
    };
    let mut places = l.defence(below, false);
    let font = l.font(10.5);
    let height = 16.0 + 1.35 * font * text.len() as f64;
    // Wide enough for the longest line, in Fira Mono 0.6 of the size per letter.
    let longest = text.iter().map(|t| t.0.chars().count()).max().unwrap_or(0);
    let width = places.panel.size[0].max(18.0 + 0.61 * font * longest as f64);
    // On the right side the panel grows to the left.
    let right = places.panel.min[0] + places.panel.size[0];
    if places.panel.min[0] > 0.5 * f64::from(window.x) {
        places.panel.min[0] = right - width;
    }
    places.panel.size = [width, height];
    occupied.0.push(places.panel);
    let px = |v: f64| Val::Px(v as f32);
    let mut new = node.clone();
    (new.left, new.top) = (px(places.panel.min[0]), px(places.panel.min[1]));
    (new.width, new.height) = (px(width), px(height));
    new.border_radius = BorderRadius::all(px(6.0 * l.scale));
    node.set_if_neq(new);
    map.defence = Some(places);
    for (&Row(i), mut node, mut words, mut size, mut color) in &mut rows {
        let Some((wanted, ink)) = text.get(i) else {
            node.display = bevy::ui::Display::None;
            continue;
        };
        node.display = bevy::ui::Display::Flex;
        node.height = px(1.35 * font);
        if words.0 != *wanted {
            words.0.clone_from(wanted);
        }
        let points = FontSize::Px(font as f32);
        if size.font_size != points {
            size.font_size = points;
        }
        let tint = match ink {
            Ink::Title | Ink::Text => ICE,
            Ink::Quiet => DIM,
            Ink::Warn => AMBER,
            Ink::Good => TEAL,
        };
        color.set_if_neq(TextColor(tint));
    }
}

/// Every frame: rocks, pieces, beam and marks.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn draw(
    (window, camera): (Single<&Window>, Single<&Camera, With<ShipCamera>>),
    marks: Query<
        (&Node, &ComputedNode, &Visibility),
        (With<ui::Mark>, Without<Label>, Without<Slot>, Without<Beam>),
    >,
    (frame, screen, power, options): (Res<Frame>, Res<ScreenState>, Res<Power>, Res<Options>),
    parts: Res<Shapes>,
    mut game: ResMut<Game>,
    occupied: Res<Occupied>,
    mut clickable: ResMut<RockMarks>,
    mut bodies: Query<(&Slot, &mut Transform, &mut Visibility, &mut Mesh3d), Without<Beam>>,
    mut beam: Single<(&mut Transform, &mut Visibility), With<Beam>>,
    mut labels: Query<
        (&Label, &mut Node, &mut Text, &mut TextFont, &mut TextColor, &mut Visibility),
        (Without<Beam>, Without<Slot>),
    >,
    mut busy: Local<bool>,
) {
    let voyage = game.voyage();
    let view = voyage.field_view();
    // Nothing to do, and already tidied up.
    if view.is_none() && !*busy {
        return;
    }
    *busy = view.is_some();
    let ahead = voyage.clock().snapshot().remainder * TICK;
    let time = voyage.clock().elapsed() + ahead;
    let selected = voyage.defence().selected();
    let pick = voyage.field_pick();
    let armed = voyage.armed();
    let pose = frame.pose;
    let pixel = pixel_angle(FOV_Y, f64::from(window.height()));
    for (&slot, mut transform, mut visibility, mut shape) in &mut bodies {
        let shown = view.as_ref().and_then(|v| match slot {
            Slot::Rock(i) => v.rocks.get(i).map(|r| {
                let at = to_scene(r.pos + r.vel * ahead);
                (at, r.id, r.radius, r.spin)
            }),
            Slot::Piece(i) => v
                .pieces
                .get(i)
                .map(|p| (to_scene(p.pos), p.id, p.radius, sim::Vec3::new(0.3, 0.2, 0.4))),
        });
        let Some((at, id, radius, spin)) = shown.filter(|s| s.0.length() < SEEN) else {
            visibility.set_if_neq(Visibility::Hidden);
            continue;
        };
        visibility.set_if_neq(Visibility::Inherited);
        let radius = drawn_radius(radius, (at - pose.0).length(), pixel);
        *transform = Transform {
            translation: vec3(at),
            rotation: quat(tumble(u64::from(id), spin, time)),
            scale: Vec3::splat(radius as f32),
        };
        let kind = shape_of(id);
        if shape.0 != parts.0[kind] {
            shape.0 = parts.0[kind].clone();
        }
    }

    let (transform, visibility) = &mut *beam;
    let cone = view.as_ref().and_then(|v| {
        let (pos, pull) = v.beam?;
        let piece = v.pieces.iter().find(|p| p.locked)?;
        Some((to_scene(v.hatch), to_scene(pos), piece.radius, pull))
    });
    match cone {
        Some((hatch, piece, radius, pull)) if (hatch - piece).length() > 0.5 => {
            visibility.set_if_neq(Visibility::Inherited);
            let axis = vec3(hatch - piece);
            let wide = (1.6 * radius + 0.4) as f32 * (0.7 + 0.3 * pull.abs() as f32);
            **transform = Transform {
                translation: vec3((hatch + piece) * 0.5),
                rotation: Quat::from_rotation_arc(Vec3::Y, axis.normalize()),
                scale: Vec3::new(wide, axis.length(), wide),
            };
        }
        _ => {
            visibility.set_if_neq(Visibility::Hidden);
        }
    }

    // Marks: the chosen rock first, then the pieces, nearest first.
    let size = camera.logical_viewport_size().map(|w| [f64::from(w.x), f64::from(w.y)]);
    let mut wanted: Vec<(String, [f64; 2], Color)> = Vec::new();
    let zoom = size.map_or(1.0, |s| f64::from(options.zoom([s[0] as f32, s[1] as f32])));
    let points = 10.0 * zoom;
    if let (Some(view), Some(size), true, true) =
        (&view, size, screen.0.view == ViewKind::Ship, power.on)
    {
        let place = |at: sim::Vec3| {
            let marker = project_marker(at - pose.0, pose, FOV_Y, size[0] / size[1].max(1.0));
            let center = ndc_to_pixel(marker.ndc, size);
            let covered =
                occupied.0.iter().any(|r| r.overlaps(&Rect { min: center, size: [0.0; 2] }));
            (marker.on_screen && !covered).then_some(center)
        };
        let mut blocked = occupied.0.clone();
        // The marks of the HUD, the target's among them, keep their place.
        for (node, computed, visibility) in &marks {
            let (Val::Px(x), Val::Px(y)) = (node.left, node.top) else { continue };
            if *visibility != Visibility::Hidden {
                let extent = computed.size * computed.inverse_scale_factor;
                let min = [f64::from(x), f64::from(y)];
                blocked.push(Rect { min, size: [f64::from(extent.x), f64::from(extent.y)] });
            }
        }
        let mut add = |text: String, center: [f64; 2], half: f64, color: Color| {
            let room = [0.6 * points * text.chars().count() as f64, 1.2 * points];
            if wanted.len() < LABELS
                && let Some(at) = place_name(center, half, room, size, &blocked)
            {
                blocked.push(Rect { min: at, size: room });
                wanted.push((text, at, color));
            }
        };
        {
            // Rocks can be chosen as a target also without guns; a trial has none.
            for rock in &view.rocks {
                let at = to_scene(rock.pos);
                let Some(center) = place(at) else { continue };
                let seen = (rock.radius / (at - pose.0).length()).min(1.0).asin() / pixel;
                let half = seen.clamp(6.0 * zoom, 0.3 * size[1]);
                clickable.0.push((rock.id, center, half));
                if pick == Some(rock.id) || armed && selected == Some(rock.id) {
                    add(format!("[ {} ]", rock_label(rock)), center, half, ICE);
                }
            }
        }
        let mut pieces: Vec<_> = view.pieces.iter().collect();
        pieces.sort_by(|a, b| {
            let chosen = |p: u32| pick == Some(p);
            let first = chosen(b.id).cmp(&chosen(a.id)).then(b.locked.cmp(&a.locked));
            first.then(a.distance.total_cmp(&b.distance))
        });
        for piece in pieces {
            let Some(center) = place(to_scene(piece.pos)) else { continue };
            let color = if piece.locked { ICE } else { TEAL };
            if view.site.is_some() {
                clickable.0.push((piece.id, center, 5.0 * zoom));
            }
            let text = if pick == Some(piece.id) {
                format!("[ + {} ]", piece_label(piece))
            } else {
                format!("+ {}", piece_label(piece))
            };
            let color = if pick == Some(piece.id) { ICE } else { color };
            add(text, center, 5.0 * zoom, color);
        }
    }
    for (&Label(i), mut node, mut words, mut font, mut color, mut visibility) in &mut labels {
        let Some((text, at, tint)) = wanted.get(i) else {
            visibility.set_if_neq(Visibility::Hidden);
            continue;
        };
        visibility.set_if_neq(Visibility::Inherited);
        if words.0 != *text {
            words.0.clone_from(text);
        }
        let points = FontSize::Px(points as f32);
        if font.font_size != points {
            font.font_size = points;
        }
        color.set_if_neq(TextColor(*tint));
        (node.left, node.top) = (Val::Px(at[0] as f32), Val::Px(at[1] as f32));
    }
}
