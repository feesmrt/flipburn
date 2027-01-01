//! The 3D map: input and drawing. Camera, orbits, names and panel texts live in `mission::map`.
//!
//! Two cameras: the 3D camera shows sky and planets (render layer 2, [`SCENE_LAYER`]), a 2D camera
//! lays lines, markers and readouts over it (layer 3). Lines are projected in `f64` on the CPU, so
//! nothing jitters or hides wrongly. The 3D camera stays at the origin and everything is placed
//! relative to the map eye; the lines live in logical pixels.
//!
//! [`setup`] runs at `Startup`. In the `Update` chain of `main`: [`mouse`] directly after the ship
//! view input (only while the menu is closed), then, after the ship view, [`camera`], [`panels`],
//! `planets::update_map`, [`sky`] and [`draw`] in this order. [`MapFrame`] carries what was drawn
//! to the next frame. This module owns `MapFrame`; view state is `View`.

use crate::{
    Game, ScreenState, View,
    instruments::{Covered, DIM, GROUND, ICE, MapInset, RED, TEAL},
    menu::Options,
    outage::Outage,
    saving::Saving,
    ship_view::{ShipCamera, Sky, quat},
    switches,
    ui::{BELOW_HUD, UiRoot},
};
use bevy::{
    asset::RenderAssetUsages,
    camera::{CameraOutputMode, visibility::NoFrustumCulling, visibility::RenderLayers},
    core_pipeline::tonemapping::Tonemapping,
    input::mouse::{AccumulatedMouseScroll, MouseScrollUnit},
    light::{NotShadowCaster, NotShadowReceiver, Skybox},
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
    render::render_resource::BlendState,
    text::{FontSize, LetterSpacing},
    ui::UiGlobalTransform,
};
use bord::System;
use mission::{
    Focus, Voyage,
    defence::radar::{Radar, radar},
    layout::Defence,
    map::{
        Eye, FOV_Y,
        chart::{self, Chart, Style, body_color},
        info::{self, Choice, Panel},
    },
    screen::{DRAG, Rect, ViewKind, zoom_steps},
};

/// Render layer of the 3D camera of the map. Layer 1 belongs to the explosion cloud (`blast`).
pub const SCENE_LAYER: usize = 2;
/// Render layer of the 2D camera with the lines.
const LINE_LAYER: usize = 3;
/// Brightness of the sky relative to the ship view.
const SKY_DIM: f32 = 0.35;
/// Name labels created in advance.
const LABELS: usize = 64;
/// Info panels: flight or preview, orbit, selected object, ship.
const PANELS: usize = 4;
/// Rows per panel.
const ROWS: usize = 11;
/// Index of the panel about the selected object (the only one with buttons).
const INFO: usize = 2;
/// Index of the panel with the state of the ship.
const SHIP: usize = 3;

/// The 3D camera of the map.
#[derive(Component)]
pub struct MapScene;
/// The 2D camera above it; the map readouts are attached to it.
#[derive(Component)]
pub struct MapCamera;
/// The dimmed copy of the star mesh.
#[derive(Component)]
pub struct MapStars;
/// The single mesh that holds all lines and markers of the chart.
#[derive(Component)]
pub struct LineMesh;
/// Name label with its index into the chart labels.
#[derive(Component)]
pub struct MapLabel(usize);
/// Info panel with its index.
#[derive(Component)]
pub struct MapPanel(usize);
/// Title text of a panel.
#[derive(Component)]
pub struct PanelTitle(usize);
/// Row node: panel and row index.
#[derive(Component)]
pub struct PanelRow(usize, usize);
/// Text in a row: panel, row and whether it is the value (right) rather than the name.
#[derive(Component)]
pub struct PanelCell(usize, usize, bool);
/// "Fly there" button of the info panel.
#[derive(Component)]
pub struct ChooseButton;
/// Its text.
#[derive(Component)]
pub struct ChooseText;
/// Closes the info panel.
#[derive(Component)]
pub struct CloseButton;
/// Line with help on the focus at the bottom of the map.
#[derive(Component)]
pub struct Footer;

/// What the last frame showed.
#[derive(Resource, Default)]
pub struct MapFrame {
    /// Map camera of this frame; `None` before the first frame with a viewport.
    pub eye: Option<Eye>,
    /// Lines, labels and clickable spots that were drawn.
    pub chart: Chart,
    /// Areas of the readouts: clicks belong to them, names give way.
    pub blocked: Vec<Rect>,
    /// The defence panel, if it shows; set by `defence_hud` for the next frame.
    pub defence: Option<Defence>,
    /// The close-range display below it, while rocks are around.
    pub radar: Option<(Rect, Radar)>,
}

/// Mouse button held down: where it started, where it was last, and whether it became a drag.
#[derive(Clone, Copy)]
pub struct Press {
    /// Cursor position at the press.
    start: Vec2,
    /// Position up to which the camera has been dragged.
    last: Vec2,
    /// The travel exceeded the click threshold.
    dragging: bool,
}

/// Position of the focused object at this instant in m (heliocentric ecliptic); `None` without a
/// focus.
pub fn focus_position(voyage: &Voyage, focus: Option<Focus>) -> Option<sim::Vec3> {
    focus.map(|f| match f {
        Focus::Ship => voyage.render_state().0.pos,
        Focus::Station(site) => voyage.station(site).state(voyage.clock().time()).pos,
        Focus::Body(body) => body.position(voyage.clock().time()),
        Focus::Traffic(k) => {
            let found = voyage.sails().into_iter().find(|s| s.ship == k);
            found.map_or_else(|| voyage.render_state().0.pos, |s| s.pos)
        }
    })
}

/// Render layer set with just layer `n`.
fn layer(n: usize) -> RenderLayers {
    RenderLayers::layer(n)
}

/// Hidden, column-wise panel node.
fn panel_node() -> Node {
    Node {
        position_type: PositionType::Absolute,
        flex_direction: FlexDirection::Column,
        border: UiRect::all(Val::Px(1.0)),
        display: Display::None,
        ..default()
    }
}

/// Text bundle with the components the panel systems change.
fn text(label: &str, color: Color) -> impl Bundle {
    (
        Text::new(label),
        TextFont::default(),
        LetterSpacing::default(),
        TextColor(color),
        TextLayout::no_wrap(),
        Node::default(),
    )
}

/// How the camera of the lines writes its picture: `plain` alone on black, otherwise over that of
/// the 3D camera.
pub fn output(plain: bool) -> (ClearColorConfig, CameraOutputMode) {
    if plain {
        return (ClearColorConfig::Custom(Color::BLACK), CameraOutputMode::default());
    }
    // Its own image, empty every time, laid over that of the 3D camera. Drawn into it with alpha, it
    // is premultiplied.
    let output = CameraOutputMode::Write {
        blend_state: Some(BlendState::PREMULTIPLIED_ALPHA_BLENDING),
        clear_color: ClearColorConfig::None,
    };
    (ClearColorConfig::Custom(Color::NONE), output)
}

/// Creates both cameras (inactive), the empty line mesh, the label pool, the three panels and the
/// footer.
pub fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
) {
    commands.spawn((
        Camera3d::default(),
        Camera { is_active: false, ..default() },
        Projection::Perspective(PerspectiveProjection {
            fov: FOV_Y as f32,
            near: 0.5,
            far: 1e9,
            ..default()
        }),
        Tonemapping::ReinhardLuminance,
        crate::ship_view::grading(),
        crate::ship_view::bloom(),
        Transform::default(),
        layer(SCENE_LAYER),
        MapScene,
    ));
    let (clear_color, output_mode) = output(false);
    commands.spawn((
        Camera2d,
        Camera { is_active: false, order: 1, clear_color, output_mode, ..default() },
        layer(LINE_LAYER),
        MapCamera,
    ));
    let mut lines = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    );
    fill(&mut lines, &Default::default(), [0.0; 2]);
    commands.spawn((
        Mesh2d(meshes.add(lines)),
        MeshMaterial2d(materials.add(ColorMaterial::default())),
        Transform::default(),
        NoFrustumCulling,
        layer(LINE_LAYER),
        LineMesh,
    ));

    // Name labels, reused every frame.
    for index in 0..LABELS {
        commands.spawn((
            text("", Color::WHITE),
            TextShadow { offset: Vec2::splat(1.0), color: Color::BLACK },
            Visibility::Hidden,
            MapLabel(index),
            BELOW_HUD,
            UiRoot,
        ));
    }
    // Panels: title (the info panel also has a close button), rows of name and value, and the
    // target button.
    for index in 0..PANELS {
        let panel = commands
            .spawn((panel_node(), BackgroundColor(GROUND), BorderColor::all(ICE.with_alpha(0.14))))
            .insert((MapPanel(index), UiRoot))
            .id();
        let head = Node {
            justify_content: JustifyContent::SpaceBetween,
            align_items: AlignItems::Center,
            ..default()
        };
        let head = commands.spawn((head, ChildOf(panel))).id();
        commands.spawn((text("", TEAL), PanelTitle(index), ChildOf(head)));
        if index == INFO {
            let close = commands.spawn((Button, Node::default(), CloseButton, ChildOf(head))).id();
            commands.spawn((text("×", DIM), ChildOf(close)));
        }
        for row in 0..ROWS {
            let node = Node { justify_content: JustifyContent::SpaceBetween, ..default() };
            let node = commands.spawn((node, PanelRow(index, row), ChildOf(panel))).id();
            commands.spawn((text("", DIM), PanelCell(index, row, false), ChildOf(node)));
            commands.spawn((text("", ICE), PanelCell(index, row, true), ChildOf(node)));
        }
        if index == INFO {
            let node = Node {
                border: UiRect::all(Val::Px(1.0)),
                justify_content: JustifyContent::Center,
                ..default()
            };
            let button = commands
                .spawn((Button, node, BackgroundColor(Color::NONE), ChooseButton, ChildOf(panel)))
                .insert(BorderColor::all(TEAL))
                .id();
            commands.spawn((text("", ICE), ChooseText, ChildOf(button)));
        }
    }
    // Footer across the whole width.
    let foot = Node {
        position_type: PositionType::Absolute,
        width: Val::Percent(100.0),
        justify_content: JustifyContent::Center,
        ..default()
    };
    let foot = commands.spawn((foot, Visibility::Hidden, Footer, UiRoot, BELOW_HUD)).id();
    commands.spawn((
        text("", DIM.with_alpha(0.75)),
        TextShadow { offset: Vec2::splat(1.0), color: Color::BLACK },
        ChildOf(foot),
    ));
}

/// Rotating, zooming and clicking. Readouts, buttons and the board terminal swallow the mouse. A
/// press without noticeable travel selects the object under the cursor and focuses it.
#[allow(clippy::too_many_arguments)]
pub fn mouse(
    buttons: Res<ButtonInput<MouseButton>>,
    scroll: Res<AccumulatedMouseScroll>,
    window: Single<&Window>,
    mut view: ResMut<View>,
    frame: Res<MapFrame>,
    (screen, options, covered): (Res<ScreenState>, Res<Options>, Res<Covered>),
    knobs: Query<&Interaction>,
) {
    if screen.0.view != ViewKind::Map {
        view.press = None;
        return;
    }
    let sensitivity = options.mouse();
    let cursor = window.cursor_position();
    let over_ui = |p: Vec2| {
        let p = [f64::from(p.x), f64::from(p.y)];
        // Readouts, buttons and the board terminal catch the mouse.
        knobs.iter().any(|i| *i != Interaction::None)
            || frame
                .blocked
                .iter()
                .chain(covered.0.iter())
                .chain(covered.1.iter())
                .any(|r| (0..2).all(|i| (r.min[i]..r.min[i] + r.size[i]).contains(&p[i])))
    };
    if !cursor.is_some_and(over_ui) {
        let pixels = matches!(scroll.unit, MouseScrollUnit::Pixel);
        view.cam.zoom(sensitivity * zoom_steps(f64::from(scroll.delta.y), pixels));
    }
    if buttons.just_pressed(MouseButton::Left) {
        view.press =
            cursor.filter(|&p| !over_ui(p)).map(|p| Press { start: p, last: p, dragging: false });
    }
    let Some(mut press) = view.press else { return };
    if let Some(at) = cursor {
        press.dragging |= f64::from((at - press.start).length()) > DRAG;
        if press.dragging {
            let d = at - press.last;
            view.cam.drag(sensitivity * f64::from(d.x), sensitivity * f64::from(d.y));
            press.last = at;
        }
    }
    view.press = Some(press);
    if buttons.pressed(MouseButton::Left) {
        return;
    }
    view.press = None;
    if press.dragging {
        return;
    }
    let at = cursor.unwrap_or(press.start);
    match frame.chart.hit([f64::from(at.x), f64::from(at.y)]) {
        Some(focus) => {
            view.cam.set_focus(focus);
            view.selected = Some(focus);
        }
        None => view.selected = None,
    }
}

/// Moves the map camera towards its focus, on opening the map the own ship, and records the eye of
/// this frame.
pub fn camera(
    time: Res<Time<Real>>,
    screen: Res<ScreenState>,
    mut game: ResMut<Game>,
    mut view: ResMut<View>,
    mut frame: ResMut<MapFrame>,
    scene: Single<(&Camera, &mut Transform), With<MapScene>>,
) {
    let voyage = game.voyage();
    // Opened, the map looks at the own ship.
    view.cam.watch(screen.0.view == ViewKind::Map, voyage.render_state().0.pos);
    let focus = view.cam.focus;
    view.cam.advance(time.delta_secs_f64(), focus_position(voyage, focus));
    let (camera, mut transform) = scene.into_inner();
    let Some(size) = camera.logical_viewport_size() else { return };
    let window = [f64::from(size.x), f64::from(size.y)];
    let eye = view.cam.eye(window, voyage.clock().time());
    // The camera stays at the origin: everything is placed relative to it.
    transform.rotation = quat(eye.rotation());
    frame.eye = Some(eye);
}

/// Sky and stars of the map, dimmed: copies star mesh and skybox from the ship view once they
/// exist.
#[allow(clippy::type_complexity)]
pub fn sky(
    mut commands: Commands,
    ship: Single<Option<&Skybox>, With<ShipCamera>>,
    scene: Single<(Entity, Option<&mut Skybox>), (With<MapScene>, Without<ShipCamera>)>,
    stars: Query<(), With<MapStars>>,
    original: Query<(&Mesh3d, &MeshMaterial3d<StandardMaterial>), With<Sky>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    if stars.is_empty()
        && let Some((mesh, material)) = original.iter().next()
        && let Some(mut dimmed) = materials.get(&material.0).cloned()
    {
        dimmed.base_color = Color::linear_rgb(SKY_DIM, SKY_DIM, SKY_DIM);
        commands.spawn((
            mesh.clone(),
            MeshMaterial3d(materials.add(dimmed)),
            Transform::default(),
            NotShadowCaster,
            NotShadowReceiver,
            layer(SCENE_LAYER),
            MapStars,
        ));
    }
    let (entity, own) = scene.into_inner();
    let Some(sky) = ship.into_inner() else { return };
    let brightness = SKY_DIM * sky.brightness;
    match own {
        Some(mut own) => own.brightness = brightness,
        None => {
            let sky = Skybox { image: sky.image.clone(), brightness, ..default() };
            commands.entity(entity).insert(sky);
        }
    }
}

/// sRGB colour with alpha to linear RGBA.
fn linear(color: [f32; 4]) -> [f32; 4] {
    let [r, g, b, a] = color;
    Color::srgba(r, g, b, a).to_linear().to_f32_array()
}

/// Writes the shapes into the line mesh: pixels (y down) to the world of the 2D camera (origin in
/// the centre, y up).
fn fill(mesh: &mut Mesh, shapes: &mission::map::lines::Shapes, window: [f64; 2]) {
    let [w, h] = window.map(|v| v as f32);
    let mut positions: Vec<[f32; 3]> =
        shapes.positions.iter().map(|&[x, y]| [x - 0.5 * w, 0.5 * h - y, 0.0]).collect();
    let mut colors: Vec<[f32; 4]> = shapes.colors.iter().map(|&c| linear(c)).collect();
    let mut indices = shapes.indices.clone();
    // The renderer rejects an empty mesh.
    if indices.is_empty() {
        positions = vec![[0.0; 3]; 3];
        colors = vec![[0.0; 4]; 3];
        indices = vec![0, 1, 2];
    }
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
    mesh.insert_indices(Indices::U32(indices));
}

/// Size factor of the map readouts for this window.
fn scale(options: &Options, window: [f64; 2]) -> f64 {
    // Names stay legible even in the smallest window.
    options.layout(window).scale.max(0.75)
}

/// The close-range display while rocks are around, below the defence panel and above whatever
/// stands at the bottom of that side.
fn close_range(
    voyage: &Voyage,
    eye: &Eye,
    frame: &MapFrame,
    options: &Options,
) -> Option<(Rect, Radar)> {
    let display = voyage
        .defence_display()
        .filter(|d| d.alarm.is_some())
        .or_else(|| mission::mining::panel::radar_display(voyage))?;
    let panel = frame.defence.as_ref()?;
    let layout = options.layout(eye.window);
    let whole = layout.close_range(panel, f64::INFINITY);
    let own = frame.radar.as_ref().map(|r| r.0);
    let floor = frame
        .blocked
        .iter()
        .filter(|&&r| Some(r) != own && r.min[1] > whole.min[1] && r.overlaps(&whole))
        .map(|r| r.min[1] - 4.0)
        .fold(eye.window[1], f64::min);
    let area = layout.close_range(panel, floor);
    let nose = voyage.render_state().1.rotate(sim::attitude::NOSE);
    Some((area, radar(&display, eye, nose, area, scale(options, eye.window))))
}

/// Draws the chart of this frame: line mesh and name labels. Outside the map it hides the labels
/// and clears the chart.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn draw(
    mut game: ResMut<Game>,
    view: Res<View>,
    (screen, options, saving): (Res<ScreenState>, Res<Options>, Res<Saving>),
    mut frame: ResMut<MapFrame>,
    lines: Single<&Mesh2d, With<LineMesh>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut labels: Query<(
        &MapLabel,
        &mut Node,
        &mut Text,
        &mut TextFont,
        &mut TextColor,
        &mut Visibility,
    )>,
) {
    let eye = frame.eye.filter(|_| screen.0.view == ViewKind::Map);
    let Some(eye) = eye else {
        for (.., mut visibility) in &mut labels {
            visibility.set_if_neq(Visibility::Hidden);
        }
        (frame.chart, frame.radar) = (Chart::default(), None);
        return;
    };
    let voyage = game.voyage();
    let style = Style {
        scale: scale(&options, eye.window),
        lesson: voyage.learning(),
        selected: view.selected,
        blocked: frame.blocked.clone(),
        plain: saving.0.plain(),
        traffic_hidden: view.hide_traffic,
    };
    let mut chart = chart::draw(voyage, &eye, &style);
    frame.radar = close_range(voyage, &eye, &frame, &options);
    if let Some((_, radar)) = &frame.radar {
        chart.shapes.append(&radar.shapes);
        // The names in front: the pool of labels is limited.
        chart.labels.splice(0..0, radar.labels.iter().cloned());
    }
    if let Some(mut mesh) = meshes.get_mut(&lines.0) {
        fill(&mut mesh, &chart.shapes, eye.window);
    }
    for (&MapLabel(index), mut node, mut text, mut font, mut tint, mut visibility) in &mut labels {
        let Some(label) = chart.labels.get(index) else {
            visibility.set_if_neq(Visibility::Hidden);
            continue;
        };
        visibility.set_if_neq(Visibility::Inherited);
        if text.0 != label.text {
            text.0.clone_from(&label.text);
        }
        let size = FontSize::Px(label.font as f32);
        if font.font_size != size {
            font.font_size = size;
        }
        let [r, g, b, a] = label.color;
        tint.set_if_neq(TextColor(Color::srgba(r, g, b, a)));
        let mut new = node.clone();
        new.position_type = PositionType::Absolute;
        new.left = Val::Px(label.area.min[0].round() as f32);
        new.top = Val::Px(label.area.min[1].round() as f32);
        node.set_if_neq(new);
    }
    frame.chart = chart;
}

/// Whether the scanner delivers values yet; always without the learning mode.
fn scanner(outage: Option<ResMut<Outage>>) -> bool {
    outage.is_none_or(|mut o| o.state().session.is_done(System::Scanner))
}

/// Handles the panel buttons, fills and lays out the panels and footer, reports the covered areas
/// in [`MapFrame::blocked`] and the room messages need in `MapInset`.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn panels(
    mut game: ResMut<Game>,
    mut view: ResMut<View>,
    (screen, options, covered, switches): (
        Res<ScreenState>,
        Res<Options>,
        Res<Covered>,
        Option<Res<switches::Places>>,
    ),
    outage: Option<ResMut<Outage>>,
    mut frame: ResMut<MapFrame>,
    mut inset: ResMut<MapInset>,
    clicked: Query<(&Interaction, Has<ChooseButton>, Has<CloseButton>), Changed<Interaction>>,
    mut boxes: Query<
        (
            &mut Node,
            Option<&MapPanel>,
            Option<&PanelRow>,
            Has<ChooseButton>,
            Option<&mut BackgroundColor>,
            Option<&mut BorderColor>,
            Option<&Interaction>,
        ),
        (Or<(With<MapPanel>, With<PanelRow>, With<ChooseButton>)>, Without<Footer>),
    >,
    mut texts: Query<
        (
            &mut Text,
            &mut TextFont,
            &mut TextColor,
            Option<&PanelTitle>,
            Option<&PanelCell>,
            Has<ChooseText>,
            &ChildOf,
        ),
        Without<MapLabel>,
    >,
    footer: Single<(Entity, &mut Visibility, &mut Node), With<Footer>>,
    placed: Query<(&ComputedNode, &UiGlobalTransform, &InheritedVisibility), With<MapPanel>>,
) {
    let shown = screen.0.view == ViewKind::Map;
    let (footer, mut foot_visibility, mut foot_node) = footer.into_inner();
    foot_visibility.set_if_neq(if shown { Visibility::Inherited } else { Visibility::Hidden });
    frame.blocked.clear();
    inset.0 = 0.0;
    let Some(eye) = frame.eye.filter(|_| shown) else {
        for (mut node, panel, ..) in &mut boxes {
            if panel.is_some() {
                let mut new = node.clone();
                new.display = Display::None;
                node.set_if_neq(new);
            }
        }
        return;
    };
    let window = eye.window;
    let layout = options.layout(window);
    let s = scale(&options, window);
    let font = |size: f64| (size * s).max(9.5) as f32;
    let px = |v: f64| Val::Px((v * s) as f32);
    let voyage = game.voyage();
    let scan = scanner(outage) || voyage.bought(mission::trade::Program::Scanner);
    let lesson = voyage.learning();

    for (interaction, choose, close) in &clicked {
        if *interaction != Interaction::Pressed {
            continue;
        }
        if close {
            view.selected = None;
        } else if choose
            && let Some(focus) = view.selected
            && info::choice(voyage, focus, lesson) == Choice::Fly
            && let Some(destination) = info::destination_of(focus)
        {
            voyage.fly_there(destination);
        }
    }

    let chosen = view.selected.and_then(|f| match f {
        Focus::Body(body) => Some((info::body(voyage, body, scan), body_color(body))),
        Focus::Station(site) => {
            let [r, g, b, _] = chart::HARBOR;
            Some((info::station(voyage, site, scan), [r, g, b]))
        }
        Focus::Traffic(k) => {
            let [r, g, b, _] = chart::OTHER;
            info::traffic(voyage, k).map(|panel| (panel, [r, g, b]))
        }
        Focus::Ship => None,
    });
    let color = chosen.as_ref().map(|c| c.1);
    let mut contents = [
        // By hand the preview stands where the autopilot shows its flight.
        info::flight(voyage, lesson).or_else(|| info::preview(voyage)),
        info::orbit_panel(voyage),
        chosen.map(|c| c.0),
        voyage.crash().is_none().then(|| info::ship(voyage)),
    ];
    let choice = view.selected.map_or(Choice::Hidden, |f| info::choice(voyage, f, lesson));

    // Footer at the bottom, above it flight and orbit on the left and the selected body on the
    // right.
    let foot = 1.3 * f64::from(font(10.5)) + 6.0;
    let width = (250.0 * s).min(0.5 * window[0] - 12.0);
    let row = 1.25 * f64::from(font(12.0)) + 1.0 * s;
    let height = |contents: &[Option<Panel>; PANELS], index: usize| {
        contents[index].as_ref().map_or(0.0, |p| {
            let extra = if index == INFO && choice != Choice::Hidden { 26.0 * s } else { 0.0 };
            16.0 * s + 1.3 * f64::from(font(12.0)) + p.rows.len() as f64 * row + extra + 2.0
        })
    };
    // Flight at the very bottom, orbit and ship above it.
    let gap = 6.0 * s;
    let over = |contents: &[Option<Panel>; PANELS], index: usize| {
        let top =
            foot + if contents[index].is_some() { height(contents, index) + gap } else { 0.0 };
        top - foot
    };
    let orbit_at = foot + over(&contents, 0);
    // The open terminal lies over the left side.
    if covered.0.is_some() {
        [0, 1, SHIP].into_iter().for_each(|index| contents[index] = None);
    }
    // In a small window the orbit gives way to the preview, and then the last rows of the ship
    // to the block at the top.
    let top = layout.top_left();
    let above = |at: f64| window[1] - at - (top.min[1] + top.size[1] + gap);
    if height(&contents, 1) > above(orbit_at) && voyage.preview().is_some() {
        contents[1] = None;
    }
    let ship_at = orbit_at + over(&contents, 1);
    let room = above(ship_at);
    while height(&contents, SHIP) > room
        && let Some(ship) = &mut contents[SHIP]
        && ship.rows.pop().is_some()
    {}
    if contents[SHIP].as_ref().is_some_and(|p| p.rows.is_empty()) {
        contents[SHIP] = None;
    }
    let margin = 10.0;
    for (mut node, panel, row, choose, background, border, interaction) in &mut boxes {
        let mut new = node.clone();
        if let Some(&MapPanel(index)) = panel {
            new.display = if contents[index].is_some() { Display::Flex } else { Display::None };
            new.width = Val::Px(width as f32);
            new.padding = UiRect::axes(px(10.0), px(7.0));
            new.row_gap = px(1.0);
            new.border_radius = BorderRadius::all(px(6.0));
            let bottom = match index {
                1 => orbit_at,
                SHIP => ship_at,
                _ => foot,
            };
            new.bottom = Val::Px(bottom as f32);
            if index == INFO {
                new.right = Val::Px(margin);
            } else {
                new.left = Val::Px(margin);
            }
        } else if let Some(&PanelRow(index, row)) = row {
            let used = contents[index].as_ref().is_some_and(|p| row < p.rows.len());
            new.display = if used { Display::Flex } else { Display::None };
            new.column_gap = px(8.0);
        } else if choose {
            new.display = if choice == Choice::Hidden { Display::None } else { Display::Flex };
            new.margin.top = px(5.0);
            new.padding = UiRect::axes(px(6.0), px(2.0));
            new.border_radius = BorderRadius::all(px(4.0));
            let open = choice == Choice::Fly;
            let hover = open && interaction.is_some_and(|&i| i != Interaction::None);
            if let Some(mut background) = background {
                background.0 = TEAL.with_alpha(match (open, hover) {
                    (true, true) => 0.35,
                    (true, false) => 0.14,
                    _ => 0.0,
                });
            }
            if let Some(mut border) = border {
                *border = BorderColor::all(TEAL.with_alpha(if open { 0.8 } else { 0.2 }));
            }
        }
        node.set_if_neq(new);
    }
    // Then the texts: titles, names and values, button label, footer.
    for (mut text, mut text_font, mut tint, title, cell, button, parent) in &mut texts {
        let (wanted, size) = if let Some(&PanelTitle(index)) = title {
            if let (INFO, Some([r, g, b])) = (index, color) {
                tint.set_if_neq(TextColor(Color::srgb(r, g, b)));
            }
            (contents[index].as_ref().map(|p| p.title.clone()), 12.0)
        } else if let Some(&PanelCell(index, row, value)) = cell {
            let red = contents[index].as_ref().and_then(|p| p.red).is_some_and(|r| row >= r);
            let usual = if value { ICE } else { DIM };
            tint.set_if_neq(TextColor(if red { RED } else { usual }));
            let found = contents[index].as_ref().and_then(|p| p.rows.get(row));
            (found.map(|r| if value { r.1.clone() } else { r.0.clone() }), 12.0)
        } else if button {
            let destination = view.selected.and_then(info::destination_of);
            (destination.map(|d| choice.label(d)), 12.0)
        } else if parent.parent() == footer {
            (Some(info::footer(view.cam.focus)), 10.5)
        } else {
            continue;
        };
        let wanted = wanted.unwrap_or_default();
        if text.0 != wanted {
            text.0 = wanted;
        }
        let size = FontSize::Px(font(size));
        if text_font.font_size != size {
            text_font.font_size = size;
        }
    }
    let mut new = foot_node.clone();
    new.bottom = Val::Px(3.0);
    foot_node.set_if_neq(new);

    // Areas taken in the previous frame (node sizes are known only after layout).
    let footer = Rect { min: [0.0, window[1] - foot], size: [window[0], foot] };
    frame.blocked = vec![layout.top_left(), layout.target(0.0), footer];
    let defence = [frame.defence.as_ref().map(|d| d.panel), frame.radar.as_ref().map(|r| r.0)];
    frame.blocked.extend(defence.into_iter().chain([covered.0, covered.1]).flatten());
    frame.blocked.extend(switches.and_then(|s| s.0).into_iter().flatten());
    let mut highest: f64 = foot;
    for (node, transform, visibility) in &placed {
        let size = node.size * node.inverse_scale_factor;
        if !visibility.get() || size.x < 1.0 {
            continue;
        }
        let center = transform.translation * node.inverse_scale_factor;
        let min = center - 0.5 * size;
        let rect = Rect {
            min: [f64::from(min.x), f64::from(min.y)],
            size: [f64::from(size.x), f64::from(size.y)],
        };
        highest = highest.max(window[1] - rect.min[1]);
        frame.blocked.push(rect);
    }
    // If messages fit between the panels they sit low.
    let between = window[0] - 2.0 * (width + 2.0 * f64::from(margin));
    inset.0 = if between >= 420.0 * s { foot } else { highest };
}
