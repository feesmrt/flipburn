//! The sounds of the own ship, made from nothing but numbers: no samples, no engine, no
//! dependencies. Space carries no sound, so everything heard comes from the own ship, either
//! through its structure (muffled, see [`hull`]) or from the cabin itself.
//!
//! The caller describes the steady state in a [`Scene`], reports single events as [`Cue`]s and
//! lets a [`Synth`] render stereo samples at [`SAMPLE_RATE`].
//!
//! ```
//! use sound::{Cue, Scene, Synth};
//!
//! let mut synth = Synth::new();
//! synth.set(Scene { jet: 0.5, power: 1.0, ..Scene::default() });
//! synth.cue(Cue::Latch);
//! let mut block = [[0.0; 2]; 256];
//! synth.render(&mut block);
//! ```
//!
//! After [`Synth::new`] nothing allocates, locks, panics or reads and writes files, so rendering
//! may run on the sound thread. The same calls at the same sample positions give the same
//! samples, whatever the block size.

#![warn(missing_docs)]

mod cabin;
mod docking;
mod engine;
mod envelope;
mod filter;
mod guns;
mod hull;
mod impacts;
mod machines;
mod mixer;
pub mod music;
mod noise;
mod oscillator;
mod signals;
mod thrusters;
mod voice;
pub mod wav;

pub use engine::EngineVoice;
pub use signals::AlarmKind;

use noise::Noise;
use voice::Pool;

/// Samples per second and channel.
pub const SAMPLE_RATE: u32 = 48_000;
/// Nozzles of the control thrusters, as `mission::thrusters::COUNT`.
pub const MAX_THRUSTERS: usize = 32;

/// The steady state of the ship, as far as it can be heard. All levels go from 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scene {
    /// Strength of the jet of the main engine, as a share of the ship's full thrust.
    pub jet: f32,
    /// How the engine of this ship sounds.
    pub engine: EngineVoice,
    /// Level of every nozzle, in the order of `mission::thrusters`.
    pub thrusters: [f32; MAX_THRUSTERS],
    /// Pull of the tractor beam.
    pub beam: f32,
    /// Whether the motor of the solar arrays runs.
    pub arrays: f32,
    /// Whether fuel flows.
    pub refuel: f32,
    /// Power in the cabin.
    pub power: f32,
    /// Volume of all effects.
    pub volume: f32,
}

impl Default for Scene {
    /// Everything off, at full volume: silent.
    fn default() -> Self {
        Self {
            jet: 0.0,
            engine: EngineVoice::default(),
            thrusters: [0.0; MAX_THRUSTERS],
            beam: 0.0,
            arrays: 0.0,
            refuel: 0.0,
            power: 0.0,
            volume: 1.0,
        }
    }
}

/// Something that happens once.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cue {
    /// One of the own guns fires a round.
    Round,
    /// A rock strikes the hull.
    Strike {
        /// How hard, 0 to 1.
        force: f32,
    },
    /// The latches of a dock close.
    Latch,
    /// The ship bumps into something.
    Bump {
        /// How hard, 0 to 1.
        force: f32,
    },
    /// The latches open.
    Undock,
    /// The own ship explodes. Afterwards there is silence until [`Synth::reset`].
    Explosion,
    /// An alarm sounds once; the caller decides how often.
    Alarm(AlarmKind),
    /// A key or button was pressed.
    Key,
    /// A message arrived.
    Message,
}

/// The loudness of the other sounds falls to nothing in this many samples at the explosion.
const DEAFEN: u32 = SAMPLE_RATE / 25;
/// Samples of the blow of the explosion, and of the fade at its end.
const BLOW: u32 = (impacts::EXPLOSION * SAMPLE_RATE as f64) as u32;
const BLOW_END: u32 = SAMPLE_RATE / 4;
/// Rounds that arrive at once are spread out, as far apart as they come on average, within
/// these limits in samples.
const ROUND_GAP: (f64, f64) = (SAMPLE_RATE as f64 / 200.0, SAMPLE_RATE as f64 / 40.0);
/// Rounds per second are averaged over about this many samples.
const ROUND_MEMORY: f64 = SAMPLE_RATE as f64 / 8.0;
/// But none waits longer than this.
const ROUND_WAIT: u64 = SAMPLE_RATE as u64 / 40;

/// The synthesizer of all effects. One-shots play on a fixed number of voices, apart for guns,
/// blows, signals and keys; if all of a kind are busy, the oldest fades out in 4 ms and makes
/// room.
#[derive(Clone, Debug)]
pub struct Synth {
    engine: engine::Engine,
    thrusters: thrusters::Thrusters,
    refuel: docking::Refuel,
    arrays: machines::Arrays,
    beam: machines::Beam,
    cabin: cabin::Cabin,
    hull: hull::Hull,
    master: mixer::Master,
    guns: Pool<12>,
    knocks: Pool<6>,
    signals: Pool<4>,
    /// Keys apart, so that typing never cuts off an alarm.
    keys: Pool<3>,
    blast: Pool<1>,
    chance: Noise,
    /// Samples rendered so far.
    time: u64,
    /// When the next round may start.
    next_round: u64,
    /// Rounds lately, for their average spacing, and when the last one was asked for.
    rounds: f64,
    last_round: u64,
    /// Samples since the explosion.
    exploded: Option<u32>,
}

impl Default for Synth {
    fn default() -> Self {
        Self::new()
    }
}

/// A level from 0 to 1; anything that is no number counts as 0.
fn level(x: f32) -> f64 {
    if x.is_finite() { f64::from(x.clamp(0.0, 1.0)) } else { 0.0 }
}

impl Synth {
    /// A silent ship. Nothing is heard until a [`Scene`] is set, which also sets the volume.
    pub fn new() -> Self {
        Self {
            engine: engine::Engine::new(),
            thrusters: thrusters::Thrusters::new(),
            refuel: docking::Refuel::new(),
            arrays: machines::Arrays::new(),
            beam: machines::Beam::new(),
            cabin: cabin::Cabin::new(),
            hull: hull::Hull::new(),
            master: mixer::Master::new(),
            guns: Pool::new(),
            knocks: Pool::new(),
            signals: Pool::new(),
            keys: Pool::new(),
            blast: Pool::new(),
            chance: Noise::new(1),
            time: 0,
            next_round: 0,
            rounds: 0.0,
            last_round: 0,
            exploded: None,
        }
    }

    /// Back to a silent new ship, also after an explosion. Set the scene again afterwards.
    pub fn reset(&mut self) {
        *self = Self::new();
    }

    /// Sets the steady state. The sound moves towards it softly. Values outside 0 to 1 are
    /// clamped.
    pub fn set(&mut self, scene: Scene) {
        if self.exploded.is_some() {
            return;
        }
        let voice = EngineVoice {
            pitch: if scene.engine.pitch.is_finite() {
                scene.engine.pitch.clamp(20.0, 150.0)
            } else {
                55.0
            },
            roughness: level(scene.engine.roughness) as f32,
            size: level(scene.engine.size) as f32,
        };
        self.engine.set(level(scene.jet), voice);
        self.hull.set(f64::from(voice.size));
        self.thrusters.set(&scene.thrusters.map(level));
        self.beam.set(level(scene.beam));
        self.arrays.set(level(scene.arrays));
        self.refuel.set(level(scene.refuel));
        self.cabin.set(level(scene.power));
        self.master.set(level(scene.volume));
    }

    /// Starts a one-shot with the next sample. After an explosion it is ignored.
    pub fn cue(&mut self, cue: Cue) {
        if self.exploded.is_some() {
            return;
        }
        let seed = self.chance.next_value().to_bits();
        let chance = &mut self.chance;
        match cue {
            Cue::Round => {
                let mut recipe = guns::round(chance);
                // Never quite even, or many guns would hum a tone.
                let uneven = chance.between(0.65, 1.35);
                let since = (self.time - self.last_round) as f64;
                self.rounds = self.rounds * (-since / ROUND_MEMORY).exp() + 1.0;
                self.last_round = self.time;
                let gap = (ROUND_MEMORY / self.rounds).clamp(ROUND_GAP.0, ROUND_GAP.1);
                let start = self.next_round.clamp(self.time, self.time + ROUND_WAIT);
                self.next_round = start + (gap * uneven) as u64;
                recipe.later((start - self.time) as f64 / f64::from(SAMPLE_RATE));
                self.guns.play(recipe, seed);
            }
            Cue::Strike { force } => {
                self.knocks.play(impacts::strike(level(force), chance), seed);
            }
            Cue::Bump { force } => self.knocks.play(impacts::bump(level(force), chance), seed),
            Cue::Latch => self.knocks.play(docking::latch(chance), seed),
            Cue::Undock => self.knocks.play(docking::undock(chance), seed),
            Cue::Explosion => {
                self.blast.play(impacts::explosion(), seed);
                self.exploded = Some(0);
            }
            Cue::Alarm(kind) => self.signals.play(signals::alarm(kind), seed),
            Cue::Key => self.keys.play(signals::key(), seed),
            Cue::Message => self.signals.play(signals::message(), seed),
        }
    }

    /// Writes the next samples (left, right) into `out`, replacing what is there. No sample is
    /// outside -1 to 1.
    pub fn render(&mut self, out: &mut [[f32; 2]]) {
        self.render_with(out, || [0.0; 2]);
    }

    /// Like [`Synth::render`], but with `extra` added to every sample in front of the limiter, for
    /// the music. The volume of the [`Scene`] does not touch it, and at the explosion it falls
    /// silent with the rest. `extra` is asked once per sample.
    pub fn render_with(&mut self, out: &mut [[f32; 2]], mut extra: impl FnMut() -> [f64; 2]) {
        for sample in out {
            *sample = self.next_sample(extra());
        }
    }

    fn next_sample(&mut self, extra: [f64; 2]) -> [f32; 2] {
        // How much of the ship is still to be heard, and of the blow.
        let (mut ship, mut blow) = (1.0, 0.0);
        if let Some(age) = self.exploded {
            if age >= BLOW {
                return [0.0; 2];
            }
            self.exploded = Some(age + 1);
            ship = f64::from(DEAFEN.saturating_sub(age)) / f64::from(DEAFEN);
            blow = (f64::from(BLOW - 1 - age) / f64::from(BLOW_END)).min(1.0);
        }
        self.time += 1;

        let mut structure = [0.0; 2];
        let mut cabin = [0.0; 2];
        if ship > 0.0 {
            self.engine.add_to(&mut structure);
            self.thrusters.add_to(&mut structure);
            self.refuel.add_to(&mut structure);
            self.arrays.add_to(&mut structure);
            self.beam.add_to(&mut structure);
            self.guns.add_to(&mut structure);
            self.knocks.add_to(&mut structure);
            self.cabin.add_to(&mut cabin);
            self.signals.add_to(&mut cabin);
            self.keys.add_to(&mut cabin);
        }
        structure = structure.map(|x| x * ship);
        if self.exploded.is_some() {
            let mut blast = [0.0; 2];
            self.blast.add_to(&mut blast);
            structure = [structure[0] + blast[0] * blow, structure[1] + blast[1] * blow];
        }
        let mut mix = self.hull.next_value(structure);
        if self.exploded.is_some() {
            // The hull rings no longer than the blow.
            mix = mix.map(|x| x * blow);
        }
        self.master.next_value(
            [mix[0] + cabin[0] * ship, mix[1] + cabin[1] * ship],
            extra.map(|x| x * ship),
        )
    }
}
