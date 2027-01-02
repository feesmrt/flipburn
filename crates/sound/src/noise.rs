//! Seeded random numbers, so that the same inputs always give the same sound.

/// A source of white noise (xorshift64*).
#[derive(Clone, Copy, Debug)]
pub struct Noise {
    state: u64,
}

impl Noise {
    /// A source of its own for every `seed`.
    pub fn new(seed: u64) -> Self {
        // Spread small seeds over all bits; the state must never be zero.
        let mixed = (seed ^ 0x9E37_79B9_7F4A_7C15).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        Self { state: mixed | 1 }
    }

    /// The next value, evenly spread over -1 to 1.
    pub fn next_value(&mut self) -> f64 {
        self.state ^= self.state >> 12;
        self.state ^= self.state << 25;
        self.state ^= self.state >> 27;
        let bits = self.state.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 11;
        bits as f64 / (1_u64 << 52) as f64 - 1.0
    }

    /// A value between `low` and `high`.
    pub fn between(&mut self, low: f64, high: f64) -> f64 {
        low + (high - low) * 0.5 * (self.next_value() + 1.0)
    }
}
