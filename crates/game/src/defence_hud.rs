//! The asteroid defence as the player sees and uses it: the panel below the destination (alarm,
//! hull, rounds, the buttons for fire and the automatic defence), brackets on the rocks with
//! arrows to threats out of view, the flash of a hit and the keys and clicks. Texts and marks come
//! from `mission::defence::display`, the places from `mission::layout`.
//!
//! In the frame chain of `main`: [`controls`] before the clock (only while the menu is closed),
//! [`panel`] after the HUD, which it adds its area to, [`marks`] after the other marks, which it
//! keeps clear of. Nothing of it shows without board power, after a crash or in the learning mode
//! outside a practice. On the map the panel and the keys work the same; instead of the brackets
//! there is the close-range display (`mission::defence::radar`, drawn by `map`).

use crate::{
    Game, ScreenState,
    instruments::{AMBER, DIM, GROUND, ICE, Occupied, Power, RED, TEAL},
    map::MapFrame,
    menu::Options,
    perf::PerfPanel,
    rocks::Fx,
    ship_view::{FOV_Y, Frame, ShipCamera, vec3},
    ui::{self, BELOW_HUD, UiRoot},
};
use bevy::{prelude::*, text::FontSize, ui::FocusPolicy};
use lang::t;
use mission::{
    defence::{Display as Shown, Mark},
    scene::{project_marker, to_scene},
    screen::{
        Click, Rect, ViewKind, edge_arrow, ndc_to_pixel, pixel_angle, place_mark, place_name,
    },
};
use sim::debris::TICK;

/// Rocks on their way that get their numbers written beside them.
const LABELLED: usize = 5;
/// Arrows to threats out of view at the same time.
const ARROWS: usize = 2;
/// Text nodes for labels and arrows: the labelled ones, the chosen one and the arrows.
const LABELS: usize = LABELLED + 1 + ARROWS;
/// Font size of a label in logical pixels before zoom.
const LABEL_SIZE: f32 = 12.0;
/// Character width per point of font size; Fira Mono is monospaced.
const CHAR: f64 = 0.6;

/// The gizmo group of the brackets.
#[derive(Default, Reflect, GizmoConfigGroup)]
pub struct Brackets;

/// The brackets of this frame: rock, centre in logical pixels and half the edge. A click there
/// chooses the rock.
#[derive(Resource, Default)]
pub struct RockMarks(pub(crate) Vec<(u32, [f64; 2], f64)>);

/// The whole panel. It takes the mouse, so that a click on it does not drag the camera.
#[derive(Component)]
pub struct Panel;

/// One part of the panel.
#[derive(Component, Clone, Copy, PartialEq)]
pub enum Part {
    Alarm,
    Gauge(usize),
    Bar(usize),
    Fill(usize),
    Button(usize),
    Caption(usize),
}

/// The button that fires while it is held.
#[derive(Component)]
pub struct FireButton;
/// The button that switches the automatic defence.
#[derive(Component)]
pub struct AutoButton;
/// A label of a rock or an arrow.
#[derive(Component)]
pub struct Label(usize);
/// The flash over the picture after a hit.
#[derive(Component)]
pub struct Flash;

/// Registers gizmo group, resource and setup.
pub struct DefenceHudPlugin;

impl Plugin for DefenceHudPlugin {
    fn build(&self, app: &mut App) {
        let line = GizmoLineConfig { width: 2.0, ..default() };
        // In front of the hull.
        let config = GizmoConfig { line, depth_bias: -1.0, ..default() };
        app.insert_gizmo_config(Brackets, config)
            .init_resource::<RockMarks>()
            .add_systems(Startup, setup);
    }
}

fn absolute() -> Node {
    Node { position_type: PositionType::Absolute, ..default() }
}

fn text(color: Color) -> impl Bundle {
    (
        Text::new(""),
        TextFont::default(),
        TextColor(color),
        TextLayout::no_wrap(),
        TextShadow { offset: Vec2::splat(1.0), color: Color::srgba(0.0, 0.0, 0.0, 0.9) },
    )
}

/// Builds panel, labels and flash, all hidden.
fn setup(mut commands: Commands) {
    let node = Node { border: UiRect::all(Val::Px(1.0)), ..absolute() };
    let panel = commands
        .spawn((node, BackgroundColor(GROUND), BorderColor::all(ICE.with_alpha(0.16))))
        .insert((Interaction::default(), FocusPolicy::Block, Visibility::Hidden))
        .insert((Panel, UiRoot))
        .id();
    commands.spawn((text(AMBER), absolute(), Part::Alarm, ChildOf(panel)));
    for i in 0..2 {
        commands.spawn((text(ICE), absolute(), Part::Gauge(i), ChildOf(panel)));
        let bar = commands
            .spawn((absolute(), BackgroundColor(ICE.with_alpha(0.14)), Part::Bar(i)))
            .insert(ChildOf(panel))
            .id();
        let fill = Node { height: Val::Percent(100.0), ..default() };
        commands.spawn((fill, BackgroundColor(TEAL), Part::Fill(i), ChildOf(bar)));
        let node = Node {
            border: UiRect::all(Val::Px(1.0)),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            ..absolute()
        };
        let mut button = commands.spawn((
            Button,
            node,
            BackgroundColor(Color::NONE),
            BorderColor::all(ICE.with_alpha(0.2)),
            Part::Button(i),
            ChildOf(panel),
        ));
        if i == 0 {
            button.insert(FireButton);
        } else {
            button.insert(AutoButton);
        }
        let button = button.id();
        commands.spawn((text(ICE), Part::Caption(i), ChildOf(button)));
    }
    for i in 0..LABELS {
        commands.spawn((text(RED), absolute(), Visibility::Hidden, Label(i), UiRoot, BELOW_HUD));
    }
    let screen = Node { width: Val::Percent(100.0), height: Val::Percent(100.0), ..absolute() };
    commands.spawn((
        screen,
        BackgroundColor(Color::NONE),
        Visibility::Hidden,
        FocusPolicy::Pass,
        Flash,
        UiRoot,
        GlobalZIndex(-2),
    ));
}

/// Keys, buttons and clicks: held F (or the FIRE button) fires, Shift+P switches the automatic
/// defence, Shift+B calls a practice alarm, a click on a bracket chooses the rock. With programs
/// only once the chapter about the guns is done; there Shift+B is the practice of `outage`.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn controls(
    keys: Res<ButtonInput<KeyCode>>,
    buttons: Res<ButtonInput<MouseButton>>,
    window: Single<&Window>,
    (screen, options, map): (Res<ScreenState>, Res<Options>, Res<MapFrame>),
    mut game: ResMut<Game>,
    fire: Query<&Interaction, With<FireButton>>,
    automatic: Query<&Interaction, (With<AutoButton>, Changed<Interaction>)>,
    knobs: Query<&Interaction>,
    (marks, occupied): (Res<RockMarks>, Res<Occupied>),
    mut click: Local<Option<Click>>,
) {
    let voyage = game.voyage();
    // In the learning mode the guns are the player's only after the chapter about them.
    // In a field a click also chooses a target without the guns.
    if !voyage.armed() && !voyage.in_field() {
        voyage.set_fire(false);
        return;
    }
    let held = keys.pressed(KeyCode::KeyF);
    voyage.set_fire(held || fire.iter().any(|&i| i == Interaction::Pressed));
    let shift = keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
    if shift && keys.just_pressed(KeyCode::KeyP) {
        voyage.toggle_automatic();
    }
    if shift && keys.just_pressed(KeyCode::KeyB) {
        voyage.practice_alarm();
    }
    if automatic.iter().any(|&i| i == Interaction::Pressed) {
        voyage.toggle_automatic();
    }

    let at = window.cursor_position().map(|p| [f64::from(p.x), f64::from(p.y)]);
    if buttons.just_pressed(MouseButton::Left) {
        let on_knob = knobs.iter().any(|&i| i != Interaction::None);
        let covered =
            |p: [f64; 2]| occupied.0.iter().any(|r| r.overlaps(&Rect { min: p, size: [0.0; 2] }));
        *click = at.filter(|&p| !on_knob && !covered(p)).map(Click::at);
    }
    if buttons.pressed(MouseButton::Left) {
        if let (Some(click), Some(at)) = (click.as_mut(), at) {
            click.moved(at);
        }
        return;
    }
    let Some(released) = click.take().zip(at).and_then(|(press, at)| press.released(at)) else {
        return;
    };
    if screen.0.view == ViewKind::Map {
        let zoom = options.layout([window.width(), window.height()].map(f64::from)).scale;
        let rock = map.radar.as_ref().and_then(|(_, radar)| radar.hit(released, zoom));
        if let Some(rock) = rock {
            voyage.select_rock(rock);
        }
        return;
    }
    let away = |p: [f64; 2]| (p[0] - released[0]).hypot(p[1] - released[1]);
    let near = marks
        .0
        .iter()
        .filter(|m| away(m.1) <= (1.3 * m.2).max(16.0))
        .min_by(|a, b| away(a.1).total_cmp(&away(b.1)));
    if let Some(&(rock, ..)) = near {
        voyage.select_rock(rock);
    }
}

/// What the panel and the marks show in this frame, if anything.
fn shown(game: &mut Game, power: &Power) -> Option<Shown> {
    // In a field the mining panel stands here instead.
    let voyage = game.voyage();
    let field = voyage.in_field() && !voyage.defence().running();
    power.on.then(|| voyage.defence_display()).flatten().filter(|_| !field)
}

/// Every frame: fills and places the panel and the flash of a hit. Runs after the HUD, which has
/// just listed its areas, so that the other marks also keep clear of the panel.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn panel(
    time: Res<Time<Real>>,
    camera: Single<&Camera, With<ShipCamera>>,
    (power, options, fx): (Res<Power>, Res<Options>, Res<Fx>),
    mut map: ResMut<MapFrame>,
    mut game: ResMut<Game>,
    mut occupied: ResMut<Occupied>,
    perf: Single<(&ComputedNode, &Visibility), (With<PerfPanel>, Without<Panel>, Without<Flash>)>,
    mut panel: Single<
        (&mut Node, &mut Visibility, &mut BorderColor),
        (With<Panel>, Without<Flash>, Without<Part>),
    >,
    mut flash: Single<(&mut BackgroundColor, &mut Visibility), (With<Flash>, Without<Part>)>,
    mut parts: Query<
        (
            &Part,
            &mut Node,
            Option<&mut Text>,
            Option<&mut TextFont>,
            Option<&mut TextColor>,
            Option<&mut BackgroundColor>,
            Option<&mut BorderColor>,
            Option<&Interaction>,
        ),
        (Without<Panel>, Without<Flash>),
    >,
) {
    let glare = fx.0.flash();
    map.defence = None;
    let (tint, visibility) = &mut *flash;
    if glare > 0.0 {
        tint.0 = Color::srgba(1.0, 0.45, 0.25, (0.07 * glare) as f32);
        visibility.set_if_neq(Visibility::Inherited);
    } else {
        visibility.set_if_neq(Visibility::Hidden);
    }

    let (node, visibility, border) = &mut *panel;
    // Calm as long as nothing is wrong. Docked it shows how far repair and reload have to go.
    let display = shown(&mut game, &power).filter(|d| {
        d.alarm.is_some() || game.voyage().docked() || d.hull_share < 1.0 || d.rounds_share < 1.0
    });
    let (Some(d), Some(window)) = (display, camera.logical_viewport_size()) else {
        visibility.set_if_neq(Visibility::Hidden);
        return;
    };
    visibility.set_if_neq(Visibility::Inherited);
    let l = options.layout([f64::from(window.x), f64::from(window.y)]);
    let s = l.scale;
    let (perf, shown_perf) = *perf;
    let below = if *shown_perf == Visibility::Hidden {
        0.0
    } else {
        10.0 + f64::from(perf.size.y * perf.inverse_scale_factor)
    };
    let swarm = d.alarm.is_some();
    let mut places = l.defence(below, swarm);
    // Without the guns in the player's hand there are no buttons, and the panel ends above them.
    if !d.armed {
        places.panel.size[1] = places.buttons[0].min[1] - places.panel.min[1];
    }
    occupied.0.push(places.panel);
    map.defence = Some(places.clone());
    let px = |v: f64| Val::Px(v as f32);
    let mut new = node.clone();
    (new.left, new.top) = (px(places.panel.min[0]), px(places.panel.min[1]));
    (new.width, new.height) = (px(places.panel.size[0]), px(places.panel.size[1]));
    new.border_radius = BorderRadius::all(px(6.0 * s));
    node.set_if_neq(new);
    // A quiet breathing of the frame while rocks are on their way.
    let coming = d.marks.iter().any(|m| m.on_course);
    let breath = 0.5 + 0.5 * (time.elapsed_secs() * 2.4).sin();
    **border = BorderColor::all(if coming {
        AMBER.with_alpha(0.3 + 0.4 * breath)
    } else {
        ICE.with_alpha(0.16)
    });

    // Children start inside the border.
    let origin = [places.panel.min[0] + 1.0, places.panel.min[1] + 1.0];
    let shares = [d.hull_share, d.rounds_share];
    let gauges = [&d.hull, &d.rounds];
    let low = [d.hull_share < 0.5, d.rounds_share < 0.2];
    let fire = format!("{} · F", t!("FEUER", "FIRE"));
    let auto = if d.automatic {
        t!("AUTO AN · Shift+P", "AUTO ON · Shift+P")
    } else {
        t!("AUTO AUS · Shift+P", "AUTO OFF · Shift+P")
    };
    let font = |size: f64| FontSize::Px(l.font(size) as f32);
    for (&part, mut node, words, size, color, background, edge, interaction) in &mut parts {
        let mut new = node.clone();
        let hover = interaction.is_some_and(|&i| i != Interaction::None);
        let held = interaction.is_some_and(|&i| i == Interaction::Pressed);
        let (rect, wanted) = match part {
            Part::Alarm => {
                new.display = if swarm { bevy::ui::Display::Flex } else { bevy::ui::Display::None };
                let wanted = d.alarm.clone().unwrap_or_default();
                (Some(places.alarm), Some((wanted, if coming { AMBER } else { ICE }, 11.0)))
            }
            Part::Gauge(i) => {
                let tint = if low[i] { RED } else { ICE };
                (Some(places.gauges[i]), Some((gauges[i].clone(), tint, 10.5)))
            }
            Part::Bar(i) => (Some(places.bars[i]), None),
            Part::Fill(i) => {
                new.width = Val::Percent((100.0 * shares[i]) as f32);
                if let Some(mut background) = background {
                    background.0 = if low[i] { RED } else { TEAL };
                }
                node.set_if_neq(new);
                continue;
            }
            Part::Button(i) => {
                new.display = if swarm && d.armed {
                    bevy::ui::Display::Flex
                } else {
                    bevy::ui::Display::None
                };
                new.border_radius = BorderRadius::all(px(4.0 * s));
                // Fire glows while the key or the button is held, auto while it is on.
                let (on, accent) = if i == 0 { (held, AMBER) } else { (d.automatic, TEAL) };
                if let Some(mut background) = background {
                    let fill = if on {
                        0.28
                    } else if hover {
                        0.14
                    } else {
                        0.04
                    };
                    background.0 = accent.with_alpha(fill);
                }
                if let Some(mut edge) = edge {
                    let line = if on {
                        0.9
                    } else if hover {
                        0.6
                    } else {
                        0.28
                    };
                    *edge = BorderColor::all(accent.with_alpha(line));
                }
                (Some(places.buttons[i]), None)
            }
            Part::Caption(i) => {
                let (words, tint) = if i == 0 {
                    (fire.clone(), AMBER)
                } else {
                    (auto.to_string(), if d.automatic { ICE } else { DIM })
                };
                (None, Some((words, tint, 10.0)))
            }
        };
        if let Some(r) = rect {
            (new.left, new.top) = (px(r.min[0] - origin[0]), px(r.min[1] - origin[1]));
            if wanted.is_none() {
                (new.width, new.height) = (px(r.size[0]), px(r.size[1]));
            }
        }
        node.set_if_neq(new);
        let Some((wanted, tint, points)) = wanted else { continue };
        if let Some(mut words) = words
            && words.0 != wanted
        {
            words.0 = wanted;
        }
        if let Some(mut size) = size
            && size.font_size != font(points)
        {
            size.font_size = font(points);
        }
        if let Some(mut color) = color {
            color.set_if_neq(TextColor(tint));
        }
    }
}

/// One bracket in logical pixels.
struct Bracket {
    mark: Mark,
    center: [f64; 2],
    half: f64,
    on_screen: bool,
    /// Which way an arrow at the edge points.
    arrow: &'static str,
}

/// Draws a corner at each of the four corners of a square facing the camera.
fn square(gizmos: &mut Gizmos<Brackets>, at: Vec3, right: Vec3, up: Vec3, half: f32, color: Color) {
    for (x, y) in [(1.0, 1.0), (1.0, -1.0), (-1.0, -1.0), (-1.0, 1.0)] {
        let corner = at + (right * x + up * y) * half;
        let arm = 0.5 * half;
        gizmos.linestrip([corner - right * x * arm, corner, corner - up * y * arm], color);
    }
}

/// Every frame: brackets on the rocks, numbers beside the most urgent ones and the chosen one, and
/// arrows at the edge to the two most urgent threats out of view. Runs after the other marks and
/// keeps clear of them and of the HUD.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn marks(
    camera: Single<&Camera, With<ShipCamera>>,
    (screen, power, options, frame): (Res<ScreenState>, Res<Power>, Res<Options>, Res<Frame>),
    mut game: ResMut<Game>,
    occupied: Res<Occupied>,
    others: Query<(&Node, &ComputedNode, &Visibility), (With<ui::Mark>, Without<Label>)>,
    mut labels: Query<(
        &Label,
        &mut Node,
        &mut Text,
        &mut TextFont,
        &mut TextColor,
        &mut Visibility,
    )>,
    mut found: ResMut<RockMarks>,
    mut gizmos: Gizmos<Brackets>,
) {
    found.0.clear();
    let display = shown(&mut game, &power).filter(|_| screen.0.view == ViewKind::Ship);
    let window = camera.logical_viewport_size();
    let (Some(display), Some(window)) = (display, window) else {
        for (.., mut visibility) in &mut labels {
            visibility.set_if_neq(Visibility::Hidden);
        }
        return;
    };
    let size = [f64::from(window.x), f64::from(window.y)];
    let zoom = options.zoom([window.x, window.y]);
    let pixel = pixel_angle(FOV_Y, size[1]);
    let ahead = game.voyage().clock().snapshot().remainder * TICK;
    let pose = frame.pose;
    let turn = crate::ship_view::quat(pose.1);
    let (right, up, forward) = (turn * Vec3::X, turn * Vec3::Y, turn * Vec3::NEG_Z);
    let covered =
        |p: [f64; 2]| occupied.0.iter().any(|r| r.overlaps(&Rect { min: p, size: [0.0; 2] }));

    let mut brackets: Vec<Bracket> = display
        .marks
        .into_iter()
        .map(|mark| {
            let at = to_scene(mark.position + mark.velocity * ahead);
            let to = at - pose.0;
            let marker = project_marker(to, pose, FOV_Y, size[0] / size[1].max(1.0));
            let seen = (mark.radius / to.length()).min(1.0).asin() / pixel;
            let least = if mark.selected {
                13.0
            } else if mark.on_course {
                8.0
            } else {
                4.5
            };
            let half = (1.35 * seen).max(least * f64::from(zoom)).min(0.3 * size[1]);
            let center = ndc_to_pixel(marker.ndc, size);
            let arrow = edge_arrow(marker);
            let on_screen = marker.on_screen;
            if on_screen && !covered(center) {
                let color = match (mark.selected, mark.on_course) {
                    (true, _) => ICE,
                    (false, true) => RED,
                    (false, false) => DIM.with_alpha(0.45),
                };
                let place = vec3(at);
                let depth = (place - vec3(pose.0)).dot(forward);
                let world = (half * pixel) as f32 * depth;
                square(&mut gizmos, place, right, up, world, color);
                if mark.selected {
                    // A second bracket around it, in the colour of what it is.
                    let outer = (half + 5.0 * f64::from(zoom)) * pixel;
                    let color = if mark.on_course { RED } else { TEAL };
                    square(&mut gizmos, place, right, up, outer as f32 * depth, color);
                }
                found.0.push((mark.rock, center, half));
            }
            Bracket { mark, center, half, on_screen, arrow }
        })
        .collect();
    // The chosen one first, then by urgency.
    brackets.sort_by_key(|b| (!b.mark.selected, b.mark.urgency.unwrap_or(usize::MAX)));

    let mut blocked = occupied.0.clone();
    for (node, computed, visibility) in &others {
        if *visibility == Visibility::Hidden {
            continue;
        }
        let (Val::Px(x), Val::Px(y)) = (node.left, node.top) else { continue };
        let extent = computed.size * computed.inverse_scale_factor;
        let min = [f64::from(x), f64::from(y)];
        blocked.push(Rect { min, size: [f64::from(extent.x), f64::from(extent.y)] });
    }
    blocked.extend(brackets.iter().filter(|b| b.on_screen && b.mark.on_course).map(|b| {
        let half = b.half;
        Rect { min: [b.center[0] - half, b.center[1] - half], size: [2.0 * half; 2] }
    }));

    let points = LABEL_SIZE * zoom;
    let extent = |text: &str| {
        [CHAR * f64::from(points) * text.chars().count() as f64, f64::from(points) * 1.2]
    };
    // Text, top left corner and colour.
    let mut written: Vec<(String, [f64; 2], Color)> = Vec::new();
    let mut arrows = 0;
    for b in &brackets {
        let m = &b.mark;
        let urgent = m.urgency.is_some_and(|u| u < LABELLED);
        let color = if m.selected && !m.on_course { ICE } else { RED };
        let placed = if b.on_screen {
            if !(urgent || m.selected) || covered(b.center) || written.len() >= LABELS {
                continue;
            }
            let color = if m.selected { ICE } else { color };
            let room = extent(&m.label);
            let beside = place_name(b.center, b.half + 2.0, room, size, &blocked);
            // The chosen one is always written.
            let at = beside.or_else(|| {
                let wanted = [b.center[0] + b.half, b.center[1] - 0.5 * room[1]];
                m.selected.then(|| place_mark(wanted, room, size, &blocked))
            });
            at.map(|at| (m.label.clone(), at, color))
        } else {
            if arrows >= ARROWS || !(m.on_course || m.selected) {
                continue;
            }
            arrows += 1;
            let label = format!("{} {}", b.arrow, m.label);
            let room = extent(&label);
            let wanted = [b.center[0] - 0.5 * room[0], b.center[1] - 0.5 * room[1]];
            let at = place_mark(wanted, room, size, &blocked);
            let color = if m.selected { ICE } else { color };
            Some((label, at, color))
        };
        if let Some((words, at, color)) = placed {
            blocked.push(Rect { min: at, size: extent(&words) });
            written.push((words, at, color));
        }
    }
    for (&Label(i), mut node, mut words, mut font, mut color, mut visibility) in &mut labels {
        let Some((wanted, at, tint)) = written.get(i) else {
            visibility.set_if_neq(Visibility::Hidden);
            continue;
        };
        visibility.set_if_neq(Visibility::Inherited);
        if words.0 != *wanted {
            words.0.clone_from(wanted);
        }
        if font.font_size != FontSize::Px(points) {
            font.font_size = FontSize::Px(points);
        }
        color.set_if_neq(TextColor(*tint));
        (node.left, node.top) = (Val::Px(at[0] as f32), Val::Px(at[1] as f32));
    }
}
