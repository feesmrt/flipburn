//! Keyboard, mouse and clock of the flight. Registered by `main` as the first links of the `Update`
//! chain, in this order: [`keys`], [`steering`], [`mouse`] (then `map::mouse`), [`advance`]. All of
//! them run only while `menu::closed`; the open board terminal and the menu clear `ButtonInput`
//! before these systems see it, so typing never flies the ship.
//!
//! Keys are read by their physical position (key code), not by the character they produce.

use crate::{
    Game, ScreenState, ShipView, View, instruments::Occupied, menu::Options, ui::PortMarks,
};
use bevy::{
    input::mouse::{AccumulatedMouseScroll, MouseScrollUnit},
    prelude::*,
};
use mission::{
    Controls, Focus,
    control::cycle_focus,
    docking::{
        keys::{self as thruster_keys, Held, ThrusterKey},
        view,
    },
    fleet::design,
    flight::date_in_range,
    scene::CameraMode,
    screen::{Click, ViewKind, zoom_steps},
};
use sim::{Aim, Vec3 as DVec3, time::DAY};

/// One-shot keys, every frame:
///
/// - M map and back, 1 ship view (there while docking and in fine control: hatch camera on /
///   off), 2 map; T solar
///   arrays open / folded; Tab cycle the map
///   focus (Shift: backwards), in the ship view while docking the next port instead.
/// - Space pause, Up / Down faster / slower time.
/// - Period: the other ships on the map on / off.
/// - P autopilot, N manual control or coasting (`mission::modes`), 4 orbit autopilot, G docking
///   mode near a station, fine control elsewhere (docked: undock).
/// - 5 to 9 pointing aids (Shift on 7 to 9: opposite direction); docked, the services of the
///   station. On the way into a dock 8 starts and stops the player's docking program.
/// - Shift+G, in the ship view while docking and in fine control: arrows at the ship on / off
///   (remembered in the settings).
/// - Comma switch the reference of speed, prograde and retrograde between orbit and station,
///   Shift+Comma start or abort the engine program (in the learning mode either does). H attitude
///   hold, Shift+H the ship to the trade captain and back, X throttle 0, B full throttle.
/// - X thrust off, Shift+X the throttle that the flight preview asks for.
/// - Shift+V / Shift+C raise / lower the acceleration of the autopilot, Right / Left move the departure date by 1 day
///   (Shift: 30), Z (or Y) next destination, Enter fly on from here to it, Shift+Enter a fresh
///   journey from the Earth on that date (asks for a second press once there is progress), R after
///   a crash back to the last dock (learning mode: always start over).
pub fn keys(
    keys: Res<ButtonInput<KeyCode>>,
    mut game: ResMut<Game>,
    mut view: ResMut<View>,
    mut screen: ResMut<ScreenState>,
    mut ship: ResMut<ShipView>,
    mut options: ResMut<Options>,
) {
    if keys.just_pressed(KeyCode::Digit1) {
        if screen.0.view == ViewKind::Ship && game.voyage().hatch_view() {
            ship.mode = view::toggle_hatch(ship.mode);
        }
        screen.0.view = ViewKind::Ship;
    }
    if keys.just_pressed(KeyCode::Digit2) {
        screen.0.view = ViewKind::Map;
    }
    let shift = keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight);
    if keys.just_pressed(KeyCode::KeyM) {
        screen.0.toggle_view();
    }
    // All letters are taken: the other ships on the map.
    if keys.just_pressed(KeyCode::Period) {
        view.hide_traffic = !view.hide_traffic;
        if view.hide_traffic && matches!(view.selected, Some(Focus::Traffic(_))) {
            view.selected = None;
        }
    }
    let voyage = game.voyage();
    // T folds the arrays, Shift+T switches the tractor beam.
    if keys.just_pressed(KeyCode::KeyT) && shift {
        voyage.toggle_beam();
    } else if keys.just_pressed(KeyCode::KeyT) {
        voyage.toggle_arrays();
    }
    if keys.just_pressed(KeyCode::Space) {
        voyage.toggle_pause();
    }
    if keys.just_pressed(KeyCode::ArrowUp) {
        voyage.faster();
    }
    if keys.just_pressed(KeyCode::ArrowDown) {
        voyage.slower();
    }
    if keys.just_pressed(KeyCode::Tab)
        && screen.0.view == ViewKind::Ship
        && voyage.docking().is_some()
    {
        voyage.next_dock(shift);
    } else if keys.just_pressed(KeyCode::Tab)
        && (voyage.defence().running() && voyage.armed()
            || voyage.in_field() && screen.0.view == ViewKind::Ship)
    {
        voyage.select_next_rock(shift);
    } else if keys.just_pressed(KeyCode::Tab) {
        let focus = cycle_focus(view.cam.focus, shift);
        view.cam.set_focus(focus);
        // An open info panel follows the focus.
        view.selected = view.selected.and(Some(focus));
    }
    // With Shift, P and B belong to the defence (`defence_hud::controls`).
    let practice = voyage.systems().is_some_and(|s| s.drill);
    let taken = shift && (!voyage.learning() || practice);
    if keys.just_pressed(KeyCode::KeyP) && !taken {
        voyage.choose_autopilot();
    }
    if keys.just_pressed(KeyCode::KeyN) {
        voyage.toggle_manual();
    }
    // Not with Shift, which once was the docking mode.
    if keys.just_pressed(KeyCode::Digit4) && !shift {
        voyage.orbit();
    }
    if keys.just_pressed(KeyCode::KeyG) && !shift {
        voyage.toggle_docking();
    }
    // Pointing aids; with Shift 7 to 9 aim the opposite way. Docked, the same digits are the
    // services of the station.
    for (service, (key, aim, opposite)) in [
        (KeyCode::Digit5, Aim::Prograde, Aim::Prograde),
        (KeyCode::Digit6, Aim::Retrograde, Aim::Retrograde),
        (KeyCode::Digit7, Aim::Target, Aim::AntiTarget),
        (KeyCode::Digit8, Aim::Normal, Aim::AntiNormal),
        (KeyCode::Digit9, Aim::RadialOut, Aim::RadialIn),
    ]
    .into_iter()
    .enumerate()
    {
        if !keys.just_pressed(key) {
            continue;
        }
        if voyage.docked() {
            voyage.serve(service);
        } else if key == KeyCode::Digit8 && voyage.program_possible() {
            // On the way in, 8 hands the ship to the player's docking program.
            voyage.toggle_program();
        } else {
            voyage.aim(if shift { opposite } else { aim });
        }
    }
    if keys.just_pressed(KeyCode::KeyG)
        && shift
        && screen.0.view == ViewKind::Ship
        && thruster_keys::switchable(voyage, ship.mode)
    {
        options.change(|s| s.arrows = !s.arrows);
    }
    // All letters are taken: orbit or station as the reference of the speed, the engine program.
    if keys.just_pressed(KeyCode::Comma) {
        voyage.comma(shift);
    }
    if keys.just_pressed(KeyCode::KeyH) {
        // With Shift the ship goes to the trade captain, or comes back.
        if shift && voyage.stage() == mission::Stage::Open {
            voyage.toggle_captain();
        } else {
            voyage.toggle_hold();
        }
    }
    if keys.just_pressed(KeyCode::KeyX) {
        if shift {
            voyage.set_preview_throttle();
        } else {
            voyage.set_throttle(0.0);
        }
    }
    if keys.just_pressed(KeyCode::KeyB) && !taken {
        voyage.set_throttle(1.0);
    }
    for (key, step) in [(KeyCode::KeyV, 1), (KeyCode::KeyC, -1)] {
        if shift && keys.just_pressed(key) {
            voyage.step_thrust(step);
        }
    }
    let days = if shift { 30.0 } else { 1.0 };
    for (key, sign) in [(KeyCode::ArrowRight, 1.0), (KeyCode::ArrowLeft, -1.0)] {
        let date = voyage.pending.date + sign * days * DAY;
        if keys.just_pressed(key) && date_in_range(date) {
            voyage.pending.date = date;
        }
    }
    // A key code names the position: on a German keyboard the key labelled Z reports as the Y
    // position, so both work.
    if keys.just_pressed(KeyCode::KeyZ) || keys.just_pressed(KeyCode::KeyY) {
        voyage.choose_next_destination();
    }
    if keys.just_pressed(KeyCode::Enter) {
        if shift {
            voyage.press_fresh();
        } else {
            voyage.depart();
        }
    }
    if keys.just_pressed(KeyCode::KeyR) {
        voyage.press_restart();
    }
}

/// The thruster keys that are down.
pub fn thrusters(keys: &ButtonInput<KeyCode>) -> Held {
    Held::of(|key| {
        keys.pressed(match key {
            ThrusterKey::I => KeyCode::KeyI,
            ThrusterKey::J => KeyCode::KeyJ,
            ThrusterKey::K => KeyCode::KeyK,
            ThrusterKey::L => KeyCode::KeyL,
            ThrusterKey::U => KeyCode::KeyU,
            ThrusterKey::O => KeyCode::KeyO,
        })
    })
}

/// Held keys of manual control, handed to the voyage every frame: Q/E roll, S/W pitch, D/A yaw,
/// I J K L U O thrusters (`mission::docking::keys`), C/V less/more throttle (with Shift they set
/// the autopilot in [`keys`] and leave the throttle alone).
pub fn steering(keys: Res<ButtonInput<KeyCode>>, time: Res<Time>, mut game: ResMut<Game>) {
    let axis =
        |plus, minus| f64::from(i8::from(keys.pressed(plus)) - i8::from(keys.pressed(minus)));
    let full = keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
    let controls = Controls {
        rotate: DVec3::new(
            axis(KeyCode::KeyE, KeyCode::KeyQ),
            axis(KeyCode::KeyW, KeyCode::KeyS),
            axis(KeyCode::KeyA, KeyCode::KeyD),
        ),
        translate: DVec3::ZERO,
        thrusters: thrusters(&keys),
        throttle: if full { 0.0 } else { axis(KeyCode::KeyV, KeyCode::KeyC) },
        left: keys.pressed(KeyCode::KeyA),
        right: keys.pressed(KeyCode::KeyD),
        full,
    };
    game.voyage().control(controls, time.delta_secs_f64());
}

/// Camera of the ship view: scroll zooms, left drag orbits, neither in the hatch view. A click on
/// the mark of a port chooses it. Does nothing in the map, which has its own input (`map::mouse`).
#[allow(clippy::too_many_arguments)]
pub fn mouse(
    buttons: Res<ButtonInput<MouseButton>>,
    scroll: Res<AccumulatedMouseScroll>,
    window: Single<&Window>,
    mut ship: ResMut<ShipView>,
    (screen, options): (Res<ScreenState>, Res<Options>),
    knobs: Query<&Interaction>,
    (ports, occupied): (Res<PortMarks>, Res<Occupied>),
    mut game: ResMut<Game>,
    mut on_knob: Local<bool>,
    mut click: Local<Option<Click>>,
) {
    if screen.0.view != ViewKind::Ship {
        ship.drag = None;
        *click = None;
        return;
    }
    let cursor = window.cursor_position();
    let at = cursor.map(|p| [f64::from(p.x), f64::from(p.y)]);
    // A click on the HUD does not drag the camera: remember where the press started.
    if buttons.just_pressed(MouseButton::Left) {
        *on_knob = knobs.iter().any(|i| *i != Interaction::None);
        let hidden = |p: [f64; 2]| {
            let inside = |i: usize, r: &mission::screen::Rect| {
                (r.min[i]..r.min[i] + r.size[i]).contains(&p[i])
            };
            occupied.0.iter().any(|r| inside(0, r) && inside(1, r))
        };
        *click = at.filter(|&p| !*on_knob && !hidden(p)).map(Click::at);
    }
    if buttons.pressed(MouseButton::Left) {
        if let (Some(click), Some(at)) = (click.as_mut(), at) {
            click.moved(at);
        }
    } else if let Some(press) = click.take()
        && let Some(port) =
            at.and_then(|at| press.released(at)).and_then(|p| view::pick(&ports.0, p))
    {
        game.voyage().choose_dock(port);
    }
    if ship.mode == CameraMode::Hatch {
        ship.drag = None;
        return;
    }
    let sensitivity = options.mouse();
    let held = cursor.filter(|_| buttons.pressed(MouseButton::Left) && !*on_knob);
    let pixels = matches!(scroll.unit, MouseScrollUnit::Pixel);
    let drag = ship.drag.zip(held).map(|(from, to)| to - from);
    ship.drag = held;
    // While docking the camera that hangs on the ship takes the input.
    let orbit = if ship.dock.active() { &mut ship.dock.orbit } else { &mut ship.orbit };
    let closest = design(game.ship_id()).cameras.min_distance;
    orbit.zoom(sensitivity * zoom_steps(f64::from(scroll.delta.y), pixels), closest);
    if let Some(d) = drag {
        orbit.drag(sensitivity * f64::from(d.x), sensitivity * f64::from(d.y));
    }
}

/// Advances the voyage by the real frame time; the voyage applies time warp and pause and steps in
/// fixed ticks, so the result does not depend on the frame rate. How often swarms come is the
/// player's setting.
pub fn advance(
    time: Res<Time>,
    mut game: ResMut<Game>,
    options: Res<Options>,
    warp: Option<Res<crate::warp::Warp>>,
) {
    let voyage = game.voyage();
    // No swarms around the warp gates.
    let swarms =
        if warp.is_some() { mission::defence::Frequency::Off } else { options.settings.asteroids };
    voyage.set_swarms(swarms);
    voyage.advance(time.delta_secs_f64());
}
