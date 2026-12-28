//! Zeichnen. `MapView` liefert Pixel, die Bevy-Kamera bleibt unbewegt.

use crate::{Clock, CurrentFlight, Planning, View, input::planner};
use bevy::{prelude::*, text::FontSize};
use mission::{MapView, circle_points, clip_segment, hud, orbit_points};
use sim::{Body, Vec3 as DVec3};

const ORBIT_SEGMENTS: usize = 720;
/// Bis zu diesem Radius werden Scheiben gefüllt gezeichnet.
const DOT_PIXELS: f64 = 8.0;
/// Ab diesem Abstand zur Erde wird der Mond gezeigt.
const MOON_PIXELS: f64 = 10.0;

/// `None` ist das Schiff.
#[derive(Component)]
pub struct Label(Option<Body>);

#[derive(Component)]
pub struct Hud;

pub fn setup(mut commands: Commands) {
    commands.spawn(Camera2d);
    for target in Body::ALL.map(Some).into_iter().chain([None]) {
        commands.spawn((
            Text2d::new(target.map_or("Schiff", hud::body_name)),
            TextFont { font_size: FontSize::Px(14.0), ..default() },
            TextColor(target.map_or(ship_color(), |b| color(b, 1.0))),
            Transform::default(),
            Visibility::Hidden,
            Label(target),
        ));
    }
    commands.spawn((
        Text::new(""),
        TextFont { font_size: FontSize::Px(16.0), ..default() },
        TextColor(Color::srgb(0.85, 0.85, 0.85)),
        Node {
            position_type: PositionType::Absolute,
            top: Val::Px(10.0),
            left: Val::Px(10.0),
            ..default()
        },
        Hud,
    ));
}

fn rgb(body: Body) -> [f32; 3] {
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
    clock: Res<Clock>,
    current: Res<CurrentFlight>,
    view: Res<View>,
) {
    let map = &view.map;
    let half = [f64::from(window.width()) / 2.0, f64::from(window.height()) / 2.0];
    let t = clock.0.time();
    let project = |points: Vec<DVec3>| -> Vec<[f64; 2]> {
        points.into_iter().map(|p| map.project(p)).collect()
    };

    for body in Body::ALL {
        if !visible(map, body, t) {
            continue;
        }
        let orbit = project(orbit_points(body, t, ORBIT_SEGMENTS));
        line(&mut gizmos, half, &orbit, color(body, 0.4));
        let center = map.project(body.position(t));
        disc(&mut gizmos, half, center, body_radius(map, body), color(body, 1.0));
    }

    let flight = &current.flight;
    let (flown, remaining) = flight.path(t, 8);
    line(&mut gizmos, half, &project(flown), ship_color());
    line(&mut gizmos, half, &project(remaining), Color::srgb(0.5, 0.5, 0.6));

    let ship = map.project(flight.track.sample(t).pos);
    disc(&mut gizmos, half, ship, 4.0, ship_color());
    let thrust = flight.plan.thrust(t).normalize();
    if thrust != DVec3::ZERO {
        let tip = [ship[0] + 24.0 * thrust.x, ship[1] + 24.0 * thrust.y];
        line(&mut gizmos, half, &[ship, tip], Color::srgb(1.0, 0.6, 0.1));
    }
}

pub fn labels(
    window: Single<&Window>,
    clock: Res<Clock>,
    current: Res<CurrentFlight>,
    view: Res<View>,
    mut labels: Query<(&Label, &mut Transform, &mut Visibility)>,
) {
    let map = &view.map;
    let half = [f64::from(window.width()) / 2.0, f64::from(window.height()) / 2.0];
    let t = clock.0.time();
    for (label, mut transform, mut visibility) in &mut labels {
        // Schiff unter, Körper über dem Punkt, damit sie sich nicht decken.
        let (pos, offset, shown) = match label.0 {
            Some(body) => {
                let above = body_radius(map, body).min(DOT_PIXELS) + 10.0;
                (body.position(t), above, visible(map, body, t))
            }
            None => (current.flight.track.sample(t).pos, -14.0, true),
        };
        let [x, y] = map.project(pos);
        if shown && x.abs() < half[0] && y.abs() < half[1] {
            transform.translation.x = x as f32;
            transform.translation.y = (y + offset) as f32;
            *visibility = Visibility::Inherited;
        } else {
            *visibility = Visibility::Hidden;
        }
    }
}

pub fn hud(
    clock: Res<Clock>,
    current: Res<CurrentFlight>,
    mut planning: ResMut<Planning>,
    mut text: Single<&mut Text>,
) {
    let busy = planner(&mut planning).is_planning();
    let error = current.error.as_deref();
    text.0 = hud::text(&current.flight, &clock.0, current.pending, busy, error);
}
