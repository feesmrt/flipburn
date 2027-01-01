//! The switches autopilot, manual and coasting at the right edge of both views. What they show,
//! where they go and what a click does comes from `mission::modes`; here they are only drawn.
//!
//! In the frame chain of `main`: [`click`] after the keys (only while the menu is closed) and
//! [`update`] after every panel of the HUD, which it keeps clear of, and before the marks, which
//! keep clear of the switches. The map adds their places to its own areas (`map::panels`).

use crate::{
    Game, ScreenState,
    instruments::{Covered, DIM, GROUND, ICE, MapInset, Occupied, Power, TEAL},
    map::MapFrame,
    menu::{self, Menu, Options},
    perf::PerfPanel,
    ship_view::ShipCamera,
    ui::UiRoot,
};
use bevy::{prelude::*, text::FontSize};
use mission::{
    modes::{self, Kind, State},
    screen::{Rect, ViewKind},
};

/// Where the switches were drawn in the last frame; `None` while they are hidden.
#[derive(Resource, Default)]
pub struct Places(pub Option<[Rect; 3]>);

/// One switch.
#[derive(Component)]
pub struct Switch(usize);
/// Its label.
#[derive(Component)]
pub struct Label(usize);
/// Its key in the corner.
#[derive(Component)]
pub struct Key(usize);

/// Font size of the key relative to the label.
const KEY: f64 = 0.8;

/// Builds the three switches, hidden.
pub fn setup(mut commands: Commands) {
    for (i, kind) in Kind::ALL.into_iter().enumerate() {
        let node = Node {
            position_type: PositionType::Absolute,
            border: UiRect::all(Val::Px(1.0)),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            ..default()
        };
        let switch = commands
            .spawn((Button, node, BackgroundColor(GROUND), BorderColor::all(Color::NONE)))
            .insert((Visibility::Hidden, Switch(i), UiRoot))
            .id();
        commands.spawn((
            Text::new(""),
            TextFont::default(),
            TextColor(ICE),
            TextLayout::no_wrap(),
            Label(i),
            ChildOf(switch),
        ));
        let corner = Node {
            position_type: PositionType::Absolute,
            top: Val::Px(0.0),
            right: Val::Px(3.0),
            ..default()
        };
        commands.spawn((
            Text::new(kind.key().to_string()),
            TextFont::default(),
            TextColor(DIM),
            corner,
            Key(i),
            ChildOf(switch),
        ));
    }
}

/// A click on a switch leads into its mode.
pub fn click(
    buttons: Res<ButtonInput<MouseButton>>,
    window: Single<&Window>,
    places: Res<Places>,
    mut game: ResMut<Game>,
) {
    let Some(places) = places.0.filter(|_| buttons.just_pressed(MouseButton::Left)) else { return };
    let at = window.cursor_position().map(|p| [f64::from(p.x), f64::from(p.y)]);
    if let Some(kind) = at.and_then(|at| modes::hit(&places, at)) {
        modes::choose(game.voyage(), kind);
    }
}

/// Every frame: places the switches clear of the HUD, shows their state and adds them to the
/// areas that the marks keep clear of. Hidden docked, after a crash, without board power and
/// while the menu or the terminal is open.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn update(
    camera: Single<&Camera, With<ShipCamera>>,
    (screen, power, options, covered): (Res<ScreenState>, Res<Power>, Res<Options>, Res<Covered>),
    (inset, map): (Res<MapInset>, Res<MapFrame>),
    menu: Option<Res<Menu>>,
    perf: Single<(&ComputedNode, &Visibility), (With<PerfPanel>, Without<Switch>)>,
    mut game: ResMut<Game>,
    mut occupied: ResMut<Occupied>,
    mut places: ResMut<Places>,
    mut switches: Query<(
        &Switch,
        &mut Node,
        &mut Visibility,
        &mut BackgroundColor,
        &mut BorderColor,
        &Interaction,
    )>,
    mut labels: Query<(&Label, &mut Text, &mut TextFont, &mut TextColor), Without<Key>>,
    mut keys: Query<(&Key, &mut TextFont, &mut TextColor), Without<Label>>,
) {
    let chart = screen.0.view == ViewKind::Map;
    let shown = power.on && covered.0.is_none() && menu::closed(menu);
    let voyage = game.voyage();
    let states = modes::switches(voyage).filter(|_| shown);
    let window = camera.logical_viewport_size();
    let (Some(states), Some(window)) = (states, window) else {
        places.0 = None;
        for (_, _, mut visibility, ..) in &mut switches {
            visibility.set_if_neq(Visibility::Hidden);
        }
        return;
    };
    let l = options.layout([f64::from(window.x), f64::from(window.y)]);
    let (perf, shown_perf) = *perf;
    let below = if *shown_perf == Visibility::Hidden {
        0.0
    } else {
        10.0 + f64::from(perf.size.y * perf.inverse_scale_factor)
    };
    let mut taken = occupied.0.clone();
    if chart {
        // Of the ship view's instruments the map has none; its own panels are in `map`, which
        // also holds the switches of the last frame.
        taken.retain(|r| !modes::ship_only(&l, r));
        let last = places.0.unwrap_or([Rect { min: [0.0; 2], size: [0.0; 2] }; 3]);
        taken.extend(map.blocked.iter().filter(|r| !last.contains(r)));
    }
    let messages = if chart { l.window[1] - inset.0 - 8.0 } else { l.alerts_bottom() };
    let reserved = modes::reserved(&l, below, voyage.armed(), messages);
    places.0 = modes::arrange(&l, &taken, &reserved);
    occupied.0.extend(places.0.into_iter().flatten());

    let px = |v: f64| Val::Px(v as f32);
    for (&Switch(i), mut node, mut visibility, mut background, mut border, interaction) in
        &mut switches
    {
        let Some(r) = places.0.map(|p| p[i]) else {
            visibility.set_if_neq(Visibility::Hidden);
            continue;
        };
        visibility.set_if_neq(Visibility::Inherited);
        let mut new = node.clone();
        (new.left, new.top) = (px(r.min[0]), px(r.min[1]));
        (new.width, new.height) = (px(r.size[0]), px(r.size[1]));
        new.border_radius = BorderRadius::all(px(4.0 * l.scale));
        node.set_if_neq(new);
        let hover = *interaction != Interaction::None;
        let (fill, edge) = match states[i].state {
            State::Active => (TEAL.mix(&Color::BLACK, 0.72).with_alpha(0.94), TEAL),
            State::Available => (GROUND, ICE.with_alpha(if hover { 0.5 } else { 0.16 })),
            State::Blocked => (GROUND.with_alpha(0.45), ICE.with_alpha(0.03)),
        };
        background.set_if_neq(BackgroundColor(fill));
        border.set_if_neq(BorderColor::all(edge));
    }
    let Some(first) = places.0.map(|p| p[0]) else { return };
    let size = modes::font(&l, first);
    let ink = |state| match state {
        State::Active => ICE,
        State::Available => DIM,
        State::Blocked => DIM.with_alpha(0.3),
    };
    for (&Label(i), mut text, mut font, mut color) in &mut labels {
        let wanted = states[i].label.get();
        if text.0 != wanted {
            text.0 = wanted.into();
        }
        if font.font_size != FontSize::Px(size as f32) {
            font.font_size = FontSize::Px(size as f32);
        }
        color.set_if_neq(TextColor(ink(states[i].state)));
    }
    for (&Key(i), mut font, mut color) in &mut keys {
        let small = FontSize::Px((KEY * size) as f32);
        if font.font_size != small {
            font.font_size = small;
        }
        let faded = if states[i].state == State::Blocked { 0.25 } else { 0.8 };
        color.set_if_neq(TextColor(DIM.with_alpha(faded)));
    }
}
