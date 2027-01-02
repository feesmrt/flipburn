//! What the player hears of a [`Voyage`]: the steady state as a [`Scene`] and single events as
//! [`Cue`]s for the synthesizer of the crate `sound`, and in [`music`] which music plays.
//!
//! [`Listener`] only reads. It takes no events away from the drawing or the saves, changes
//! nothing of the flight and is not saved. Events are seen by comparing with the frame before
//! (rounds left, hull, clamps, crash), so a fresh memory never rings for old things: after
//! [`Listener::forget`] or a new journey the first frame only takes note.
//!
//! [`Deck`] is the other end: it holds the synthesizer and carries out [`Command`]s, on the
//! sound thread of the game or when rendering into a file.
//!
//! What is heard when:
//!
//! - Paused, in the menu and after a crash the ship is silent; menu clicks remain.
//! - Above 1x time warp only engine, cabin, beam and alarms.
//! - Without power there is no cabin and no alarm.
//! - On the map everything is quieter ([`MAP_VOLUME`]).
//! - A window without focus follows [`Background`].

pub mod music;

use crate::{
    Voyage, autopilot::Notice as Own, captain::Notice as Captain, defence,
    docking::program::Notice as Docking, fleet::design, power, saving::IMPACT,
    settings::Background,
};
use music::{Director, Library, Order, Situation};
use sim::docking::Touch;
use sound::{
    AlarmKind, Cue, EngineVoice, MAX_THRUSTERS, Scene, Synth,
    music::{Intake, Player, VOICES},
};

/// On the map the sounds of the ship are this much quieter.
pub const MAP_VOLUME: f32 = 0.6;
/// An alarm repeats at most this often while its danger lasts, s of real time.
pub const ALARM_PERIOD: f64 = 10.0;
/// Decides the lengths of the pieces of music and of the silences between them.
const SEED: u64 = 0x5eed_f11b;
/// Fuel is heard at least this long, s, however little flows.
const REFUEL_TIME: f64 = 2.0;
/// The motor of the arrays runs on this long after their last movement, s.
const MOTOR_TIME: f64 = 0.15;
/// Most rounds reported for one frame; more would only be a burst after a stall.
const MOST_ROUNDS: u32 = 24;
/// The beam is heard even while it hardly pulls.
const LEAST_BEAM: f64 = 0.1;

/// The circumstances of listening, which the voyage does not know.
#[derive(Clone, Copy, Debug)]
pub struct Hearing {
    /// Volume of the effects, 0 to 1: total times effects.
    pub volume: f32,
    /// Volume of the music, 0 to 1: total times music.
    pub music: f32,
    /// What a window without focus plays.
    pub background: Background,
    /// The window has the focus; `true` without a window.
    pub focused: bool,
    /// The map is shown.
    pub map: bool,
    /// The menu, the help or the trade page is open.
    pub menu: bool,
    /// The board has power (not in the prologue before the emergency power).
    pub board_power: bool,
    /// A button or menu entry was pressed since the last call.
    pub clicked: bool,
}

impl Default for Hearing {
    fn default() -> Self {
        Self {
            volume: 1.0,
            music: 1.0,
            background: Background::default(),
            focused: true,
            map: false,
            menu: false,
            board_power: true,
            clicked: false,
        }
    }
}

/// What one frame sounds like.
#[derive(Clone, Debug, Default)]
pub struct Heard {
    /// Another voyage: the synthesizer starts afresh before the rest.
    pub reset: bool,
    /// The steady state.
    pub scene: Scene,
    /// What happens once.
    pub cues: Vec<Cue>,
    /// What the voices of the music do.
    pub music: [Order; VOICES],
}

/// What was there in the frame before.
#[derive(Clone, Copy, Debug)]
struct Memory {
    journey: u64,
    elapsed: f64,
    ammunition: u32,
    hull: u32,
    drilling: bool,
    docked: bool,
    touch: Option<(u64, Touch)>,
    /// Closing speed at a port, m/s.
    speed: f64,
    crashed: bool,
    arrays: f64,
    propellant: f64,
    swarm: bool,
    greeting: Option<(usize, usize, f64)>,
    told: usize,
    captain: Option<Captain>,
    docking: Option<Docking>,
    own: Option<Own>,
}

impl Memory {
    fn of(voyage: &Voyage) -> Self {
        let defence = voyage.defence();
        Self {
            journey: voyage.journey(),
            elapsed: voyage.clock().elapsed(),
            ammunition: defence.ammunition(),
            hull: defence.hull(),
            drilling: defence.drilling(),
            docked: voyage.docked(),
            touch: voyage.vessel().touch(),
            speed: voyage.docking().map_or(0.0, |(_, r)| r.velocity.length()),
            crashed: voyage.crash().is_some(),
            arrays: if voyage.arrays_running() { voyage.arrays_shown().0 } else { 0.0 },
            propellant: voyage.vessel().ship().propellant,
            swarm: defence.running(),
            greeting: voyage.last_greeting(),
            told: voyage.story_log().log().len(),
            captain: voyage.captain_notice(),
            docking: voyage.program_notice(),
            own: voyage.own_notice(),
        }
    }
}

/// Watches a voyage from frame to frame.
#[derive(Clone, Debug)]
pub struct Listener {
    memory: Option<Memory>,
    /// Time until each alarm may sound again, in the order rocks, impact, battery.
    rest: [f64; 3],
    refuel: f64,
    motor: f64,
    fresh: bool,
    /// Goes on from voyage to voyage.
    music: Director,
}

impl Default for Listener {
    fn default() -> Self {
        Self::new()
    }
}

impl Listener {
    /// One that has heard nothing yet, and has no music.
    pub fn new() -> Self {
        Self::with_music(Library::default())
    }

    /// One that has heard nothing yet, with the pieces of `library`.
    pub fn with_music(library: Library) -> Self {
        Self {
            memory: None,
            rest: [0.0; 3],
            refuel: 0.0,
            motor: 0.0,
            fresh: false,
            music: Director::new(library, SEED),
        }
    }

    /// Forgets everything: for a loaded save, a restart or a new journey. The next frame only
    /// takes note and asks the synthesizer to start afresh.
    pub fn forget(&mut self) {
        (self.memory, self.rest, self.refuel, self.motor) = (None, [0.0; 3], 0.0, 0.0);
        self.fresh = true;
    }

    /// What is heard of `voyage` in a frame that took `dt` seconds of real time.
    pub fn listen(&mut self, voyage: &Voyage, hearing: &Hearing, dt: f64) -> Heard {
        let dt = if dt.is_finite() { dt.clamp(0.0, 1.0) } else { 0.0 };
        let clock = voyage.clock();
        // A voyage was exchanged: another journey, or one that is earlier.
        if self
            .memory
            .is_some_and(|m| m.journey != voyage.journey() || clock.elapsed() < m.elapsed - 1e-3)
        {
            self.forget();
        }
        let now = Memory::of(voyage);
        let before = self.memory.replace(now).unwrap_or(now);
        let reset = std::mem::take(&mut self.fresh);

        let away = !hearing.focused;
        let background = if away { hearing.background } else { Background::On };
        let mut volume = hearing.volume.clamp(0.0, 1.0);
        if hearing.map {
            volume *= MAP_VOLUME;
        }
        if background == Background::Off {
            volume = 0.0;
        }

        let crashed = now.crashed;
        let still = hearing.menu || clock.is_paused() || crashed;
        let warped = clock.warp() > 1;
        let flat = !voyage.learning() && voyage.power().charge() <= 0.0;
        let power = hearing.board_power && !flat;
        // The sounds of the ship itself, and those of them that go on under time warp.
        let ship = !still && background == Background::On;
        let real = ship && !warped;

        // Fuel: as long as it flows, but never too short to be heard.
        let flowing = voyage.vessel().refuelling()
            || (now.docked && before.docked && now.propellant > before.propellant + 1.0);
        self.refuel = if flowing { REFUEL_TIME } else { (self.refuel - dt).max(0.0) };
        if !now.docked {
            self.refuel = 0.0;
        }
        let moving = (now.arrays - before.arrays).abs() > 1e-9;
        self.motor = if moving { MOTOR_TIME } else { (self.motor - dt).max(0.0) };

        let spec = voyage.ship_id().spec();
        let mut scene = Scene {
            engine: EngineVoice::new(spec.dry_mass, spec.thrust_g.1),
            volume,
            ..Scene::default()
        };
        if ship {
            scene.jet = voyage.jet() as f32;
            scene.power = f32::from(u8::from(power));
            let pull = voyage.beam_pull().map(|p| p.abs().max(LEAST_BEAM));
            scene.beam = pull.unwrap_or(0.0) as f32;
        }
        if real {
            let mut levels = [0.0; MAX_THRUSTERS];
            for (to, from) in levels.iter_mut().zip(voyage.thruster_levels()) {
                *to = from as f32;
            }
            scene.thrusters = levels;
            scene.arrays = f32::from(u8::from(self.motor > 0.0));
            scene.refuel = f32::from(u8::from(flowing || self.refuel > 0.0));
        }

        let mut cues = Vec::new();
        for rest in &mut self.rest {
            *rest = (*rest - dt).max(0.0);
        }
        if background != Background::Off {
            // The end of the ship is always heard by whoever listens to the ship.
            if now.crashed && !before.crashed && background == Background::On {
                cues.push(Cue::Explosion);
            }
            if real && !now.crashed {
                events(voyage, &before, &now, &mut cues);
            }
            if !still && power {
                self.alarms(voyage, now.swarm && !before.swarm, &mut cues);
            }
            let heard = background == Background::On && power;
            if heard && !still && !warped && message(voyage, &before, &now) {
                cues.push(Cue::Message);
            }
            if hearing.clicked && !away && (hearing.menu || !warped) {
                cues.push(Cue::Key);
            }
        }
        let music = self.music.direct(&Situation::of(voyage, hearing), dt);
        Heard { reset, scene, cues, music }
    }

    // A swarm is announced when it comes, and again only while a rock is on its way here.
    fn alarms(&mut self, voyage: &Voyage, swarm: bool, cues: &mut Vec<Cue>) {
        let warp = f64::from(voyage.clock().warp());
        let near = voyage.collision().is_some_and(|(_, left)| left / warp < IMPACT);
        let low = voyage.arrays_running() && voyage.power().charge() < power::LOW;
        let dangers = [
            (swarm || voyage.defence().threats().0 > 0, AlarmKind::Rocks),
            (near, AlarmKind::Impact),
            (low, AlarmKind::Battery),
        ];
        for (rest, (danger, kind)) in self.rest.iter_mut().zip(dangers) {
            if danger && *rest <= 0.0 {
                *rest = ALARM_PERIOD;
                cues.push(Cue::Alarm(kind));
            }
        }
    }
}

/// Rounds, blows and clamps since the frame before.
fn events(voyage: &Voyage, before: &Memory, now: &Memory, cues: &mut Vec<Cue>) {
    // A practice begins and ends with a hull and a magazine of its own.
    if before.drilling == now.drilling {
        let rounds = before.ammunition.saturating_sub(now.ammunition).min(MOST_ROUNDS);
        cues.extend((0..rounds).map(|_| Cue::Round));
        let lost = before.hull.saturating_sub(now.hull);
        if lost > 0 {
            cues.push(Cue::Strike { force: force(voyage, lost) });
        }
    }
    if now.docked && !before.docked {
        cues.push(Cue::Latch);
    }
    if before.docked && !now.docked {
        cues.push(Cue::Undock);
    }
    if now.touch != before.touch
        && let Some((_, Touch::Bump(_))) = now.touch
    {
        cues.push(Cue::Bump { force: (before.speed / 1.5).clamp(0.2, 1.0) as f32 });
    }
}

/// How hard a blow was that cost `lost` percent of the hull: by the size of the rock, whatever
/// the ship bears.
fn force(voyage: &Voyage, lost: u32) -> f32 {
    let cost = f64::from(lost) * design(voyage.ship_id()).toughness;
    let least = f64::from(defence::damage(defence::Size::Small));
    let most = f64::from(defence::damage(defence::Size::Large));
    (0.25 + 0.75 * (cost - least) / (most - least)).clamp(0.15, 1.0) as f32
}

/// A word of the story, a greeting on the radio, or a program that gives up.
fn message(voyage: &Voyage, before: &Memory, now: &Memory) -> bool {
    let story = now.told > before.told && voyage.story_message().is_some();
    let radio = now.greeting.is_some_and(|(ship, line, left)| {
        before.greeting.is_none_or(|(s, l, t)| (s, l) != (ship, line) || left > t)
    });
    let captain = now.captain != before.captain
        && matches!(
            now.captain,
            Some(
                Captain::Failed
                    | Captain::Stuck(_)
                    | Captain::Hull
                    | Captain::Lost
                    | Captain::NotReady
            )
        );
    let docking = now.docking != before.docking
        && matches!(now.docking, Some(Docking::Failed | Docking::Lost | Docking::NotReady));
    let own = now.own != before.own
        && matches!(
            now.own,
            Some(
                Own::Failed | Own::Lost | Own::NotReady | Own::Dry | Own::FalseArrival | Own::Gone
            )
        );
    story || radio || captain || docking || own
}

/// What the game tells the synthesizer.
#[derive(Clone, Copy, Debug)]
pub enum Command {
    /// Start afresh.
    Reset,
    /// The steady state from now on.
    Scene(Scene),
    /// Something that happens once.
    Cue(Cue),
    /// What the voices of the music do from now on.
    Music([Order; VOICES]),
}

impl Heard {
    /// The commands of this frame, in the order in which they are to be carried out.
    pub fn commands(&self) -> impl Iterator<Item = Command> + '_ {
        let cues = self.cues.iter().map(|&c| Command::Cue(c));
        self.reset
            .then_some(Command::Reset)
            .into_iter()
            .chain([Command::Scene(self.scene), Command::Music(self.music)])
            .chain(cues)
    }
}

/// A reset fades out what was playing within this many samples.
const FADE: usize = sound::SAMPLE_RATE as usize / 100;

/// The synthesizer, the music and what is left of the sound before a reset. Nothing here
/// allocates or locks once it is made.
pub struct Deck {
    synth: Synth,
    player: Option<Player>,
    tail: [[f32; 2]; FADE],
    /// Where in the tail; [`FADE`]: it is over.
    at: usize,
}

impl Default for Deck {
    fn default() -> Self {
        Self::new()
    }
}

impl Deck {
    /// A silent ship without music.
    pub fn new() -> Self {
        Self { synth: Synth::new(), player: None, tail: [[0.0; 2]; FADE], at: FADE }
    }

    /// A silent ship whose music comes through `intakes`.
    pub fn with_music(intakes: [Intake; VOICES]) -> Self {
        Self { player: Some(Player::new(intakes)), ..Self::new() }
    }

    /// Carries out one command with the next sample.
    pub fn apply(&mut self, command: Command) {
        match command {
            Command::Scene(scene) => self.synth.set(scene),
            Command::Cue(cue) => self.synth.cue(cue),
            Command::Music(orders) => {
                if let Some(player) = &mut self.player {
                    for (voice, order) in orders.iter().enumerate() {
                        player.set(voice, order.generation, order.gains);
                    }
                }
            }
            Command::Reset => {
                let mut tail = [[0.0; 2]; FADE];
                self.synth.render(&mut tail);
                let left = &self.tail[self.at..];
                for (i, sample) in tail.iter_mut().enumerate() {
                    let share = 1.0 - i as f32 / FADE as f32;
                    let old = left.get(i).copied().unwrap_or_default();
                    *sample = [0, 1].map(|c| (sample[c] * share + old[c]).clamp(-1.0, 1.0));
                }
                (self.tail, self.at) = (tail, 0);
                self.synth.reset();
            }
        }
    }

    /// Writes the next samples (left, right) into `out`.
    pub fn render(&mut self, out: &mut [[f32; 2]]) {
        match &mut self.player {
            Some(player) => self.synth.render_with(out, || player.next_value()),
            None => self.synth.render(out),
        }
        for (sample, tail) in out.iter_mut().zip(&self.tail[self.at..]) {
            *sample = [0, 1].map(|c| (sample[c] + tail[c]).clamp(-1.0, 1.0));
            self.at += 1;
        }
    }
}

#[cfg(test)]
mod tests;
