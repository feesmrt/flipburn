//! The looks of space: lens flare, dust, fly-through nebulae and the cool colour tint. All of it is
//! only looks and never touches the flight. [`flare`] says where and how strongly the Sun and the
//! engines flare, [`nebula`] holds the invented gas clouds and their haze, [`dust`] the fine
//! particles around the ship, and [`Style`] how strong each effect is at each setting.

pub mod dust;
pub mod flare;
pub mod nebula;

use crate::settings::Effects;

/// How strong the effects are.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Style {
    /// Factor on dark parts of the picture (linear RGB).
    pub shadow_tint: [f64; 3],
    /// Factor on bright parts of the picture.
    pub light_tint: [f64; 3],
    /// Intensity of Bevy's bloom.
    pub bloom_intensity: f64,
    /// Brightness from which light spreads, after exposure.
    pub bloom_threshold: f64,
    /// Strength of the flare of the Sun; 0 switches it off.
    pub flare: f64,
    /// Strength of the flare of the engines.
    pub jet_flare: f64,
    /// Strength of the nebula haze.
    pub haze: f64,
    /// Share of the dust particles that are drawn at all.
    pub dust: f64,
}

impl Style {
    /// The style of a setting; `None` for off, which leaves the picture as it is without effects.
    pub fn of(effects: Effects) -> Option<Self> {
        match effects {
            Effects::Off => None,
            Effects::Low => Some(Self {
                shadow_tint: [0.89, 0.97, 1.11],
                light_tint: [0.985, 0.998, 1.018],
                bloom_intensity: 0.15,
                bloom_threshold: 1.4,
                flare: 0.5,
                jet_flare: 0.4,
                haze: 0.7,
                dust: 0.55,
            }),
            Effects::High => Some(Self {
                shadow_tint: [0.79, 0.94, 1.22],
                light_tint: [0.965, 0.995, 1.04],
                bloom_intensity: 0.19,
                bloom_threshold: 1.2,
                flare: 1.0,
                jet_flare: 1.0,
                haze: 1.0,
                dust: 1.0,
            }),
        }
    }
}

/// 0 below `from`, 1 above `to`, smooth between; `from` may be the larger one.
pub(crate) fn smooth(from: f64, to: f64, x: f64) -> f64 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn off_has_no_style_and_low_is_weaker_than_high() {
        assert_eq!(Style::of(Effects::Off), None);
        let (low, high) = (Style::of(Effects::Low).unwrap(), Style::of(Effects::High).unwrap());
        assert!(low.bloom_intensity < high.bloom_intensity && low.flare < high.flare);
        assert!(low.haze < high.haze && low.dust < high.dust);
        // The tint only cools: red down, blue up, shadows more than light.
        for s in [low, high] {
            assert!(s.shadow_tint[0] < s.light_tint[0] && s.shadow_tint[2] > s.light_tint[2]);
            assert!(s.light_tint[0] < 1.0 && s.light_tint[2] > 1.0);
        }
    }
}
