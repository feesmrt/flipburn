//! The cabin: as long as there is power, a very quiet hum of the electrics and air from the
//! vents. Heard in the cabin itself, not through the hull.

use crate::{
    envelope::{Follow, Wander},
    filter::{Filter, LowPass4},
    noise::Noise,
    oscillator::Sine,
};

/// The sound of the cabin.
#[derive(Clone, Debug)]
pub struct Cabin {
    power: Follow,
    hum: [Sine; 3],
    noise: [Noise; 2],
    low_cut: [Filter; 2],
    high_cut: [LowPass4; 2],
    breath: Wander,
}

impl Cabin {
    /// Dark and silent.
    pub fn new() -> Self {
        Self {
            power: Follow::new(0.8, 0.25),
            hum: [Sine::default(); 3],
            noise: [Noise::new(70), Noise::new(71)],
            low_cut: [Filter::new(160.0, 0.707); 2],
            high_cut: [LowPass4::new(750.0); 2],
            breath: Wander::new(72, 0.35),
        }
    }

    /// How much power there is, 0 to 1.
    pub fn set(&mut self, power: f64) {
        self.power.set(power);
    }

    /// Adds one sample to `bus`.
    pub fn add_to(&mut self, bus: &mut [f64; 2]) {
        let power = self.power.next_value();
        let breath = self.breath.next_value();
        if power == 0.0 {
            return;
        }
        let [a, b, c] = &mut self.hum;
        let hum = 0.0045 * a.next_value(58.0)
            + 0.003 * b.next_value(116.0)
            + 0.0012 * c.next_value(232.6);
        for (i, out) in bus.iter_mut().enumerate() {
            let x = self.noise[i].next_value() * (1.0 + 0.15 * breath);
            let air = self.high_cut[i].next_value(self.low_cut[i].next_value(x).high);
            *out += power * (hum + 0.032 * air);
        }
    }
}
