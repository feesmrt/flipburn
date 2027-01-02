//! What the cabin says: alarms, keys and messages. Clear, soft tones without hard edges.

use crate::{
    envelope::Shape,
    voice::{Recipe, Tone},
};

/// Which alarm.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AlarmKind {
    /// Rocks are coming: three quick high-low pairs.
    Rocks,
    /// An impact is close: two long falling tones, twice.
    Impact,
    /// The battery is low: two slow low tones.
    Battery,
}

// A note with a soft start and end, and a little of its octave for warmth.
fn note(recipe: &mut Recipe, frequency: f64, level: f64, delay: f64, hold: f64, decay: f64) {
    for (times, share) in [(1.0, 1.0), (2.0, 0.14)] {
        let shape = Shape { delay, attack: 0.012, hold, decay };
        let frequency = frequency * times;
        recipe.tone(Tone { frequency, end: frequency, glide: 1.0, level: level * share, shape });
    }
}

/// An alarm, sounding once.
pub fn alarm(kind: AlarmKind) -> Recipe {
    let mut recipe = Recipe::default();
    match kind {
        AlarmKind::Rocks => {
            for i in 0..3 {
                let start = 0.3 * f64::from(i);
                note(&mut recipe, 880.0, 0.16, start, 0.07, 0.015);
                note(&mut recipe, 659.3, 0.16, start + 0.12, 0.07, 0.015);
            }
        }
        AlarmKind::Impact => {
            for i in 0..2 {
                let start = 0.7 * f64::from(i);
                note(&mut recipe, 740.0, 0.18, start, 0.2, 0.025);
                note(&mut recipe, 523.3, 0.18, start + 0.28, 0.24, 0.035);
            }
        }
        AlarmKind::Battery => {
            note(&mut recipe, 415.3, 0.19, 0.0, 0.22, 0.05);
            note(&mut recipe, 311.1, 0.19, 0.45, 0.3, 0.09);
        }
    }
    recipe
}

/// A key or button: a small soft tick.
pub fn key() -> Recipe {
    let mut recipe = Recipe::default();
    recipe.ring(1046.5, 0.035, 0.0, 0.004, 0.01);
    recipe.ring(392.0, 0.035, 0.0, 0.004, 0.012);
    recipe
}

/// A message arrives: two gentle rising chimes.
pub fn message() -> Recipe {
    let mut recipe = Recipe::default();
    note(&mut recipe, 587.3, 0.09, 0.0, 0.02, 0.15);
    note(&mut recipe, 880.0, 0.08, 0.14, 0.02, 0.3);
    recipe
}
