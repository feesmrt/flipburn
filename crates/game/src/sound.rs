//! The sounds of the own ship and the music. What is to be heard comes from `mission::sound`,
//! how it sounds from the crate `sound`; here only the two are connected to `bevy_audio`, and the
//! music is decoded (see [`crate::music`]).
//!
//! [`SoundPlugin`] registers [`listen`] in `PostUpdate`, after everything that flies the ship or
//! answers input. It tells the sound thread through a bounded channel that never blocks: one
//! source ([`ShipSound`]) owns the synthesizer and lives as long as the game. The sound thread
//! neither locks nor allocates in our code.
//!
//! Runs without a window never open the sound device: `main` leaves out Bevy's `AudioPlugin`
//! there. With `FLIPBURN_SOUND_FILE=<file.wav>` such a run writes what would have been heard into
//! a file instead, as long as the run took, when the game ends.

use crate::{
    Game, ScreenState,
    instruments::Power,
    menu::{Menu, Options},
    music::{self, Conductor},
};
use bevy::{
    audio::{
        AddAudioSource, AudioPlayer, AudioPlugin, ChannelCount, Decodable, SampleRate, Source,
    },
    input::{ButtonState, keyboard::KeyboardInput},
    prelude::*,
    window::PrimaryWindow,
};
use mission::{
    screen::ViewKind,
    sound::{Command, Deck, Heard, Hearing, Listener},
};
use sound::{
    SAMPLE_RATE,
    music::{BLOCK as MUSIC_BLOCK, Feeder, Intake, VOICES, channel},
    wav,
};
use std::{
    fs,
    io::BufWriter,
    num::NonZero,
    path::PathBuf,
    sync::{
        Mutex, PoisonError,
        mpsc::{Receiver, SyncSender, TrySendError, sync_channel},
    },
};

/// Commands that can wait for the sound thread: a few seconds of frames.
const WAITING: usize = 256;
/// Samples per channel that the sound thread renders at once; commands are taken in between.
const BLOCK: usize = 128;
/// A frame counts at most this long in a recording, s.
const LONGEST: f64 = 0.5;

/// The one audio source: it hands the synthesizer to `bevy_audio`.
#[derive(Asset, TypePath)]
pub struct ShipSound(Mutex<Option<Stream>>);

/// The endless stream of samples on the sound thread.
pub struct Stream {
    deck: Box<Deck>,
    commands: Option<Receiver<Command>>,
    block: [[f32; 2]; BLOCK],
    /// Next sample of the block, both channels counted.
    at: usize,
}

impl Stream {
    fn new(commands: Option<Receiver<Command>>, music: Option<[Intake; VOICES]>) -> Self {
        let block = [[0.0; 2]; BLOCK];
        let deck = Box::new(music.map_or_else(Deck::new, Deck::with_music));
        Self { deck, commands, block, at: 2 * BLOCK }
    }
}

impl Iterator for Stream {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        if self.at == 2 * BLOCK {
            if let Some(commands) = &self.commands {
                // No more than the channel holds, however fast they come.
                for command in commands.try_iter().take(WAITING) {
                    self.deck.apply(command);
                }
            }
            self.deck.render(&mut self.block);
            self.at = 0;
        }
        let sample = self.block[self.at / 2][self.at % 2];
        self.at += 1;
        Some(sample)
    }
}

impl Source for Stream {
    fn current_span_len(&self) -> Option<usize> {
        None
    }

    fn channels(&self) -> ChannelCount {
        NonZero::new(2).expect("two is not zero")
    }

    fn sample_rate(&self) -> SampleRate {
        NonZero::new(SAMPLE_RATE).expect("the sample rate is not zero")
    }

    fn total_duration(&self) -> Option<std::time::Duration> {
        None
    }
}

impl Decodable for ShipSound {
    type Decoder = Stream;

    fn decoder(&self) -> Stream {
        let stream = self.0.lock().unwrap_or_else(PoisonError::into_inner).take();
        // Asked for once; a second player would be silent.
        stream.unwrap_or_else(|| Stream::new(None, None))
    }
}

/// The sending end of the channel.
struct Speaker {
    commands: SyncSender<Command>,
    /// A reset that found no room and must not be lost.
    reset: bool,
    /// What the decoding thread was told to load.
    conductor: Conductor,
    requests: std::sync::mpsc::Sender<music::Request>,
}

impl Speaker {
    /// Never blocks. What finds no room is dropped: the next frame brings a newer scene.
    fn send(&mut self, heard: &Heard) {
        self.reset |= heard.reset;
        for request in self.conductor.requests(&heard.music) {
            // Fails only if the decoding thread is gone.
            let _ = self.requests.send(request);
        }
        for command in heard.commands() {
            if matches!(command, Command::Reset) {
                continue;
            }
            if self.reset {
                match self.commands.try_send(Command::Reset) {
                    Err(TrySendError::Full(_)) => return,
                    _ => self.reset = false,
                }
            }
            let _ = self.commands.try_send(command);
        }
    }
}

/// What a windowless run hears, written to its file at the end.
struct Recording {
    path: PathBuf,
    deck: Deck,
    samples: Vec<[f32; 2]>,
    /// Samples due but not yet rendered, less than one.
    owed: f64,
    /// The music is decoded here and now, so that the file does not depend on the machine.
    feeder: Feeder,
    conductor: Conductor,
}

impl Recording {
    fn new(path: PathBuf) -> Self {
        let (a, b) = (channel(), channel());
        Self {
            path,
            deck: Deck::with_music([a.1, b.1]),
            samples: Vec::new(),
            owed: 0.0,
            feeder: Feeder::new([a.0, b.0]),
            conductor: Conductor::default(),
        }
    }

    fn record(&mut self, heard: &Heard, dt: f64) {
        heard.commands().for_each(|c| self.deck.apply(c));
        self.owed += dt.clamp(0.0, LONGEST) * f64::from(SAMPLE_RATE);
        let due = self.owed as usize;
        self.owed -= due as f64;
        for request in self.conductor.requests(&heard.music) {
            request.carry_out(&mut self.feeder);
        }
        let start = self.samples.len();
        self.samples.resize(start + due, [0.0; 2]);
        for part in self.samples[start..].chunks_mut(MUSIC_BLOCK) {
            self.feeder.pump();
            self.deck.render(part);
        }
    }
}

impl Drop for Recording {
    /// The game ends without another frame, so the file is written as the world is torn down.
    fn drop(&mut self) {
        let written = fs::File::create(&self.path)
            .and_then(|file| wav::write(BufWriter::new(file), &self.samples));
        match written {
            Ok(()) => info!("Sound written to {}", self.path.display()),
            Err(e) => error!("Sound not written to {}: {e}", self.path.display()),
        }
    }
}

enum Output {
    Device(Speaker),
    File(Box<Recording>),
}

/// The listening: present only if there is somewhere for the sound to go.
#[derive(Resource)]
pub struct Ears {
    listener: Listener,
    /// Only reached through `&mut`; the lock makes it a resource.
    output: Mutex<Output>,
}

impl Ears {
    /// Another voyage takes the place of this one: a loaded save or a new start.
    pub fn forget(&mut self) {
        self.listener.forget();
    }
}

/// Whether a key press moves or chooses in the menu.
fn menu_key(key: &KeyboardInput) -> bool {
    use KeyCode as K;
    let moves = matches!(
        key.key_code,
        K::ArrowUp | K::ArrowDown | K::ArrowLeft | K::ArrowRight | K::Enter | K::Escape
    );
    moves && !key.repeat && key.state == ButtonState::Pressed
}

/// Every frame: what is to be heard of the voyage goes to the sound thread or into the file.
#[allow(clippy::too_many_arguments)]
fn listen(
    time: Res<Time<Real>>,
    mut ears: ResMut<Ears>,
    game: Res<Game>,
    (options, screen, power): (Res<Options>, Res<ScreenState>, Res<Power>),
    menu: Option<Res<Menu>>,
    window: Option<Single<&Window, With<PrimaryWindow>>>,
    buttons: Query<&Interaction, Changed<Interaction>>,
    mut keys: MessageReader<KeyboardInput>,
) {
    let settings = &options.settings;
    let open = menu.is_some_and(|m| m.open);
    let typed = keys.read().filter(|k| menu_key(k)).count() > 0;
    let recording =
        matches!(ears.output.get_mut().unwrap_or_else(PoisonError::into_inner), Output::File(_));
    let hearing = Hearing {
        volume: f32::from(settings.sound_total) * f32::from(settings.sound_effects) / 1e4,
        music: f32::from(settings.sound_total) * f32::from(settings.sound_music) / 1e4,
        background: settings.sound_background,
        focused: recording || window.is_none_or(|w| w.focused),
        map: screen.0.view == ViewKind::Map,
        menu: open,
        board_power: power.on,
        clicked: (open && typed) || buttons.iter().any(|&i| i == Interaction::Pressed),
    };
    let dt = time.delta_secs_f64();
    let Ears { listener, output } = &mut *ears;
    let output = output.get_mut().unwrap_or_else(PoisonError::into_inner);
    let voyage = game.0.lock().unwrap_or_else(PoisonError::into_inner);
    let heard = listener.listen(&voyage, &hearing, dt);
    drop(voyage);
    match output {
        Output::Device(speaker) => speaker.send(&heard),
        Output::File(recording) => recording.record(&heard, dt),
    }
}

/// The source until it is handed to Bevy.
#[derive(Resource)]
struct Waiting(Option<ShipSound>);

/// Starts the one source, which plays until the game ends. Without a device Bevy says so once and
/// nothing is heard.
fn play(
    mut commands: Commands,
    mut waiting: ResMut<Waiting>,
    mut sources: ResMut<Assets<ShipSound>>,
) {
    if let Some(source) = waiting.0.take() {
        commands.spawn(AudioPlayer(sources.add(source)));
    }
}

/// Sound to the device, or into a file in a run without a window. Add it after Bevy's plugins.
pub struct SoundPlugin;

impl Plugin for SoundPlugin {
    fn build(&self, app: &mut App) {
        let library = music::library();
        let output = if app.is_plugin_added::<AudioPlugin>() {
            let (commands, waiting) = sync_channel(WAITING);
            app.add_audio_source::<ShipSound>();
            let (a, b) = (channel(), channel());
            let requests = music::decode(Feeder::new([a.0, b.0]));
            let source = ShipSound(Mutex::new(Some(Stream::new(Some(waiting), Some([a.1, b.1])))));
            app.insert_resource(Waiting(Some(source))).add_systems(Startup, play);
            let conductor = Conductor::default();
            Output::Device(Speaker { commands, reset: false, conductor, requests })
        } else if let Some(path) = std::env::var_os("FLIPBURN_SOUND_FILE") {
            info!("Sound: no window, the audio device stays closed; writing to a file");
            Output::File(Box::new(Recording::new(path.into())))
        } else {
            info!("Sound: no window, the audio device stays closed");
            return;
        };
        app.insert_resource(Ears {
            listener: Listener::with_music(library),
            output: Mutex::new(output),
        })
        .add_systems(PostUpdate, listen);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mission::sound::music::Order;
    use sound::Scene;

    fn heard(jet: f32) -> Heard {
        let scene = Scene { jet, power: 1.0, ..Scene::default() };
        Heard { reset: false, scene, cues: Vec::new(), music: [Order::default(); VOICES] }
    }

    fn speaker(room: usize) -> (Speaker, Receiver<Command>) {
        let (commands, waiting) = sync_channel(room);
        let (requests, _) = std::sync::mpsc::channel();
        let conductor = Conductor::default();
        (Speaker { commands, reset: false, conductor, requests }, waiting)
    }

    /// Only the device's side of rodio, without a device: a mixer at another sample rate, as
    /// `bevy_audio` uses it.
    #[test]
    fn the_source_is_converted_to_the_rate_of_the_device() {
        use rodio::{Player, mixer::mixer};
        for rate in [44_100, 48_000, 96_000] {
            let (input, mut output) = mixer(NonZero::new(2).unwrap(), NonZero::new(rate).unwrap());
            let player = Player::connect_new(&input);
            let (mut speaker, waiting) = speaker(WAITING);
            speaker.send(&heard(1.0));
            player.append(Stream::new(Some(waiting), None));
            let one_second = 2 * rate as usize;
            let samples: Vec<f32> = output.by_ref().take(one_second).collect();
            assert_eq!(samples.len(), one_second);
            assert!(samples[one_second / 2..].iter().any(|s| s.abs() > 0.01), "{rate}");
            // Without conversion the same commands give these samples; from a tenth of a second
            // on, both must show the same signal at the same times.
            let mut direct = Stream::new(None, None);
            direct.deck.apply(Command::Scene(heard(1.0).scene));
            let direct: Vec<f32> = direct.take(2 * 48_000).collect();
            let crossings = |s: &[f32], rate: u32| {
                let left: Vec<f32> = s.chunks(2).map(|f| f[0]).collect();
                let part = &left[rate as usize / 10..rate as usize * 9 / 10];
                part.windows(2).filter(|w| w[0] * w[1] < 0.0).count()
            };
            let (here, there) = (crossings(&samples, rate), crossings(&direct, SAMPLE_RATE));
            assert!(here.abs_diff(there) <= 4, "{rate}: {here} {there}");
        }
    }

    #[test]
    fn a_full_channel_never_blocks_and_the_newest_scene_comes_through() {
        // Scene and music fill it.
        let (mut speaker, waiting) = speaker(2);
        for jet in [0.1, 0.2, 0.3, 0.4] {
            speaker.send(&heard(jet));
        }
        // A reset that finds no room waits.
        speaker.send(&Heard { reset: true, ..heard(0.5) });
        assert!(speaker.reset);
        assert_eq!(waiting.try_iter().count(), 2);
        speaker.send(&heard(0.6));
        let got: Vec<Command> = waiting.try_iter().collect();
        assert!(!speaker.reset);
        assert!(
            matches!(
                got[..],
                [Command::Reset, Command::Scene(Scene { jet, .. })] if jet == 0.6
            ),
            "{got:?}"
        );
    }
}
