//! Karte. `MapView` liefert Pixel, die Bevy-Kamera bleibt unbewegt. Gizmos
//! und `Text2d` erschienen auch in der 3D-Kamera, daher nur in der Karte.

use crate::{Game, ScreenState, View, menu::Options, ui::MapCamera};
use bevy::{prelude::*, text::FontSize};
use lang::t;
use mission::{MapView, circle_points, clip_segment, hud, orbit_points, screen::ViewKind};
use sim::{Body, Mode, Vec3 as DVec3};

const ORBIT_SEGMENTS: usize = 720;
/// Bis zu diesem Radius werden Scheiben gefüllt gezeichnet.
const DOT_PIXELS: f64 = 8.0;
/// Ab diesem Abstand zur Erde wird der Mond gezeigt.
const MOON_PIXELS: f64 = 10.0;

/// `None` ist das Schiff.
#[derive(Component)]
pub struct Label(Option<Body>);

pub fn setup(mut commands: Commands) {
    commands.spawn((Camera2d, Camera { is_active: false, order: 1, ..default() }, MapCamera));
    for target in Body::ALL.map(Some).into_iter().chain([None]) {
        commands.spawn((
            Text2d::new(name(target)),
            TextFont { font_size: FontSize::Px(14.0), ..default() },
            TextColor(target.map_or(ship_color(), |b| color(b, 1.0))),
            Transform::default(),
            Visibility::Hidden,
            Label(target),
        ));
    }
}

fn name(target: Option<Body>) -> &'static str {
    target.map_or(t!("Schiff", "Ship"), hud::body_name)
}

pub fn rgb(body: Body) -> [f32; 3] {
    match body {
        Body::Sun => [1.0, 0.85, 0.2],
        Body::Mercury => [0.65, 0.6, 0.55],
        Body::Venus => [0.95, 0.8, 0.5],
        Body::Earth => [0.3, 0.55, 1.0],
        Body::Moon => [0.7, 0.7, 0.7],
        Body::Mars => [0.95, 0.4, 0.25],
        Body::Jupiter => [0.85, 0.65, 0.45],
        Body::Saturn => [0.9, 0.8, 0.55],
        Body::Uranus => [0.55, 0.85, 0.9],
        Body::Neptune => [0.35, 0.45, 0.95],
    }
}

/// `brightness` dunkelt ab, z. B. für Bahnlinien.
fn color(body: Body, brightness: f32) -> Color {
    let [r, g, b] = rgb(body).map(|c| c * brightness);
    Color::srgb(r, g, b)
}

fn ship_color() -> Color {
    Color::srgb(0.4, 1.0, 0.5)
}

/// Radius der Scheibe in Pixeln: maßstäblich, aber nie unsichtbar klein.
fn body_radius(map: &MapView, body: Body) -> f64 {
    let min = match body {
        Body::Sun => 6.0,
        Body::Moon => 2.0,
        _ => 3.0,
    };
    (body.radius() / map.metres_per_pixel).max(min)
}

fn visible(map: &MapView, body: Body, t: f64) -> bool {
    let [x, y] = map.project(body.position(t));
    let [ex, ey] = map.project(Body::Earth.position(t));
    body != Body::Moon || (x - ex).hypot(y - ey) > MOON_PIXELS
}

fn vec2(p: [f64; 2]) -> Vec2 {
    Vec2::new(p[0] as f32, p[1] as f32)
}

/// Linienzug in Pixeln, jede Strecke in `f64` auf das Fenster beschnitten.
fn line(gizmos: &mut Gizmos, half: [f64; 2], points: &[[f64; 2]], color: Color) {
    for w in points.windows(2) {
        if let Some((a, b)) = clip_segment(w[0], w[1], half) {
            gizmos.line_2d(vec2(a), vec2(b), color);
        }
    }
}

fn disc(gizmos: &mut Gizmos, half: [f64; 2], center: [f64; 2], radius: f64, color: Color) {
    if radius > DOT_PIXELS {
        line(gizmos, half, &circle_points(center, radius), color);
    } else if center[0].abs() < half[0] + radius && center[1].abs() < half[1] + radius {
        let mut r = radius;
        while r > 0.0 {
            gizmos
                .circle_2d(Isometry2d::from_translation(vec2(center)), r as f32, color)
                .resolution(24);
            r -= 1.0;
        }
    }
}

pub fn map(
    mut gizmos: Gizmos,
    window: Single<&Window>,
    mut game: ResMut<Game>,
    view: Res<View>,
    screen: Res<ScreenState>,
) {
    if screen.0.view != ViewKind::Map {
        return;
    }
    let voyage = game.voyage();
    let map = &view.map;
    let half = [f64::from(window.width()) / 2.0, f64::from(window.height()) / 2.0];
    let t = voyage.clock().time();
    let project =
        |points: &[DVec3]| -> Vec<[f64; 2]> { points.iter().map(|p| map.project(*p)).collect() };

    for body in Body::ALL {
        if !visible(map, body, t) {
            continue;
        }
        let orbit = project(&orbit_points(body, t, ORBIT_SEGMENTS));
        line(&mut gizmos, half, &orbit, color(body, 0.4));
        let center = map.project(body.position(t));
        disc(&mut gizmos, half, center, body_radius(map, body), color(body, 1.0));
    }

    // Plan, Vorschau und Spur in eigenen Farben.
    line(&mut gizmos, half, &project(voyage.plan_path()), Color::srgb(0.45, 0.35, 0.6));
    let ahead = if voyage.mode() == Mode::Autopilot {
        Color::srgb(0.6, 0.6, 0.7)
    } else {
        Color::srgb(1.0, 0.9, 0.2)
    };
    line(&mut gizmos, half, &project(&voyage.prediction()), ahead);
    line(&mut gizmos, half, &project(&voyage.trail()), ship_color());

    let ship = map.project(voyage.render_state().0.pos);
    disc(&mut gizmos, half, ship, 4.0, ship_color());
    // Die Nase in die Kartenebene projiziert: senkrecht dazu wird sie kurz.
    let nose = voyage.nose();
    let ray = |length: f64| [ship[0] + length * nose.x, ship[1] + length * nose.y];
    line(&mut gizmos, half, &[ship, ray(16.0)], Color::srgb(1.0, 1.0, 1.0));
    let exhaust = voyage.exhaust();
    if exhaust > 0.0 {
        let flame = ray(-8.0 - 24.0 * exhaust);
        line(&mut gizmos, half, &[ship, flame], Color::srgb(1.0, 0.6, 0.1));
    }
}

pub fn labels(
    window: Single<&Window>,
    mut game: ResMut<Game>,
    view: Res<View>,
    (screen, options): (Res<ScreenState>, Res<Options>),
    mut labels: Query<(&Label, &mut Transform, &mut Visibility, &mut TextFont, &mut Text2d)>,
) {
    let zoom = options.zoom([window.width(), window.height()]);
    let in_map = screen.0.view == ViewKind::Map;
    let voyage = game.voyage();
    let map = &view.map;
    let half = [f64::from(window.width()) / 2.0, f64::from(window.height()) / 2.0];
    let t = voyage.clock().time();
    let ship = voyage.render_state().0.pos;
    for (label, mut transform, mut visibility, mut font, mut text) in &mut labels {
        if text.0 != name(label.0) {
            text.0 = name(label.0).into();
        }
        let size = FontSize::Px(14.0 * zoom);
        if font.font_size != size {
            font.font_size = size;
        }
        // Schiff unter, Körper über dem Punkt, damit sie sich nicht decken.
        let (pos, offset, shown) = match label.0 {
            Some(body) => {
                let above = body_radius(map, body).min(DOT_PIXELS) + 10.0;
                (body.position(t), above, visible(map, body, t))
            }
            None => (ship, -14.0, true),
        };
        let [x, y] = map.project(pos);
        if in_map && shown && x.abs() < half[0] && y.abs() < half[1] {
            transform.translation.x = x as f32;
            transform.translation.y = (y + offset) as f32;
            *visibility = Visibility::Inherited;
        } else {
            *visibility = Visibility::Hidden;
        }
    }
}
