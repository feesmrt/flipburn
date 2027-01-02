//! The main engine: a deep rumble from filtered noise that moves slowly and irregularly. A drive
//! burns unevenly; a steady tone would sound like an organ.

use crate::{
    envelope::{Follow, Wander},
    filter::{Filter, LowPass4},
    noise::Noise,
};

/// How the engine of a ship sounds. Made from its numbers, so new ships sound right without
/// being listed here.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EngineVoice {
    /// Upper edge of the deep rumble, Hz. Small engines sit higher.
    pub pitch: f32,
    /// How uneven it burns, 0 to 1. Strong drives are rougher.
    pub roughness: f32,
    /// How large the ship is, 0 (about 40 t) to 1 (2500 t and more). It tunes the hull and how
    /// slowly everything moves.
    pub size: f32,
}

impl EngineVoice {
    /// The voice of a ship of `mass` kg without propellant whose engine gives at most
    /// `max_thrust_g` g.
    pub fn new(mass: f64, max_thrust_g: f64) -> Self {
        let mass = if mass.is_finite() { mass.clamp(5e3, 5e7) } else { 500e3 };
        let thrust = if max_thrust_g.is_finite() { max_thrust_g.clamp(0.05, 20.0) } else { 5.0 };
        Self {
            pitch: (55.0 * (500e3 / mass).powf(0.25)).clamp(28.0, 110.0) as f32,
            roughness: (0.25 + 0.25 * (thrust / 0.4).log10()).clamp(0.1, 1.0) as f32,
            size: ((mass / 40e3).log10() / (2500.0_f64 / 40.0).log10()).clamp(0.0, 1.0) as f32,
        }
    }
}

impl Default for EngineVoice {
    /// The Kestrel: 500 t, 5 g.
    fn default() -> Self {
        Self::new(500e3, 5.0)
    }
}

/// Filters are tuned anew every this many samples.
const CONTROL: u64 = 64;

/// One side of the parts that differ between left and right.
#[derive(Clone, Copy, Debug)]
struct Side {
    noise: Noise,
    body: Filter,
    body_cut: LowPass4,
    upper: Filter,
    upper_cut: LowPass4,
}

/// The sound of the engine.
#[derive(Clone, Debug)]
pub struct Engine {
    voice: EngineVoice,
    jet: Follow,
    noise: Noise,
    deep: Filter,
    deep_cut: LowPass4,
    rumble_cut: Filter,
    sides: [Side; 2],
    slow: Wander,
    medium: Wander,
    grain: Wander,
    age: u64,
}

impl Engine {
    /// Silent until set.
    pub fn new() -> Self {
        let side = |seed| Side {
            noise: Noise::new(seed),
            body: Filter::default(),
            body_cut: LowPass4::default(),
            upper: Filter::default(),
            upper_cut: LowPass4::new(340.0),
        };
        let mut engine = Self {
            voice: EngineVoice::default(),
            jet: Follow::new(0.18, 0.35),
            noise: Noise::new(11),
            deep: Filter::default(),
            deep_cut: LowPass4::default(),
            rumble_cut: Filter::new(22.0, 0.707),
            sides: [side(12), side(13)],
            slow: Wander::new(14, 0.7),
            medium: Wander::new(15, 2.9),
            grain: Wander::new(16, 17.0),
            age: 0,
        };
        engine.tune(0.0, 0.0);
        engine
    }

    /// Sets the strength of the jet (0 to 1) and the voice of the ship.
    pub fn set(&mut self, jet: f64, voice: EngineVoice) {
        self.jet.set(jet);
        self.voice = voice;
    }

    fn tune(&mut self, jet: f64, movement: f64) {
        let pitch = f64::from(self.voice.pitch);
        // The harder it burns, the brighter.
        let open = (0.75 + 0.35 * jet) * (1.0 + 0.14 * movement);
        self.deep.tune(pitch * open, 1.1);
        self.deep_cut.tune(pitch * 1.7 * open);
        for (i, side) in self.sides.iter_mut().enumerate() {
            let apart = if i == 0 { 0.97 } else { 1.03 };
            side.body.tune(pitch * 2.1 * open * apart, 1.3);
            side.body_cut.tune(pitch * 3.6 * open);
            side.upper.tune((pitch * 3.9).clamp(140.0, 260.0) * apart, 1.1);
        }
    }

    /// Adds one sample to `bus`.
    pub fn add_to(&mut self, bus: &mut [f64; 2]) {
        let jet = self.jet.next_value();
        // The movement runs on while the engine rests, so that it does not depend on history.
        let calm = 1.0 - 0.35 * f64::from(self.voice.size);
        let slow = self.slow.next_value() * calm;
        let medium = self.medium.next_value();
        let grain = self.grain.next_value();
        let age = self.age;
        self.age += 1;
        if jet == 0.0 {
            return;
        }
        if age.is_multiple_of(CONTROL) {
            self.tune(jet, 0.7 * slow + 0.3 * medium);
        }
        let rough = f64::from(self.voice.roughness);
        let pitch = f64::from(self.voice.pitch);
        // A narrower band of noise is quieter; make up for it.
        let even = (55.0 / pitch).sqrt();
        // Higher tones seem louder, so a small engine gets a little less.
        let small = (55.0 / pitch).powf(0.4).min(1.1);
        let loud = small * jet.powf(0.7) * (1.0 + 0.16 * slow + 0.09 * medium);
        let uneven = 1.0 + 0.55 * rough * grain;

        let x = self.noise.next_value();
        let deep = self.deep_cut.next_value(self.deep.next_value(x).low);
        let deep = self.rumble_cut.next_value(deep).high;
        // Soft clipping adds overtones, so that small speakers play something too.
        let deep = (deep * 9.0 * even).tanh() * 0.3;

        for (out, side) in bus.iter_mut().zip(&mut self.sides) {
            let x = side.noise.next_value();
            let body = side.body_cut.next_value(side.body.next_value(x).band) * 1.1 * even;
            let upper = side.upper_cut.next_value(side.upper.next_value(x).band) * 0.6;
            *out += 1.55 * loud * (deep + (body + upper * (0.6 + 0.4 * jet)) * uneven);
        }
    }
}
