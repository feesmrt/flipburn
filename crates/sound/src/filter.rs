//! Filters: they take frequencies out of a signal.

use crate::SAMPLE_RATE;
use std::f64::consts::PI;

/// Values this small are set to zero: inaudible, and silence becomes exactly silent.
const TINY: f64 = 1e-12;

fn flush(x: f64) -> f64 {
    if x.abs() < TINY { 0.0 } else { x }
}

/// A second-order filter (state variable filter after Zavalishin): 12 dB per octave. It stays
/// stable while its frequency changes.
#[derive(Clone, Copy, Debug, Default)]
pub struct Filter {
    a1: f64,
    a2: f64,
    a3: f64,
    k: f64,
    s1: f64,
    s2: f64,
}

/// What comes out of a [`Filter`] at one sample.
#[derive(Clone, Copy, Debug)]
pub struct Bands {
    /// Everything below the frequency.
    pub low: f64,
    /// Around the frequency; loudness 1 right at it.
    pub band: f64,
    /// Everything above the frequency.
    pub high: f64,
}

impl Filter {
    /// A filter at `frequency` in Hz. `q` is how narrow it rings; 0.707 does not ring.
    pub fn new(frequency: f64, q: f64) -> Self {
        let mut filter = Self::default();
        filter.tune(frequency, q);
        filter
    }

    /// Changes frequency and `q` without losing what is ringing.
    pub fn tune(&mut self, frequency: f64, q: f64) {
        let g = (PI * frequency.clamp(5.0, 0.45 * f64::from(SAMPLE_RATE)) / f64::from(SAMPLE_RATE))
            .tan();
        self.k = 1.0 / q.max(0.1);
        self.a1 = 1.0 / (1.0 + g * (g + self.k));
        self.a2 = g * self.a1;
        self.a3 = g * self.a2;
    }

    /// Takes one sample in and gives the three bands.
    pub fn next_value(&mut self, x: f64) -> Bands {
        let v3 = x - self.s2;
        let v1 = self.a1 * self.s1 + self.a2 * v3;
        let v2 = self.s2 + self.a2 * self.s1 + self.a3 * v3;
        self.s1 = flush(2.0 * v1 - self.s1);
        self.s2 = flush(2.0 * v2 - self.s2);
        Bands { low: v2, band: self.k * v1, high: x - self.k * v1 - v2 }
    }
}

/// A fourth-order low-pass, 24 dB per octave, flat up to the frequency.
#[derive(Clone, Copy, Debug, Default)]
pub struct LowPass4 {
    stages: [Filter; 2],
}

impl LowPass4 {
    /// A low-pass at `frequency` in Hz.
    pub fn new(frequency: f64) -> Self {
        Self { stages: [Filter::new(frequency, 0.541), Filter::new(frequency, 1.307)] }
    }

    /// Changes the frequency without losing what is ringing.
    pub fn tune(&mut self, frequency: f64) {
        let [a, b] = &mut self.stages;
        a.tune(frequency, 0.541);
        b.tune(frequency, 1.307);
    }

    /// Takes one sample in and gives the filtered one.
    pub fn next_value(&mut self, x: f64) -> f64 {
        let [a, b] = &mut self.stages;
        b.next_value(a.next_value(x).low).low
    }
}
