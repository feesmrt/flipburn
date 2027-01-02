//! Which music goes with the voyage: a piece and a gain for each of its stems
//! ([`sound::music`]). All of it runs on real time, so time warp never hurries the music, and
//! it only reads the voyage.

use super::Hearing;
use crate::{Voyage, saving::IMPACT, settings::Background};
use sound::music::{STEMS, Stem, VOICES};

/// The pieces of music.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Piece {
    /// Open flight; it stands in for a piece that is not there.
    OpenFlight,
    /// Near a station, while docking and docked.
    Station,
    /// In an asteroid field, mining.
    Belt,
    /// On the map and in the menu.
    Map,
}

impl Piece {
    /// All pieces.
    pub const ALL: [Self; 4] = [Self::OpenFlight, Self::Station, Self::Belt, Self::Map];

    /// The name in file names.
    pub fn name(self) -> &'static str {
        ["open_flight", "station", "belt", "map"][self as usize]
    }

    /// Length of one bar, s: changes of the music take this long.
    fn bar(self) -> f64 {
        match self {
            Self::Map => 4.0,
            // Station and belt are still to be composed.
            Self::OpenFlight | Self::Station | Self::Belt => 2.4,
        }
    }
}

/// The pieces that have files.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Library([bool; 4]);

impl Library {
    /// Those of [`Piece::ALL`] for which `there` answers yes.
    pub fn of(there: impl FnMut(Piece) -> bool) -> Self {
        Self(Piece::ALL.map(there))
    }

    /// What plays when `piece` is asked for.
    fn resolve(self, piece: Piece) -> Option<Piece> {
        let there = |p: Piece| self.0[p as usize].then_some(p);
        there(piece).or_else(|| there(Piece::OpenFlight))
    }
}

/// The one table of levels, as the composer set them, in dB per stem (pad, tones, motion,
/// thrust, danger).
mod table {
    use super::Piece;
    use sound::music::STEMS;

    const OFF: f32 = f32::NEG_INFINITY;
    /// Flying along.
    pub const FLIGHT: [f32; STEMS] = [0.0, 0.0, 0.0, OFF, OFF];
    /// Now and then on a long coast.
    pub const COAST: [f32; STEMS] = [0.0, 0.0, OFF, OFF, OFF];
    /// The thrust stem while the engine burns.
    pub const BURN: f32 = 0.0;
    /// In danger.
    pub const DANGER: [f32; STEMS] = [-6.0, -9.0, -9.0, OFF, 0.0];
    /// The thrust stem in danger while the engine burns.
    pub const DANGER_BURN: f32 = -9.0;
    /// All of the music, so that it stays under the sounds of the ship and the limiter seldom
    /// has work: the stems of a piece add up to nearly full scale.
    pub const HEADROOM: f32 = -6.0;

    /// A whole piece: the map is the louder one.
    pub fn trim(piece: Piece) -> f32 {
        match piece {
            Piece::Map => -3.0,
            Piece::OpenFlight | Piece::Station | Piece::Belt => 0.0,
        }
    }

    /// The factor of a level in dB.
    pub fn gain(db: f32) -> f32 {
        10.0_f32.powf(db / 20.0)
    }
}

/// A burn is heard in the music once it has lasted this long, s.
const BURN_AFTER: f64 = 2.0;
/// And is left again after this long without, s.
const BURN_OVER: f64 = 1.5;
/// Danger comes this fast, s. Every other change takes one bar of the piece.
const DANGER_IN: f64 = 0.25;
/// A coast this long is long, s; from then on the motion rests now and then.
const LONG_COAST: f64 = 60.0;
/// How long until the next such choice, s.
const CHOICE: (f64, f64) = (30.0, 60.0);
/// A piece plays this long, and then there is silence this long, s.
const PLAYING: (f64, f64) = (120.0, 240.0);
const SILENCE: (f64, f64) = (60.0, 180.0);
/// At least this long between two pieces, and a new situation must have held this long, s.
const HOLD: f64 = 20.0;
const SETTLED: f64 = 3.0;
/// In pause and menu the music is this loud.
const QUIET: f64 = 0.5;
/// A jet stronger than this is a burn.
const BURNING: f64 = 0.05;

/// What the music must know of a frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Situation {
    /// The piece that fits.
    pub piece: Piece,
    /// The main engine burns.
    pub burning: bool,
    /// Rocks are coming, or an impact is close.
    pub danger: bool,
    /// The clamps hold the ship.
    pub docked: bool,
    /// The ship is lost.
    pub crashed: bool,
    /// The board has no power yet (prologue).
    pub dead: bool,
    /// Pause or menu.
    pub quiet: bool,
    /// Volume of the music, 0 to 1. Nothing is even decoded at 0.
    pub volume: f32,
    /// A window in the background that wants no music.
    pub muted: bool,
}

impl Situation {
    /// The situation of `voyage`.
    pub fn of(voyage: &Voyage, hearing: &Hearing) -> Self {
        let piece = if hearing.map || hearing.menu {
            Piece::Map
        } else if voyage.in_field() {
            Piece::Belt
        } else if voyage.docked() || voyage.approach().is_some() || voyage.speed_station().is_some()
        {
            Piece::Station
        } else {
            Piece::OpenFlight
        };
        let warp = f64::from(voyage.clock().warp());
        let near = voyage.collision().is_some_and(|(_, left)| left / warp < IMPACT);
        Self {
            piece,
            burning: voyage.jet() > BURNING,
            danger: voyage.defence().running() || near,
            docked: voyage.docked(),
            crashed: voyage.crash().is_some(),
            dead: voyage.learning() && !hearing.board_power,
            quiet: hearing.menu || voyage.clock().is_paused(),
            volume: hearing.music.clamp(0.0, 1.0),
            muted: !hearing.focused && hearing.background != Background::On,
        }
    }
}

/// What one voice of the player is to do.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Order {
    /// Counts up whenever the voice gets something else to play.
    pub generation: u32,
    /// The piece to decode from its start; `None`: nothing.
    pub piece: Option<Piece>,
    /// Gain of each stem.
    pub gains: [f32; STEMS],
}

#[derive(Clone, Copy, Debug, Default)]
struct Voice {
    generation: u32,
    piece: Option<Piece>,
    /// 0 to 1, moving towards 1 for the active voice and 0 for the others.
    fade: f64,
    rise: f64,
    fall: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Phase {
    #[default]
    Stopped,
    /// So many seconds of the piece are left.
    Playing(f64),
    /// So many seconds of silence are left.
    Resting(f64),
}

/// The choice of music from frame to frame.
#[derive(Clone, Debug)]
pub struct Director {
    library: Library,
    chance: u64,
    phase: Phase,
    voices: [Voice; VOICES],
    active: usize,
    since_change: f64,
    wished: Option<Piece>,
    wished_for: f64,
    burn: f64,
    idle: f64,
    thrusting: bool,
    coasted: f64,
    choose_at: f64,
    resting_motion: bool,
    /// The layers, each from 0 to 1.
    thrust: f64,
    motion: f64,
    danger: f64,
    quiet: f64,
}

// Moves `value` towards `target`, taking `seconds` from nothing to full.
fn glide(value: &mut f64, target: f64, dt: f64, seconds: f64) {
    // A first frame takes no time.
    let step = dt / seconds.max(1e-3);
    *value += (target - *value).clamp(-step, step);
}

impl Director {
    /// One that plays from `library`; `seed` decides the lengths of pieces and silences.
    pub fn new(library: Library, seed: u64) -> Self {
        Self {
            library,
            chance: seed | 1,
            phase: Phase::Stopped,
            voices: [Voice::default(); VOICES],
            active: 0,
            since_change: 0.0,
            wished: None,
            wished_for: 0.0,
            burn: 0.0,
            idle: 0.0,
            thrusting: false,
            coasted: 0.0,
            choose_at: LONG_COAST,
            resting_motion: false,
            thrust: 0.0,
            motion: 1.0,
            danger: 0.0,
            quiet: 1.0,
        }
    }

    // Xorshift: a number within `range`.
    fn between(&mut self, (low, high): (f64, f64)) -> f64 {
        self.chance ^= self.chance << 13;
        self.chance ^= self.chance >> 7;
        self.chance ^= self.chance << 17;
        low + (high - low) * (self.chance >> 11) as f64 / (1_u64 << 53) as f64
    }

    // Another voice takes over with `piece`, coming within `rise` seconds, and what played
    // fades away.
    fn start(&mut self, piece: Piece, rise: f64) {
        let next = (0..VOICES)
            .filter(|&v| v != self.active)
            .min_by(|&a, &b| self.voices[a].fade.total_cmp(&self.voices[b].fade))
            .unwrap_or(0);
        self.active = next;
        let voice = &mut self.voices[next];
        *voice = Voice {
            generation: voice.generation.wrapping_add(1),
            piece: Some(piece),
            fade: 0.0,
            rise,
            fall: piece.bar(),
        };
        self.since_change = 0.0;
        // The layers of a new beginning are where they belong at once.
        self.motion = 1.0;
    }

    fn drop_voice(voice: &mut Voice) {
        if voice.piece.take().is_some() {
            voice.generation = voice.generation.wrapping_add(1);
        }
        voice.fade = 0.0;
    }

    /// The orders for a frame that took `dt` seconds.
    pub fn direct(&mut self, now: &Situation, dt: f64) -> [Order; VOICES] {
        let wanted = self.library.resolve(now.piece);
        let silent = now.crashed || now.dead || now.volume <= 0.0;
        let Some(wanted) = wanted.filter(|_| !silent) else {
            // At once; with the explosion the synthesizer fades the sound out by itself.
            self.voices.iter_mut().for_each(Self::drop_voice);
            self.phase = Phase::Stopped;
            (self.thrust, self.danger, self.thrusting, self.burn) = (0.0, 0.0, false, 0.0);
            return self.orders(now);
        };

        // The burn, without flutter.
        if now.burning && !now.docked {
            (self.burn, self.idle) = (self.burn + dt, 0.0);
        } else {
            (self.burn, self.idle) = (0.0, self.idle + dt);
        }
        self.thrusting = !now.docked
            && if self.thrusting { self.idle < BURN_OVER } else { self.burn >= BURN_AFTER };
        if self.thrusting || now.danger {
            (self.coasted, self.choose_at, self.resting_motion) = (0.0, LONG_COAST, false);
        } else {
            self.coasted += dt;
            if self.coasted >= self.choose_at {
                self.resting_motion = self.between((0.0, 1.0)) < 0.5;
                self.choose_at += self.between(CHOICE);
            }
        }

        if self.wished == Some(wanted) {
            self.wished_for += dt;
        } else {
            (self.wished, self.wished_for) = (Some(wanted), 0.0);
        }
        self.since_change += dt;
        match self.phase {
            Phase::Stopped => {
                let rise = if now.danger { DANGER_IN } else { wanted.bar() };
                self.start(wanted, rise);
                self.phase = Phase::Playing(self.between(PLAYING));
            }
            Phase::Resting(left) => {
                if now.danger || left <= dt {
                    let rise = if now.danger { DANGER_IN } else { wanted.bar() };
                    self.start(wanted, rise);
                    self.phase = Phase::Playing(self.between(PLAYING));
                } else {
                    self.phase = Phase::Resting(left - dt);
                }
            }
            Phase::Playing(left) => {
                let other = self.voices[self.active].piece != Some(wanted);
                if now.danger {
                    // Nothing changes in the middle of a fight.
                    self.phase = Phase::Playing(left);
                } else if other && self.since_change >= HOLD && self.wished_for >= SETTLED {
                    self.start(wanted, wanted.bar());
                    self.phase = Phase::Playing(self.between(PLAYING));
                } else if left <= dt {
                    self.phase = Phase::Resting(self.between(SILENCE));
                } else {
                    self.phase = Phase::Playing(left - dt);
                }
            }
        }

        let playing = matches!(self.phase, Phase::Playing(_));
        for (index, voice) in self.voices.iter_mut().enumerate() {
            if playing && index == self.active {
                glide(&mut voice.fade, 1.0, dt, voice.rise);
            } else {
                glide(&mut voice.fade, 0.0, dt, voice.fall);
                if voice.fade <= 0.0 {
                    Self::drop_voice(voice);
                }
            }
        }
        let bar = self.voices[self.active].piece.map_or(wanted.bar(), Piece::bar);
        glide(&mut self.thrust, f64::from(u8::from(self.thrusting)), dt, bar);
        glide(&mut self.motion, f64::from(u8::from(!self.resting_motion)), dt, bar);
        let seconds = if now.danger { DANGER_IN } else { bar };
        glide(&mut self.danger, f64::from(u8::from(now.danger)), dt, seconds);
        glide(&mut self.quiet, if now.quiet { QUIET } else { 1.0 }, dt, bar);
        self.orders(now)
    }

    fn orders(&self, now: &Situation) -> [Order; VOICES] {
        let mix = |a: f32, b: f32, share: f64| a + (b - a) * share as f32;
        let level = if now.muted { 0.0 } else { now.volume * self.quiet as f32 };
        let gain = table::gain;
        let thrust = self.thrust as f32;
        self.voices.map(|voice| {
            let trim = voice.piece.map_or(0.0, table::trim) + table::HEADROOM;
            let level = level * voice.fade as f32 * gain(trim);
            let gains = std::array::from_fn(|stem| {
                let mut calm =
                    mix(gain(table::COAST[stem]), gain(table::FLIGHT[stem]), self.motion);
                let mut danger = gain(table::DANGER[stem]);
                if stem == Stem::Thrust as usize {
                    calm = thrust * gain(table::BURN);
                    danger = thrust * gain(table::DANGER_BURN);
                }
                mix(calm, danger, self.danger) * level
            });
            Order { generation: voice.generation, piece: voice.piece, gains }
        })
    }
}

#[cfg(test)]
mod tests;
