//! The panel of a docked ship in the ship view: title, tank with its bar and one clickable row per
//! action. Texts come from `mission::docking::panel`, the places from `mission::layout`; a click
//! does what `mission::docking::choose` says. There is one row per service, one for the departure
//! and one to undock, so a new service needs nothing here.
//!
//! In the map view, where the panel is not shown, a docked ship has a button to the trade page.
//!
//! [`setup`] runs at `Startup`; [`click`] (only while the menu is closed) and [`update`] run in the
//! `Update` chain of `main`, beside the HUD, which hides what the panel replaces.

use crate::{
    Game, ScreenState,
    instruments::{DIM, GROUND, ICE, Power, RED, TEAL},
    menu::Options,
    ui::UiRoot,
};
use bevy::{prelude::*, text::FontSize, ui::FocusPolicy};
use lang::t;
use mission::{
    docking::{self, PANEL_ROWS, RowState},
    screen::{Rect, ViewKind},
};

/// The whole panel. It takes the mouse, so that a click on it does not drag the camera.
#[derive(Component)]
pub struct DockPanel;

/// The place of one part of the panel.
#[derive(Component, Clone, Copy, PartialEq)]
pub enum Part {
    /// "Angedockt · Dock 2".
    Title,
    /// The tank as text.
    Tank,
    /// The bar of the tank.
    Bar,
    /// The row of the action with this index.
    Row(usize),
}

/// The map's way to the trade page.
#[derive(Component)]
pub struct MapTrade;

/// The filled part of the tank bar.
#[derive(Component)]
pub struct Fill;

/// A text of a row.
#[derive(Component, Clone, Copy)]
pub enum Cell {
    /// The key that does it.
    Key,
    /// What it does.
    Name,
    /// How far it is.
    Status,
}

/// Font size of a text in design points.
#[derive(Component)]
pub struct Points(f64);

/// A text of the panel; content and size are set by [`update`].
fn text(points: f64, color: Color) -> impl Bundle {
    (
        Text::new(""),
        TextFont::default(),
        TextColor(color),
        TextLayout::no_wrap(),
        TextShadow { offset: Vec2::splat(1.0), color: Color::srgba(0.0, 0.0, 0.0, 0.85) },
        Points(points),
    )
}

/// Absolutely positioned node.
fn absolute() -> Node {
    Node { position_type: PositionType::Absolute, ..default() }
}

/// Builds the panel, hidden.
pub fn setup(mut commands: Commands) {
    let node = Node {
        display: Display::None,
        border: UiRect::all(Val::Px(1.0)),
        justify_content: JustifyContent::Center,
        align_items: AlignItems::Center,
        ..absolute()
    };
    let button = commands
        .spawn((Button, node, BackgroundColor(GROUND), BorderColor::all(TEAL.with_alpha(0.6))))
        .insert((MapTrade, UiRoot))
        .id();
    commands.spawn((text(14.0, ICE), Node::default(), ChildOf(button)));
    let node = Node { border: UiRect::all(Val::Px(1.0)), ..absolute() };
    let panel = commands
        .spawn((node, BackgroundColor(GROUND), BorderColor::all(ICE.with_alpha(0.16))))
        .insert((Interaction::default(), FocusPolicy::Block, Visibility::Hidden))
        .insert((DockPanel, UiRoot))
        .id();
    for (part, points, color) in [(Part::Title, 18.0, TEAL), (Part::Tank, 13.0, ICE)] {
        commands.spawn((text(points, color), absolute(), part, ChildOf(panel)));
    }
    let bar = commands
        .spawn((absolute(), BackgroundColor(ICE.with_alpha(0.12)), Part::Bar, ChildOf(panel)))
        .id();
    let fill = Node { height: Val::Percent(100.0), ..default() };
    commands.spawn((fill, BackgroundColor(TEAL), Fill, ChildOf(bar)));
    for index in 0..PANEL_ROWS {
        let node = Node {
            border: UiRect::all(Val::Px(1.0)),
            align_items: AlignItems::Center,
            ..absolute()
        };
        let row = commands
            .spawn((Button, node, BackgroundColor(Color::NONE), BorderColor::all(Color::NONE)))
            .insert((Part::Row(index), ChildOf(panel)))
            .id();
        for (cell, points) in [(Cell::Key, 14.0), (Cell::Name, 15.0), (Cell::Status, 12.5)] {
            commands.spawn((text(points, ICE), Node::default(), cell, ChildOf(row)));
        }
    }
}

/// Shows the map's button to the trade page while there is a dock to trade at.
pub fn map_button(
    mut game: ResMut<Game>,
    screen: Res<ScreenState>,
    options: Res<Options>,
    window: Single<&Window>,
    button: Single<(&mut Node, &Children), With<MapTrade>>,
    mut texts: Query<(&mut Text, &mut TextFont)>,
) {
    let (mut node, children) = button.into_inner();
    let shown = screen.0.view == ViewKind::Map && game.voyage().market_here().is_some();
    let size = window.resolution.size();
    let l = options.layout([f64::from(size.x), f64::from(size.y)]);
    let px = |v: f64| Val::Px((v * l.scale) as f32);
    let mut new = node.clone();
    new.display = if shown { Display::Flex } else { Display::None };
    let width = 220.0 * l.scale;
    new.left = Val::Px((0.5 * (f64::from(size.x) - width)) as f32);
    new.width = Val::Px(width as f32);
    // Above the foot of the map.
    new.bottom = px(64.0);
    new.height = px(30.0);
    new.border_radius = BorderRadius::all(px(5.0));
    node.set_if_neq(new);
    for &child in children {
        if let Ok((mut text, mut font)) = texts.get_mut(child) {
            let wanted = t!("8 · Handel und Programme", "8 · Trade and programs");
            if text.0 != wanted {
                text.0 = wanted.into();
            }
            let size = FontSize::Px((14.0 * l.scale) as f32);
            if font.font_size != size {
                font.font_size = size;
            }
        }
    }
}

/// A click on a row acts like its key.
pub fn click(
    rows: Query<(&Interaction, &Part), Changed<Interaction>>,
    trade: Query<&Interaction, (With<MapTrade>, Changed<Interaction>)>,
    mut game: ResMut<Game>,
) {
    if trade.iter().any(|&i| i == Interaction::Pressed) {
        game.voyage().ask_trade();
    }
    for (&interaction, &part) in &rows {
        if let (Interaction::Pressed, Part::Row(index)) = (interaction, part) {
            docking::choose(game.voyage(), index);
        }
    }
}

/// Puts `node` at `r`, seen from the top left corner of the panel.
fn place(node: &mut Node, r: Rect, origin: [f64; 2]) {
    let px = |v: f64| Val::Px(v as f32);
    (node.left, node.top) = (px(r.min[0] - origin[0]), px(r.min[1] - origin[1]));
    (node.width, node.height) = (px(r.size[0]), px(r.size[1]));
}

/// Every frame: shows the panel while the ship is docked, fills and places it.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn update(
    window: Single<&Window>,
    (screen, power, options): (Res<ScreenState>, Res<Power>, Res<Options>),
    mut game: ResMut<Game>,
    mut panel: Single<(&mut Node, &mut Visibility), With<DockPanel>>,
    mut parts: Query<
        (
            &Part,
            &mut Node,
            Option<&Interaction>,
            Option<&mut BackgroundColor>,
            Option<&mut BorderColor>,
        ),
        (Without<DockPanel>, Without<Fill>, Without<Points>),
    >,
    mut fill: Single<&mut Node, (With<Fill>, Without<DockPanel>, Without<Points>)>,
    mut texts: Query<
        (
            &mut Text,
            &mut TextFont,
            &mut TextColor,
            &mut Node,
            &Points,
            Option<&Part>,
            Option<&Cell>,
            &ChildOf,
        ),
        Without<DockPanel>,
    >,
    rows: Query<&Part, With<Button>>,
) {
    let (node, visibility) = &mut *panel;
    let shown = (screen.0.view == ViewKind::Ship && power.on)
        .then(|| docking::panel(game.voyage()))
        .flatten();
    let Some(content) = shown else {
        visibility.set_if_neq(Visibility::Hidden);
        return;
    };
    visibility.set_if_neq(Visibility::Inherited);
    let size = window.resolution.size();
    let l = options.layout([f64::from(size.x), f64::from(size.y)]).dock_panel(content.rows.len());
    let px = |v: f64| Val::Px((v * l.scale) as f32);
    let origin = l.panel.min;
    let mut new = node.clone();
    place(&mut new, l.panel, [0.0, 0.0]);
    new.border_radius = BorderRadius::all(px(8.0));
    node.set_if_neq(new);
    // Absolute children start inside the border.
    let origin = [origin[0] + 1.0, origin[1] + 1.0];

    for (&part, mut node, interaction, background, border) in &mut parts {
        let mut new = node.clone();
        match part {
            // Texts: placed below.
            Part::Title | Part::Tank => continue,
            Part::Bar => {
                place(&mut new, l.bar, origin);
                new.border_radius = BorderRadius::all(px(4.0));
            }
            Part::Row(index) => {
                let Some(row) = content.rows.get(index) else {
                    new.display = Display::None;
                    node.set_if_neq(new);
                    continue;
                };
                new.display = Display::Flex;
                place(&mut new, l.rows[index], origin);
                new.padding = UiRect::horizontal(px(10.0));
                new.column_gap = px(12.0);
                new.border_radius = BorderRadius::all(px(5.0));
                let hover = interaction.is_some_and(|&i| i != Interaction::None);
                let accent = if row.state == RowState::Running { TEAL } else { ICE };
                let (fill, edge) = match (row.state, hover) {
                    (RowState::Done, _) => (0.02, 0.08),
                    (RowState::Short, _) => (0.02, 0.18),
                    (RowState::Running, false) => (0.12, 0.7),
                    (RowState::Running, true) => (0.24, 1.0),
                    (RowState::Ready, false) => (0.05, 0.18),
                    (RowState::Ready, true) => (0.18, 0.75),
                };
                if let Some(mut background) = background {
                    background.0 = accent.with_alpha(fill);
                }
                if let Some(mut border) = border {
                    *border = BorderColor::all(accent.with_alpha(edge));
                }
            }
        }
        node.set_if_neq(new);
    }

    let mut width = Val::Percent(content.share as f32 * 100.0);
    if fill.width != width {
        std::mem::swap(&mut fill.width, &mut width);
        fill.border_radius = BorderRadius::all(px(4.0));
    }

    for (mut text, mut font, mut color, mut node, points, part, cell, parent) in &mut texts {
        let row = rows.get(parent.parent()).ok().and_then(|p| match p {
            Part::Row(index) => content.rows.get(*index),
            _ => None,
        });
        let (wanted, tint) = match (part, cell, row) {
            (Some(&part @ (Part::Title | Part::Tank)), ..) => {
                let (wanted, r) = match part {
                    Part::Title => (&content.title, l.title),
                    _ => (&content.tank, l.tank),
                };
                let mut new = node.clone();
                place(&mut new, r, origin);
                node.set_if_neq(new);
                (wanted.as_str(), None)
            }
            (_, Some(&cell), Some(row)) => {
                let dim = row.state == RowState::Done;
                let plain = if dim { DIM.with_alpha(0.6) } else { ICE };
                let mut new = node.clone();
                let (wanted, tint) = match cell {
                    Cell::Key => {
                        new.min_width = px(30.0);
                        (row.key.as_str(), if dim { plain } else { TEAL })
                    }
                    Cell::Name => {
                        new.flex_grow = 1.0;
                        (row.name.as_str(), plain)
                    }
                    Cell::Status => {
                        let running = row.state == RowState::Running;
                        let tint = match row.state {
                            RowState::Short => RED,
                            _ if running => TEAL,
                            _ => DIM,
                        };
                        (row.status.as_str(), tint)
                    }
                };
                node.set_if_neq(new);
                (wanted, Some(tint))
            }
            _ => continue,
        };
        if text.0 != wanted {
            text.0 = wanted.into();
        }
        if let Some(tint) = tint {
            color.set_if_neq(TextColor(tint));
        }
        let size = FontSize::Px(l.font(points.0) as f32);
        if font.font_size != size {
            font.font_size = size;
        }
    }
}
