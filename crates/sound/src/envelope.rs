//! How loudness changes over time: following a setting, swelling and dying, wandering.

use crate::{SAMPLE_RATE, noise::Noise};

/// A value that follows its goal softly, sample by sample, so that nothing jumps.
#[derive(Clone, Copy, Debug, Default)]
pub struct Follow {
    value: f64,
    goal: f64,
    rise: f64,
    fall: f64,
}

impl Follow {
    /// Starts at zero. `rise` and `fall` are the times in s to cover about two thirds of the way.
    pub fn new(rise: f64, fall: f64) -> Self {
        let step = |time: f64| 1.0 - (-1.0 / (time * f64::from(SAMPLE_RATE))).exp();
        Self { value: 0.0, goal: 0.0, rise: step(rise), fall: step(fall) }
    }

    /// Where the value shall go.
    pub fn set(&mut self, goal: f64) {
        self.goal = goal;
    }

    /// The value at this sample.
    pub fn next_value(&mut self) -> f64 {
        let way = self.goal - self.value;
        if way.abs() < 1e-5 {
            // Arrive, so that "off" is exactly off.
            self.value = self.goal;
        } else {
            self.value += way * if way > 0.0 { self.rise } else { self.fall };
        }
        self.value
    }
}

/// The loudness of a one-shot tone or noise: nothing for `delay`, up in `attack`, stays for
/// `hold`, then dies away, to a third after every `decay`. All in s.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Shape {
    /// Wait before the start.
    pub delay: f64,
    /// Time to swell.
    pub attack: f64,
    /// Time at full loudness.
    pub hold: f64,
    /// Time constant of dying away.
    pub decay: f64,
}

/// A [`Shape`] being played.
#[derive(Clone, Copy, Debug, Default)]
pub struct Envelope {
    delay: u32,
    attack: u32,
    hold: u32,
    factor: f64,
    age: u32,
    level: f64,
    done: bool,
}

impl Envelope {
    /// Starts to play the shape.
    pub fn new(shape: Shape) -> Self {
        let samples = |s: f64| (s * f64::from(SAMPLE_RATE)) as u32;
        Self {
            delay: samples(shape.delay),
            attack: samples(shape.attack).max(1),
            hold: samples(shape.hold),
            factor: (-1.0 / (shape.decay.max(1e-4) * f64::from(SAMPLE_RATE))).exp(),
            age: 0,
            level: 0.0,
            done: false,
        }
    }

    /// Whether it has died away.
    pub fn done(&self) -> bool {
        self.done
    }

    /// The loudness at this sample, 0 to 1.
    pub fn next_value(&mut self) -> f64 {
        if self.done || self.age < self.delay {
            self.age = self.age.saturating_add(1);
            return 0.0;
        }
        let t = self.age - self.delay;
        self.age += 1;
        if t < self.attack {
            let u = f64::from(t) / f64::from(self.attack);
            self.level = u * u * (3.0 - 2.0 * u);
        } else if t < self.attack + self.hold {
            self.level = 1.0;
        } else {
            self.level *= self.factor;
            // -90 dB.
            if self.level < 3e-5 {
                self.level = 0.0;
                self.done = true;
            }
        }
        self.level
    }
}

/// Slow irregular movement between -1 and 1: a new random point `rate` times a second, joined
/// smoothly.
#[derive(Clone, Copy, Debug)]
pub struct Wander {
    noise: Noise,
    from: f64,
    to: f64,
    phase: f64,
    step: f64,
}

impl Wander {
    /// Movement with about `rate` changes per second.
    pub fn new(seed: u64, rate: f64) -> Self {
        let mut noise = Noise::new(seed);
        let (from, to) = (noise.next_value(), noise.next_value());
        Self { noise, from, to, phase: 0.0, step: rate / f64::from(SAMPLE_RATE) }
    }

    /// The value at this sample.
    pub fn next_value(&mut self) -> f64 {
        let u = self.phase;
        let value = self.from + (self.to - self.from) * u * u * (3.0 - 2.0 * u);
        self.phase += self.step;
        if self.phase >= 1.0 {
            self.phase -= 1.0;
            (self.from, self.to) = (self.to, self.noise.next_value());
        }
        value
    }
}
