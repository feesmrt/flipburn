//! Machines on board: the motor that folds the solar arrays and the tractor beam.

use crate::{
    envelope::{Follow, Wander},
    filter::LowPass4,
    noise::Noise,
    oscillator::Sine,
};

/// The motor of the solar arrays: a quiet whirr with the teeth of its gear.
#[derive(Clone, Debug)]
pub struct Arrays {
    level: Follow,
    motor: [Sine; 3],
    teeth: Sine,
    noise: Noise,
    cut: LowPass4,
    load: Wander,
}

impl Arrays {
    /// Standing still.
    pub fn new() -> Self {
        Self {
            level: Follow::new(0.15, 0.08),
            motor: [Sine::default(); 3],
            teeth: Sine::default(),
            noise: Noise::new(60),
            cut: LowPass4::new(520.0),
            load: Wander::new(61, 3.0),
        }
    }

    /// Whether the motor runs, 0 to 1.
    pub fn set(&mut self, level: f64) {
        self.level.set(level);
    }

    /// Adds one sample to `bus`.
    pub fn add_to(&mut self, bus: &mut [f64; 2]) {
        let level = self.level.next_value();
        let load = self.load.next_value();
        if level == 0.0 {
            return;
        }
        // The motor speeds up as it starts and labours a little.
        let speed = (0.6 + 0.4 * level) * (1.0 + 0.025 * load);
        let [a, b, c] = &mut self.motor;
        let whirr = a.next_value(86.0 * speed)
            + 0.5 * b.next_value(172.3 * speed)
            + 0.35 * c.next_value(346.0 * speed);
        let tooth = self.teeth.next_value(21.0 * speed).max(0.0).powi(3);
        let grind = self.cut.next_value(self.noise.next_value() * tooth);
        let x = level * (0.016 * whirr * (1.0 + 0.3 * load) + 0.34 * grind);
        bus[0] += x;
        bus[1] += x;
    }
}

/// The tractor beam: a low electric hum that rises with the pull.
#[derive(Clone, Debug)]
pub struct Beam {
    level: Follow,
    pull: Follow,
    tones: [Sine; 5],
    noise: Noise,
    cut: LowPass4,
    waver: Wander,
}

impl Beam {
    /// Off.
    pub fn new() -> Self {
        Self {
            level: Follow::new(0.06, 0.15),
            pull: Follow::new(0.25, 0.25),
            tones: [Sine::default(); 5],
            noise: Noise::new(62),
            cut: LowPass4::new(420.0),
            waver: Wander::new(63, 5.0),
        }
    }

    /// How hard it pulls, 0 (off) to 1.
    pub fn set(&mut self, pull: f64) {
        self.level.set(if pull > 0.0 { 1.0 } else { 0.0 });
        self.pull.set(pull);
    }

    /// Adds one sample to `bus`.
    pub fn add_to(&mut self, bus: &mut [f64; 2]) {
        let level = self.level.next_value();
        let pull = self.pull.next_value();
        let waver = self.waver.next_value();
        if level == 0.0 {
            return;
        }
        let pitch = (52.0 + 46.0 * pull) * (1.0 + 0.006 * waver);
        let [a, b, c, d, e] = &mut self.tones;
        // Two slightly different pairs beat against each other.
        let hum = a.next_value(pitch) + 0.6 * b.next_value(2.0 * pitch);
        let shimmer = 0.4 * c.next_value(3.0 * pitch + 0.9);
        let left = d.next_value(2.0 * pitch + 0.6);
        let right = e.next_value(2.0 * pitch - 0.7);
        // The current makes the noise around it pulse twice a period.
        let buzz = self.cut.next_value(self.noise.next_value()) * hum.abs();
        let loud = level * (0.35 + 0.65 * pull) * (1.0 + 0.18 * waver) * 0.045;
        bus[0] += loud * (hum + shimmer + 0.45 * left + 1.4 * buzz);
        bus[1] += loud * (hum + shimmer + 0.45 * right + 1.4 * buzz);
    }
}
