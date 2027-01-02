//! The metal hull. Every sound that reaches the ear through the structure goes through it: a few
//! resonances that they all share, so that it is one ship, and a low-pass that muffles.

use crate::filter::{Filter, LowPass4};

/// Resonances of the hull of a ship of middle size: Hz, how narrow, how loud.
const MODES: [(f64, f64, f64); 5] = [
    (47.0, 9.0, 0.5),
    (79.0, 12.0, 0.6),
    (127.0, 14.0, 0.7),
    (191.0, 16.0, 0.5),
    (307.0, 18.0, 0.35),
];
/// Above this the hull lets little through, Hz.
const MUFFLE: f64 = 760.0;

/// The hull, left and right.
#[derive(Clone, Debug)]
pub struct Hull {
    modes: [[Filter; MODES.len()]; 2],
    muffle: [LowPass4; 2],
    rumble: [Filter; 2],
    size: f64,
}

impl Hull {
    /// A hull of middle size.
    pub fn new() -> Self {
        let mut hull = Self {
            modes: [[Filter::default(); MODES.len()]; 2],
            muffle: [LowPass4::new(MUFFLE); 2],
            // Below this nobody hears anything, it would only use up headroom.
            rumble: [Filter::new(24.0, 0.707); 2],
            size: -1.0,
        };
        hull.set(0.6);
        hull
    }

    /// Tunes the resonances to the size of the ship, 0 to 1: large hulls ring lower.
    pub fn set(&mut self, size: f64) {
        if size == self.size {
            return;
        }
        self.size = size;
        let scale = 1.3 - 0.45 * size;
        for (side, filters) in self.modes.iter_mut().enumerate() {
            let apart = if side == 0 { 0.99 } else { 1.01 };
            for (filter, (frequency, q, _)) in filters.iter_mut().zip(MODES) {
                filter.tune(frequency * scale * apart, q);
            }
        }
    }

    /// What of `bus` arrives in the cabin.
    pub fn next_value(&mut self, bus: [f64; 2]) -> [f64; 2] {
        std::array::from_fn(|side| {
            let mut out = bus[side];
            for (filter, (.., level)) in self.modes[side].iter_mut().zip(MODES) {
                out += level * filter.next_value(bus[side]).band;
            }
            let out = self.muffle[side].next_value(out);
            self.rumble[side].next_value(out).high
        })
    }
}
