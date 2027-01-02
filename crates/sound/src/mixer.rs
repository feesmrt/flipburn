//! The end of the chain: low tones in the middle, the volume, and a limiter.

use crate::{envelope::Follow, filter::Filter};

/// Up to here the limiter changes nothing.
const KNEE: f64 = 0.7;
/// Differences between left and right below this frequency are taken out, Hz.
const MONO_BELOW: f64 = 150.0;

/// Bends what is louder than [`KNEE`] softly towards 1, which it never exceeds.
pub fn limit(x: f64) -> f64 {
    let loud = x.abs();
    if loud <= KNEE {
        x
    } else {
        (KNEE + (1.0 - KNEE) * ((loud - KNEE) / (1.0 - KNEE)).tanh()).copysign(x)
    }
}

/// The master of the effects.
#[derive(Clone, Debug)]
pub struct Master {
    volume: Follow,
    side: [Filter; 2],
}

impl Master {
    /// Silent until a volume is set.
    pub fn new() -> Self {
        Self { volume: Follow::new(0.03, 0.03), side: [Filter::new(MONO_BELOW, 0.707); 2] }
    }

    /// The volume of the effects, 0 to 1.
    pub fn set(&mut self, volume: f64) {
        self.volume.set(volume);
    }

    /// The finished sample. `extra` joins after the volume and before the limiter.
    pub fn next_value(&mut self, [left, right]: [f64; 2], extra: [f64; 2]) -> [f32; 2] {
        let middle = 0.5 * (left + right);
        let mut side = 0.5 * (left - right);
        for filter in &mut self.side {
            side = filter.next_value(side).high;
        }
        let volume = self.volume.next_value();
        [
            limit((middle + side) * volume + extra[0]) as f32,
            limit((middle - side) * volume + extra[1]) as f32,
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_limiter_leaves_normal_levels_alone() {
        for x in [-0.7, -0.3, 0.0, 0.5, 0.7] {
            assert_eq!(limit(x), x);
        }
        for x in [0.71, 1.0, 3.0, 1e9] {
            assert!(limit(x) > 0.7 && limit(x) <= 1.0);
            assert_eq!(limit(-x), -limit(x));
        }
    }
}
