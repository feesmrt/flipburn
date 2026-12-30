//! Developer help for [`screenshot`](crate::screenshot): flight state and window size for a
//! picture. [`setup`] runs once in `PostStartup`, before `screenshot::setup`.
//!
//! - `FLIPBURN_AIM=5` to `9`: pointing aid as with the key; the autopilot is switched off
//!   for it.
//! - `FLIPBURN_ORBIT=1`: orbit autopilot.
//! - `FLIPBURN_ADVANCE=<s>`: this many seconds of flight time before the picture.
//! - `FLIPBURN_CUTOFF=<s>`: cut the thrust after this many seconds of that run.
//! - `FLIPBURN_WINDOW=WxH`: window size in pixels, one pixel per point.
//! - `FLIPBURN_THROTTLE=0..1`: manual control with this throttle already during the run (see
//!   `screenshot`).
//!
//! All of them only work together with `FLIPBURN_SCREENSHOT`; `FLIPBURN_WINDOW` also works with
//! `FLIPBURN_PLAY`.

use crate::Game;
use bevy::prelude::*;
use sim::{Aim, Mode};

/// Numeric environment variable; `None` if unset or not a number.
fn number(name: &str) -> Option<f64> {
    std::env::var(name).ok()?.parse().ok()
}

/// Applies the variables above to the voyage and the window.
pub fn setup(mut game: ResMut<Game>, mut window: Single<&mut Window>) {
    let picture = std::env::var_os("FLIPBURN_SCREENSHOT").is_some();
    // The window size also holds for scripted runs (`play`).
    if !picture && std::env::var_os("FLIPBURN_PLAY").is_none() {
        return;
    }
    if let Ok(size) = std::env::var("FLIPBURN_WINDOW")
        && let Some((w, h)) = size.split_once('x')
        && let (Ok(w), Ok(h)) = (w.parse::<u32>(), h.parse::<u32>())
    {
        window.resolution.set_scale_factor_override(Some(1.0));
        window.resolution.set(w as f32, h as f32);
    }
    if !picture {
        return;
    }
    let voyage = game.voyage();
    // Set here so that the run below already flies with thrust.
    if let Some(throttle) = number("FLIPBURN_THROTTLE") {
        voyage.toggle_manual();
        voyage.set_throttle(throttle);
    }
    // Indexed by key number minus 5.
    let aims = [Aim::Prograde, Aim::Retrograde, Aim::Target, Aim::Normal, Aim::RadialOut];
    let aim = number("FLIPBURN_AIM").and_then(|k| aims.get((k as usize).wrapping_sub(5)));
    if let Some(&aim) = aim {
        if voyage.mode() == Mode::Autopilot {
            voyage.coast();
        }
        voyage.aim(aim);
    }
    if number("FLIPBURN_ORBIT").is_some_and(|x| x > 0.0) {
        voyage.orbit();
    }
    // Fast-forward in fixed real-time slices at a higher time warp, then return to the previous
    // warp.
    if let Some(seconds) = number("FLIPBURN_ADVANCE") {
        for _ in 0..3 {
            voyage.faster();
        }
        let off = number("FLIPBURN_CUTOFF").unwrap_or(f64::INFINITY);
        while voyage.clock().elapsed() < seconds && voyage.crash().is_none() {
            if voyage.clock().elapsed() >= off && voyage.throttle() > 0.0 {
                voyage.set_throttle(0.0);
            }
            // The arrival of the autopilot slows the time down to 1x; on again after it.
            if voyage.clock().warp() == 1 {
                for _ in 0..3 {
                    voyage.faster();
                }
            }
            voyage.advance(0.25);
        }
        for _ in 0..8 {
            voyage.slower();
        }
    }
}
