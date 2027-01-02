//! The music: pieces made of stems that play in step, mixed on the sound thread and decoded on
//! another.
//!
//! - A [`Source`] is one stem: something that gives samples and can start again. This crate
//!   knows no file formats; the game brings the decoder.
//! - [`Loops`] are the stems of one piece. The first main stem that is there sets the length of
//!   the piece; where it ends, all begin again. [`Stem::Danger`] may be shorter and loops by
//!   itself in between.
//! - A [`Feeder`] lives on the decoding thread and fills [`Block`]s. One block holds the same
//!   stretch of time of all stems, so they cannot drift apart, whatever happens.
//! - A [`Player`] lives on the sound thread, takes the blocks and mixes them with a gain per
//!   stem. It has two voices, to fade from one piece to another.
//!
//! The blocks go round: made once by [`channel`], filled by the feeder, played and handed back.
//! The player never waits, allocates or frees, and the channels are only ever polled, so neither
//! side wakes the other through a lock. If no block is ready the music fades out and comes back
//! later where it stopped.

use std::sync::mpsc::{Receiver, SyncSender, sync_channel};

/// Stems of a piece, see [`Stem`].
pub const STEMS: usize = 5;
/// Pieces that can sound at once.
pub const VOICES: usize = 2;
/// Samples per channel of one [`Block`].
pub const BLOCK: usize = 2048;
/// Blocks per voice: about half a second ahead.
pub const BLOCKS: usize = 12;
/// Samples of the fade when blocks run out or a voice changes its piece.
const RAMP: f32 = 480.0;
/// A gain takes at least this many samples from nothing to full.
const GLIDE: f32 = 2400.0;

/// The layers of a piece, in the order of the gains.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stem {
    /// Chords.
    Pad,
    /// The theme.
    Tones,
    /// Bass and arpeggio.
    Motion,
    /// While the engine burns.
    Thrust,
    /// While danger lasts.
    Danger,
}

impl Stem {
    /// All, in order.
    pub const ALL: [Self; STEMS] =
        [Self::Pad, Self::Tones, Self::Motion, Self::Thrust, Self::Danger];

    /// The name in file names.
    pub fn name(self) -> &'static str {
        ["pad", "tones", "motion", "thrust", "danger"][self as usize]
    }
}

/// One stem as a stream of stereo samples at [`crate::SAMPLE_RATE`].
pub trait Source: Send {
    /// Writes the next samples into the start of `out` and says how many; 0 only at the end.
    fn read(&mut self, out: &mut [[f32; 2]]) -> usize;
    /// Back to the first sample; `false` if that fails, and the stem is silent from then on.
    fn rewind(&mut self) -> bool;
}

/// The stems of one piece, read in step.
pub struct Loops {
    stems: [Option<Box<dyn Source>>; STEMS],
    scratch: Vec<[f32; 2]>,
}

/// Fills `out` from `source`; what it cannot give is silence. With `again` it begins anew at
/// its end. Returns `false` if the source is dead.
fn read_full(source: &mut dyn Source, out: &mut [[f32; 2]], again: bool) -> bool {
    let mut at = 0;
    let mut rewound = false;
    while at < out.len() {
        let read = source.read(&mut out[at..]).min(out.len() - at);
        at += read;
        if read > 0 {
            rewound = false;
        } else if !again {
            break;
        } else if rewound || !source.rewind() {
            out[at..].fill([0.0; 2]);
            return false;
        } else {
            rewound = true;
        }
    }
    out[at..].fill([0.0; 2]);
    true
}

impl Loops {
    /// Stems in the order of [`Stem::ALL`]; any may be missing.
    pub fn new(stems: [Option<Box<dyn Source>>; STEMS]) -> Self {
        Self { stems, scratch: vec![[0.0; 2]; BLOCK] }
    }

    fn master(&self) -> Option<usize> {
        self.stems.iter().position(Option::is_some)
    }

    /// The next stretch of the piece.
    fn fill(&mut self, frames: &mut [[[f32; 2]; STEMS]]) {
        let mut at = 0;
        let mut rewound = false;
        while at < frames.len() {
            let Some(master) = self.master() else { break };
            let Some(source) = self.stems[master].as_mut() else { break };
            let wanted = (frames.len() - at).min(self.scratch.len());
            let read = source.read(&mut self.scratch[..wanted]).min(wanted);
            if read == 0 {
                // The piece is over: all begin again together.
                if rewound {
                    self.stems[master] = None;
                }
                for stem in &mut self.stems {
                    if stem.as_mut().is_some_and(|s| !s.rewind()) {
                        *stem = None;
                    }
                }
                rewound = true;
                continue;
            }
            rewound = false;
            let part = &mut frames[at..at + read];
            for (frame, sample) in part.iter_mut().zip(&self.scratch) {
                frame[master] = *sample;
            }
            for (index, stem) in self.stems.iter_mut().enumerate() {
                if index == master {
                    continue;
                }
                let out = &mut self.scratch[..read];
                match stem {
                    Some(source) => {
                        let danger = index == Stem::Danger as usize;
                        if !read_full(source.as_mut(), out, danger) {
                            *stem = None;
                        }
                    }
                    None => out.fill([0.0; 2]),
                }
                for (frame, sample) in part.iter_mut().zip(out.iter()) {
                    frame[index] = *sample;
                }
            }
            at += read;
        }
        frames[at..].fill([[0.0; 2]; STEMS]);
    }
}

/// A stretch of a piece, all stems.
pub struct Block {
    generation: u32,
    frames: Box<[[[f32; 2]; STEMS]]>,
}

/// The decoder's end of a voice.
pub struct Feed {
    full: SyncSender<Block>,
    empty: Receiver<Block>,
}

/// The sound thread's end of a voice.
pub struct Intake {
    full: Receiver<Block>,
    empty: SyncSender<Block>,
}

/// The way of the blocks of one voice, with all of them waiting to be filled.
pub fn channel() -> (Feed, Intake) {
    let (full, taken) = sync_channel(BLOCKS);
    let (back, empty) = sync_channel(BLOCKS);
    for _ in 0..BLOCKS {
        let frames = vec![[[0.0; 2]; STEMS]; BLOCK].into_boxed_slice();
        // There is room for all of them.
        let _ = back.try_send(Block { generation: 0, frames });
    }
    (Feed { full, empty }, Intake { full: taken, empty: back })
}

struct Supply {
    feed: Feed,
    loops: Option<Loops>,
    generation: u32,
}

/// Fills the blocks; lives on the decoding thread.
pub struct Feeder {
    voices: [Supply; VOICES],
}

impl Feeder {
    /// A feeder with nothing to play.
    pub fn new(feeds: [Feed; VOICES]) -> Self {
        Self { voices: feeds.map(|feed| Supply { feed, loops: None, generation: 0 }) }
    }

    /// `voice` plays `loops` from the start; `None` stops it. The player takes only blocks of
    /// the `generation` that it is told.
    pub fn load(&mut self, voice: usize, generation: u32, loops: Option<Loops>) {
        let supply = &mut self.voices[voice];
        supply.generation = generation;
        supply.loops = loops;
    }

    /// Fills every block that has come back.
    pub fn pump(&mut self) {
        for supply in &mut self.voices {
            let Some(loops) = &mut supply.loops else { continue };
            while let Ok(mut block) = supply.feed.empty.try_recv() {
                block.generation = supply.generation;
                loops.fill(&mut block.frames);
                // There is room for every block that exists.
                let _ = supply.feed.full.try_send(block);
            }
        }
    }
}

struct Voice {
    intake: Intake,
    generation: u32,
    current: Option<Block>,
    next: Option<Block>,
    at: usize,
    /// Fade against gaps, 0 to 1.
    level: f32,
    gains: [f32; STEMS],
    targets: [f32; STEMS],
}

// The next block of this generation; older ones go straight back.
fn take(intake: &Intake, generation: u32) -> Option<Block> {
    while let Ok(block) = intake.full.try_recv() {
        if block.generation == generation {
            return Some(block);
        }
        let _ = intake.empty.try_send(block);
    }
    None
}

impl Voice {
    fn next_value(&mut self) -> [f64; 2] {
        if self.current.is_none() {
            self.current = self.next.take().or_else(|| take(&self.intake, self.generation));
            self.at = 0;
            if self.current.is_none() {
                self.level = 0.0;
                return [0.0; 2];
            }
        }
        if self.next.is_none() {
            self.next = take(&self.intake, self.generation);
        }
        let Some(block) = &self.current else { return [0.0; 2] };
        let stale = block.generation != self.generation;
        // Without a following block the level reaches nothing with the last sample.
        let limit = if stale {
            0.0
        } else if self.next.is_some() {
            1.0
        } else {
            ((BLOCK - self.at - 1) as f32 / RAMP).min(1.0)
        };
        let step = 1.0 / RAMP;
        self.level = if limit > self.level {
            (self.level + step).min(limit)
        } else {
            (self.level - step).max(limit)
        };
        let frame = &block.frames[self.at];
        let mut out = [0.0; 2];
        for ((gain, target), sample) in self.gains.iter_mut().zip(self.targets).zip(frame) {
            *gain += (target - *gain).clamp(-1.0 / GLIDE, 1.0 / GLIDE);
            let weight = f64::from(*gain * self.level);
            out = [0, 1].map(|c| out[c] + f64::from(sample[c]) * weight);
        }
        self.at += 1;
        let spent = self.at == BLOCK || stale && self.level <= 0.0;
        if spent {
            if let Some(block) = self.current.take() {
                let _ = self.intake.empty.try_send(block);
            }
            if stale && let Some(block) = self.next.take() {
                if block.generation == self.generation {
                    self.next = Some(block);
                } else {
                    let _ = self.intake.empty.try_send(block);
                }
            }
        }
        out
    }
}

/// Mixes the blocks; lives on the sound thread.
pub struct Player {
    voices: [Voice; VOICES],
}

impl Player {
    /// A silent player.
    pub fn new(intakes: [Intake; VOICES]) -> Self {
        Self {
            voices: intakes.map(|intake| Voice {
                intake,
                generation: 0,
                current: None,
                next: None,
                at: 0,
                level: 0.0,
                gains: [0.0; STEMS],
                targets: [0.0; STEMS],
            }),
        }
    }

    /// What `voice` plays: only blocks of this `generation`, each stem as loud as `gains` says.
    /// The sound glides there.
    pub fn set(&mut self, voice: usize, generation: u32, gains: [f32; STEMS]) {
        let voice = &mut self.voices[voice];
        let gains = gains.map(|g| if g.is_finite() { g.clamp(0.0, 1.0) } else { 0.0 });
        if voice.generation != generation {
            voice.generation = generation;
            // A block of the old piece that waits is of no use any more.
            if let Some(block) = voice.next.take() {
                let _ = voice.intake.empty.try_send(block);
            }
        }
        voice.targets = gains;
    }

    /// The next sample of the mix, not limited.
    pub fn next_value(&mut self) -> [f64; 2] {
        let mut out = [0.0; 2];
        for voice in &mut self.voices {
            let sample = voice.next_value();
            out = [out[0] + sample[0], out[1] + sample[1]];
        }
        out
    }
}

#[cfg(test)]
mod tests;
