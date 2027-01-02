use super::*;
use crate::Synth;

/// A stem whose samples tell where they are: `base + position`, in pieces of uneven size.
struct Ramp {
    length: u64,
    at: u64,
    base: f32,
}

impl Source for Ramp {
    fn read(&mut self, out: &mut [[f32; 2]]) -> usize {
        let wanted = 1 + (self.at as usize * 7) % 977;
        let count = out.len().min(wanted).min((self.length - self.at) as usize);
        for sample in &mut out[..count] {
            *sample = [self.base + self.at as f32, self.base];
            self.at += 1;
        }
        count
    }

    fn rewind(&mut self) -> bool {
        self.at = 0;
        true
    }
}

fn ramp(length: u64, base: f32) -> Option<Box<dyn Source>> {
    Some(Box::new(Ramp { length, at: 0, base }))
}

/// A stem that is one level throughout.
struct Flat(f32);

impl Source for Flat {
    fn read(&mut self, out: &mut [[f32; 2]]) -> usize {
        out.fill([self.0; 2]);
        out.len()
    }

    fn rewind(&mut self) -> bool {
        true
    }
}

fn flat(level: f32) -> Loops {
    Loops::new([Some(Box::new(Flat(level))), None, None, None, None])
}

fn pair() -> (Feeder, Player) {
    let (a, b) = (channel(), channel());
    (Feeder::new([a.0, b.0]), Player::new([a.1, b.1]))
}

const FULL: [f32; STEMS] = [1.0; STEMS];

#[test]
fn the_stems_stay_in_step_for_hours_and_loop_without_a_gap() {
    // Lengths of no particular kind; the danger stem is a third of the piece.
    let (length, danger) = (30_011 * 3, 30_011);
    let mut loops = Loops::new([
        ramp(length, 0.0),
        ramp(length, 1e6),
        ramp(length - 5, 2e6),
        ramp(length + 5, 3e6),
        ramp(danger, 4e6),
    ]);
    let mut frames = vec![[[0.0; 2]; STEMS]; BLOCK];
    let mut t: u64 = 0;
    // Three hours.
    while t < 3 * 3600 * 48_000 {
        loops.fill(&mut frames);
        for frame in &frames {
            let at = t % length;
            let expect = [
                at as f32,
                1e6 + at as f32,
                // A stem that is too short is silent to the end, one too long is cut.
                if at < length - 5 { 2e6 + at as f32 } else { 0.0 },
                3e6 + at as f32,
                4e6 + (at % danger) as f32,
            ];
            assert_eq!(frame.map(|s| s[0]), expect, "at {t}");
            t += 1;
        }
    }
}

#[test]
fn a_dead_or_missing_stem_is_silent() {
    let mut loops = Loops::new([None, ramp(100, 1.0), ramp(0, 2.0), None, ramp(0, 3.0)]);
    let mut frames = vec![[[9.0; 2]; STEMS]; 250];
    loops.fill(&mut frames);
    assert_eq!(frames[201][1][1], 1.0);
    assert!(frames.iter().all(|f| [0, 2, 3, 4].iter().all(|&s| f[s] == [0.0; 2])));
    // Nothing at all is left: silence, and no endless loop.
    let mut nothing = Loops::new([ramp(0, 1.0), None, None, None, None]);
    nothing.fill(&mut frames);
    assert!(frames.iter().all(|f| *f == [[0.0; 2]; STEMS]));
}

/// The largest step between two samples of the left channel.
fn largest_step(samples: &[f32]) -> f32 {
    samples.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max)
}

fn play(player: &mut Player, count: usize) -> Vec<f32> {
    (0..count).map(|_| player.next_value()[0] as f32).collect()
}

#[test]
fn starting_running_dry_and_coming_back_never_click() {
    let (mut feeder, mut player) = pair();
    feeder.load(0, 1, Some(flat(0.5)));
    player.set(0, 1, [1.0, 0.0, 0.0, 0.0, 0.0]);
    assert!(play(&mut player, 100).iter().all(|&x| x == 0.0), "nothing decoded yet");
    feeder.pump();
    let start = play(&mut player, 3000);
    assert!(largest_step(&start) < 0.002 && start[2999] == 0.5);
    // The decoder stops: what is there runs out softly.
    let dry = play(&mut player, BLOCKS * BLOCK + 100);
    assert!(largest_step(&dry) < 0.002, "{}", largest_step(&dry));
    assert_eq!(*dry.last().unwrap(), 0.0);
    feeder.pump();
    let back = play(&mut player, 3000);
    assert!(largest_step(&back) < 0.002 && back[2999] == 0.5);
    // The gain glides.
    player.set(0, 1, [0.0; STEMS]);
    let off = play(&mut player, 3000);
    assert!(largest_step(&off) < 0.001 && off[2999] == 0.0);
}

#[test]
fn a_new_piece_in_a_sounding_voice_fades_over() {
    let (mut feeder, mut player) = pair();
    feeder.load(0, 1, Some(flat(0.5)));
    player.set(0, 1, FULL);
    feeder.pump();
    play(&mut player, 5000);
    feeder.load(0, 2, Some(flat(-0.5)));
    player.set(0, 2, FULL);
    let mut all = Vec::new();
    for _ in 0..40 {
        feeder.pump();
        all.extend(play(&mut player, BLOCK));
    }
    assert!(largest_step(&all) < 0.002, "{}", largest_step(&all));
    assert_eq!(*all.last().unwrap(), -0.5);
}

#[test]
fn two_voices_add_up() {
    let (mut feeder, mut player) = pair();
    feeder.load(0, 1, Some(flat(0.25)));
    feeder.load(1, 1, Some(flat(0.5)));
    player.set(0, 1, FULL);
    player.set(1, 1, FULL);
    feeder.pump();
    assert_eq!(*play(&mut player, 5000).last().unwrap(), 0.75);
}

#[test]
fn music_never_exceeds_full_scale_and_leaves_the_effects_alone() {
    let scene = crate::Scene { jet: 1.0, power: 1.0, ..crate::Scene::default() };
    let (mut a, mut b, mut c) = (Synth::new(), Synth::new(), Synth::new());
    let (mut plain, mut silent, mut loud) =
        (vec![[0.0; 2]; 9600], vec![[0.0; 2]; 9600], vec![[0.0; 2]; 9600]);
    for synth in [&mut a, &mut b, &mut c] {
        synth.set(scene);
        synth.cue(crate::Cue::Latch);
    }
    let (_, mut player) = pair();
    a.render(&mut plain);
    b.render_with(&mut silent, || player.next_value());
    c.render_with(&mut loud, || [5.0, -5.0]);
    assert_eq!(plain, silent);
    assert!(loud.iter().flatten().all(|x| x.abs() <= 1.0));
    // At the explosion the music stops with the ship.
    // After the first 40 ms the music adds nothing.
    let mut again = Synth::new();
    again.cue(crate::Cue::Explosion);
    let mut with = vec![[0.0; 2]; 96_000];
    let mut bare = with.clone();
    again.clone().render(&mut bare);
    again.render_with(&mut with, || [0.5, 0.5]);
    assert_eq!(with[2000..], bare[2000..]);
}
