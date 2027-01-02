//! Writes demonstration files of all ship sounds, to judge them by ear without the game, and
//! prints what rendering costs.
//!
//! `cargo run --release -p sound --example listen -- <folder>`

use sound::{AlarmKind, Cue, EngineVoice, MAX_THRUSTERS, SAMPLE_RATE, Scene, Synth, wav};
use std::{fs, path::PathBuf, time::Instant};

/// Changes are applied on a grid like a game's frames.
const FRAME: usize = SAMPLE_RATE as usize / 60;

/// A synth that records what it renders.
struct Tape {
    synth: Synth,
    scene: Scene,
    samples: Vec<[f32; 2]>,
}

impl Tape {
    fn new() -> Self {
        Self { synth: Synth::new(), scene: Scene::default(), samples: Vec::new() }
    }

    /// Lets `seconds` pass; `change` sees the scene and the time since the start of this part,
    /// once per frame.
    fn run(&mut self, seconds: f64, mut change: impl FnMut(&mut Scene, &mut Synth, Frame)) {
        let frames = (seconds * 60.0).round() as usize;
        for index in 0..frames {
            change(&mut self.scene, &mut self.synth, Frame { index });
            self.synth.set(self.scene);
            let mut block = [[0.0; 2]; FRAME];
            self.synth.render(&mut block);
            self.samples.extend_from_slice(&block);
        }
    }

    fn wait(&mut self, seconds: f64) {
        self.run(seconds, |_, _, _| {});
    }

    fn cue(&mut self, cue: Cue, seconds: f64) {
        self.synth.cue(cue);
        self.wait(seconds);
    }

    /// Pulses thrusters `nozzles` for `on` seconds, then waits `off`.
    fn puff(&mut self, nozzles: &[usize], level: f32, on: f64, off: f64) {
        for &n in nozzles {
            self.scene.thrusters[n] = level;
        }
        self.wait(on);
        self.scene.thrusters = [0.0; MAX_THRUSTERS];
        self.wait(off);
    }

    /// `guns` guns fire for `seconds`.
    fn fire(&mut self, guns: u32, seconds: f64) {
        // Each gun fires 40 rounds per second.
        let mut due = 0.0;
        self.run(seconds, |_, synth, _| {
            due += f64::from(guns) * 40.0 / 60.0;
            while due >= 1.0 {
                synth.cue(Cue::Round);
                due -= 1.0;
            }
        });
    }
}

/// Which frame of a part.
struct Frame {
    index: usize,
}

impl Frame {
    fn time(&self) -> f64 {
        self.index as f64 / 60.0
    }
}

const SHIPS: [(&str, f64, f64); 4] = [
    ("Swift", 40e3, 9.0),
    ("Kestrel", 500e3, 5.0),
    ("Heron", 600e3, 0.6),
    ("Albatross", 2500e3, 0.4),
];

// Pairs of nozzles at bow and stern that push sideways, and the four that push ahead.
const NUDGE_PORT: [usize; 2] = [0, 20];
const NUDGE_STARBOARD: [usize; 2] = [5, 17];
const AHEAD: [usize; 4] = [19, 23, 27, 31];
const TURN: [usize; 4] = [2, 10, 18, 26];

fn engine() -> Tape {
    let mut tape = Tape::new();
    tape.wait(0.5);
    tape.scene.jet = 0.12;
    tape.wait(4.0);
    tape.scene.jet = 0.5;
    tape.wait(6.0);
    tape.scene.jet = 1.0;
    tape.wait(8.0);
    tape.scene.jet = 0.0;
    tape.wait(3.0);
    tape
}

fn engines() -> Tape {
    let mut tape = Tape::new();
    for (_, mass, thrust) in SHIPS {
        tape.scene.engine = EngineVoice::new(mass, thrust);
        tape.scene.jet = 0.8;
        tape.wait(6.0);
        tape.scene.jet = 0.0;
        tape.wait(2.0);
    }
    tape
}

fn thrusters() -> Tape {
    let mut tape = Tape::new();
    tape.wait(0.5);
    // Single taps, then longer pushes, then the flicker of the autopilot.
    for nozzles in [NUDGE_PORT, NUDGE_STARBOARD, NUDGE_PORT] {
        tape.puff(&nozzles, 1.0, 0.18, 0.8);
    }
    tape.puff(&AHEAD, 1.0, 1.5, 1.0);
    tape.puff(&TURN, 0.6, 1.0, 0.3);
    tape.puff(&NUDGE_STARBOARD, 1.0, 0.7, 1.0);
    for i in 0..14 {
        let nozzles = if i % 3 == 0 { NUDGE_PORT } else { NUDGE_STARBOARD };
        tape.puff(&nozzles, 0.25, 0.07, 0.15);
    }
    tape.wait(0.5);
    tape
}

fn guns() -> Tape {
    let mut tape = Tape::new();
    tape.wait(0.5);
    tape.fire(1, 1.5);
    tape.wait(0.8);
    tape.fire(2, 2.0);
    tape.wait(0.8);
    tape.fire(4, 2.5);
    tape.wait(0.5);
    for _ in 0..4 {
        tape.fire(2, 0.25);
        tape.wait(0.35);
    }
    tape.wait(0.5);
    tape
}

fn strikes() -> Tape {
    let mut tape = Tape::new();
    tape.wait(0.5);
    for force in [0.15, 0.4, 0.7, 1.0] {
        tape.cue(Cue::Strike { force }, 2.5);
    }
    tape.cue(Cue::Strike { force: 0.3 }, 0.15);
    tape.cue(Cue::Strike { force: 0.8 }, 0.25);
    tape.cue(Cue::Strike { force: 0.2 }, 2.5);
    tape
}

fn docking() -> Tape {
    let mut tape = Tape::new();
    tape.scene.power = 1.0;
    tape.wait(2.0);
    tape.puff(&NUDGE_PORT, 0.8, 0.25, 0.9);
    tape.puff(&NUDGE_STARBOARD, 0.5, 0.2, 0.9);
    tape.puff(&AHEAD, 0.4, 0.4, 1.5);
    tape.cue(Cue::Bump { force: 0.25 }, 2.0);
    tape.puff(&AHEAD, 0.3, 0.3, 1.2);
    tape.cue(Cue::Latch, 3.5);
    tape.scene.refuel = 1.0;
    tape.wait(3.0);
    tape.scene.refuel = 0.0;
    tape.wait(1.0);
    tape.cue(Cue::Undock, 2.5);
    tape.puff(&TURN, 0.8, 0.5, 2.0);
    tape
}

fn machines() -> Tape {
    let mut tape = Tape::new();
    tape.wait(0.5);
    tape.scene.arrays = 1.0;
    tape.wait(5.0);
    tape.scene.arrays = 0.0;
    tape.wait(1.0);
    tape.run(7.0, |scene, _, frame| {
        let t = frame.time();
        scene.beam = (0.15 + 0.85 * (t - 1.0).clamp(0.0, 4.0) / 4.0) as f32;
    });
    tape.scene.beam = 0.0;
    tape.wait(1.0);
    tape.scene.refuel = 1.0;
    tape.wait(6.0);
    tape.scene.refuel = 0.0;
    tape.wait(1.0);
    tape
}

fn cabin() -> Tape {
    let mut tape = Tape::new();
    tape.wait(0.5);
    tape.scene.power = 1.0;
    tape.wait(5.0);
    for _ in 0..6 {
        tape.cue(Cue::Key, 0.25);
    }
    tape.wait(1.0);
    tape.cue(Cue::Message, 2.0);
    for kind in [AlarmKind::Rocks, AlarmKind::Impact, AlarmKind::Battery] {
        tape.cue(Cue::Alarm(kind), 2.5);
    }
    tape.scene.power = 0.0;
    tape.wait(2.0);
    tape
}

fn scene() -> Tape {
    let mut tape = Tape::new();
    // Dark and silent.
    tape.wait(2.0);
    tape.cue(Cue::Key, 0.6);
    tape.cue(Cue::Key, 1.4);
    // Power returns.
    tape.scene.power = 1.0;
    tape.wait(4.0);
    tape.cue(Cue::Message, 2.0);
    // The arrays unfold.
    tape.scene.arrays = 1.0;
    tape.wait(5.0);
    tape.scene.arrays = 0.0;
    tape.wait(1.5);
    // Engine burn, with the attitude held by small puffs.
    tape.run(13.0, |scene, _, frame| {
        scene.jet = (frame.time() / 3.0).min(1.0) as f32 * 0.85;
        scene.thrusters = [0.0; MAX_THRUSTERS];
        if frame.index % 130 < 6 {
            scene.thrusters[1] = 0.4;
            scene.thrusters[21] = 0.4;
        }
    });
    tape.scene.thrusters = [0.0; MAX_THRUSTERS];
    // Rocks.
    tape.cue(Cue::Alarm(AlarmKind::Rocks), 1.5);
    tape.puff(&NUDGE_PORT, 1.0, 0.6, 0.4);
    tape.fire(2, 1.5);
    tape.fire(4, 2.0);
    tape.cue(Cue::Strike { force: 0.35 }, 0.1);
    tape.fire(3, 1.2);
    tape.synth.cue(Cue::Strike { force: 0.9 });
    tape.fire(3, 0.6);
    tape.cue(Cue::Alarm(AlarmKind::Impact), 2.5);
    // Engine off.
    tape.scene.jet = 0.0;
    tape.wait(3.0);
    // Docking.
    tape.puff(&NUDGE_STARBOARD, 0.8, 0.25, 0.8);
    tape.puff(&NUDGE_PORT, 0.6, 0.2, 0.8);
    tape.puff(&AHEAD, 0.4, 0.3, 1.2);
    tape.cue(Cue::Latch, 4.0);
    tape
}

fn explosion() -> Tape {
    let mut tape = Tape::new();
    tape.scene.power = 1.0;
    tape.scene.jet = 0.6;
    tape.wait(3.0);
    tape.cue(Cue::Alarm(AlarmKind::Rocks), 1.2);
    tape.fire(4, 1.0);
    tape.synth.cue(Cue::Explosion);
    tape.wait(4.0);
    tape
}

/// A demonstration file: its name and what records it.
type Demo = (&'static str, fn() -> Tape);

/// Share of real time that rendering takes with everything on at once.
fn cost() -> f64 {
    const SECONDS: usize = 60;
    let mut synth = Synth::new();
    synth.set(Scene {
        jet: 1.0,
        thrusters: [1.0; MAX_THRUSTERS],
        beam: 1.0,
        arrays: 1.0,
        refuel: 1.0,
        power: 1.0,
        ..Scene::default()
    });
    let mut block = [[0.0; 2]; FRAME];
    let start = Instant::now();
    for frame in 0..SECONDS * 60 {
        // Four guns, and something else twice a second.
        for _ in 0..(8 + frame % 3) / 3 {
            synth.cue(Cue::Round);
        }
        match frame % 30 {
            0 => synth.cue(Cue::Strike { force: 1.0 }),
            15 => synth.cue(Cue::Alarm(AlarmKind::Rocks)),
            _ => {}
        }
        synth.render(&mut block);
        std::hint::black_box(&block);
    }
    start.elapsed().as_secs_f64() / SECONDS as f64
}

fn main() -> std::io::Result<()> {
    let folder = PathBuf::from(std::env::args().nth(1).unwrap_or_else(|| "sound-demo".into()));
    fs::create_dir_all(&folder)?;
    let files: [Demo; 10] = [
        ("01_engine_kestrel", engine),
        ("02_engines_compare", engines),
        ("03_thrusters", thrusters),
        ("04_guns", guns),
        ("05_strikes", strikes),
        ("06_docking", docking),
        ("07_arrays_beam_refuel", machines),
        ("08_cabin_alarms_keys", cabin),
        ("09_scene", scene),
        ("10_explosion", explosion),
    ];
    for (name, make) in files {
        let tape = make();
        let path = folder.join(format!("{name}.wav"));
        wav::write(std::io::BufWriter::new(fs::File::create(&path)?), &tape.samples)?;
        let seconds = tape.samples.len() as f64 / f64::from(SAMPLE_RATE);
        println!("{} ({seconds:.1} s)", path.display());
    }
    println!("cost with everything on: {:.2} % of one core", 100.0 * cost());
    Ok(())
}
