//! At a dock: the latches, the pressure, undocking, and fuel flowing.

use crate::{
    envelope::{Follow, Shape, Wander},
    filter::{Filter, LowPass4},
    noise::Noise,
    oscillator::Sine,
    voice::{Burst, Recipe},
};

// A heavy clunk of a latch at `delay` s: a thump, a few short metal modes and the impact.
fn clunk(recipe: &mut Recipe, delay: f64, size: f64, loud: f64, chance: &mut Noise) {
    recipe.thump(130.0 * size, 58.0 * size, 0.42 * loud, delay, 0.06);
    for (mode, level) in [(173.0, 0.11), (184.0, 0.08), (277.0, 0.07), (449.0, 0.035)] {
        let frequency = mode * size * chance.between(0.96, 1.04);
        recipe.ring(frequency, level * loud, delay, 0.003, 0.065);
    }
    recipe.burst(Burst {
        from: 80.0,
        to: 650.0,
        level: 1.5 * loud,
        shape: Shape { delay, attack: 0.002, hold: 0.004, decay: 0.032 },
    });
}

// Air rushing through a valve.
fn pressure(recipe: &mut Recipe, delay: f64, level: f64, hold: f64) {
    recipe.burst(Burst {
        from: 260.0,
        to: 820.0,
        level,
        shape: Shape { delay, attack: 0.07, hold, decay: 0.4 },
    });
}

/// The latches close: two clunks, then the pressure is let in.
pub fn latch(chance: &mut Noise) -> Recipe {
    let mut recipe = Recipe::default();
    clunk(&mut recipe, 0.0, 1.15, 0.65, chance);
    clunk(&mut recipe, 0.28, 0.85, 1.0, chance);
    pressure(&mut recipe, 0.62, 0.28, 0.5);
    recipe
}

/// The latches open: the pressure goes, a clunk, and a last knock.
pub fn undock(chance: &mut Noise) -> Recipe {
    let mut recipe = Recipe::default();
    pressure(&mut recipe, 0.0, 0.22, 0.2);
    clunk(&mut recipe, 0.55, 0.95, 0.85, chance);
    clunk(&mut recipe, 0.9, 1.3, 0.35, chance);
    recipe
}

/// Fuel flowing through the pipes: gurgling noise and the slow beat of a pump.
#[derive(Clone, Debug)]
pub struct Refuel {
    level: Follow,
    noise: [Noise; 2],
    pipes: [Filter; 2],
    cut: [LowPass4; 2],
    gurgle: [Wander; 2],
    pump: Sine,
    beat: Sine,
    age: u32,
}

impl Refuel {
    /// Not flowing.
    pub fn new() -> Self {
        Self {
            level: Follow::new(0.4, 0.25),
            noise: [Noise::new(50), Noise::new(51)],
            pipes: [Filter::new(240.0, 4.0), Filter::new(390.0, 5.0)],
            cut: [LowPass4::new(600.0); 2],
            gurgle: [Wander::new(52, 7.0), Wander::new(53, 11.0)],
            pump: Sine::default(),
            beat: Sine::default(),
            age: 0,
        }
    }

    /// How much flows, 0 to 1.
    pub fn set(&mut self, level: f64) {
        self.level.set(level);
    }

    /// Adds one sample to `bus`.
    pub fn add_to(&mut self, bus: &mut [f64; 2]) {
        let level = self.level.next_value();
        let moves = [self.gurgle[0].next_value(), self.gurgle[1].next_value()];
        let age = self.age;
        self.age = self.age.wrapping_add(1);
        if level == 0.0 {
            return;
        }
        if age.is_multiple_of(32) {
            self.pipes[0].tune(240.0 * (1.0 + 0.35 * moves[0]), 4.0);
            self.pipes[1].tune(390.0 * (1.0 + 0.3 * moves[1]), 5.0);
        }
        let beat = self.beat.next_value(2.4).max(0.0);
        let pump = self.pump.next_value(46.0) * beat * beat * 0.012;
        let mut flow = [0.0; 2];
        for i in 0..2 {
            let x = self.noise[i].next_value();
            let bubble = 0.65 + 0.35 * moves[1 - i];
            flow[i] = self.cut[i].next_value(self.pipes[i].next_value(x).band) * 0.42 * bubble;
        }
        bus[0] += level * (pump + flow[0] + 0.4 * flow[1]);
        bus[1] += level * (pump + flow[1] + 0.4 * flow[0]);
    }
}
