//! Sine oscillators.

use crate::SAMPLE_RATE;
use std::f64::consts::TAU;

/// A sine whose pitch may change at any sample, for steady sounds. The phase is kept between 0
/// and 1, so it stays exact however long the game runs.
#[derive(Clone, Copy, Debug, Default)]
pub struct Sine {
    phase: f64,
}

impl Sine {
    /// The value at this sample; then moves on by one sample at `frequency` in Hz.
    pub fn next_value(&mut self, frequency: f64) -> f64 {
        let value = (TAU * self.phase).sin();
        self.phase += frequency / f64::from(SAMPLE_RATE);
        self.phase -= self.phase.floor();
        value
    }
}

/// A sine made by turning a point on a circle, much cheaper than [`Sine`]. It slowly loses
/// precision, so it is only for the short tones of one-shots.
#[derive(Clone, Copy, Debug)]
pub struct Rotor {
    x: f64,
    y: f64,
    cos: f64,
    sin: f64,
}

impl Default for Rotor {
    fn default() -> Self {
        Self { x: 1.0, y: 0.0, cos: 1.0, sin: 0.0 }
    }
}

impl Rotor {
    /// A rotor at phase zero.
    pub fn new(frequency: f64) -> Self {
        let mut rotor = Self::default();
        rotor.tune(frequency);
        rotor
    }

    /// Changes the pitch, keeping the phase.
    pub fn tune(&mut self, frequency: f64) {
        (self.sin, self.cos) = (TAU * frequency / f64::from(SAMPLE_RATE)).sin_cos();
    }

    /// The value at this sample; then moves on by one sample.
    pub fn next_value(&mut self) -> f64 {
        let value = self.y;
        (self.x, self.y) =
            (self.x * self.cos - self.y * self.sin, self.x * self.sin + self.y * self.cos);
        value
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_phase_is_still_right_after_three_hours() {
        // 3 h at 48 kHz are 518,400,000 samples; 437.5 Hz make a whole number of turns in them.
        let mut sine = Sine::default();
        for _ in 0..3 * 3600 * SAMPLE_RATE {
            sine.next_value(437.5);
        }
        let off = sine.phase.min(1.0 - sine.phase);
        assert!(off < 1e-5, "phase off by {off} turns");
    }
}
