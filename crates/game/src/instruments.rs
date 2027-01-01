//! The HUD: course lens, numbers, row of pointing aids and messages. Only drawing; values come from
//! `mission::hud` and `mission::lens`, the layout from `mission::layout`. The lens, the aid symbols
//! and the soft backdrops are drawn by the UI material `instruments.wgsl`.
//!
//! [`InstrumentPlugin`] registers the material and the resources [`Power`], [`Occupied`],
//! [`Covered`] and [`MapInset`]; [`setup`] runs at `Startup`; [`click`] (only while the menu is
//! closed) and then [`update`] run in the `Update` chain of `main`, before `ui::markers`, which
//! reads the areas [`update`] puts into `Occupied`.

use crate::{
    Game, ScreenState, ShipView, menu::Options, perf::PerfPanel, picker, ship_view::ShipCamera,
    ui::UiRoot,
};
use bevy::{
    asset::embedded_asset,
    prelude::*,
    render::render_resource::{AsBindGroup, ShaderType},
    shader::ShaderRef,
    text::{FontSize, LetterSpacing},
    ui_render::prelude::{MaterialNode, UiMaterial, UiMaterialPlugin},
};
use lang::{Text as Both, t};
use mission::{
    docking::{self, Closing, keys, view},
    hud::{self, Instruments, Severity},
    layout, lens,
    menu::text as menu_text,
    scene::CameraMode,
    screen::{Rect, ViewKind},
};
use sim::{Aim, Mode};

/// Embedded shader of the UI material.
const SHADER: &str = "embedded://game/instruments.wgsl";

/// Ice white, the main text colour of the HUD.
pub const ICE: Color = Color::srgb(0.863, 0.922, 0.949);
/// Dimmed text.
pub const DIM: Color = Color::srgb(0.70, 0.79, 0.84);
/// Accent: prograde, active, good.
pub const TEAL: Color = Color::srgb(0.310, 0.890, 0.757);
/// Warning and retrograde.
pub const AMBER: Color = Color::srgb(1.0, 0.690, 0.341);
/// Target direction.
const CORAL: Color = Color::srgb(1.0, 0.435, 0.569);
/// Critical.
pub const RED: Color = Color::srgb(1.0, 0.30, 0.37);
/// Normal and radial directions.
const VIOLET: Color = Color::srgb(0.561, 0.659, 1.0);
/// Dark translucent background of boxes.
pub const GROUND: Color = Color::srgba(0.027, 0.075, 0.102, 0.86);
/// The five buttons: direction, opposite direction (Shift) and their names.
const ASSISTS: [(Aim, Aim, [Both; 2]); layout::BUTTONS] = [
    (Aim::Prograde, Aim::Prograde, [PROGRADE, PROGRADE]),
    (Aim::Retrograde, Aim::Retrograde, [RETROGRADE, RETROGRADE]),
    (
        Aim::Target,
        Aim::AntiTarget,
        [Both::new("ZIEL", "TARGET"), Both::new("ZIEL WEG", "ANTITARGET")],
    ),
    (
        Aim::Normal,
        Aim::AntiNormal,
        [Both::new("NORMAL", "NORMAL"), Both::new("ANTINORMAL", "ANTINORMAL")],
    ),
    (
        Aim::RadialOut,
        Aim::RadialIn,
        [Both::new("RADIAL", "RADIAL"), Both::new("RADIAL IN", "RADIAL IN")],
    ),
];
/// Button name for prograde.
const PROGRADE: Both = Both::new("PROGRAD", "PROGRADE");
/// Button name for retrograde.
const RETROGRADE: Both = Both::new("RETROGRAD", "RETROGRADE");
/// Radius of the area of the docking cross and ring in design points; the key letters lie beyond.
const DOCK_DISC: f64 = 72.0;
/// The middle of the ring stays this close to the middle, so that it never reaches the letters.
const DOCK_RING_REACH: f32 = 52.0;
/// Radius of the ring of the angle error in design points.
const DOCK_RING: f64 = 20.0;
/// Distance of the key letters from the middle in design points.
const DOCK_KEY_AT: f64 = 88.0;
/// Seconds after the impact when the report appears; until then the picture belongs to the
/// explosion.
const REPORT_AFTER: f64 = 3.0;
/// Maximum number of messages at once.
const PILLS: usize = 6;

/// Colour of a direction, the same as in the shader.
pub fn color(aim: Aim) -> Color {
    match aim {
        Aim::Prograde => TEAL,
        Aim::Retrograde => AMBER,
        Aim::Target | Aim::AntiTarget => CORAL,
        _ => VIOLET,
    }
}

/// Index of the direction's symbol in the shader.
fn kind(aim: Aim) -> f32 {
    Aim::ALL.iter().position(|&a| a == aim).map_or(-1.0, |i| i as f32)
}

/// Uniforms of `instruments.wgsl`: `head` = (kind: 0 lens, 1 symbol, 2 backdrop, 3 docking
/// display; half width; symbol; opacity), `arcs` = (engine, throttle lever or negative, delta-v,
/// unused), `rings` = radii of the 10°, 30°, 90° rings and rim, `marks` = position, symbol
/// (negative: invisible) and opacity (2: active). Only for the docking display: `cross` =
/// position, tolerance radius, 1 if good; `ring` = position, radius, 1 if good; `notch` =
/// direction, unused; `heading` = position, symbol (negative: none), unused.
#[derive(Clone, Copy, Default, ShaderType)]
pub struct Params {
    head: Vec4,
    arcs: Vec4,
    rings: Vec4,
    marks: [Vec4; 8],
    cross: Vec4,
    ring: Vec4,
    notch: Vec4,
    heading: Vec4,
}

/// UI material of the HUD shapes.
#[derive(Asset, TypePath, AsBindGroup, Clone)]
pub struct Instrument {
    #[uniform(0)]
    params: Params,
}

impl UiMaterial for Instrument {
    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }
}

/// Embeds the shader and initialises the HUD resources.
pub struct InstrumentPlugin;

impl Plugin for InstrumentPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "instruments.wgsl");
        app.add_plugins(UiMaterialPlugin::<Instrument>::default())
            .init_resource::<Power>()
            .init_resource::<Occupied>()
            .init_resource::<Covered>()
            .init_resource::<MapInset>();
    }
}

/// Board power; off only in the learning mode.
#[derive(Resource)]
pub struct Power {
    /// Readouts and marks are there.
    pub on: bool,
    /// Brightness of the ship's lights, 0 to 1.
    pub lights: f32,
}

impl Default for Power {
    fn default() -> Self {
        Self { on: true, lights: 1.0 }
    }
}

/// Areas taken by the HUD in logical pixels; marks and names give way.
#[derive(Resource, Default)]
pub struct Occupied(pub Vec<Rect>);

/// How many pixels the panels of the map take at the bottom; messages stand above them.
#[derive(Resource, Default)]
pub struct MapInset(pub f64);

/// Area of the open board terminal and of the chat panel to its right: what would lie below gives
/// way or rests.
#[derive(Resource, Default)]
pub struct Covered(pub Option<Rect>, pub Option<Rect>);

/// Material node for a single direction symbol.
pub fn symbol(
    materials: &mut Assets<Instrument>,
    aim: Aim,
    alpha: f32,
) -> MaterialNode<Instrument> {
    let head = Vec4::new(1.0, 10.0, kind(aim), alpha);
    MaterialNode(materials.add(Instrument { params: Params { head, ..default() } }))
}

/// Root node of the whole HUD.
#[derive(Component)]
pub struct Root;

/// Type in design points: size, letter spacing and gap above.
#[derive(Component, Clone, Copy)]
pub struct Style {
    /// Font size.
    size: f32,
    /// Letter spacing.
    spacing: f32,
    /// Margin above.
    gap: f32,
}

/// Which value a HUD text shows.
#[derive(Component, Clone, Copy, PartialEq)]
pub enum Field {
    /// Date and time of the flight.
    Date,
    /// Time warp.
    Warp,
    /// Pause notice.
    Pause,
    /// Control mode and flight phase.
    Mode,
    /// Time to the braking burn and to the arrival, only on autopilot.
    Countdown,
    /// The flight selected next.
    Next,
    /// Solar arrays and battery, only while there is something to tell.
    Solar,
    /// Help key hint.
    Help,
    /// Text of the menu button.
    Menu,
    /// Destination name.
    TargetName,
    /// Distance to it.
    TargetDistance,
    /// Relative speed.
    TargetSpeed,
    /// Speed.
    Speed,
    /// What that speed is relative to.
    SpeedName,
    /// Engine thrust.
    Thrust,
    /// Label, with the throttle lever if it differs.
    ThrustName,
    /// Angle to the active aid.
    Angle,
    /// Rotation rate and hold state.
    Turn,
    /// Altitude in orbit.
    Height,
    /// Label with the body.
    HeightName,
    /// Remaining delta-v.
    DeltaV,
    /// Label with the propellant.
    DeltaVName,
    /// Lowest and highest point of the orbit.
    Low,
    /// Orbital period.
    Period,
    /// Degree label of the lens ring with this index.
    Ring(usize),
    /// Thruster key with this index in `keys::RIM`, on the rim of the docking display.
    Key(usize),
    /// Line 0 or 1 of the crash report.
    Destroyed(usize),
}

/// A group of HUD texts with its own place and backdrop.
#[derive(Component, Clone, Copy, PartialEq)]
pub enum Block {
    /// Date, mode, help and menu.
    TopLeft,
    /// Destination, top right.
    Target,
    /// Column left of the lens.
    Left,
    /// Column right of the lens.
    Right,
    /// Crash report.
    Destroyed,
}

/// The course lens node.
#[derive(Component)]
pub struct Lens;
/// The button to the pause menu next to "0: help"; it stays without power and after a crash.
#[derive(Component)]
pub struct MenuHint;
/// The other lines at the top left.
#[derive(Component)]
pub struct Detail;
/// Soft dark background behind a block.
#[derive(Component)]
pub struct Backdrop(Block);
/// Stack of messages.
#[derive(Component)]
pub struct Pills;
/// Message box with its index.
#[derive(Component)]
pub struct Pill(usize);
/// Button of a pointing aid, index into `ASSISTS`.
#[derive(Component)]
pub struct AssistButton(usize);
/// Symbol on that button.
#[derive(Component)]
pub struct AssistIcon(usize);
/// Name on that button.
#[derive(Component)]
pub struct AssistText(usize);
/// Key number on a button.
#[derive(Component)]
pub struct AssistKey;
/// A button shown beside DOCK while docking.
#[derive(Component, Clone, Copy, PartialEq)]
pub enum Switch {
    /// The hatch camera.
    Hatch,
    /// The arrows at the ship.
    Arrows,
    /// The player's docking program, in the free game of the story.
    Program,
}

impl Switch {
    /// Its place in the aiming bar and its key.
    fn place(self) -> (usize, &'static str) {
        match self {
            Self::Hatch => (layout::HATCH_BUTTON, "1"),
            Self::Arrows => (layout::ARROWS_BUTTON, "⇧G"),
            Self::Program => (layout::PROGRAM_BUTTON, "8"),
        }
    }
}

/// The words under the left speed; a click switches between orbit and station, as Comma does.
#[derive(Component)]
pub struct ReferenceButton;

/// The state of H behind the rotation or, while docking, the propellant; amber when off.
#[derive(Component)]
pub struct HoldNote;

/// Name on such a button.
#[derive(Component)]
pub struct SwitchText(Switch);

/// Absolutely positioned node.
fn absolute() -> Node {
    Node { position_type: PositionType::Absolute, ..default() }
}

/// Text shadow of the HUD.
fn shadow() -> TextShadow {
    TextShadow { offset: Vec2::splat(1.0), color: Color::srgba(0.0, 0.0, 0.0, 0.85) }
}

/// Bundle of a HUD text; content and size are set by [`update`].
fn text(label: Field, size: f32, spacing: f32, gap: f32, color: Color) -> impl Bundle {
    (
        Text::new(""),
        TextFont::default(),
        LetterSpacing::default(),
        TextColor(color),
        TextLayout::no_wrap(),
        shadow(),
        Node::default(),
        Style { size, spacing, gap },
        label,
    )
}

/// Absolute flex column.
fn column(align: AlignItems) -> Node {
    Node { flex_direction: FlexDirection::Column, align_items: align, ..absolute() }
}

/// Builds the whole HUD tree, initially without positions.
pub fn setup(mut commands: Commands, mut materials: ResMut<Assets<Instrument>>) {
    use Field as L;
    let screen = Node { width: Val::Percent(100.0), height: Val::Percent(100.0), ..absolute() };
    let root = commands.spawn((screen, Visibility::Hidden, Root, UiRoot)).id();

    // First the backdrops, everything else above them.
    for block in [Block::TopLeft, Block::Target, Block::Left, Block::Right, Block::Destroyed] {
        let head = Vec4::new(2.0, 1.0, 0.0, 0.8);
        let material = materials.add(Instrument { params: Params { head, ..default() } });
        commands.spawn((MaterialNode(material), absolute(), Backdrop(block), ChildOf(root)));
    }
    let lens = materials.add(Instrument { params: Params::default() });
    commands.spawn((MaterialNode(lens), absolute(), Lens, ChildOf(root)));
    for (i, _) in lens::RINGS.iter().enumerate() {
        commands.spawn((text(L::Ring(i), 8.5, 0.0, 0.0, DIM), ChildOf(root))).insert(absolute());
    }

    for (i, _) in keys::RIM.iter().enumerate() {
        commands.spawn((text(L::Key(i), 13.0, 0.0, 0.0, DIM), ChildOf(root))).insert(absolute());
    }

    // Top left block: date, warp, pause, mode, next flight, help and menu button.
    let block =
        |commands: &mut Commands, block, node| commands.spawn((node, block, ChildOf(root))).id();
    let top = block(&mut commands, Block::TopLeft, column(AlignItems::FlexStart));
    let row = Node { column_gap: Val::Px(12.0), ..default() };
    let row = commands.spawn((row, Detail, ChildOf(top))).id();
    for (label, color) in [(L::Date, ICE), (L::Warp, TEAL), (L::Pause, AMBER)] {
        commands.spawn((text(label, 15.0, 0.0, 0.0, color), ChildOf(row)));
    }
    commands.spawn((text(L::Mode, 12.0, 1.5, 4.0, DIM), Detail, ChildOf(top)));
    commands.spawn((text(L::Countdown, 12.0, 0.0, 4.0, ICE), Detail, ChildOf(top)));
    let next = commands.spawn((text(L::Next, 11.0, 0.0, 9.0, DIM), Detail, ChildOf(top))).id();
    commands.entity(next).insert(picker::button());
    commands.spawn((text(L::Solar, 11.0, 0.0, 5.0, DIM), Detail, ChildOf(top)));
    let row = Node { column_gap: Val::Px(12.0), align_items: AlignItems::FlexEnd, ..default() };
    let row = commands.spawn((row, ChildOf(top))).id();
    commands.spawn((text(L::Help, 10.0, 0.0, 3.0, DIM.with_alpha(0.7)), Detail, ChildOf(row)));
    let node = Node { border: UiRect::all(Val::Px(1.0)), ..default() };
    let button = commands
        .spawn((Button, node, BackgroundColor(Color::NONE), BorderColor::all(Color::NONE)))
        .insert((MenuHint, ChildOf(row)))
        .id();
    commands.spawn((text(L::Menu, 10.0, 0.0, 0.0, DIM.with_alpha(0.7)), ChildOf(button)));

    // Destination block.
    let target = block(&mut commands, Block::Target, column(AlignItems::FlexEnd));
    commands.spawn((text(L::TargetName, 12.0, 1.5, 0.0, CORAL), ChildOf(target)));
    commands.spawn((text(L::TargetDistance, 18.0, 0.0, 4.0, ICE), ChildOf(target)));
    commands.spawn((text(L::TargetSpeed, 12.5, 0.0, 2.0, DIM), ChildOf(target)));

    let left = block(&mut commands, Block::Left, column(AlignItems::FlexEnd));
    let right = block(&mut commands, Block::Right, column(AlignItems::FlexStart));
    // Both columns have the same rows so that they correspond.
    for (parent, [big, big_name, value, name, first, second]) in [
        (left, [L::Speed, L::SpeedName, L::Thrust, L::ThrustName, L::Angle, L::Turn]),
        (right, [L::Height, L::HeightName, L::DeltaV, L::DeltaVName, L::Low, L::Period]),
    ] {
        for (label, size, spacing, gap, color) in [
            (big, 24.0, 0.0, 0.0, ICE),
            (big_name, 10.5, 1.4, 0.0, DIM),
            (value, 20.0, 0.0, 12.0, ICE),
            (name, 10.5, 1.4, 0.0, DIM),
            (first, 13.0, 0.0, 25.0, ICE),
            (second, 11.5, 0.0, 2.0, DIM),
        ] {
            let mut entity =
                commands.spawn((text(label, size, spacing, gap, color), ChildOf(parent)));
            if matches!(label, L::Turn | L::Low) {
                entity.with_child((
                    TextSpan::new(""),
                    TextFont::default(),
                    TextColor(DIM),
                    HoldNote,
                ));
            }
            if label == L::SpeedName {
                entity.insert((Button, ReferenceButton));
            }
        }
    }

    let destroyed = block(&mut commands, Block::Destroyed, column(AlignItems::Center));
    commands.spawn((text(L::Destroyed(0), 24.0, 0.0, 0.0, RED), ChildOf(destroyed)));
    commands.spawn((text(L::Destroyed(1), 13.0, 1.0, 8.0, ICE), ChildOf(destroyed)));

    // Buttons of the pointing aids with symbol, name and key number.
    for (index, _) in ASSISTS.iter().enumerate() {
        let node = Node { border: UiRect::all(Val::Px(1.0)), ..absolute() };
        let button = commands
            .spawn((Button, node, BackgroundColor(GROUND), BorderColor::all(Color::NONE)))
            .insert((AssistButton(index), ChildOf(root)))
            .id();
        let icon = symbol(&mut materials, ASSISTS[index].0, 1.0);
        commands.spawn((icon, absolute(), AssistIcon(index), ChildOf(button)));
        for (key, size) in [(false, 10.5), (true, 8.5)] {
            let mut entity = commands.spawn((
                Text::new(if key { (index + 5).to_string() } else { String::new() }),
                TextFont::default(),
                LetterSpacing::default(),
                TextColor(DIM),
                TextLayout::no_wrap(),
                absolute(),
                Style { size, spacing: 0.4, gap: 0.0 },
                ChildOf(button),
            ));
            if key {
                entity.insert(AssistKey);
            } else {
                entity.insert(AssistText(index));
            }
        }
    }

    // The buttons of the hatch camera and of the arrows, each with its name and key.
    for switch in [Switch::Hatch, Switch::Arrows, Switch::Program] {
        let node = Node { border: UiRect::all(Val::Px(1.0)), ..absolute() };
        let button = commands
            .spawn((Button, node, BackgroundColor(GROUND), BorderColor::all(Color::NONE)))
            .insert((switch, ChildOf(root)))
            .id();
        for (key, size) in [(false, 10.5), (true, 8.5)] {
            let mut entity = commands.spawn((
                Text::new(if key { switch.place().1 } else { "" }),
                TextFont::default(),
                LetterSpacing::default(),
                TextColor(DIM),
                TextLayout::no_wrap(),
                absolute(),
                Style { size, spacing: 0.4, gap: 0.0 },
                ChildOf(button),
            ));
            if key {
                entity.insert(AssistKey);
            } else {
                entity.insert(SwitchText(switch));
            }
        }
    }

    // Messages stack above the lens.
    let stack =
        Node { width: Val::Percent(100.0), row_gap: Val::Px(6.0), ..column(AlignItems::Center) };
    let stack = commands.spawn((stack, Pills, ChildOf(root))).id();
    for index in 0..PILLS {
        let node = Node {
            border: UiRect::all(Val::Px(1.0)),
            border_radius: BorderRadius::all(Val::Px(4.0)),
            padding: UiRect::axes(Val::Px(12.0), Val::Px(4.0)),
            max_width: Val::Percent(94.0),
            ..default()
        };
        let pill = commands
            .spawn((node, BackgroundColor(GROUND), BorderColor::all(Color::NONE), ChildOf(stack)))
            .insert(Pill(index))
            .id();
        commands.spawn((
            Text::new(""),
            TextFont::default(),
            LetterSpacing::default(),
            TextColor(ICE),
            TextLayout::justify(Justify::Center),
            Style { size: 14.0, spacing: 0.0, gap: 0.0 },
            ChildOf(pill),
        ));
    }
}

/// Writes the state of H, which decides whether the ship stops turning (and while docking moving)
/// by itself. Runs after [`update`], which sets the text before it.
pub fn hold_note(
    mut game: ResMut<Game>,
    lines: Query<(&Field, &TextFont, &TextColor), Without<HoldNote>>,
    mut notes: Query<(&mut TextSpan, &mut TextFont, &mut TextColor, &ChildOf), With<HoldNote>>,
) {
    let instruments = hud::instruments(game.voyage());
    for (mut span, mut font, mut color, line) in &mut notes {
        let Ok((&field, of_line, tint)) = lines.get(line.parent()) else { continue };
        let note = match (field, &instruments.docking) {
            (Field::Low, Some(d)) => Some((d.braking, d.braking_on)),
            (Field::Turn, None) => instruments.hold_note.map(|n| (n, instruments.hold)),
            _ => None,
        };
        let (wanted, on) = note.map_or((String::new(), true), |(n, on)| (format!(" · {n}"), on));
        if span.0 != wanted {
            span.0 = wanted;
        }
        color.set_if_neq(if on { *tint } else { TextColor(AMBER) });
        if font.font_size != of_line.font_size {
            *font = of_line.clone();
        }
    }
}

/// A click acts like the key, with Shift on the opposite direction.
pub fn click(
    keys: Res<ButtonInput<KeyCode>>,
    buttons: Query<(&Interaction, &AssistButton), Changed<Interaction>>,
    switches: Query<(&Interaction, &Switch), Changed<Interaction>>,
    references: Query<&Interaction, (With<ReferenceButton>, Changed<Interaction>)>,
    mut game: ResMut<Game>,
    mut ship: ResMut<ShipView>,
    mut options: ResMut<Options>,
) {
    for (_, &switch) in switches.iter().filter(|s| *s.0 == Interaction::Pressed) {
        match switch {
            Switch::Hatch if game.voyage().approach().is_some() => {
                ship.mode = view::toggle_hatch(ship.mode);
            }
            Switch::Arrows if keys::switchable(game.voyage(), ship.mode) => {
                options.change(|s| s.arrows = !s.arrows);
            }
            Switch::Program => game.voyage().toggle_program(),
            Switch::Hatch | Switch::Arrows => {}
        }
    }
    // Where nothing can be switched, the words are only words.
    if references.iter().any(|i| *i == Interaction::Pressed) && game.voyage().switchable() {
        game.voyage().toggle_reference();
    }
    let shift = keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight);
    for (interaction, &AssistButton(index)) in &buttons {
        if *interaction == Interaction::Pressed {
            let (aim, opposite, _) = ASSISTS[index];
            let voyage = game.voyage();
            // While docking Shift means full force and does not turn the aids around.
            let other = shift && voyage.docking().is_none();
            voyage.aim(if other { opposite } else { aim });
        }
    }
}

/// Content and colour of the texts that the docking display replaces; `None` for all others.
fn docking_content(label: Field, d: &docking::Display) -> Option<(String, Option<Color>)> {
    use Field as L;
    let good = |good: bool| if good { TEAL } else { ICE };
    let (text, color) = match label {
        L::Speed => (
            &d.closing,
            Some(match d.closing_kind {
                Closing::Safe => ICE,
                Closing::Brake => AMBER,
                Closing::Collision => RED,
            }),
        ),
        L::SpeedName => (&d.closing_name, None),
        L::Thrust => (&d.offset, Some(good(d.cross_good))),
        L::ThrustName => (&d.offset_name, None),
        L::Angle => (&d.angle, Some(good(d.ring_good))),
        L::Turn => (&d.align, None),
        L::Height => (&d.distance, Some(ICE)),
        L::HeightName => (&d.distance_name, None),
        L::DeltaV => (&d.drift, None),
        L::DeltaVName => (&d.drift_name, None),
        L::Low => (&d.propellant, None),
        L::Period => (&d.approach, None),
        L::Key(n) => {
            let color = if d.keys[n] { ICE } else { DIM.with_alpha(0.4) };
            return Some((keys::RIM[n].letter().into(), Some(color)));
        }
        _ => return None,
    };
    Some((text.clone(), color))
}

/// Content and colour of a text; `None` keeps the colour.
fn content(label: Field, i: &Instruments, mode: Mode) -> (String, Option<Color>) {
    use Field as L;
    if let Some(shown) = i.docking.as_ref().and_then(|d| docking_content(label, d)) {
        return shown;
    }
    let orbit = i.orbit.as_ref();
    let assist = i.assist.as_ref();
    let text = match label {
        L::Date => i.date.clone(),
        L::Warp => i.warp.clone(),
        L::Pause if i.paused => t!("PAUSE", "PAUSED").into(),
        L::Mode => match i.phase {
            Some(phase) => format!("{} · {phase}", i.mode).to_uppercase(),
            None => i.mode.to_uppercase(),
        },
        L::Countdown => i.countdown.clone().unwrap_or_default(),
        L::Solar => match &i.solar {
            Some((line, low)) => return (line.clone(), Some(if *low { AMBER } else { DIM })),
            None => String::new(),
        },
        L::Next => {
            let tint = if i.next_flight_short { RED } else { DIM };
            return (i.next_flight.clone(), Some(tint));
        }
        L::Help => t!("0: Hilfe", "0: help").into(),
        L::Menu => menu_text::HINT.get().into(),
        L::TargetName => {
            let name = i.target.name.to_uppercase();
            t!(format!("ZIEL  {name}"), format!("TARGET  {name}"))
        }
        L::TargetDistance => i.target.distance.clone(),
        L::TargetSpeed => {
            t!(format!("{} relativ", i.target.speed), format!("{} relative", i.target.speed))
        }
        L::Speed => return (i.speed.clone(), Some(ICE)),
        L::SpeedName if i.speed_switch => format!("{}  [,]", i.speed_label.to_uppercase()),
        L::SpeedName => i.speed_label.to_uppercase(),
        L::Thrust => return (i.engine.text.clone(), Some(ICE)),
        L::ThrustName if mode == Mode::Manual && i.engine != i.throttle => {
            t!(
                format!("SCHUB · REGLER {}", i.throttle.text),
                format!("THRUST · THROTTLE {}", i.throttle.text)
            )
        }
        L::ThrustName => {
            let name = t!("SCHUB", "THRUST");
            i.thrust.as_ref().map_or_else(|| name.into(), |g| format!("{name} · {g}"))
        }
        L::Angle => {
            return match assist {
                Some(a) => (a.angle.clone(), Some(color(a.aim))),
                None => (String::new(), None),
            };
        }
        L::Turn => match assist.and_then(|a| a.remaining.as_ref()) {
            Some(left) => format!("{} · {left}", i.rotation),
            None => i.rotation.clone(),
        },
        L::Height => {
            return (orbit.map(|o| o.altitude.clone()).unwrap_or_default(), Some(ICE));
        }
        L::HeightName => {
            let body = |o: &hud::OrbitInfo| o.body.to_uppercase();
            orbit
                .map(|o| t!(format!("HÖHE · {}", body(o)), format!("ALTITUDE · {}", body(o))))
                .unwrap_or_default()
        }
        L::DeltaV => i.delta_v.text.clone(),
        L::DeltaVName => format!("DELTA-V · {}", i.propellant.text),
        L::Low => orbit
            .map(|o| match &o.apoapsis {
                Some(high) => t!(
                    format!("tief {} · hoch {high}", o.periapsis),
                    format!("low {} · high {high}", o.periapsis)
                ),
                None => t!(format!("tief {}", o.periapsis), format!("low {}", o.periapsis)),
            })
            .unwrap_or_default(),
        L::Period => orbit
            .map(|o| match o.apoapsis {
                Some(_) => t!(format!("Umlauf {}", o.period), format!("Period {}", o.period)),
                None => o.period.clone(),
            })
            .unwrap_or_default(),
        L::Ring(n) => format!("{:.0}°", lens::RINGS[n]),
        L::Destroyed(n) => {
            let line = i.destroyed.as_ref().map(|d| d[n].clone()).unwrap_or_default();
            line.replace("    ", " · ")
        }
        L::Pause | L::Key(_) => String::new(),
    };
    (text, None)
}

/// Sets position and optionally size, only on change.
fn place(node: &mut Mut<Node>, min: [f64; 2], size: Option<[f64; 2]>) {
    let px = |v: f64| Val::Px(v as f32);
    let mut new = (**node).clone();
    (new.left, new.top) = (px(min[0]), px(min[1]));
    if let Some([w, h]) = size {
        (new.width, new.height) = (px(w), px(h));
    }
    node.set_if_neq(new);
}

/// Every frame: fills all texts, positions all nodes from `mission::layout`, sets the lens uniforms
/// and publishes the covered areas in `Occupied`.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn update(
    time: Res<Time<Real>>,
    keys: Res<ButtonInput<KeyCode>>,
    screen: Res<ScreenState>,
    mut game: ResMut<Game>,
    camera: Single<&Camera, With<ShipCamera>>,
    perf: Single<(&ComputedNode, &Visibility), (With<PerfPanel>, Without<Root>)>,
    (mut occupied, covered, power, options, inset, ship): (
        ResMut<Occupied>,
        Res<Covered>,
        Res<Power>,
        Res<Options>,
        Res<MapInset>,
        Res<ShipView>,
    ),
    mut materials: ResMut<Assets<Instrument>>,
    mut root: Single<&mut Visibility, With<Root>>,
    mut texts: Query<(
        &Style,
        Option<&Field>,
        &mut Text,
        &mut TextFont,
        &mut LetterSpacing,
        &mut TextColor,
        &mut Node,
        Option<&ChildOf>,
        Has<Detail>,
    )>,
    mut parts: Query<
        (
            &mut Node,
            Option<&Block>,
            Option<&Backdrop>,
            Option<&Lens>,
            Option<&AssistButton>,
            Option<&AssistIcon>,
            Option<&Pills>,
            Option<&Pill>,
            Option<&mut BackgroundColor>,
            Option<&mut BorderColor>,
            Option<&MaterialNode<Instrument>>,
            (Has<Detail>, Option<&Interaction>, Has<MenuHint>, Option<&Switch>),
        ),
        Without<Style>,
    >,
    assist_texts: Query<(Option<&AssistText>, Option<&AssistKey>, Option<&SwitchText>)>,
    entities: Query<Entity, With<Style>>,
    pills: Query<&Pill>,
) {
    // In the map, date, destination and messages remain.
    let chart = screen.0.view == ViewKind::Map;
    root.set_if_neq(Visibility::Inherited);
    occupied.0.clear();
    let Some(window) = camera.logical_viewport_size() else { return };
    let l = options.layout([f64::from(window.x), f64::from(window.y)]);
    let s = l.scale;
    let voyage = game.voyage();
    let i = hud::instruments(voyage);
    let destination_chosen = voyage.pending.destination;
    let mode = voyage.mode();
    let marks = voyage.marks();
    let free = matches!(mode, Mode::Manual | Mode::Coast)
        && voyage.crash().is_none()
        && !voyage.is_replanning();
    let crash = voyage.crash().map(|c| c.since);
    let active = voyage.assist().map(|a| a.aim);
    // Failed pointing aids are visibly dimmed.
    let locked = voyage.systems().is_some_and(|s| !s.aim);
    let shift = keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight);
    let dock = i.docking.as_ref();
    // On the way in only 7 aims, and the hatch camera has its button beside it.
    let approach = voyage.approach().is_some();
    let in_hatch = ship.mode == CameraMode::Hatch;
    let program_button = voyage.program_possible();
    // In the hatch view there are no arrows, so their button is not lit there.
    let arrows = options.settings.arrows && !in_hatch;
    let switched_on = |switch| match switch {
        Switch::Hatch => in_hatch,
        Switch::Arrows => arrows,
        Switch::Program => voyage.program_flying(),
    };
    // While docking Shift means full force and the target aid lines the ship up with the port.
    let shown_aim = |index: usize| {
        let (aim, opposite, names) = ASSISTS[index];
        if let Some(d) = dock.filter(|_| aim == Aim::Target) {
            return (aim, d.button);
        }
        let other = opposite != aim && (active == Some(opposite) || shift && dock.is_none());
        if other { (opposite, names[1].get()) } else { (aim, names[0].get()) }
    };
    let aligned = voyage.dock_aligned();
    let lit_aim = |aim: Aim| active == Some(aim) || aim == Aim::Target && aligned;

    // The performance display sits at the top right, the target block moves below it.
    let (node, visibility) = *perf;
    let panel = (*visibility != Visibility::Hidden).then(|| {
        let [width, height] = (node.size * node.inverse_scale_factor).to_array().map(f64::from);
        Rect { min: [f64::from(window.x) - 10.0 - width, 10.0], size: [width, height] }
    });
    let below = panel.map_or(0.0, |p| p.min[1] + p.size[1]);
    let pill_texts: Vec<(String, Option<Severity>)> = i
        .alerts
        .iter()
        .map(|a| (a.text.clone(), Some(a.severity)))
        .chain(i.hints.iter().map(|h| (h.clone(), None)))
        .take(PILLS)
        .collect();
    // Docked, a panel (`dock_panel`) takes the place of lens, columns and aiming bar.
    let docked =
        docking::panel(voyage).filter(|_| !chart && power.on).map(|p| l.dock_panel(p.rows.len()));
    occupied.0 = match &docked {
        Some(d) => l.blocked_docked(below, pill_texts.len(), d),
        None if approach => l.blocked_docking(below, pill_texts.len()),
        None => l.blocked(below, pill_texts.len()),
    };
    occupied.0.extend(panel);
    occupied.0.extend(covered.1);
    if let Some(desk) = covered.0 {
        occupied.0.push(desk);
    } else if voyage.attitude_failed() && voyage.crash().is_none() {
        occupied.0.push(l.board());
    }
    // Where the terminal ends; messages and crash report start there.
    let clear = covered.0.map_or(0.0, |c| c.min[0] + c.size[0]);
    let pulse = 0.5 + 0.5 * (time.elapsed_secs() * 3.5).sin();

    // After the impact only the report remains.
    let details = crash.is_none() && power.on;
    let detail = if details { Display::Flex } else { Display::None };
    // After the impact only the report remains.
    let display = |block: Option<Block>| {
        let under = |c: Rect| c.overlaps(&l.columns()[0]);
        let on = match block {
            Some(Block::Left | Block::Right) if chart || docked.is_some() => false,
            Some(Block::Left) if covered.0.is_some_and(under) => false,
            Some(Block::Destroyed) => crash.is_some_and(|t| t >= REPORT_AFTER),
            // It carries the menu button; its lines vanish one by one.
            Some(Block::TopLeft) => true,
            _ => crash.is_none() && power.on,
        };
        if on { Display::Flex } else { Display::None }
    };
    // Without power lens and aid row are missing too, messages stay.
    let lit = if power.on && !chart && docked.is_none() { display(None) } else { Display::None };
    let rect_of = |block: Block| -> Rect {
        let [left, right] = l.columns();
        match block {
            Block::TopLeft => l.top_left(),
            Block::Target => l.target(below),
            Block::Left => left,
            Block::Right => right,
            Block::Destroyed => {
                let w = (l.window[0] - clear).min(720.0 * s);
                let min = [(0.5 * (l.window[0] - w)).max(clear), 0.8 * l.window[1]];
                Rect { min, size: [w, 72.0 * s] }
            }
        }
    };

    for (
        mut node,
        block,
        backdrop,
        lens_node,
        button,
        icon,
        stack,
        pill,
        bg,
        border,
        material,
        own,
    ) in &mut parts
    {
        let (is_detail, interaction, hint, switch) = own;
        if let Some(&switch) = switch {
            let r = l.button(switch.place().0);
            place(&mut node, r.min, Some(r.size));
            let mut new = node.clone();
            new.border_radius = BorderRadius::all(Val::Px((4.0 * s) as f32));
            let there = approach && (switch != Switch::Program || program_button);
            new.display = if there { lit } else { Display::None };
            node.set_if_neq(new);
            let hover = interaction.is_some_and(|&i| i != Interaction::None);
            let on = switched_on(switch);
            if let Some(mut bg) = bg {
                bg.0 = if on { TEAL.mix(&Color::BLACK, 0.72).with_alpha(0.94) } else { GROUND };
            }
            if let Some(mut border) = border {
                let edge = if hover { 0.5 } else { 0.16 };
                *border = BorderColor::all(if on { TEAL } else { ICE.with_alpha(edge) });
            }
        } else if is_detail {
            let mut new = node.clone();
            new.display = detail;
            node.set_if_neq(new);
        } else if hint {
            let mut new = node.clone();
            new.padding = UiRect::axes(Val::Px((5.0 * s) as f32), Val::Px(0.0));
            new.border_radius = BorderRadius::all(Val::Px((3.0 * s) as f32));
            node.set_if_neq(new);
            let hover = interaction.is_some_and(|&i| i != Interaction::None);
            if let Some(mut bg) = bg {
                bg.0 = if hover { ICE.with_alpha(0.16) } else { GROUND.with_alpha(0.5) };
            }
            if let Some(mut border) = border {
                *border = BorderColor::all(ICE.with_alpha(0.25));
            }
        } else if let Some(&block) = block {
            let r = rect_of(block);
            let mut new = node.clone();
            new.display = display(Some(block));
            // The top left block is as tall as its lines: in small windows the smallest font
            // outgrows the design height, and the lines would run into each other.
            let fixed = block != Block::TopLeft;
            if !fixed {
                (new.width, new.height) = (Val::Px(r.size[0] as f32), Val::Auto);
            }
            node.set_if_neq(new);
            place(&mut node, r.min, fixed.then_some(r.size));
        } else if let Some(&Backdrop(block)) = backdrop {
            let r = rect_of(block);
            let grow = [0.2 * r.size[0], 0.3 * r.size[1]];
            let mut new = node.clone();
            new.display = if block == Block::TopLeft { detail } else { display(Some(block)) };
            node.set_if_neq(new);
            let min = [r.min[0] - grow[0], r.min[1] - grow[1]];
            place(&mut node, min, Some([r.size[0] + 2.0 * grow[0], r.size[1] + 2.0 * grow[1]]));
        } else if lens_node.is_some() {
            let half = layout::HALF * s;
            let mut new = node.clone();
            new.display = lit;
            node.set_if_neq(new);
            place(&mut node, l.at(-layout::HALF, -layout::HALF), Some([2.0 * half, 2.0 * half]));
            let Some(mut material) = material.and_then(|m| materials.get_mut(&m.0)) else {
                continue;
            };
            let radius = |deg: f64| (layout::LENS * lens::radius(deg.to_radians())) as f32;
            let [a, b, c] = lens::RINGS.map(radius);
            let params = &mut material.params;
            params.head = Vec4::new(0.0, layout::HALF as f32, 0.0, 1.0);
            let lever = if mode == Mode::Manual && i.destroyed.is_none() && dock.is_none() {
                i.throttle.share as f32
            } else {
                -1.0
            };
            params.arcs = Vec4::new(i.engine.share as f32, lever, i.delta_v.share as f32, 0.0);
            params.rings = Vec4::new(a, b, c, layout::LENS as f32);
            params.marks = marks.map(|m| {
                let [x, y] = m.pos.map(|v| (v * layout::LENS) as f32);
                let alpha = match (m.active, m.covered) {
                    (true, _) => 2.0,
                    (false, true) => 0.4,
                    (false, false) => 1.0,
                };
                Vec4::new(x, -y, if m.visible { kind(m.aim) } else { -1.0 }, alpha)
            });
            if let Some(d) = dock {
                params.head.x = 3.0;
                let flag = |b: bool| if b { 1.0 } else { 0.0 };
                let at = |p: [f64; 2]| {
                    let [x, y] = p.map(|v| (v * DOCK_DISC) as f32);
                    Vec2::new(x, -y)
                };
                let tolerance = (d.tolerance * DOCK_DISC) as f32;
                params.cross = at(d.cross).extend(tolerance).extend(flag(d.cross_good));
                params.ring = at(d.ring)
                    .clamp_length_max(DOCK_RING_REACH)
                    .extend(DOCK_RING as f32)
                    .extend(flag(d.ring_good));
                params.notch = Vec4::new(d.notch[0] as f32, -d.notch[1] as f32, 0.0, 0.0);
                params.heading = d.heading.map_or(Vec4::new(0.0, 0.0, -1.0, 0.0), |h| {
                    let symbol = kind(if h.retrograde { Aim::Retrograde } else { Aim::Prograde });
                    at(h.pos).extend(symbol).extend(0.0)
                });
            }
        } else if let Some(&AssistButton(index)) = button {
            let r = l.button(index);
            place(&mut node, r.min, Some(r.size));
            let mut new = node.clone();
            new.border_radius = BorderRadius::all(Val::Px((4.0 * s) as f32));
            new.display =
                if approach && index != layout::DOCK_BUTTON { Display::None } else { lit };
            node.set_if_neq(new);
            let (aim, _) = shown_aim(index);
            let on = lit_aim(aim);
            if let Some(mut bg) = bg {
                bg.0 = if on {
                    color(aim).mix(&Color::BLACK, 0.72).with_alpha(0.94)
                } else {
                    GROUND.with_alpha(match (locked, free) {
                        (true, _) => 0.45,
                        (false, true) => 0.86,
                        (false, false) => 0.6,
                    })
                };
            }
            if let Some(mut border) = border {
                *border = BorderColor::all(if on {
                    color(aim)
                } else {
                    ICE.with_alpha(match (locked, free) {
                        (true, _) => 0.03,
                        (false, true) => 0.16,
                        (false, false) => 0.07,
                    })
                });
            }
        } else if let Some(&AssistIcon(index)) = icon {
            let side = 20.0 * s;
            place(
                &mut node,
                [6.0 * s, 0.5 * (layout::BUTTON[1] * s - side) - 1.0],
                Some([side, side]),
            );
            let Some(material) = material else { continue };
            let (aim, _) = shown_aim(index);
            let alpha = match (locked, free) {
                (true, _) => 0.22,
                (false, true) => 1.0,
                (false, false) => 0.35,
            };
            let head = Vec4::new(1.0, 10.0, kind(aim), alpha);
            if materials.get(&material.0).is_some_and(|m| m.params.head != head)
                && let Some(mut m) = materials.get_mut(&material.0)
            {
                m.params.head = head;
            }
        } else if stack.is_some() {
            let mut new = node.clone();
            new.display = if crash.is_none() { Display::Flex } else { Display::None };
            let alerts = docked.as_ref().map_or(l.alerts_bottom(), |d| l.alerts_above(d));
            let bottom = if chart { inset.0 + 8.0 } else { l.window[1] - alerts + 2.0 };
            new.bottom = Val::Px(bottom as f32);
            new.left = Val::Px(clear as f32);
            // And it ends before the chat panel.
            let to = covered.1.map_or(l.window[0], |c| c.min[0]);
            new.width = Val::Px((to - clear) as f32);
            node.set_if_neq(new);
        } else if let Some(&Pill(index)) = pill {
            let mut new = node.clone();
            new.display = if index < pill_texts.len() { Display::Flex } else { Display::None };
            node.set_if_neq(new);
            let severity = pill_texts.get(index).and_then(|p| p.1);
            let (fill, edge) = match severity {
                Some(Severity::Critical) => (
                    Color::srgb(0.22 + 0.08 * pulse, 0.035, 0.06).with_alpha(0.94),
                    RED.with_alpha(0.55 + 0.45 * pulse),
                ),
                Some(Severity::Warning) => {
                    (Color::srgba(0.12, 0.08, 0.03, 0.92), AMBER.with_alpha(0.6))
                }
                None => (GROUND, ICE.with_alpha(0.16)),
            };
            if let Some(mut bg) = bg {
                bg.0 = fill;
            }
            if let Some(mut border) = border {
                *border = BorderColor::all(edge);
            }
        }
    }

    // Then all texts: content, size, spacing and place.
    for entity in &entities {
        let Ok((style, label, mut text, mut font, mut spacing, mut tint, mut node, parent, own)) =
            texts.get_mut(entity)
        else {
            continue;
        };
        if own {
            // A line without anything to tell takes no room.
            let empty = match label {
                Some(Field::Solar) => i.solar.is_none(),
                Some(Field::Countdown) => i.countdown.is_none(),
                // Nor is there an empty button.
                Some(Field::Next) => i.next_flight.is_empty(),
                _ => false,
            };
            let mut new = node.clone();
            new.display = if empty { Display::None } else { detail };
            node.set_if_neq(new);
        }
        let mut size = l.font(f64::from(style.size)) as f32;
        let parent = parent.map(ChildOf::parent);
        let mut margin = f64::from(style.gap) * s;
        if let Some(&label) = label {
            let (mut wanted, colored) = content(label, &i, mode);
            // It opens the list of destinations.
            if label == Field::Next && !wanted.is_empty() {
                wanted = mission::picker::marked(&wanted, destination_chosen);
            }
            if text.0 != wanted {
                text.0 = wanted;
            }
            if let Some(c) = colored {
                tint.set_if_neq(TextColor(c));
            }
            if let Field::Ring(n) = label {
                let r = layout::LENS * lens::radius(lens::RINGS[n].to_radians());
                // On the lower right diagonal, where a mark rarely lies.
                let d = r * std::f64::consts::FRAC_1_SQRT_2;
                let mut new = node.clone();
                new.display = if dock.is_none() { lit } else { Display::None };
                node.set_if_neq(new);
                place(&mut node, l.at(d + 1.0, d - 4.0), None);
                margin = 0.0;
            }
            if let Field::Key(n) = label {
                // On the side of the disc it pushes to: nose left, +Z up.
                let way = keys::RIM[n].direction(true);
                let [x, y] = [-way.x, -way.z].map(|v| v * DOCK_KEY_AT);
                let mut new = node.clone();
                new.display = if dock.is_some() { lit } else { Display::None };
                node.set_if_neq(new);
                // Centred on the place: one character, 0.6 by 1.2 of the font size.
                let at = l.at(x, y);
                place(
                    &mut node,
                    [at[0] - 0.3 * f64::from(size), at[1] - 0.6 * f64::from(size)],
                    None,
                );
                margin = 0.0;
            }
        } else if let Ok((assist, key, switch)) = assist_texts.get(entity) {
            let alpha = match (locked, free) {
                (true, _) => 0.3,
                (false, true) => 1.0,
                (false, false) => 0.4,
            };
            if let Some(&SwitchText(switch)) = switch {
                let name = dock.map_or("", |d| match switch {
                    Switch::Hatch => d.hatch,
                    Switch::Arrows => d.arrows,
                    Switch::Program => mission::docking::program::button_label(),
                });
                if text.0 != name {
                    text.0 = name.into();
                }
                tint.set_if_neq(TextColor(if switched_on(switch) { ICE } else { DIM }));
                // Centred: 0.6 of the font size per character.
                let chars = name.chars().count() as f64;
                let width = chars * (0.6 * f64::from(size) + f64::from(style.spacing) * s);
                let x = 0.5 * (layout::BUTTON[0] * s - width);
                let y = 0.5 * (layout::BUTTON[1] * s - 1.2 * f64::from(size)) - 1.0;
                place(&mut node, [x, y], None);
            } else if let Some(&AssistText(index)) = assist {
                let (aim, name) = shown_aim(index);
                if text.0 != name {
                    text.0 = name.into();
                }
                let c = if lit_aim(aim) { ICE } else { DIM };
                tint.set_if_neq(TextColor(c.with_alpha(alpha)));
                let y = 0.5 * (layout::BUTTON[1] * s - 1.2 * f64::from(size)) - 1.0;
                place(&mut node, [29.0 * s, y], None);
            } else if key.is_some() {
                tint.set_if_neq(TextColor(DIM.with_alpha(0.8 * alpha)));
                // Against the right edge, however many characters.
                let width = 5.1 * text.0.chars().count() as f64;
                place(&mut node, [(layout::BUTTON[0] - 3.9 - width) * s, 1.0 * s], None);
            } else if let Some(&Pill(index)) = parent.and_then(|p| pills.get(p).ok()) {
                let (wanted, severity) = pill_texts.get(index).cloned().unwrap_or_default();
                if text.0 != wanted {
                    text.0 = wanted;
                }
                let (c, base) = match severity {
                    Some(Severity::Critical) => (Color::WHITE, 15.0),
                    Some(Severity::Warning) => (AMBER, 13.0),
                    None => (ICE, 12.5),
                };
                tint.set_if_neq(TextColor(c));
                size = l.font(base) as f32;
            }
        }
        if font.font_size != FontSize::Px(size) {
            font.font_size = FontSize::Px(size);
        }
        spacing.set_if_neq(LetterSpacing::Px(style.spacing * s as f32));
        let mut new = node.clone();
        new.margin.top = Val::Px(margin as f32);
        // Empty lines keep their room so that nothing jumps.
        // Messages wrap and grow with their text.
        if label.is_some() && !(label == Some(&Field::Pause) && !i.paused) {
            new.min_height = Val::Px(1.2 * size);
        } else if label == Some(&Field::Pause) {
            new.min_height = Val::Auto;
        }
        node.set_if_neq(new);
    }
}
