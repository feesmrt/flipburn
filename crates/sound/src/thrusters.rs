//! Control thrusters: a short dull hiss of cold gas, and a soft knock of the valve as it opens.
//!
//! The nozzles sit in eight blocks of four (`mission::thrusters`): four at the bow, then four at
//! the stern, at 45, 135, 225 and 315°. Each block has one hiss for its nozzles.

use crate::{
    MAX_THRUSTERS, SAMPLE_RATE,
    envelope::{Envelope, Follow, Shape, Wander},
    filter::Filter,
    noise::Noise,
    oscillator::Rotor,
};

const BLOCKS: usize = 8;
const PER_BLOCK: usize = MAX_THRUSTERS / BLOCKS;
/// A nozzle counts as open from this level on.
const OPEN: f64 = 0.02;
/// A block knocks at most this often: once in 70 ms.
const REST: u32 = SAMPLE_RATE * 7 / 100;

#[derive(Clone, Copy, Debug)]
struct Block {
    level: Follow,
    noise: Noise,
    low_cut: Filter,
    high_cut: Filter,
    flutter: Wander,
    knock: Rotor,
    knock_envelope: Envelope,
    knock_level: f64,
    /// The knock that waits to be played: its level.
    waiting: f64,
    rest: u32,
}

/// The sound of all thrusters.
#[derive(Clone, Debug)]
pub struct Thrusters {
    blocks: [Block; BLOCKS],
    open: [bool; MAX_THRUSTERS],
}

impl Thrusters {
    /// All closed.
    pub fn new() -> Self {
        let blocks = std::array::from_fn(|i| {
            let seed = 30 + i as u64;
            let mut noise = Noise::new(seed);
            // No two blocks quite alike, the stern ones darker.
            let cut = if i < 4 { 620.0 } else { 520.0 } * noise.between(0.92, 1.08);
            Block {
                level: Follow::new(0.008, 0.045),
                noise,
                low_cut: Filter::new(190.0, 0.8),
                high_cut: Filter::new(cut, 0.8),
                flutter: Wander::new(seed + 100, 23.0),
                knock: Rotor::new(104.0 + 13.0 * (i % 4) as f64 + if i < 4 { 9.0 } else { 0.0 }),
                knock_envelope: Envelope::default(),
                knock_level: 0.0,
                waiting: 0.0,
                rest: 0,
            }
        });
        Self { blocks, open: [false; MAX_THRUSTERS] }
    }

    /// Sets the level of every nozzle, 0 to 1.
    pub fn set(&mut self, levels: &[f64; MAX_THRUSTERS]) {
        for (b, block) in self.blocks.iter_mut().enumerate() {
            let mut squares = 0.0;
            for n in b * PER_BLOCK..(b + 1) * PER_BLOCK {
                squares += levels[n] * levels[n];
                let open = levels[n] >= OPEN;
                if open && !self.open[n] {
                    block.waiting = block.waiting.max(0.35 + 0.65 * levels[n]);
                }
                self.open[n] = open;
            }
            block.level.set(squares.sqrt().min(1.0));
        }
    }

    /// Adds one sample to `bus`.
    pub fn add_to(&mut self, bus: &mut [f64; 2]) {
        let mut hiss = [0.0; 2];
        let mut knock = [0.0; 2];
        let mut together = 0.0;
        for (i, block) in self.blocks.iter_mut().enumerate() {
            // Port blocks are heard on the left.
            let pan = if i % 4 == 0 || i % 4 == 3 { -0.4 } else { 0.4 };
            let gains = [(1.0 - pan) * 0.5, (1.0 + pan) * 0.5];
            let level = block.level.next_value();
            let flutter = block.flutter.next_value();
            let noise = block.noise.next_value();
            let x = noise * level * (1.0 + 0.25 * flutter);
            let x = block.high_cut.next_value(block.low_cut.next_value(x).high).low;
            together += level * level;

            block.rest = block.rest.saturating_sub(1);
            if block.waiting > 0.0 && block.rest == 0 {
                block.knock_level = block.waiting;
                block.waiting = 0.0;
                block.rest = REST;
                let shape = Shape { delay: 0.0, attack: 0.004, hold: 0.0, decay: 0.014 };
                block.knock_envelope = Envelope::new(shape);
            }
            let thud = if block.knock_level > 0.0 && !block.knock_envelope.done() {
                block.knock.next_value() * block.knock_envelope.next_value() * block.knock_level
            } else {
                0.0
            };
            for (ch, gain) in gains.into_iter().enumerate() {
                hiss[ch] += x * gain;
                knock[ch] += thud * gain;
            }
        }
        // Many open at once are louder, but not eight times.
        let even = 1.0 / (1.0 + 0.35 * together).sqrt();
        for ch in 0..2 {
            bus[ch] += 0.65 * hiss[ch] * even + 0.09 * knock[ch];
        }
    }
}
