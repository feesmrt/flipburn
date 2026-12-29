//! Tastatur, Maus und Uhr.

use crate::{Game, ScreenState, ShipView, View, menu::Options};
use bevy::{
    input::mouse::{AccumulatedMouseScroll, MouseScrollUnit},
    prelude::*,
};
use mission::{
    Controls,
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
        let focus = cycle_focus(view.cam.focus, shift);
        view.cam.set_focus(focus);
        // Ein offenes Feld folgt.
        view.selected = view.selected.and(Some(focus));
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

/// Kamera der Schiffsansicht; die Karte hat ihre eigene Eingabe.
pub fn mouse(
    buttons: Res<ButtonInput<MouseButton>>,
    scroll: Res<AccumulatedMouseScroll>,
    window: Single<&Window>,
    mut ship: ResMut<ShipView>,
    (screen, options): (Res<ScreenState>, Res<Options>),
    knobs: Query<&Interaction>,
    mut on_knob: Local<bool>,
) {
    if screen.0.view != ViewKind::Ship {
        ship.drag = None;
        return;
    }
    let cursor = window.cursor_position();
    let sensitivity = options.mouse();
    // Ein Klick auf das HUD zieht nicht an der Kamera.
    if buttons.just_pressed(MouseButton::Left) {
        *on_knob = knobs.iter().any(|i| *i != Interaction::None);
    }
    let held = cursor.filter(|_| buttons.pressed(MouseButton::Left) && !*on_knob);
    let pixels = matches!(scroll.unit, MouseScrollUnit::Pixel);
    ship.orbit.zoom(sensitivity * zoom_steps(f64::from(scroll.delta.y), pixels));
    if let (Some(from), Some(to)) = (ship.drag, held) {
        let d = to - from;
        ship.orbit.drag(sensitivity * f64::from(d.x), sensitivity * f64::from(d.y));
    }
    ship.drag = held;
}

/// Reise weiterrechnen.
pub fn advance(time: Res<Time>, mut game: ResMut<Game>) {
    game.voyage().advance(time.delta_secs_f64());
}
