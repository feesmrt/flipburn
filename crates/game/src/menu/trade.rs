//! Draws the trade page; content and layout from `mission::trade::page`. It belongs to the menu:
//! while it is open everything rests. [`setup`] spawns the root (`GlobalZIndex` 110), [`draw`]
//! rebuilds its children when the page or the window changes.

use super::{Menu, Options};
use crate::{
    Game,
    instruments::{AMBER, DIM, GROUND, ICE, TEAL},
    map::MapCamera,
    ship_view::ShipCamera,
    ui::UiRoot,
};
use bevy::{prelude::*, text::FontSize, ui::FocusPolicy};
use mission::{
    help,
    trade::page::{self, Action, Element, Page, Tone},
};

/// Where the help stands: the two are never open together.
const LAYER: GlobalZIndex = GlobalZIndex(110);

/// Full screen dimmer that carries the page.
#[derive(Component)]
pub struct TradeRoot;

/// A button of the page and what it does (`None`: dimmed).
#[derive(Component, Clone, Copy)]
pub struct TradeButton(pub Option<Action>);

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
        .insert((TradeRoot, Interaction::default(), LAYER, UiRoot));
}

/// Single-line text of a size.
fn label(text: String, size: f64, color: Color) -> impl Bundle {
    let font = TextFont { font_size: FontSize::Px(size as f32), ..default() };
    (Text::new(text), font, TextColor(color), TextLayout::no_wrap())
}

/// Spawns the panel and all elements of the page below `root`.
fn build(commands: &mut Commands, root: Entity, page: &Page, (scale, origin): (f64, [f64; 2])) {
    let spot = |min: [f64; 2], size: [f64; 2]| {
        let px = |v: f64| Val::Px(v as f32);
        Node {
            left: px(origin[0] + min[0] * scale),
            top: px(origin[1] + min[1] * scale),
            width: px(size[0] * scale),
            height: px(size[1] * scale),
            ..absolute()
        }
    };
    let radius = |r: f64| BorderRadius::all(Val::Px((r * scale) as f32));
    let border = UiRect::all(Val::Px(1.0));
    let panel = Node { border, border_radius: radius(8.0), ..spot([0.0, 0.0], page::SIZE) };
    commands.spawn((
        panel,
        BackgroundColor(GROUND.with_alpha(1.0)),
        BorderColor::all(ICE.with_alpha(0.14)),
        ChildOf(root),
    ));
    for element in &page.elements {
        match element {
            Element::Text { rect, text, size, tone } => {
                let color = match tone {
                    Tone::Title | Tone::Good => TEAL,
                    Tone::Heading => DIM,
                    Tone::Text => ICE,
                    Tone::Dim => DIM.with_alpha(0.85),
                    Tone::Bad => AMBER,
                };
                let node = Node { align_items: AlignItems::Center, ..spot(rect.min, rect.size) };
                let holder = commands.spawn((node, ChildOf(root))).id();
                commands.spawn((label(text.clone(), size * scale, color), ChildOf(holder)));
            }
            Element::Button { rect, label: text, size, action, chosen } => {
                let node = Node {
                    border,
                    border_radius: radius(4.0),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    ..spot(rect.min, rect.size)
                };
                let (fill, edge, ink) = match (action.is_some(), *chosen) {
                    (true, true) => (TEAL.with_alpha(0.2), TEAL, ICE),
                    (true, false) => (ICE.with_alpha(0.04), ICE.with_alpha(0.28), ICE),
                    (false, true) => (ICE.with_alpha(0.02), TEAL.with_alpha(0.5), DIM),
                    (false, false) => (Color::NONE, ICE.with_alpha(0.1), DIM.with_alpha(0.45)),
                };
                let button = commands
                    .spawn((Button, node, BackgroundColor(fill), BorderColor::all(edge)))
                    .insert((TradeButton(*action), ChildOf(root)))
                    .id();
                commands.spawn((label(text.clone(), size * scale, ink), ChildOf(button)));
            }
            Element::Rule(rect) => {
                let mut node = spot(rect.min, rect.size);
                node.height = Val::Px(1.0);
                commands.spawn((node, BackgroundColor(ICE.with_alpha(0.12)), ChildOf(root)));
            }
        }
    }
}

/// Rebuilds the page when it, the window or the scale changes.
#[allow(clippy::type_complexity)]
pub fn draw(
    mut commands: Commands,
    menu: Res<Menu>,
    options: Res<Options>,
    mut game: ResMut<Game>,
    cameras: Query<&Camera, Or<(With<ShipCamera>, With<MapCamera>)>>,
    root: Single<(Entity, &mut Node, Option<&Children>), With<TradeRoot>>,
    mut drawn: Local<Option<(Page, Vec2, u16)>>,
) {
    let size = cameras.iter().find(|c| c.is_active).and_then(Camera::logical_viewport_size);
    let wanted = menu.trade().zip(size).and_then(|(state, window)| {
        Some((page::page(game.voyage(), state)?, window, options.settings.ui_scale))
    });
    let (root, mut node, children) = root.into_inner();
    let mut new = node.clone();
    new.display = if wanted.is_some() { Display::Flex } else { Display::None };
    node.set_if_neq(new);
    if *drawn != wanted {
        if let Some((page, window, scale)) = &wanted {
            for &child in children.into_iter().flatten() {
                commands.entity(child).try_despawn();
            }
            let window = [f64::from(window.x), f64::from(window.y)];
            build(&mut commands, root, page, help::place(window, f64::from(*scale) / 100.0));
        }
        *drawn = wanted;
    }
}
