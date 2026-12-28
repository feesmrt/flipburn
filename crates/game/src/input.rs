//! Tastatur, Maus und Uhr.

use crate::{Clock, CurrentFlight, Planning, View};
use bevy::{
    input::mouse::{AccumulatedMouseScroll, MouseScrollUnit},
    prelude::*,
};
use mission::{
    Flight, Focus, Planner,
    control::{cycle_focus, next_destination, step_g},
    flight::date_in_range,
};
use sim::time::DAY;
use std::sync::PoisonError;

pub fn keys(
    keys: Res<ButtonInput<KeyCode>>,
    mut clock: ResMut<Clock>,
    mut current: ResMut<CurrentFlight>,
    mut view: ResMut<View>,
    mut planning: ResMut<Planning>,
) {
    let shift = keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight);
    if keys.just_pressed(KeyCode::Space) {
        clock.0.toggle_pause();
    }
    if keys.just_pressed(KeyCode::ArrowUp) {
        clock.0.faster();
    }
    if keys.just_pressed(KeyCode::ArrowDown) {
        clock.0.slower();
    }
    if keys.just_pressed(KeyCode::Tab) {
        view.focus = Some(cycle_focus(view.focus, shift));
    }
    if keys.just_pressed(KeyCode::KeyG) {
        current.pending.g = step_g(current.pending.g, 1);
    }
    if keys.just_pressed(KeyCode::KeyF) {
        current.pending.g = step_g(current.pending.g, -1);
    }
    let days = if shift { 30.0 } else { 1.0 };
    for (key, sign) in [(KeyCode::ArrowRight, 1.0), (KeyCode::ArrowLeft, -1.0)] {
        let date = current.pending.date + sign * days * DAY;
        if keys.just_pressed(key) && date_in_range(date) {
            current.pending.date = date;
        }
    }
    // `KeyCode` meint die Position: auf deutscher Tastatur ist Z bei `KeyY`.
    if keys.just_pressed(KeyCode::KeyZ) || keys.just_pressed(KeyCode::KeyY) {
        current.pending.destination = next_destination(current.pending.destination);
    }
    if keys.just_pressed(KeyCode::Enter) {
        planner(&mut planning).request(current.pending);
        current.error = None;
    }
    if keys.just_pressed(KeyCode::KeyR) {
        restart(&mut clock, &current.flight);
    }
}

pub fn planner(planning: &mut Planning) -> &mut Planner {
    planning.0.get_mut().unwrap_or_else(PoisonError::into_inner)
}

/// Übernimmt einen fertig geplanten Flug.
pub fn poll(
    mut planning: ResMut<Planning>,
    mut current: ResMut<CurrentFlight>,
    mut clock: ResMut<Clock>,
) {
    match planner(&mut planning).poll() {
        Some(Ok(flight)) => {
            current.flight = flight;
            restart(&mut clock, &current.flight);
        }
        Some(Err(error)) => current.error = Some(error),
        None => {}
    }
}

fn restart(clock: &mut Clock, flight: &Flight) {
    clock.0.reset(flight.plan.start.t);
    clock.0.set_limit(Some(flight.track.duration()));
}

pub fn mouse(
    buttons: Res<ButtonInput<MouseButton>>,
    scroll: Res<AccumulatedMouseScroll>,
    window: Single<&Window>,
    mut view: ResMut<View>,
) {
    let cursor = window.cursor_position();
    if let Some(c) = cursor
        && scroll.delta.y != 0.0
    {
        let base: f64 = match scroll.unit {
            MouseScrollUnit::Line => 1.2,
            MouseScrollUnit::Pixel => 1.002,
        };
        // Fensterkoordinaten: Ursprung links oben, y nach unten.
        let px = [f64::from(c.x - window.width() / 2.0), f64::from(window.height() / 2.0 - c.y)];
        view.map.zoom_at(px, base.powf(f64::from(scroll.delta.y)));
    }
    if let (Some(from), Some(to)) = (view.drag, cursor)
        && from != to
        && buttons.pressed(MouseButton::Left)
    {
        view.map.pan([f64::from(to.x - from.x), f64::from(from.y - to.y)]);
        view.focus = None;
    }
    view.drag = cursor.filter(|_| buttons.pressed(MouseButton::Left));
}

/// Uhr weiterstellen und die Karte dem Fokus nachführen.
pub fn advance(
    time: Res<Time>,
    current: Res<CurrentFlight>,
    mut clock: ResMut<Clock>,
    mut view: ResMut<View>,
) {
    clock.0.advance(time.delta_secs_f64());
    let t = clock.0.time();
    if let Some(focus) = view.focus {
        view.map.center = match focus {
            Focus::Ship => current.flight.track.sample(t).pos,
            Focus::Body(body) => body.position(t),
        };
    }
}
