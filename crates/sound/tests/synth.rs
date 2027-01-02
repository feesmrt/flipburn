//! What the ship's sounds have to hold to, whatever they sound like.

use sound::{AlarmKind, Cue, EngineVoice, MAX_THRUSTERS, SAMPLE_RATE, Scene, Synth};
use std::f64::consts::{PI, TAU};

const SR: usize = SAMPLE_RATE as usize;

fn kestrel() -> EngineVoice {
    EngineVoice::new(500e3, 5.0)
}

fn full() -> Scene {
    Scene {
        jet: 1.0,
        engine: kestrel(),
        thrusters: [1.0; MAX_THRUSTERS],
        beam: 1.0,
        arrays: 1.0,
        refuel: 1.0,
        power: 1.0,
        volume: 1.0,
    }
}

const CUES: [Cue; 12] = [
    Cue::Round,
    Cue::Strike { force: 1.0 },
    Cue::Latch,
    Cue::Bump { force: 1.0 },
    Cue::Undock,
    Cue::Alarm(AlarmKind::Rocks),
    Cue::Alarm(AlarmKind::Impact),
    Cue::Alarm(AlarmKind::Battery),
    Cue::Key,
    Cue::Message,
    Cue::Round,
    Cue::Strike { force: 0.2 },
];

fn render(synth: &mut Synth, samples: usize) -> Vec<[f32; 2]> {
    let mut out = vec![[0.0; 2]; samples];
    for block in out.chunks_mut(512) {
        synth.render(block);
    }
    out
}

fn left(samples: &[[f32; 2]]) -> Vec<f64> {
    samples.iter().map(|s| f64::from(s[0])).collect()
}

/// Power spectrum, averaged over half-overlapping Hann windows of 8192 samples.
fn spectrum(signal: &[f64]) -> Vec<f64> {
    const N: usize = 8192;
    let mut power = vec![0.0; N / 2];
    let mut start = 0;
    while start + N <= signal.len() {
        let mut re: Vec<f64> = (0..N)
            .map(|i| signal[start + i] * (0.5 - 0.5 * (TAU * i as f64 / N as f64).cos()))
            .collect();
        let mut im = vec![0.0; N];
        fft(&mut re, &mut im);
        for (i, p) in power.iter_mut().enumerate() {
            *p += re[i] * re[i] + im[i] * im[i];
        }
        start += N / 2;
    }
    power
}

fn fft(re: &mut [f64], im: &mut [f64]) {
    let n = re.len();
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= n {
        for start in (0..n).step_by(len) {
            for k in 0..len / 2 {
                let (s, c) = (-TAU * k as f64 / len as f64).sin_cos();
                let (a, b) = (start + k, start + k + len / 2);
                let (x, y) = (re[b] * c - im[b] * s, re[b] * s + im[b] * c);
                (re[b], im[b]) = (re[a] - x, im[a] - y);
                (re[a], im[a]) = (re[a] + x, im[a] + y);
            }
        }
        len *= 2;
    }
}

fn hz(bin: usize) -> f64 {
    bin as f64 * f64::from(SAMPLE_RATE) / 8192.0
}

fn share_below(signal: &[f64], limit: f64) -> f64 {
    let power = spectrum(signal);
    let total: f64 = power.iter().sum();
    assert!(total > 0.0, "silent signal");
    power.iter().enumerate().filter(|(i, _)| hz(*i) < limit).map(|(_, p)| p).sum::<f64>() / total
}

fn centroid(signal: &[f64]) -> f64 {
    let power = spectrum(signal);
    let total: f64 = power.iter().sum();
    power.iter().enumerate().map(|(i, p)| hz(i) * p).sum::<f64>() / total
}

/// A click is a jump, and a jump holds energy at all frequencies, while all sounds of the ship
/// are low. So the signal goes through a steep high-pass at 5 kHz (four second-order stages) and
/// what is left must stay tiny. Returns the largest value left, over both channels.
fn clicks(samples: &[[f32; 2]]) -> f64 {
    let mut worst: f64 = 0.0;
    for ch in 0..2 {
        let mut signal: Vec<f64> = samples.iter().map(|s| f64::from(s[ch])).collect();
        for q in [0.51, 0.60, 0.90, 2.56] {
            let w = TAU * 5000.0 / f64::from(SAMPLE_RATE);
            let alpha = w.sin() / (2.0 * q);
            let (a0, a1, a2) = (1.0 + alpha, -2.0 * w.cos(), 1.0 - alpha);
            let (b0, b1) = ((1.0 + w.cos()) / 2.0, -(1.0 + w.cos()));
            let (mut x1, mut x2, mut y1, mut y2) = (0.0, 0.0, 0.0, 0.0);
            for x in &mut signal {
                let y = (b0 * *x + b1 * x1 + b0 * x2 - a1 * y1 - a2 * y2) / a0;
                (x2, x1, y2, y1) = (x1, *x, y1, y);
                *x = y;
            }
        }
        worst = signal.iter().fold(worst, |m, x| m.max(x.abs()));
    }
    worst
}

/// About -54 dBFS.
const CLICK_LIMIT: f64 = 0.002;

#[test]
fn the_click_measure_finds_a_jump() {
    let tone: Vec<[f32; 2]> = (0..SR)
        .map(|i| {
            let fade = (i as f64 / 2400.0).min(1.0);
            let x = (0.5 * fade * (2.0 * PI * 200.0 * i as f64 / SR as f64).sin()) as f32;
            [x, x]
        })
        .collect();
    assert!(clicks(&tone) < CLICK_LIMIT);
    let mut broken = tone.clone();
    for s in &mut broken[SR / 2 + 37..] {
        *s = [s[0] + 0.02, s[1] + 0.02];
    }
    assert!(clicks(&broken) > CLICK_LIMIT);
}

#[test]
fn everything_at_once_stays_within_full_scale() {
    let mut synth = Synth::new();
    synth.set(full());
    let mut peak = 0.0_f32;
    for i in 0..60 {
        synth.cue(CUES[i % CUES.len()]);
        synth.cue(Cue::Strike { force: 1.0 });
        for s in render(&mut synth, SR / 20) {
            for x in s {
                assert!(x.is_finite());
                peak = peak.max(x.abs());
            }
        }
    }
    assert!(peak <= 1.0, "peak {peak}");
    assert!(peak > 0.2, "suspiciously quiet: {peak}");
}

#[test]
fn nonsense_in_the_scene_does_no_harm() {
    let mut synth = Synth::new();
    let mut scene = full();
    scene.jet = f32::NAN;
    scene.beam = f32::INFINITY;
    scene.thrusters[3] = -5.0;
    scene.engine = EngineVoice::new(f64::NAN, 0.0);
    synth.set(scene);
    synth.cue(Cue::Strike { force: f32::NAN });
    for s in render(&mut synth, SR) {
        assert!(s.iter().all(|x| x.is_finite() && x.abs() <= 1.0));
    }
}

#[test]
fn nothing_switched_on_is_exactly_silent() {
    let mut synth = Synth::new();
    synth.set(Scene::default());
    assert!(render(&mut synth, SR).iter().all(|s| *s == [0.0; 2]));
}

#[test]
fn everything_switched_off_ends_in_exact_silence() {
    let mut synth = Synth::new();
    synth.set(full());
    synth.cue(Cue::Strike { force: 1.0 });
    render(&mut synth, SR);
    synth.set(Scene::default());
    render(&mut synth, 12 * SR);
    assert!(render(&mut synth, SR).iter().all(|s| *s == [0.0; 2]));
}

#[test]
fn starting_changing_and_stopping_do_not_click() {
    let mut synth = Synth::new();
    let mut out = render(&mut synth, SR / 10);
    synth.set(full());
    out.extend(render(&mut synth, SR));
    let mut half = full();
    half.jet = 0.3;
    half.beam = 0.4;
    half.thrusters = [0.0; MAX_THRUSTERS];
    half.thrusters[5] = 1.0;
    half.engine = EngineVoice::new(40e3, 9.0);
    synth.set(half);
    out.extend(render(&mut synth, SR));
    synth.set(Scene::default());
    out.extend(render(&mut synth, SR));
    let worst = clicks(&out);
    assert!(worst < CLICK_LIMIT, "click {worst}");
}

#[test]
fn every_one_shot_starts_and_ends_without_click() {
    for cue in CUES.into_iter().chain([Cue::Explosion]) {
        let mut synth = Synth::new();
        synth.set(Scene { volume: 1.0, ..Scene::default() });
        let mut out = render(&mut synth, SR / 10);
        synth.cue(cue);
        out.extend(render(&mut synth, 5 * SR));
        let worst = clicks(&out);
        assert!(worst < CLICK_LIMIT, "{cue:?}: click {worst}");
    }
}

#[test]
fn stealing_voices_does_not_click() {
    let cues = [Cue::Round, Cue::Latch, Cue::Bump { force: 0.3 }, Cue::Message, Cue::Key];
    for cue in cues {
        let mut synth = Synth::new();
        synth.set(Scene { volume: 1.0, ..Scene::default() });
        let mut out = render(&mut synth, SR / 10);
        for _ in 0..80 {
            synth.cue(cue);
            out.extend(render(&mut synth, 331));
        }
        let worst = clicks(&out);
        assert!(worst < CLICK_LIMIT, "{cue:?}: click {worst}");
    }
}

#[test]
fn sounds_through_the_hull_are_muffled() {
    let quiet = Scene { volume: 1.0, engine: kestrel(), ..Scene::default() };
    let steady = |scene: Scene| {
        let mut synth = Synth::new();
        synth.set(scene);
        left(&render(&mut synth, 4 * SR))
    };
    let shots = |cue: Cue, every: usize| {
        let mut synth = Synth::new();
        synth.set(quiet);
        let mut out = Vec::new();
        while out.len() < 4 * SR {
            synth.cue(cue);
            out.extend(left(&render(&mut synth, every)));
        }
        out
    };
    let mut thrusters = quiet;
    thrusters.thrusters = [1.0; MAX_THRUSTERS];
    let sounds = [
        ("engine", steady(Scene { jet: 1.0, ..quiet })),
        ("swift engine", steady(Scene { jet: 1.0, engine: EngineVoice::new(40e3, 9.0), ..quiet })),
        ("thrusters", steady(thrusters)),
        ("guns", shots(Cue::Round, SR / 40)),
        ("strike", shots(Cue::Strike { force: 1.0 }, SR)),
        ("latch", shots(Cue::Latch, 2 * SR)),
    ];
    for (name, signal) in sounds {
        let share = share_below(&signal, 1000.0);
        assert!(share >= 0.95, "{name}: only {share:.3} below 1 kHz");
    }
}

fn busy(block: usize) -> Vec<[f32; 2]> {
    let mut synth = Synth::new();
    let mut out = Vec::new();
    // Scene and cues change at the same samples whatever the block size.
    for (i, &cue) in CUES.iter().enumerate() {
        let mut scene = full();
        scene.jet = i as f32 / 12.0;
        scene.thrusters[i] = if i % 2 == 0 { 0.0 } else { 0.5 };
        synth.set(scene);
        synth.cue(cue);
        synth.cue(Cue::Round);
        let mut part = vec![[0.0; 2]; 6000];
        for chunk in part.chunks_mut(block) {
            synth.render(chunk);
        }
        out.extend(part);
    }
    out
}

#[test]
fn the_block_size_does_not_matter() {
    let one = busy(1);
    assert!(one == busy(64));
    assert!(one == busy(1000));
}

#[test]
fn the_same_inputs_give_the_same_samples() {
    assert!(busy(480) == busy(480));
}

#[test]
fn bigger_ships_sound_lower() {
    let of = |mass, thrust| {
        let mut synth = Synth::new();
        synth.set(Scene {
            jet: 1.0,
            engine: EngineVoice::new(mass, thrust),
            volume: 1.0,
            ..Scene::default()
        });
        render(&mut synth, SR);
        centroid(&left(&render(&mut synth, 8 * SR)))
    };
    let (swift, kestrel, albatross) = (of(40e3, 9.0), of(500e3, 5.0), of(2500e3, 0.4));
    assert!(swift > 1.1 * kestrel, "swift {swift} kestrel {kestrel}");
    assert!(kestrel > 1.1 * albatross, "kestrel {kestrel} albatross {albatross}");
}

#[test]
fn after_the_explosion_everything_is_silent_until_reset() {
    let mut synth = Synth::new();
    synth.set(full());
    render(&mut synth, SR);
    synth.cue(Cue::Explosion);
    let blow = render(&mut synth, SR / 2);
    assert!(blow.iter().any(|s| s[0].abs() > 0.3), "no blow");
    render(&mut synth, 3 * SR);
    synth.set(full());
    synth.cue(Cue::Alarm(AlarmKind::Impact));
    assert!(render(&mut synth, 2 * SR).iter().all(|s| *s == [0.0; 2]));
    synth.reset();
    synth.set(full());
    assert!(render(&mut synth, SR).iter().any(|s| s[0].abs() > 0.05));
}

#[test]
fn typing_does_not_cut_off_an_alarm() {
    let mut synth = Synth::new();
    synth.set(Scene { volume: 1.0, ..Scene::default() });
    synth.cue(Cue::Alarm(AlarmKind::Impact));
    for _ in 0..12 {
        synth.cue(Cue::Key);
        render(&mut synth, SR / 100);
    }
    render(&mut synth, SR / 2);
    // The second pair of the alarm starts 0.7 s after the first.
    let later = render(&mut synth, SR / 4);
    assert!(later.iter().any(|s| s[0].abs() > 0.1));
}
