//! One-shots: every bang, clunk and beep is a [`Recipe`] of a few tones and bursts of noise,
//! played by one of a fixed number of voices.

use crate::{
    SAMPLE_RATE,
    envelope::{Envelope, Shape},
    filter::Filter,
    noise::Noise,
    oscillator::Rotor,
};

/// Most tones in a recipe.
const TONES: usize = 12;
/// Most bursts of noise in a recipe.
const BURSTS: usize = 3;
/// The pitch of a gliding tone is set anew every this many samples.
const CONTROL: u32 = 32;
/// A voice that is taken over fades out in this many samples (4 ms).
const FADE: u32 = SAMPLE_RATE / 250;

/// A sine tone of a one-shot.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Tone {
    /// Pitch at the start, Hz.
    pub frequency: f64,
    /// Pitch it glides to, Hz.
    pub end: f64,
    /// Time constant of the glide, s.
    pub glide: f64,
    /// Loudness.
    pub level: f64,
    /// Course of the loudness.
    pub shape: Shape,
}

/// Noise between two frequencies. It only rolls off gently upwards, so it belongs to sounds
/// that go through the hull.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Burst {
    /// Lower edge, Hz.
    pub from: f64,
    /// Upper edge, Hz.
    pub to: f64,
    /// Loudness.
    pub level: f64,
    /// Course of the loudness.
    pub shape: Shape,
}

/// What a one-shot is made of.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Recipe {
    tones: [Tone; TONES],
    bursts: [Burst; BURSTS],
    tone_count: usize,
    burst_count: usize,
    /// -1 left, 0 middle, 1 right.
    pub pan: f64,
}

impl Recipe {
    /// Adds a tone; one too many is left out.
    pub fn tone(&mut self, tone: Tone) {
        if self.tone_count < TONES {
            self.tones[self.tone_count] = tone;
            self.tone_count += 1;
        }
    }

    /// Adds a burst of noise; one too many is left out.
    pub fn burst(&mut self, burst: Burst) {
        if self.burst_count < BURSTS {
            self.bursts[self.burst_count] = burst;
            self.burst_count += 1;
        }
    }

    /// A tone of fixed pitch that is struck and dies away.
    pub fn ring(&mut self, frequency: f64, level: f64, delay: f64, attack: f64, decay: f64) {
        let shape = Shape { delay, attack, hold: 0.0, decay };
        self.tone(Tone { frequency, end: frequency, glide: 1.0, level, shape });
    }

    /// A low thump: a tone whose pitch falls.
    pub fn thump(&mut self, from: f64, end: f64, level: f64, delay: f64, decay: f64) {
        let shape = Shape { delay, attack: 0.003, hold: 0.0, decay };
        self.tone(Tone { frequency: from, end, glide: 0.5 * decay, level, shape });
    }

    /// Makes everything start later by `seconds`.
    pub fn later(&mut self, seconds: f64) {
        self.tones.iter_mut().for_each(|t| t.shape.delay += seconds);
        self.bursts.iter_mut().for_each(|b| b.shape.delay += seconds);
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct PlayingTone {
    rotor: Rotor,
    envelope: Envelope,
    /// Distance from the end pitch, and what is left of it after every control step.
    above: f64,
    keep: f64,
}

#[derive(Clone, Copy, Debug)]
struct PlayingBurst {
    noise: Noise,
    low_cut: Filter,
    high_cut: Filter,
    envelope: Envelope,
}

#[derive(Clone, Copy, Debug)]
struct Voice {
    recipe: Recipe,
    tones: [PlayingTone; TONES],
    bursts: [PlayingBurst; BURSTS],
    age: u32,
    busy: bool,
    /// Samples left until silent, if the voice is being taken over.
    fading: u32,
    /// What plays afterwards.
    next: Option<(Recipe, u64)>,
}

impl Voice {
    fn idle() -> Self {
        let burst = PlayingBurst {
            noise: Noise::new(0),
            low_cut: Filter::default(),
            high_cut: Filter::default(),
            envelope: Envelope::default(),
        };
        Self {
            recipe: Recipe::default(),
            tones: [PlayingTone::default(); TONES],
            bursts: [burst; BURSTS],
            age: 0,
            busy: false,
            fading: 0,
            next: None,
        }
    }

    fn start(&mut self, recipe: Recipe, seed: u64) {
        self.recipe = recipe;
        for (playing, tone) in self.tones.iter_mut().zip(&recipe.tones) {
            let step = f64::from(CONTROL) / f64::from(SAMPLE_RATE);
            *playing = PlayingTone {
                rotor: Rotor::new(tone.frequency),
                envelope: Envelope::new(tone.shape),
                above: tone.frequency - tone.end,
                keep: (-step / tone.glide.max(1e-3)).exp(),
            };
        }
        for (i, (playing, burst)) in self.bursts.iter_mut().zip(&recipe.bursts).enumerate() {
            *playing = PlayingBurst {
                noise: Noise::new(seed.wrapping_mul(31).wrapping_add(i as u64)),
                low_cut: Filter::new(burst.from, 0.707),
                high_cut: Filter::new(burst.to, 0.707),
                envelope: Envelope::new(burst.shape),
            };
        }
        (self.age, self.busy, self.fading, self.next) = (0, true, 0, None);
    }

    /// The sample of the voice, mono.
    fn next_value(&mut self) -> f64 {
        let mut sum = 0.0;
        let mut alive = false;
        let gliding = self.age.is_multiple_of(CONTROL);
        let tones = self.tones.iter_mut().zip(&self.recipe.tones);
        for (playing, tone) in tones.take(self.recipe.tone_count) {
            if playing.envelope.done() {
                continue;
            }
            alive = true;
            let level = playing.envelope.next_value();
            if level == 0.0 {
                continue;
            }
            if gliding && tone.end != tone.frequency {
                playing.above *= playing.keep;
                playing.rotor.tune(tone.end + playing.above);
            }
            sum += tone.level * level * playing.rotor.next_value();
        }
        let bursts = self.bursts.iter_mut().zip(&self.recipe.bursts);
        for (playing, burst) in bursts.take(self.recipe.burst_count) {
            if playing.envelope.done() {
                // The filter rings on for a moment.
                let tail = playing.high_cut.next_value(0.0).low;
                sum += tail;
                alive |= tail != 0.0;
                continue;
            }
            alive = true;
            let level = playing.envelope.next_value();
            let x = playing.noise.next_value() * level * burst.level;
            sum += playing.high_cut.next_value(playing.low_cut.next_value(x).high).low;
        }
        self.age = self.age.saturating_add(1);
        if self.fading > 0 {
            self.fading -= 1;
            sum *= f64::from(self.fading) / f64::from(FADE);
            if self.fading == 0 {
                match self.next.take() {
                    Some((recipe, seed)) => self.start(recipe, seed),
                    None => self.busy = false,
                }
            }
        } else if !alive {
            self.busy = false;
        }
        sum
    }
}

/// A fixed number of voices. If all are busy, the oldest one fades out and takes the new sound.
#[derive(Clone, Debug)]
pub struct Pool<const N: usize> {
    voices: [Voice; N],
}

impl<const N: usize> Pool<N> {
    /// All voices silent.
    pub fn new() -> Self {
        Self { voices: [Voice::idle(); N] }
    }

    /// Plays a recipe; `seed` picks its noise.
    pub fn play(&mut self, recipe: Recipe, seed: u64) {
        if let Some(voice) = self.voices.iter_mut().find(|v| !v.busy) {
            voice.start(recipe, seed);
            return;
        }
        // Rather one that is not being taken over already, then the oldest.
        let taken = self.voices.iter_mut().max_by_key(|v| (v.next.is_none(), v.age));
        if let Some(voice) = taken {
            if voice.fading == 0 {
                voice.fading = FADE;
            }
            voice.next = Some((recipe, seed));
        }
    }

    /// Adds one sample of all voices to `bus` (left, right).
    pub fn add_to(&mut self, bus: &mut [f64; 2]) {
        for voice in &mut self.voices {
            if !voice.busy {
                continue;
            }
            let pan = voice.recipe.pan;
            let x = voice.next_value();
            bus[0] += x * (1.0 - pan).min(1.0);
            bus[1] += x * (1.0 + pan).min(1.0);
        }
    }
}
