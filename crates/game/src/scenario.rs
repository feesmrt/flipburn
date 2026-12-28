//! Entwicklerhilfe zu `screenshot`: Flugzustand und Fenstergröße fürs Bild.
//!
//! - `FLIPBURN_AUSRICHTEN=5` bis `9`: Ausrichthilfe wie mit der Taste; aus dem
//!   Autopiloten wird dafür abgeschaltet.
//! - `FLIPBURN_ORBIT=1`: Orbit-Autopilot.
//! - `FLIPBURN_VOR=<s>`: so viele Sekunden Flugzeit vor dem Bild.
//! - `FLIPBURN_AUS=<s>`: dabei nach so vielen Sekunden den Schub abschalten.
//! - `FLIPBURN_FENSTER=BxH`: Fenstergröße in Pixeln, ein Pixel je Punkt.
//!
//! Wirkt nur zusammen mit `FLIPBURN_SCREENSHOT`.

use crate::Game;
use bevy::prelude::*;
use sim::{Aim, Mode};

fn number(name: &str) -> Option<f64> {
    std::env::var(name).ok()?.parse().ok()
}

pub fn setup(mut game: ResMut<Game>, mut window: Single<&mut Window>) {
    if std::env::var_os("FLIPBURN_SCREENSHOT").is_none() {
        return;
    }
    if let Ok(size) = std::env::var("FLIPBURN_FENSTER")
        && let Some((w, h)) = size.split_once('x')
        && let (Ok(w), Ok(h)) = (w.parse::<u32>(), h.parse::<u32>())
    {
        window.resolution.set_scale_factor_override(Some(1.0));
        window.resolution.set(w as f32, h as f32);
    }
    let voyage = game.voyage();
    // Schon hier, damit der Vorlauf mit Schub fliegt.
    if let Some(throttle) = number("FLIPBURN_SCHUB") {
        voyage.toggle_manual();
        voyage.set_throttle(throttle);
    }
    let aims = [Aim::Prograde, Aim::Retrograde, Aim::Target, Aim::Normal, Aim::RadialOut];
    let aim = number("FLIPBURN_AUSRICHTEN").and_then(|k| aims.get((k as usize).wrapping_sub(5)));
    if let Some(&aim) = aim {
        if voyage.mode() == Mode::Autopilot {
            voyage.coast();
        }
        voyage.aim(aim);
    }
    if number("FLIPBURN_ORBIT").is_some_and(|x| x > 0.0) {
        voyage.orbit();
    }
    if let Some(seconds) = number("FLIPBURN_VOR") {
        for _ in 0..3 {
            voyage.faster();
        }
        let off = number("FLIPBURN_AUS").unwrap_or(f64::INFINITY);
        while voyage.clock().elapsed() < seconds && voyage.crash().is_none() {
            if voyage.clock().elapsed() >= off && voyage.throttle() > 0.0 {
                voyage.set_throttle(0.0);
            }
            voyage.advance(0.25);
        }
        for _ in 0..8 {
            voyage.slower();
        }
    }
}
