//! Draws the help; content and layout from `mission::help`. It belongs to the menu: while it is
//! open everything rests as with the pause menu. [`setup`] spawns the root (`GlobalZIndex` 110),
//! [`draw`] rebuilds its children when something they depend on changes.

use super::{Menu, Options};
use crate::{
    Game,
    instruments::{self, AMBER, DIM, GROUND, ICE, Instrument, TEAL},
    map::MapCamera,
    outage::Outage,
    ship_view::ShipCamera,
    ui::UiRoot,
};
use bevy::{prelude::*, text::FontSize, ui::FocusPolicy};
use mission::{
    Stage,
    help::{self, Click, Context, Element, Tone},
};

/// Above the pause menu.
const LAYER: GlobalZIndex = GlobalZIndex(110);

/// Full screen dimmer that carries the help.
#[derive(Component)]
pub struct HelpRoot;

/// A clickable element: what it does and whether it is the chosen tab.
#[derive(Component, Clone, Copy)]
pub struct HelpButton(pub Click, pub bool);

/// Absolutely positioned node.
fn absolute() -> Node {
    Node { position_type: PositionType::Absolute, ..default() }
}

/// Spawns the hidden root.
pub fn setup(mut commands: Commands) {
    let node = Node {
        width: Val::Percent(100.0),
        height: Val::Percent(100.0),
        display: Display::None,
        ..absolute()
    };
    // It covers everything: no click reaches the buttons below.
    commands
        .spawn((node, BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.8)), FocusPolicy::Block))
        .insert((HelpRoot, Interaction::default(), LAYER, UiRoot));
}

/// What the drawing depends on.
#[derive(Clone, Copy, PartialEq)]
pub struct Drawn {
    tab: help::Tab,
    context: Context,
    window: Vec2,
    scale: u16,
    language: lang::Lang,
}

/// Colour of a tone of the help page.
fn color(tone: Tone) -> Color {
    match tone {
        Tone::Title | Tone::Heading => TEAL,
        Tone::Text => ICE,
        Tone::Dim => DIM.with_alpha(0.85),
        Tone::Faint => DIM.with_alpha(0.55),
        Tone::Off => DIM.with_alpha(0.42),
        Tone::Lock => AMBER.with_alpha(0.85),
        Tone::Aim(aim) => instruments::color(aim),
    }
}

/// Node for a rectangle in help coordinates, scaled and shifted to the window.
fn spot(min: [f64; 2], size: [f64; 2], origin: [f64; 2], scale: f64) -> Node {
    let px = |v: f64| Val::Px(v as f32);
    Node {
        left: px(origin[0] + min[0] * scale),
        top: px(origin[1] + min[1] * scale),
        width: px(size[0] * scale),
        height: px(size[1] * scale),
        ..absolute()
    }
}

/// Single-line text of a size.
fn label(text: String, size: f64, color: Color) -> impl Bundle {
    let font = TextFont { font_size: FontSize::Px(size as f32), ..default() };
    (Text::new(text), font, TextColor(color), TextLayout::no_wrap())
}

/// Spawns the panel and all elements of a page below `root`.
fn build(
    commands: &mut Commands,
    root: Entity,
    materials: &mut Assets<Instrument>,
    page: help::Page,
    (scale, origin): (f64, [f64; 2]),
) {
    let radius = |r: f64| BorderRadius::all(Val::Px((r * scale) as f32));
    let border = UiRect::all(Val::Px(1.0));
    let panel =
        Node { border, border_radius: radius(8.0), ..spot([0.0, 0.0], help::SIZE, origin, scale) };
    commands.spawn((
        panel,
        BackgroundColor(GROUND.with_alpha(1.0)),
        BorderColor::all(ICE.with_alpha(0.14)),
        ChildOf(root),
    ));
    for element in page.elements {
        match element {
            Element::Text { rect, text, size, tone, center } => {
                let node = Node {
                    justify_content: if center {
                        JustifyContent::Center
                    } else {
                        JustifyContent::FlexStart
                    },
                    align_items: AlignItems::Center,
                    ..spot(rect.min, rect.size, origin, scale)
                };
                let holder = commands.spawn((node, ChildOf(root))).id();
                commands.spawn((label(text, size * scale, color(tone)), ChildOf(holder)));
            }
            Element::Cap { rect, mouse, locked } => {
                // The mouse gets a round cap so that it is not a key.
                let node = Node {
                    border,
                    border_radius: radius(if mouse { 10.0 } else { 4.0 }),
                    ..spot(rect.min, rect.size, origin, scale)
                };
                let (fill, edge) = match (mouse, locked) {
                    (true, _) => (Color::NONE, ICE.with_alpha(0.3)),
                    (false, false) => (ICE.with_alpha(0.08), ICE.with_alpha(0.4)),
                    (false, true) => (ICE.with_alpha(0.015), ICE.with_alpha(0.14)),
                };
                commands.spawn((
                    node,
                    BackgroundColor(fill),
                    BorderColor::all(edge),
                    ChildOf(root),
                ));
            }
            Element::Symbol { rect, aim, locked } => {
                let alpha = if locked { 0.35 } else { 1.0 };
                let symbol = instruments::symbol(materials, aim, alpha);
                commands.spawn((symbol, spot(rect.min, rect.size, origin, scale), ChildOf(root)));
            }
            Element::Rule(rect) => {
                let mut node = spot(rect.min, rect.size, origin, scale);
                node.height = Val::Px(1.0);
                commands.spawn((node, BackgroundColor(ICE.with_alpha(0.12)), ChildOf(root)));
            }
            Element::Button { rect, label: text, size, click, chosen } => {
                let node = Node {
                    border,
                    border_radius: radius(4.0),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    ..spot(rect.min, rect.size, origin, scale)
                };
                let button = commands
                    .spawn((
                        Button,
                        node,
                        BackgroundColor(Color::NONE),
                        BorderColor::all(Color::NONE),
                    ))
                    .insert((HelpButton(click, chosen), ChildOf(root)))
                    .id();
                commands.spawn((label(text, size * scale, ICE), ChildOf(button)));
            }
        }
    }
}

/// Rebuilds the page when [`Drawn`] changes and updates the button highlights.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn draw(
    mut commands: Commands,
    menu: Res<Menu>,
    options: Res<Options>,
    mut game: ResMut<Game>,
    outage: Option<Res<Outage>>,
    mut materials: ResMut<Assets<Instrument>>,
    cameras: Query<&Camera, Or<(With<ShipCamera>, With<MapCamera>)>>,
    root: Single<(Entity, &mut Node, Option<&Children>), With<HelpRoot>>,
    mut buttons: Query<(&HelpButton, &Interaction, &mut BackgroundColor, &mut BorderColor)>,
    mut drawn: Local<Option<Drawn>>,
) {
    let size = cameras.iter().find(|c| c.is_active).and_then(Camera::logical_viewport_size);
    let wanted = menu.help().zip(size).map(|(state, window)| Drawn {
        tab: state.tab,
        context: Context {
            outage: outage.is_some(),
            open: game.voyage().stage() == Stage::Open,
            systems: game.voyage().systems(),
            from_menu: state.from_menu,
        },
        window,
        scale: options.settings.ui_scale,
        language: lang::current(),
    });
    let (root, mut node, children) = root.into_inner();
    let mut new = node.clone();
    new.display = if wanted.is_some() { Display::Flex } else { Display::None };
    node.set_if_neq(new);
    if *drawn != wanted {
        *drawn = wanted;
        for &child in children.into_iter().flatten() {
            commands.entity(child).try_despawn();
        }
        if let Some(d) = wanted {
            let window = [f64::from(d.window.x), f64::from(d.window.y)];
            let place = help::place(window, f64::from(d.scale) / 100.0);
            build(&mut commands, root, &mut materials, help::page(d.tab, d.context), place);
        }
    }
    for (&HelpButton(_, chosen), interaction, mut fill, mut edge) in &mut buttons {
        let hover = *interaction != Interaction::None;
        let wanted = if chosen {
            TEAL.with_alpha(0.16)
        } else if hover {
            ICE.with_alpha(0.1)
        } else {
            ICE.with_alpha(0.012)
        };
        fill.set_if_neq(BackgroundColor(wanted));
        let wanted = if chosen { TEAL } else { ICE.with_alpha(if hover { 0.5 } else { 0.25 }) };
        edge.set_if_neq(BorderColor::all(wanted));
    }
}
