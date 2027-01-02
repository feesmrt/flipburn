//! The own guns, heard through the hull: a fast dull rattle. Every round is a thump of its own,
//! a little different from the one before.

use crate::{
    envelope::Shape,
    noise::Noise,
    voice::{Burst, Recipe},
};

/// One round.
pub fn round(chance: &mut Noise) -> Recipe {
    let mut recipe = Recipe::default();
    let pitch = chance.between(0.9, 1.1);
    let loud = chance.between(0.6, 1.3);
    recipe.thump(190.0 * pitch, 85.0 * pitch, 0.17 * loud, 0.0, 0.011);
    recipe.ring(chance.between(290.0, 350.0), 0.05 * loud, 0.0, 0.002, 0.01);
    recipe.burst(Burst {
        from: 120.0,
        to: 620.0,
        level: 0.55 * loud,
        shape: Shape { delay: 0.0, attack: 0.002, hold: 0.002, decay: 0.008 },
    });
    recipe.pan = chance.between(-0.3, 0.3);
    recipe
}
