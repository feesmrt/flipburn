//! Blows on the hull: rocks, bumping into a dock, and the end of the ship.

use crate::{
    envelope::Shape,
    noise::Noise,
    voice::{Burst, Recipe},
};

/// Modes of a metal plate, not harmonic, so that it clangs and does not chime: Hz.
const PLATE: [f64; 5] = [149.0, 233.0, 347.0, 461.0, 617.0];

/// A rock strikes; `force` 0 to 1.
pub fn strike(force: f64, chance: &mut Noise) -> Recipe {
    let mut recipe = Recipe::default();
    let loud = 0.75 * (0.25 + 0.75 * force);
    // Heavier blows sound lower and ring longer.
    let size = 1.15 - 0.35 * force;
    recipe.thump(120.0 * size, 48.0 * size, 0.42 * loud, 0.0, 0.05 + 0.08 * force);
    for (i, mode) in PLATE.into_iter().enumerate() {
        let frequency = mode * size * chance.between(0.93, 1.07);
        let level = 0.27 * loud / (1.0 + 0.3 * i as f64) * chance.between(0.6, 1.3);
        // High modes die first.
        let decay = (0.1 + 0.3 * force) / (1.0 + 0.45 * i as f64);
        // Two close together beat against each other, as the plate is never quite even.
        recipe.ring(frequency, level, 0.0, 0.0025, decay);
        let twin = frequency + chance.between(5.0, 19.0);
        recipe.ring(twin, 0.7 * level, 0.0, 0.0025, 0.7 * decay);
    }
    recipe.burst(Burst {
        from: 60.0,
        to: 750.0,
        level: 2.1 * loud,
        shape: Shape { delay: 0.0, attack: 0.002, hold: 0.006, decay: 0.045 },
    });
    // The plate rustling on after the blow, then loose things rattling.
    recipe.burst(Burst {
        from: 140.0,
        to: 520.0,
        level: 0.6 * loud,
        shape: Shape { delay: 0.01, attack: 0.01, hold: 0.0, decay: 0.1 + 0.16 * force },
    });
    recipe.burst(Burst {
        from: 300.0,
        to: 700.0,
        level: 0.3 * force,
        shape: Shape { delay: chance.between(0.09, 0.16), attack: 0.004, hold: 0.0, decay: 0.04 },
    });
    recipe.pan = chance.between(-0.5, 0.5);
    recipe
}

/// Bumping into something while docking; `force` 0 to 1.
pub fn bump(force: f64, chance: &mut Noise) -> Recipe {
    let mut recipe = Recipe::default();
    let loud = 0.3 + 0.7 * force;
    recipe.thump(85.0, 44.0, 0.45 * loud, 0.0, 0.09);
    for (i, mode) in [118.0, 196.0, 331.0].into_iter().enumerate() {
        let frequency = mode * chance.between(0.95, 1.05);
        recipe.ring(frequency, 0.13 * loud / (1.0 + i as f64), 0.0, 0.004, 0.2);
    }
    recipe.burst(Burst {
        from: 50.0,
        to: 420.0,
        level: 0.8 * loud,
        shape: Shape { delay: 0.0, attack: 0.004, hold: 0.01, decay: 0.045 },
    });
    recipe
}

/// Length of the blow of the explosion in s; after it there is silence.
pub const EXPLOSION: f64 = 1.8;

/// The ship breaks apart.
pub fn explosion() -> Recipe {
    let mut recipe = Recipe::default();
    recipe.thump(95.0, 26.0, 0.46, 0.0, 0.32);
    recipe.thump(160.0, 55.0, 0.26, 0.0, 0.18);
    for (frequency, level) in [(83.0, 0.13), (131.0, 0.11), (229.0, 0.08), (367.0, 0.06)] {
        recipe.ring(frequency, level, 0.01, 0.006, 0.25);
    }
    recipe.burst(Burst {
        from: 30.0,
        to: 700.0,
        level: 1.1,
        shape: Shape { delay: 0.0, attack: 0.003, hold: 0.06, decay: 0.14 },
    });
    recipe.burst(Burst {
        from: 25.0,
        to: 180.0,
        level: 1.6,
        shape: Shape { delay: 0.03, attack: 0.05, hold: 0.25, decay: 0.28 },
    });
    recipe
}
