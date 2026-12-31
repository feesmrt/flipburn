//! Draws the choice of ship before a new journey: one card per ship with its picture and what it
//! can do. Texts and layout are in `mission::shipyard`, keys and mouse go through the menu's state
//! machine (`mission::menu::Page::Ships`): the cards are the cells of its first row, "back" that of
//! its second.

use super::{Cell, Menu};
use crate::{
    instruments::{AMBER, DIM, GROUND, ICE, TEAL},
    map::MapCamera,
    ship_view::ShipCamera,
    ui::UiRoot,
};
use bevy::{prelude::*, text::FontSize, ui::FocusPolicy};
use mission::{
    menu::{Page, text, wrap},
    screen::Rect,
    shipyard::{self, SHIPS},
};

/// The dimmer that carries the page.
#[derive(Component)]
pub struct Sheet;

/// What a node of the page shows.
#[derive(Component, Clone, Copy, PartialEq)]
pub enum Part {
    Title,
    Hint,
    Message,
    Back,
    BackLabel,
    Card(usize),
    Name(usize),
    Picture(usize),
    /// Card, line.
    Label(usize, usize),
    Value(usize, usize),
    Sentence(usize),
}

fn absolute() -> Node {
    Node { position_type: PositionType::Absolute, ..default() }
}

fn words() -> impl Bundle {
    (Text::new(""), TextFont::default(), TextColor(ICE), TextLayout::no_wrap())
}

/// How the text of a part stands in its area.
#[derive(Clone, Copy)]
enum Side {
    Left,
    Centre,
    Right,
}

/// A node of text only takes the width of its text: it is moved to where it belongs (Fira Mono is
/// 0.6 of the font size wide).
fn stand(area: Rect, text: &str, font: f64, side: Side) -> Rect {
    let longest = text.lines().map(|l| l.chars().count()).max().unwrap_or(0);
    let spare = area.size[0] - 0.6 * font * longest as f64;
    let shift = match side {
        Side::Left => 0.0,
        Side::Centre => spare / 2.0,
        Side::Right => spare,
    };
    Rect {
        min: [area.min[0] + shift.max(0.0), area.min[1]],
        size: [area.size[0] - shift.max(0.0), area.size[1]],
    }
}

/// Spawns the page, hidden.
pub fn setup(mut commands: Commands, assets: Res<AssetServer>) {
    let full = Node {
        width: Val::Percent(100.0),
        height: Val::Percent(100.0),
        display: Display::None,
        ..absolute()
    };
    let sheet = commands
        .spawn((full, BackgroundColor(GROUND.with_alpha(1.0)), FocusPolicy::Block))
        .insert((Sheet, Interaction::default(), GlobalZIndex(101), UiRoot))
        .id();
    for part in [Part::Title, Part::Hint, Part::Message] {
        commands.spawn((words(), absolute(), part, ChildOf(sheet)));
    }
    let button = || Node { border: UiRect::all(Val::Px(1.0)), ..absolute() };
    let back = commands
        .spawn((Button, button(), BackgroundColor(Color::NONE), BorderColor::all(Color::NONE)))
        .insert((Cell(1, 0), Part::Back, ChildOf(sheet)))
        .id();
    commands.spawn((words(), absolute(), Part::BackLabel, ChildOf(back)));
    for (i, ship) in SHIPS.into_iter().enumerate() {
        commands
            .spawn((Button, button(), BackgroundColor(Color::NONE), BorderColor::all(Color::NONE)))
            .insert((Cell(0, i), Part::Card(i), ChildOf(sheet)));
        let picture = ImageNode::new(assets.load(format!("portraits/{}.png", ship.code())));
        // Above the card; clicks go through to it.
        commands.spawn((picture, absolute(), Part::Picture(i), FocusPolicy::Pass, ChildOf(sheet)));
        commands.spawn((words(), absolute(), Part::Name(i), ChildOf(sheet)));
        for line in 0..shipyard::FACTS {
            commands.spawn((words(), absolute(), Part::Label(i, line), ChildOf(sheet)));
            commands.spawn((words(), absolute(), Part::Value(i, line), ChildOf(sheet)));
        }
        commands.spawn((words(), absolute(), Part::Sentence(i), ChildOf(sheet)));
    }
}

/// Lays out and fills the page while the menu shows it.
#[allow(clippy::type_complexity)]
pub fn draw(
    menu: Res<Menu>,
    cameras: Query<&Camera, Or<(With<ShipCamera>, With<MapCamera>)>>,
    mut sheet: Single<&mut Node, With<Sheet>>,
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
        Without<Sheet>,
    >,
) {
    let window = cameras.iter().find(|c| c.is_active).and_then(Camera::logical_viewport_size);
    let shown = menu.open && menu.help().is_none() && menu.page() == Page::Ships;
    let mut node = (**sheet).clone();
    node.display = if shown && window.is_some() { Display::Flex } else { Display::None };
    sheet.set_if_neq(node);
    let Some(window) = window.filter(|_| shown) else { return };
    let layout = shipyard::page([f64::from(window.x), f64::from(window.y)]);
    let cards = SHIPS.map(shipyard::card);
    let chosen = menu.cursor();
    let font = layout.font;
    let px = |v: f64| Val::Px(v as f32);
    for (&part, mut node, words, size, color, background, edge, interaction) in &mut parts {
        let hover = interaction.is_some_and(|&i| i != Interaction::None);
        // Where it lies and, for words, what it says.
        let (area, wanted): (Rect, Option<(String, f64, Color)>) = match part {
            Part::Title => {
                let title = (shipyard::TITLE.get().into(), layout.title_font, TEAL);
                (layout.title, Some(title))
            }
            Part::Hint => (layout.hint, Some((shipyard::HINT.get().into(), font, DIM))),
            Part::Message => {
                let (message, problem) = menu.message();
                let tint = if problem { AMBER } else { TEAL };
                (layout.message, Some((message.into(), font, tint)))
            }
            Part::Back => (layout.back, None),
            Part::BackLabel => {
                // Inside the button.
                let area = Rect { min: [0.0, 0.85 * font], size: layout.back.size };
                (area, Some((text::BACK.get().into(), 1.15 * font, ICE)))
            }
            Part::Card(i) => (layout.cards[i].frame, None),
            Part::Name(i) => {
                let tint = if chosen == (0, i) { TEAL } else { ICE };
                (layout.cards[i].name, Some((cards[i].name.into(), layout.name_font, tint)))
            }
            Part::Picture(i) => (layout.cards[i].picture, None),
            Part::Label(i, line) => {
                let label = cards[i].facts[line].0.into();
                (layout.cards[i].facts[line], Some((label, font, DIM)))
            }
            Part::Value(i, line) => {
                let value = cards[i].facts[line].1.clone();
                (layout.cards[i].facts[line], Some((value, font, ICE)))
            }
            Part::Sentence(i) => {
                let lines = wrap(cards[i].sentence, shipyard::COLUMNS).join("\n");
                (layout.cards[i].sentence, Some((lines, font, ICE)))
            }
        };
        let area = match &wanted {
            Some((text, size, _)) => {
                let side = match part {
                    Part::Value(..) => Side::Right,
                    Part::Label(..) | Part::Name(_) | Part::Sentence(_) => Side::Left,
                    _ => Side::Centre,
                };
                stand(area, text, *size, side)
            }
            None => area,
        };
        let mut new = node.clone();
        (new.left, new.top) = (px(area.min[0]), px(area.min[1]));
        (new.width, new.height) = (px(area.size[0]), px(area.size[1]));
        new.border_radius = BorderRadius::all(px(0.5 * font));
        node.set_if_neq(new);
        if let (Some((wanted, size_px, tint)), Some(mut words), Some(mut size), Some(mut color)) =
            (wanted, words, size, color)
        {
            if words.0 != wanted {
                words.0 = wanted;
            }
            let size_px = FontSize::Px(size_px as f32);
            if size.font_size != size_px {
                size.font_size = size_px;
            }
            color.set_if_neq(TextColor(tint));
        }
        let cell = match part {
            Part::Card(i) => Some((0, i)),
            Part::Back => Some((1, 0)),
            _ => None,
        };
        let (Some(cell), Some(mut background), Some(mut edge)) = (cell, background, edge) else {
            continue;
        };
        let selected = chosen == cell;
        let fill = if selected {
            TEAL.with_alpha(0.035)
        } else if hover {
            ICE.with_alpha(0.05)
        } else {
            ICE.with_alpha(0.012)
        };
        background.set_if_neq(BackgroundColor(fill));
        let line = if selected { TEAL } else { ICE.with_alpha(0.2) };
        edge.set_if_neq(BorderColor::all(line));
    }
}
