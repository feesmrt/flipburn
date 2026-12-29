//! Die 3D-Karte: Eingabe und Zeichnen. Kamera, Bahnen, Namen und Texte liegen
//! in `mission::map`.
//!
//! Zwei Kameras: Die 3D-Kamera zeigt Himmel und Planeten (Schicht 1), eine
//! 2D-Kamera legt Linien, Marken und Anzeigen darüber (Schicht 2). Die Linien
//! sind in `f64` projiziert, so zittert und verdeckt nichts falsch.

use crate::{
    Game, ScreenState, View,
    instruments::{Covered, DIM, GROUND, ICE, MapInset, TEAL},
    menu::Options,
    outage::Outage,
    ship_view::{ShipCamera, Sky, quat},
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
use lang::t;
use mission::{
    Focus, Voyage,
    map::{
        Eye, FOV_Y,
        chart::{self, Chart, Style, body_color},
        info::{self, Choice},
    },
    screen::{Rect, ViewKind, zoom_steps},
};

/// Schicht der 3D-Kamera bzw. der Linien.
// Schicht 1 gehört der Explosionswolke (`blast`).
pub const SCENE_LAYER: usize = 2;
const LINE_LAYER: usize = 3;
/// Ab diesem Mausweg in Pixeln ist es Ziehen statt Klick.
const DRAG: f32 = 5.0;
/// Helligkeit des Himmels gegenüber der Schiffsansicht.
const SKY_DIM: f32 = 0.35;
const LABELS: usize = 64;
const PANELS: usize = 3;
const ROWS: usize = 4;
const INFO: usize = 2;

/// Die 3D-Kamera der Karte.
#[derive(Component)]
pub struct MapScene;
/// Die 2D-Kamera darüber; an ihr hängen die Anzeigen.
#[derive(Component)]
pub struct MapCamera;
#[derive(Component)]
pub struct MapStars;
#[derive(Component)]
pub struct LineMesh;
#[derive(Component)]
pub struct MapLabel(usize);
#[derive(Component)]
pub struct MapPanel(usize);
#[derive(Component)]
pub struct PanelTitle(usize);
#[derive(Component)]
pub struct PanelRow(usize, usize);
#[derive(Component)]
pub struct PanelCell(usize, usize, bool);
#[derive(Component)]
pub struct ChooseButton;
#[derive(Component)]
pub struct ChooseText;
#[derive(Component)]
pub struct CloseButton;
#[derive(Component)]
pub struct Footer;

/// Was das letzte Bild zeigte.
#[derive(Resource, Default)]
pub struct MapFrame {
    pub eye: Option<Eye>,
    pub chart: Chart,
    /// Flächen der Anzeigen: Klicks gehören ihnen, Namen weichen aus.
    pub blocked: Vec<Rect>,
}

/// Maustaste gedrückt: wo, zuletzt wo, und ob daraus Ziehen wurde.
#[derive(Clone, Copy)]
pub struct Press {
    start: Vec2,
    last: Vec2,
    dragging: bool,
}

/// Ort des Fokus in diesem Augenblick.
pub fn focus_position(voyage: &Voyage, focus: Option<Focus>) -> Option<sim::Vec3> {
    focus.map(|f| match f {
        Focus::Ship => voyage.render_state().0.pos,
        Focus::Station => voyage.station().state(voyage.clock().time()).pos,
        Focus::Body(body) => body.position(voyage.clock().time()),
    })
}

fn layer(n: usize) -> RenderLayers {
    RenderLayers::layer(n)
}

fn panel_node() -> Node {
    Node {
        position_type: PositionType::Absolute,
        flex_direction: FlexDirection::Column,
        border: UiRect::all(Val::Px(1.0)),
        display: Display::None,
        ..default()
    }
}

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
        crate::ship_view::bloom(),
        Transform::default(),
        layer(SCENE_LAYER),
        MapScene,
    ));
    commands.spawn((
        Camera2d,
        Camera {
            is_active: false,
            order: 1,
            // Eigenes Bild, jedes Mal leer, über das der 3D-Kamera gelegt. Mit
            // Alpha darin gezeichnet ist es vormultipliziert.
            clear_color: ClearColorConfig::Custom(Color::NONE),
            output_mode: CameraOutputMode::Write {
                blend_state: Some(BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                clear_color: ClearColorConfig::None,
            },
            ..default()
        },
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

/// Drehen, Zoomen und Anklicken.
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
        // Anzeigen, Knöpfe und das Bordterminal fangen die Maus ab.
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
        press.dragging |= (at - press.start).length() > DRAG;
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

/// Kamera nachführen und das Auge dieses Bildes festhalten.
pub fn camera(
    time: Res<Time<Real>>,
    mut game: ResMut<Game>,
    mut view: ResMut<View>,
    mut frame: ResMut<MapFrame>,
    scene: Single<(&Camera, &mut Transform), With<MapScene>>,
) {
    let voyage = game.voyage();
    let focus = view.cam.focus;
    view.cam.advance(time.delta_secs_f64(), focus_position(voyage, focus));
    let (camera, mut transform) = scene.into_inner();
    let Some(size) = camera.logical_viewport_size() else { return };
    let window = [f64::from(size.x), f64::from(size.y)];
    let eye = view.cam.eye(window, voyage.clock().time());
    // Die Kamera bleibt im Ursprung: Alles wird relativ zu ihr gesetzt.
    transform.rotation = quat(eye.rotation());
    frame.eye = Some(eye);
}

/// Himmel und Sterne, gedämpft.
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

fn linear(color: [f32; 4]) -> [f32; 4] {
    let [r, g, b, a] = color;
    Color::srgba(r, g, b, a).to_linear().to_f32_array()
}

/// Bildpunkte (y nach unten) in die Welt der 2D-Kamera.
fn fill(mesh: &mut Mesh, shapes: &mission::map::lines::Shapes, window: [f64; 2]) {
    let [w, h] = window.map(|v| v as f32);
    let mut positions: Vec<[f32; 3]> =
        shapes.positions.iter().map(|&[x, y]| [x - 0.5 * w, 0.5 * h - y, 0.0]).collect();
    let mut colors: Vec<[f32; 4]> = shapes.colors.iter().map(|&c| linear(c)).collect();
    let mut indices = shapes.indices.clone();
    // Ein leeres Netz lehnt der Renderer ab.
    if indices.is_empty() {
        positions = vec![[0.0; 3]; 3];
        colors = vec![[0.0; 4]; 3];
        indices = vec![0, 1, 2];
    }
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
    mesh.insert_indices(Indices::U32(indices));
}

fn scale(options: &Options, window: [f64; 2]) -> f64 {
    // Namen bleiben auch im kleinsten Fenster lesbar.
    options.layout(window).scale.max(0.75)
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn draw(
    mut game: ResMut<Game>,
    view: Res<View>,
    (screen, options): (Res<ScreenState>, Res<Options>),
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
        frame.chart = Chart::default();
        return;
    };
    let voyage = game.voyage();
    let style = Style {
        scale: scale(&options, eye.window),
        lesson: voyage.systems().is_some(),
        selected: view.selected,
        blocked: frame.blocked.clone(),
    };
    let chart = chart::draw(voyage, &eye, &style);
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

/// Ob der Scanner schon Werte liefert; ohne Lernmodus immer.
fn scanner(outage: Option<ResMut<Outage>>) -> bool {
    outage.is_none_or(|mut o| o.state().session.is_done(System::Scanner))
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn panels(
    mut game: ResMut<Game>,
    mut view: ResMut<View>,
    (screen, options): (Res<ScreenState>, Res<Options>),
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
    let scan = scanner(outage);
    let voyage = game.voyage();
    let lesson = voyage.systems().is_some();

    for (interaction, choose, close) in &clicked {
        if *interaction != Interaction::Pressed {
            continue;
        }
        if close {
            view.selected = None;
        } else if choose
            && let Some(focus @ Focus::Body(body)) = view.selected
            && info::choice(voyage, focus, lesson) == Choice::Open
        {
            voyage.pending.destination = body;
        }
    }

    let chosen = view.selected.and_then(|f| match f {
        Focus::Body(body) => Some((info::body(voyage, body, scan), body_color(body))),
        Focus::Station => {
            let [r, g, b, _] = chart::HARBOR;
            Some((info::harbor(voyage, scan), [r, g, b]))
        }
        Focus::Ship => None,
    });
    let color = chosen.as_ref().map(|c| c.1);
    let contents = [info::flight(voyage, lesson), info::orbit_panel(voyage), chosen.map(|c| c.0)];
    let choice = view.selected.map_or(Choice::Hidden, |f| info::choice(voyage, f, lesson));

    // Unten die Fußzeile, darüber links Flug und Bahn, rechts der Körper.
    let foot = 1.3 * f64::from(font(10.5)) + 6.0;
    let width = (250.0 * s).min(0.5 * window[0] - 12.0);
    let height = |index: usize| {
        contents[index].as_ref().map_or(0.0, |p| {
            let extra = if index == INFO && choice != Choice::Hidden { 26.0 * s } else { 0.0 };
            let row = 1.25 * f64::from(font(12.0)) + 1.0 * s;
            16.0 * s + 1.3 * f64::from(font(12.0)) + p.rows.len() as f64 * row + extra + 2.0
        })
    };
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
                // Flug ganz unten, Bahn darüber.
                1 if contents[0].is_some() => foot + height(0) + 6.0 * s,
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
            let open = choice == Choice::Open;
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
    for (mut text, mut text_font, mut tint, title, cell, button, parent) in &mut texts {
        let (wanted, size) = if let Some(&PanelTitle(index)) = title {
            if let (INFO, Some([r, g, b])) = (index, color) {
                tint.set_if_neq(TextColor(Color::srgb(r, g, b)));
            }
            (contents[index].as_ref().map(|p| p.title.clone()), 12.0)
        } else if let Some(&PanelCell(index, row, value)) = cell {
            let found = contents[index].as_ref().and_then(|p| p.rows.get(row));
            (found.map(|r| if value { r.1.clone() } else { r.0.clone() }), 12.0)
        } else if button {
            let label = match choice {
                Choice::Chosen => t!("Ziel für Enter", "Target for Enter"),
                _ => t!("Als Ziel wählen", "Set as target"),
            };
            (Some(label.into()), 12.0)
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

    // Belegte Flächen des vorigen Bildes.
    let footer = Rect { min: [0.0, window[1] - foot], size: [window[0], foot] };
    frame.blocked = vec![layout.top_left(), layout.target(0.0), footer];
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
    // Passen Meldungen zwischen die Felder, stehen sie tief.
    let between = window[0] - 2.0 * (width + 2.0 * f64::from(margin));
    inset.0 = if between >= 420.0 * s { foot } else { highest };
}
