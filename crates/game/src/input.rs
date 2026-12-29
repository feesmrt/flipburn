//! Tastatur, Maus und Uhr.

use crate::{Game, ScreenState, ShipView, View, menu::Options};
use bevy::{
    input::mouse::{AccumulatedMouseScroll, MouseScrollUnit},
    prelude::*,
};
use mission::{
    Controls, Focus,
    control::{cycle_focus, next_destination, step_g},
    flight::date_in_range,
    screen::{ViewKind, zoom_steps},
};
use sim::{Aim, Vec3 as DVec3, time::DAY};

pub fn keys(
    keys: Res<ButtonInput<KeyCode>>,
    mut game: ResMut<Game>,
    mut view: ResMut<View>,
    mut screen: ResMut<ScreenState>,
) {
    if keys.just_pressed(KeyCode::Digit1) {
        screen.0.view = ViewKind::Ship;
    }
    if keys.just_pressed(KeyCode::Digit2) {
        screen.0.view = ViewKind::Map;
    }
    if keys.just_pressed(KeyCode::KeyT) {
        screen.0.toggle_view();
    }
    // Auf dem Mac liegt F1 auf der Bildschirmhelligkeit, daher auch 0.
    if keys.just_pressed(KeyCode::F1) || keys.just_pressed(KeyCode::Digit0) {
        screen.0.help = !screen.0.help;
    }
    let voyage = game.voyage();
    let shift = keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight);
    if keys.just_pressed(KeyCode::Space) {
        voyage.toggle_pause();
    }
    if keys.just_pressed(KeyCode::ArrowUp) {
        voyage.faster();
    }
    if keys.just_pressed(KeyCode::ArrowDown) {
        voyage.slower();
    }
    if keys.just_pressed(KeyCode::Tab) {
        view.focus = Some(cycle_focus(view.focus, shift));
    }
    if keys.just_pressed(KeyCode::KeyM) {
        voyage.toggle_manual();
    }
    if keys.just_pressed(KeyCode::KeyP) {
        voyage.autopilot();
    }
    if keys.just_pressed(KeyCode::KeyN) {
        voyage.coast();
    }
    if keys.just_pressed(KeyCode::Digit4) {
        voyage.orbit();
    }
    // Ausrichthilfen; mit Shift bei 7 bis 9 die Gegenrichtung.
    for (key, aim, opposite) in [
        (KeyCode::Digit5, Aim::Prograde, Aim::Prograde),
        (KeyCode::Digit6, Aim::Retrograde, Aim::Retrograde),
        (KeyCode::Digit7, Aim::Target, Aim::AntiTarget),
        (KeyCode::Digit8, Aim::Normal, Aim::AntiNormal),
        (KeyCode::Digit9, Aim::RadialOut, Aim::RadialIn),
    ] {
        if keys.just_pressed(key) {
            voyage.aim(if shift { opposite } else { aim });
        }
    }
    // Triebwerksprogramm; alle Buchstaben sind schon belegt. Wirkt nur bei
    // einem Systemausfall.
    if keys.just_pressed(KeyCode::Comma) {
        voyage.ignite();
    }
    if keys.just_pressed(KeyCode::KeyH) {
        voyage.toggle_hold();
    }
    if keys.just_pressed(KeyCode::KeyX) {
        voyage.set_throttle(0.0);
    }
    if keys.just_pressed(KeyCode::KeyB) {
        voyage.set_throttle(1.0);
    }
    if keys.just_pressed(KeyCode::KeyG) {
        voyage.pending.g = step_g(voyage.pending.g, 1);
    }
    if keys.just_pressed(KeyCode::KeyF) {
        voyage.pending.g = step_g(voyage.pending.g, -1);
    }
    let days = if shift { 30.0 } else { 1.0 };
    for (key, sign) in [(KeyCode::ArrowRight, 1.0), (KeyCode::ArrowLeft, -1.0)] {
        let date = voyage.pending.date + sign * days * DAY;
        if keys.just_pressed(key) && date_in_range(date) {
            voyage.pending.date = date;
        }
    }
    // `KeyCode` meint die Position: auf deutscher Tastatur ist Z bei `KeyY`.
    if keys.just_pressed(KeyCode::KeyZ) || keys.just_pressed(KeyCode::KeyY) {
        voyage.pending.destination = next_destination(voyage.pending.destination);
    }
    if keys.just_pressed(KeyCode::Enter) {
        voyage.plan_new();
    }
    if keys.just_pressed(KeyCode::KeyR) {
        voyage.restart();
    }
}

/// Die gehaltenen Tasten der Handsteuerung.
pub fn steering(keys: Res<ButtonInput<KeyCode>>, time: Res<Time>, mut game: ResMut<Game>) {
    let axis =
        |plus, minus| f64::from(i8::from(keys.pressed(plus)) - i8::from(keys.pressed(minus)));
    let controls = Controls {
        rotate: DVec3::new(
            axis(KeyCode::KeyE, KeyCode::KeyQ),
            axis(KeyCode::KeyW, KeyCode::KeyS),
            axis(KeyCode::KeyA, KeyCode::KeyD),
        ),
        translate: DVec3::new(
            axis(KeyCode::KeyI, KeyCode::KeyK),
            axis(KeyCode::KeyJ, KeyCode::KeyL),
            axis(KeyCode::KeyU, KeyCode::KeyO),
        ),
        throttle: axis(KeyCode::KeyV, KeyCode::KeyC),
        left: keys.pressed(KeyCode::KeyA),
        right: keys.pressed(KeyCode::KeyD),
    };
    game.voyage().control(controls, time.delta_secs_f64());
}

#[allow(clippy::too_many_arguments)]
pub fn mouse(
    buttons: Res<ButtonInput<MouseButton>>,
    scroll: Res<AccumulatedMouseScroll>,
    window: Single<&Window>,
    mut view: ResMut<View>,
    mut ship: ResMut<ShipView>,
    (screen, options): (Res<ScreenState>, Res<Options>),
    knobs: Query<&Interaction>,
    mut on_knob: Local<bool>,
) {
    let cursor = window.cursor_position();
    let sensitivity = options.mouse();
    // Ein Klick auf das HUD zieht nicht an der Kamera.
    if buttons.just_pressed(MouseButton::Left) {
        *on_knob = knobs.iter().any(|i| *i != Interaction::None);
    }
    let held = cursor.filter(|_| buttons.pressed(MouseButton::Left) && !*on_knob);
    if screen.0.view == ViewKind::Ship {
        view.drag = None;
        let pixels = matches!(scroll.unit, MouseScrollUnit::Pixel);
        ship.orbit.zoom(sensitivity * zoom_steps(f64::from(scroll.delta.y), pixels));
        if let (Some(from), Some(to)) = (ship.drag, held) {
            let d = to - from;
            ship.orbit.drag(sensitivity * f64::from(d.x), sensitivity * f64::from(d.y));
        }
        ship.drag = held;
        return;
    }
    ship.drag = None;
    if let Some(c) = cursor
        && scroll.delta.y != 0.0
    {
        let base: f64 = match scroll.unit {
            MouseScrollUnit::Line => 1.2,
            MouseScrollUnit::Pixel => 1.002,
        };
        // Fensterkoordinaten: Ursprung links oben, y nach unten.
        let px = [f64::from(c.x - window.width() / 2.0), f64::from(window.height() / 2.0 - c.y)];
        view.map.zoom_at(px, base.powf(sensitivity * f64::from(scroll.delta.y)));
    }
    if let (Some(from), Some(to)) = (view.drag, cursor)
        && from != to
        && buttons.pressed(MouseButton::Left)
    {
        view.map.pan([f64::from(to.x - from.x), f64::from(from.y - to.y)]);
        view.focus = None;
    }
    view.drag = held;
}

/// Reise weiterrechnen und die Karte dem Fokus nachführen.
pub fn advance(time: Res<Time>, mut game: ResMut<Game>, mut view: ResMut<View>) {
    let voyage = game.voyage();
    voyage.advance(time.delta_secs_f64());
    if let Some(focus) = view.focus {
        view.map.center = match focus {
            Focus::Ship => voyage.render_state().0.pos,
            Focus::Body(body) => body.position(voyage.clock().time()),
        };
    }
}
