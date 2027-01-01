//! The list of destinations that drops down from the line about the next leg at the top left. What
//! is in it, where it goes and what a click means is in `mission::picker`; here it is only drawn
//! and the mouse handed over.
//!
//! The line itself belongs to the HUD (`instruments`), which gives it the parts of [`button`]. In
//! the frame chain of `main`: [`mouse`] directly after the keys (only while the menu is closed),
//! before anything else that reads the mouse, and [`update`] after the HUD. Esc closes the list in
//! `menu::input`, which then leaves the pause menu shut.

use crate::{
    Game, ScreenState,
    instruments::{Covered, DIM, GROUND, ICE, TEAL},
    menu::{self, Menu, Options},
    ship_view::ShipCamera,
    ui::UiRoot,
};
use bevy::{
    input::mouse::AccumulatedMouseScroll,
    prelude::*,
    text::FontSize,
    ui::{FocusPolicy, UiGlobalTransform},
};
use mission::{
    DESTINATIONS, Destination,
    picker::{self, Entry, Group, Hit, List, Picker, Press},
    screen::Rect,
};

/// Lines of the list at most: a heading per group and every destination.
const LINES: usize = Group::ALL.len() + DESTINATIONS.len();
/// Real time after which the distances are written again, in s.
const REFRESH: f64 = 1.0;

/// Whether the list is open.
#[derive(Resource, Default)]
pub struct Dropdown(pub Picker);

/// The line about the next leg, which opens the list.
#[derive(Component)]
pub struct NextLine;
/// Behind the open list, over everything else: the HUD below does not feel a click there.
#[derive(Component)]
pub struct Backdrop;
/// The panel of the list.
#[derive(Component)]
pub struct Panel;
/// One line of it.
#[derive(Component)]
pub struct Line(usize);
/// A text of a line: the line and whether it stands on the right.
#[derive(Component)]
pub struct Cell(usize, bool);

/// What makes the line about the next leg look like a button.
pub fn button() -> impl Bundle {
    let node = Node {
        border: UiRect::all(Val::Px(1.0)),
        padding: UiRect::axes(Val::Px(5.0), Val::Px(1.0)),
        border_radius: BorderRadius::all(Val::Px(4.0)),
        ..default()
    };
    (NextLine, node, BackgroundColor(GROUND), BorderColor::all(ICE.with_alpha(0.3)))
}

/// The nodes of the button, as far as they are laid out.
type Lines<'w, 's> = Query<
    'w,
    's,
    (&'static ComputedNode, &'static UiGlobalTransform, &'static InheritedVisibility),
    With<NextLine>,
>;

/// Where the line stood in the last frame; `None` while it does not show.
fn place(lines: &Lines) -> Option<Rect> {
    let (node, transform, visible) = lines.iter().next()?;
    let factor = node.inverse_scale_factor;
    let size = node.size * factor;
    if !visible.get() || size.x <= 0.0 || size.y <= 0.0 {
        return None;
    }
    let min = transform.translation * factor - 0.5 * size;
    Some(Rect { min: [min.x.into(), min.y.into()], size: [size.x.into(), size.y.into()] })
}

/// The open list in a window of this size.
fn arrange(game: &mut Game, options: &Options, window: Vec2, button: Rect) -> (List, Vec<Entry>) {
    let window = [f64::from(window.x), f64::from(window.y)];
    let entries = picker::entries(game.voyage());
    let font = options.layout(window).font(11.0);
    (picker::arrange(window, button, font, &entries), entries)
}

/// Builds the list, hidden.
pub fn setup(mut commands: Commands) {
    let screen = Node {
        position_type: PositionType::Absolute,
        width: Val::Percent(100.0),
        height: Val::Percent(100.0),
        ..default()
    };
    commands
        .spawn((screen, FocusPolicy::Block, GlobalZIndex(19), Backdrop, UiRoot))
        .insert(Visibility::Hidden);
    let node = Node {
        position_type: PositionType::Absolute,
        border: UiRect::all(Val::Px(1.0)),
        border_radius: BorderRadius::all(Val::Px(6.0)),
        ..default()
    };
    let panel = commands
        .spawn((node, BackgroundColor(GROUND.with_alpha(1.0)), BorderColor::all(TEAL)))
        .insert((FocusPolicy::Block, GlobalZIndex(20), Visibility::Hidden, Panel, UiRoot))
        .id();
    for i in 0..LINES {
        let node = Node {
            position_type: PositionType::Absolute,
            justify_content: JustifyContent::SpaceBetween,
            align_items: AlignItems::Center,
            overflow: Overflow::clip(),
            ..default()
        };
        let line =
            commands.spawn((node, BackgroundColor(Color::NONE), Line(i), ChildOf(panel))).id();
        for right in [false, true] {
            commands.spawn((
                Text::new(""),
                TextFont::default(),
                TextColor(ICE),
                TextLayout::no_wrap(),
                Cell(i, right),
                ChildOf(line),
            ));
        }
    }
}

/// Every frame while the menu is closed: a click on the line opens and closes the list, one on a
/// row chooses. What the list takes, nothing behind it sees: neither the press nor the wheel.
/// Enter closes the list.
#[allow(clippy::too_many_arguments)]
pub fn mouse(
    keys: Res<ButtonInput<KeyCode>>,
    mut buttons: ResMut<ButtonInput<MouseButton>>,
    mut scroll: ResMut<AccumulatedMouseScroll>,
    window: Single<&Window>,
    camera: Single<&Camera, With<ShipCamera>>,
    (screen, options, covered): (Res<ScreenState>, Res<Options>, Res<Covered>),
    lines: Lines,
    mut dropdown: ResMut<Dropdown>,
    mut game: ResMut<Game>,
) {
    if keys.just_pressed(KeyCode::Enter) {
        dropdown.0.close();
    }
    let view = screen.0.view;
    let button = place(&lines).filter(|_| covered.0.is_none());
    dropdown.0.keep(button.is_some(), view);
    let (Some(button), Some(size), Some(at)) =
        (button, camera.logical_viewport_size(), window.cursor_position())
    else {
        return;
    };
    let list = dropdown.0.is_open().then(|| arrange(&mut game, &options, size, button).0);
    let hit = picker::hit(button, list.as_ref(), [at.x.into(), at.y.into()]);
    if hit != Hit::Outside {
        scroll.delta = Vec2::ZERO;
    }
    if !buttons.just_pressed(MouseButton::Left) {
        return;
    }
    match dropdown.0.press(hit, view) {
        Press::Pass => return,
        Press::Taken => {}
        Press::Choose(destination) => game.voyage().choose_destination(destination),
    }
    buttons.reset_all();
}

/// What the rows were last written for.
#[derive(Default)]
pub struct Written {
    age: f64,
    of: Option<(Destination, lang::Lang, Vec<Entry>)>,
}

/// Every frame: closes the list when it cannot be used, and draws it and its button.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn update(
    time: Res<Time<Real>>,
    window: Single<&Window>,
    camera: Single<&Camera, With<ShipCamera>>,
    (screen, options, covered): (Res<ScreenState>, Res<Options>, Res<Covered>),
    menu: Option<Res<Menu>>,
    lines: Lines,
    mut dropdown: ResMut<Dropdown>,
    mut game: ResMut<Game>,
    mut written: Local<Written>,
    mut button_look: Single<(&mut BackgroundColor, &mut BorderColor), With<NextLine>>,
    mut nodes: Query<
        (
            &mut Node,
            &mut Visibility,
            Option<&mut BackgroundColor>,
            Has<Backdrop>,
            Has<Panel>,
            Option<&Line>,
        ),
        (Or<(With<Backdrop>, With<Panel>, With<Line>)>, Without<NextLine>),
    >,
    mut texts: Query<(&Cell, &mut Text, &mut TextFont, &mut TextColor)>,
) {
    let button = place(&lines).filter(|_| covered.0.is_none() && menu::closed(menu));
    dropdown.0.keep(button.is_some(), screen.0.view);
    let at = window.cursor_position().map(|p| [f64::from(p.x), f64::from(p.y)]);
    let shown = match (button, camera.logical_viewport_size()) {
        (Some(button), Some(size)) if dropdown.0.is_open() => {
            Some((button, arrange(&mut game, &options, size, button)))
        }
        _ => None,
    };
    let over = button.zip(at).is_some_and(|(b, at)| picker::hit(b, None, at) == Hit::Button);
    let edge =
        if dropdown.0.is_open() { TEAL } else { ICE.with_alpha(if over { 0.7 } else { 0.3 }) };
    let (fill, border) = &mut *button_look;
    fill.set_if_neq(BackgroundColor(GROUND));
    border.set_if_neq(BorderColor::all(edge));

    let list = shown.as_ref().map(|(_, (list, _))| list);
    let hovered =
        shown.as_ref().zip(at).map(|((b, (list, _)), at)| picker::hit(*b, Some(list), at));
    let px = |v: f64| Val::Px(v as f32);
    let chosen = game.voyage().pending.destination;
    for (mut node, mut visibility, background, backdrop, panel, line) in &mut nodes {
        // The lines follow their panel.
        let wanted = match (list, line) {
            (Some(_), None) => Visibility::Visible,
            (Some(list), Some(&Line(i))) if i < list.lines.len() => Visibility::Inherited,
            _ => Visibility::Hidden,
        };
        visibility.set_if_neq(wanted);
        let Some(list) = list.filter(|_| !backdrop) else { continue };
        let mut new = node.clone();
        if panel {
            let r = list.panel;
            (new.left, new.top) = (px(r.min[0]), px(r.min[1]));
            (new.width, new.height) = (px(r.size[0]), px(r.size[1]));
        } else if let Some(&(entry, r)) = line.and_then(|l| list.lines.get(l.0)) {
            // Inside the border of the panel.
            let origin = list.panel.min.map(|v| v + 1.0);
            (new.left, new.top) = (px(r.min[0] - origin[0]), px(r.min[1] - origin[1]));
            (new.width, new.height) = (px(r.size[0] - 2.0), px(r.size[1]));
            new.padding = UiRect::axes(px(0.5 * list.font), Val::ZERO);
            if let Some(mut background) = background {
                let lit = match entry {
                    Entry::Row(d) if d == chosen => TEAL.mix(&Color::BLACK, 0.6),
                    Entry::Row(d) if hovered == Some(Hit::Row(d)) => ICE.with_alpha(0.12),
                    _ => Color::NONE,
                };
                background.set_if_neq(BackgroundColor(lit));
            }
        }
        node.set_if_neq(new);
    }

    let Some((_, (list, entries))) = shown else {
        written.of = None;
        return;
    };
    let key = (chosen, lang::current(), entries);
    written.age += time.delta_secs_f64();
    let stale = written.of.as_ref() != Some(&key) || written.age >= REFRESH;
    for (&Cell(i, right), mut text, mut font, mut color) in &mut texts {
        let Some(&(entry, _)) = list.lines.get(i) else { continue };
        let size = FontSize::Px(list.font as f32);
        if font.font_size != size {
            font.font_size = size;
        }
        let tint = match entry {
            Entry::Heading(_) => TEAL,
            Entry::Row(d) if !right || d == chosen => ICE,
            Entry::Row(_) => DIM,
        };
        color.set_if_neq(TextColor(tint));
        if !stale {
            continue;
        }
        let wanted = match (entry, right) {
            (Entry::Heading(group), false) => group.heading().get().into(),
            (Entry::Heading(_), true) => String::new(),
            (Entry::Row(d), false) => d.name(),
            (Entry::Row(d), true) => picker::note(game.voyage(), d),
        };
        if text.0 != wanted {
            text.0 = wanted;
        }
    }
    if stale {
        written.age = 0.0;
        written.of = Some(key);
    }
}
