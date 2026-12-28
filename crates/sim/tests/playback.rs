//! Abnahme: Der Flug hängt nur von der Simulationszeit ab, nicht von
//! Bildrate oder Zeitraffer.

use sim::{
    Body, G0, SimClock, State, Track, Vec3,
    autopilot::{Target, flip_and_burn},
    time::from_date,
};

fn mission(accel: f64, date: f64) -> (sim::autopilot::Plan, Target) {
    let los = Body::Mars.position(date) - Body::Earth.position(date);
    let side = los.cross(Vec3::Z);
    let start = Target::circular_orbit(Body::Earth, 42_164e3, side, Vec3::Z).state(date);
    let target = Target::circular_orbit(Body::Mars, 20_428e3, side, Vec3::Z);
    (flip_and_burn(start, &target, accel, 120.0).unwrap(), target)
}

fn bits(s: State) -> [u64; 7] {
    [s.t, s.pos.x, s.pos.y, s.pos.z, s.vel.x, s.vel.y, s.vel.z].map(f64::to_bits)
}

/// Spielt Bilder mit unregelmäßiger Dauer ab, bis das Limit erreicht ist.
fn run(clock: &mut SimClock, warp_steps: usize, frame: f64, seed: &mut u64) {
    for _ in 0..warp_steps {
        clock.faster();
    }
    for _ in 0..20_000_000 {
        if clock.at_limit() {
            return;
        }
        // Linearer Kongruenzgenerator: 0,25- bis 1,75-fache Bilddauer.
        *seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        clock.advance(frame * (0.25 + 1.5 * (*seed >> 11) as f64 / (1u64 << 53) as f64));
    }
    panic!("Limit nicht erreicht");
}

#[test]
fn arrival_is_independent_of_warp_and_frame_rate() {
    let (plan, target) = mission(0.3 * G0, from_date(2035, 9, 10));
    let track = Track::from_plan(&plan);
    let middle = 0.4 * track.duration() + 0.003;
    let mut reference = None;
    let frames = [1.0 / 30.0, 1.0 / 30.0, 1.0 / 30.0, 1.0 / 60.0, 1.0 / 144.0, 0.05];
    for (steps, frame) in frames.into_iter().enumerate() {
        let mut seed = steps as u64;
        let mut clock = SimClock::new(plan.start.t);

        clock.set_limit(Some(middle));
        run(&mut clock, steps, frame, &mut seed);
        let halfway = (clock.ticks(), bits(track.sample(clock.time())));

        clock.set_limit(Some(track.duration()));
        run(&mut clock, 0, frame, &mut seed);
        let arrival = (clock.ticks(), clock.time().to_bits(), bits(track.sample(clock.time())));

        assert_eq!(*reference.get_or_insert((halfway, arrival)), (halfway, arrival));
        assert_eq!(track.sample(clock.time()), *track.end());
    }
    let goal = target.state(track.end().t);
    assert!((track.end().pos - goal.pos).length() < 10.0);
}

/// Ohne Limit: Verschieden aufgeteilte Bilder treffen denselben Takt.
#[test]
fn same_tick_count_gives_same_state_without_limit() {
    let (plan, _) = mission(0.3 * G0, from_date(2035, 9, 10));
    let track = Track::from_plan(&plan);
    // Alle Bilddauern sind Vielfache von 1/1024 s, die Summe ist also exakt.
    let play = |warps: usize, frames: &[u32]| {
        let mut clock = SimClock::new(plan.start.t);
        for _ in 0..warps {
            clock.faster();
        }
        for &f in frames.iter().cycle().take(frames.len() * 100) {
            clock.advance(f64::from(f) / 1024.0);
        }
        (clock.ticks(), bits(track.sample(clock.time())))
    };
    assert_eq!(play(4, &[17, 3, 41, 3]), play(4, &[16; 4]));
    assert_eq!(play(3, &[170, 30, 410, 30]), play(4, &[16; 4]));
}
