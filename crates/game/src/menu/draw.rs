//! Draws the pause menu; rows from `mission::menu`, layout from `mission::layout`. [`setup`] spawns
//! a fixed grid of cells once (`GlobalZIndex` 100); [`draw`] fills it every frame.

use super::{Cell, Menu, Options};
use crate::{
    instruments::{AMBER, DIM, GROUND, ICE, TEAL},
    map::MapCamera,
    ship_view::ShipCamera,
    ui::UiRoot,
};
use bevy::{prelude::*, text::FontSize, ui::FocusPolicy};
use mission::{
    layout::{self, MENU_MESSAGE_LINES},
    menu::{Page, wrap},
    screen::Rect,
};

/// At most this many rows per page
const ROWS: usize = 13;
/// At most this many buttons per row.
const COLUMNS: usize = 3;

/// Full screen dimmer that carries the menu.
#[derive(Component)]
pub struct Overlay;
/// Fixed parts of the menu box.
#[derive(Component, Clone, Copy, PartialEq)]
pub enum Part {
    /// Box.
    Panel,
    /// Heading.
    Title,
    /// Text of the page.
    Body,
    /// Message at the foot.
    Message,
}
/// Text of a cell.
#[derive(Component)]
pub struct Label(Cell);

/// Absolutely positioned node.
fn absolute() -> Node {
    Node { position_type: PositionType::Absolute, ..default() }
}

/// Empty single-line text.
fn text() -> impl Bundle {
    (Text::new(""), TextFont::default(), TextColor(ICE), TextLayout::no_wrap(), absolute())
}

/// Spawns overlay, box, texts and the button grid.
pub fn setup(mut commands: Commands) {
    let node = Node {
        width: Val::Percent(100.0),
        height: Val::Percent(100.0),
        display: Display::None,
        ..absolute()
    };
    // It covers everything: no click reaches the buttons below.
    let overlay = commands
        .spawn((node, BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.8)), FocusPolicy::Block))
        .insert((Overlay, Interaction::default(), GlobalZIndex(100), UiRoot))
        .id();
    let node = Node { border: UiRect::all(Val::Px(1.0)), ..absolute() };
    commands.spawn((
        node,
        BackgroundColor(GROUND.with_alpha(1.0)),
        BorderColor::all(ICE.with_alpha(0.14)),
        Part::Panel,
        ChildOf(overlay),
    ));
    for part in [Part::Title, Part::Body, Part::Message] {
        commands.spawn((text(), part, ChildOf(overlay)));
    }
    for row in 0..ROWS {
        for column in 0..COLUMNS {
            let node = Node {
                border: UiRect::all(Val::Px(1.0)),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                overflow: Overflow::clip(),
                ..absolute()
            };
            let cell = Cell(row, column);
            let button = commands
                .spawn((Button, node, BackgroundColor(Color::NONE), BorderColor::all(Color::NONE)))
                .insert((cell, ChildOf(overlay)))
                .id();
            let node = Node::default();
            commands.spawn((text(), Label(cell), ChildOf(button))).insert(node);
        }
    }
}

/// Shows a node at `r` or hides it, only on change.
fn place(node: &mut Mut<Node>, r: Option<Rect>) {
    let px = |v: f64| Val::Px(v as f32);
    let mut new = (**node).clone();
    new.display = if r.is_some() { Display::Flex } else { Display::None };
    if let Some(r) = r {
        (new.left, new.top) = (px(r.min[0]), px(r.min[1]));
        (new.width, new.height) = (px(r.size[0]), px(r.size[1]));
    }
    node.set_if_neq(new);
}

/// Sets text, size and colour, only on change.
fn write(
    text: &mut Mut<Text>,
    font: &mut Mut<TextFont>,
    tint: &mut Mut<TextColor>,
    wanted: &str,
    size: f64,
    color: Color,
) {
    if text.0 != wanted {
        text.0 = wanted.into();
    }
    let size = FontSize::Px(size as f32);
    if font.font_size != size {
        font.font_size = size;
    }
    tint.set_if_neq(TextColor(color));
}

/// How many characters fit into this width (Fira Mono: 0.6 per character).
fn fitting(width: f64, font: f64) -> usize {
    (width / (0.6 * font)) as usize
}

/// Cuts a text to `columns` characters with an ellipsis.
fn shortened(text: &str, columns: usize) -> String {
    if text.chars().count() <= columns {
        return text.into();
    }
    text.chars().take(columns.saturating_sub(1)).chain(['…']).collect()
}

/// The message at the foot, at most as many lines as there is room for.
fn message_text(message: &str, columns: usize) -> String {
    let mut lines = wrap(message, columns.max(1));
    if lines.len() > MENU_MESSAGE_LINES {
        lines.truncate(MENU_MESSAGE_LINES);
        if let Some(last) = lines.last_mut() {
            let kept: String = last.chars().take(columns.saturating_sub(1)).collect();
            *last = format!("{kept}…");
        }
    }
    lines.join("\n")
}

/// Lays out and fills the current page; hidden while the menu is closed or the help is shown.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn draw(
    menu: Res<Menu>,
    options: Res<Options>,
    cameras: Query<&Camera, Or<(With<ShipCamera>, With<MapCamera>)>>,
    mut overlay: Single<&mut Node, With<Overlay>>,
    mut parts: Query<
        (&Part, &mut Node, Option<&mut Text>, Option<&mut TextFont>, Option<&mut TextColor>),
        (Without<Overlay>, Without<Button>, Without<Label>),
    >,
    mut cells: Query<
        (&Cell, &Interaction, &mut Node, &mut BackgroundColor, &mut BorderColor),
        // The buttons of the choice of ship are laid out by `ships`.
        (With<Button>, Without<Overlay>, Without<super::ships::Part>),
    >,
    mut labels: Query<(&Label, &mut Text, &mut TextFont, &mut TextColor), Without<Part>>,
) {
    let size = cameras.iter().find(|c| c.is_active).and_then(Camera::logical_viewport_size);
    let mut node = (**overlay).clone();
    // The choice of ship has a page of its own (`ships`).
    let open =
        menu.open && menu.help().is_none() && menu.trade().is_none() && menu.page() != Page::Ships;
    node.display = if open && size.is_some() { Display::Flex } else { Display::None };
    overlay.set_if_neq(node);
    let Some(window) = size.filter(|_| open) else { return };
    let screen = menu.screen(&options.settings);
    let extras: Vec<Vec<usize>> = screen
        .rows
        .iter()
        .map(|row| row.iter().skip(1).map(|i| i.label.chars().count()).collect())
        .collect();
    let size = f64::from(options.settings.ui_scale) / 100.0;
    let m =
        layout::menu([f64::from(window.x), f64::from(window.y)], size, &extras, screen.body.len());
    for (&part, mut node, label, font, tint) in &mut parts {
        let (area, wanted, size, color) = match part {
            Part::Panel => (m.panel, String::new(), 0.0, ICE),
            Part::Title => (m.title, screen.title.to_string(), m.title_font, TEAL),
            Part::Body => (m.body, screen.body.join("\n"), m.font, ICE),
            Part::Message => {
                let (message, problem) = menu.message();
                let text = message_text(message, fitting(m.message.size[0], m.font));
                (m.message, text, m.font, if problem { AMBER } else { TEAL })
            }
        };
        place(&mut node, Some(area));
        if part == Part::Panel {
            let mut new = node.clone();
            new.border_radius = BorderRadius::all(Val::Px((0.4 * m.font) as f32));
            node.set_if_neq(new);
        }
        if let (Some(mut label), Some(mut font), Some(mut tint)) = (label, font, tint) {
            write(&mut label, &mut font, &mut tint, &wanted, size, color);
        }
    }
    let (row, column) = menu.cursor();
    let at = |cell: &Cell| {
        let item = screen.rows.get(cell.0).and_then(|r| r.get(cell.1))?;
        Some((item, *m.rows.get(cell.0)?.get(cell.1)?))
    };
    for (cell, interaction, mut node, mut bg, mut border) in &mut cells {
        let found = at(cell);
        place(&mut node, found.map(|f| f.1));
        let Some((item, _)) = found else { continue };
        let mut new = node.clone();
        new.border_radius = BorderRadius::all(Val::Px((0.3 * m.font) as f32));
        node.set_if_neq(new);
        let on = item.action.is_some();
        let chosen = (row, column) == (cell.0, cell.1);
        let hover = on && *interaction != Interaction::None;
        let fill = if chosen && on {
            TEAL.with_alpha(0.1)
        } else if hover {
            ICE.with_alpha(0.06)
        } else {
            ICE.with_alpha(if on { 0.012 } else { 0.004 })
        };
        bg.set_if_neq(BackgroundColor(fill));
        let edge = if chosen { TEAL } else { ICE.with_alpha(if on { 0.3 } else { 0.08 }) };
        border.set_if_neq(BorderColor::all(edge));
    }
    for (label, mut text, mut font, mut tint) in &mut labels {
        let Some((item, area)) = at(&label.0) else { continue };
        let color = if item.action.is_some() { ICE } else { DIM.with_alpha(0.45) };
        // The narrow buttons are made for their text.
        let wanted = if label.0.1 == 0 {
            shortened(&item.label, fitting(area.size[0] - m.font, m.font))
        } else {
            item.label.clone()
        };
        write(&mut text, &mut font, &mut tint, &wanted, m.font, color);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lang::Lang;
    use mission::{
        menu::{Context, Menu as Pages, PLACES, Place},
        settings::Settings,
    };

    #[test]
    fn every_label_fits_in_both_languages() {
        let places = vec![Place::Empty; usize::from(PLACES) + 1];
        let pages = [
            Page::Main,
            Page::Save,
            Page::Load,
            Page::Settings,
            Page::Sound,
            Page::Delete(1),
            Page::Restart,
            Page::QuitFailed,
        ];
        for lang in Lang::ALL {
            lang::with(lang, || {
                for window in [[1280.0, 720.0], [640.0, 360.0]] {
                    for ui_scale in [80, 100, 140] {
                        let settings = Settings { ui_scale, ..Settings::default() };
                        let context = Context {
                            outage: true,
                            crashed: true,
                            waiting: false,
                            places: &places,
                            settings: &settings,
                        };
                        for page in pages {
                            let mut menu = Pages::default();
                            menu.open(page, &context);
                            check(&menu.screen(&context), window, ui_scale);
                        }
                    }
                }
            });
        }
    }

    fn check(screen: &mission::menu::Screen, window: [f64; 2], ui_scale: u16) {
        // Whatever exceeds the spawned cells would simply be missing.
        assert!(screen.rows.len() <= ROWS, "{} rows", screen.rows.len());
        assert!(screen.rows.iter().all(|row| row.len() <= COLUMNS));
        let extras: Vec<Vec<usize>> = screen
            .rows
            .iter()
            .map(|row| row.iter().skip(1).map(|i| i.label.chars().count()).collect())
            .collect();
        let size = f64::from(ui_scale) / 100.0;
        let m = layout::menu(window, size, &extras, screen.body.len());
        let width = |text: &str, font: f64| 0.6 * font * text.chars().count() as f64;
        assert!(width(screen.title, m.title_font) <= m.title.size[0], "{}", screen.title);
        for line in &screen.body {
            assert!(width(line, m.font) <= m.body.size[0] + 1.0, "{line} {window:?}");
        }
        for (row, areas) in screen.rows.iter().zip(&m.rows) {
            for (column, (item, area)) in row.iter().zip(areas).enumerate() {
                let room = if column == 0 { area.size[0] - m.font } else { area.size[0] };
                assert!(
                    item.label.chars().count() <= fitting(room, m.font),
                    "{} {window:?} {ui_scale}",
                    item.label
                );
            }
        }
    }
}
