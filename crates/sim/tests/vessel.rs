//! Controllable ship: flight, determinism, disturbances, propellant, energy.

use sim::{
    Body, G0, ManualInput, Mode, Quat, State, Vec3, Vessel,
    attitude::{NOSE, angle_between, turn_time},
    autopilot::{Plan, Target, flip_and_burn, replan},
    ephemeris::gravity,
    integrator::{Tolerance, dopri5},
    ship::Ship,
    time::{DAY, from_date},
    vessel::Activity,
};
use std::time::Instant;

const MAX_ACCEL: f64 = 0.3 * G0;

fn ticks(seconds: f64) -> u64 {
    (seconds * 64.0).ceil() as u64
}

/// Ship on the Earth's orbit with a finished plan to Mars, not yet started.
fn mission() -> (Vessel, Plan, Target) {
    let date = from_date(2035, 9, 10);
    let side = (Body::Mars.position(date) - Body::Earth.position(date)).cross(Vec3::Z);
    let start = Target::circular_orbit(Body::Earth, 42_164e3, side, Vec3::Z).state(date);
    let target = Target::circular_orbit(Body::Mars, 20_428e3, side, Vec3::Z);
    let vessel = Vessel::new(start, Ship::default(), MAX_ACCEL);
    let plan = flip_and_burn(start, &target, vessel.plan_accel(), 120.0).unwrap();
    (vessel, plan, target)
}

/// Flies until `after` seconds after the end of the plan and checks the arrival
/// against the target orbit computed independently.
fn finish(vessel: &mut Vessel, after: f64) -> (f64, f64) {
    let plan = *vessel.plan().unwrap();
    let target = *vessel.target().unwrap();
    let end = plan.phases()[2].0;
    let epoch = vessel.state().t - vessel.ticks() as f64 / 64.0;
    vessel.advance_to(ticks(end + after - epoch) + 64);
    let s = vessel.state();
    let tol = Tolerance { pos: 1e-4, vel: 1e-7 };
    let goal = dopri5(target.state(end), s.t, tol, gravity, |_| {});
    let miss = ((s.pos - goal.pos).length(), (s.vel - goal.vel).length());
    assert!(miss.0 < 1e3 && miss.1 < 1.0, "{miss:?} after {after} s");
    assert!(vessel.arrived() && !vessel.needs_replan());
    miss
}

#[test]
fn autopilot_flight_to_mars() {
    let (mut vessel, plan, target) = mission();
    vessel.engage(plan, target);
    let clock = Instant::now();
    let flip = plan.phases()[1].0 - plan.start.t;
    let (mut worst_pos, mut worst_vel) = (0.0_f64, 0.0_f64);
    let track = sim::Track::from_plan(&plan);
    let mut later = (0.0_f64, 0.0_f64);
    let mut t = 0;
    while t < ticks(plan.duration()) {
        t += 64 * 600;
        vessel.advance_to(t.min(ticks(plan.duration())));
        assert!(!vessel.needs_replan());
        let s = vessel.state();
        let r = track.sample(s.t);
        let (p, v) = ((s.pos - r.pos).length(), (s.vel - r.vel).length());
        worst_pos = worst_pos.max(p);
        worst_vel = worst_vel.max(v);
        if t > 64 * 3600 {
            later = (later.0.max(p), later.1.max(v));
        }
    }
    // After the flip the nose points in the braking direction.
    let (mut check, _, _) = mission();
    check.engage(plan, target);
    check.advance_to(ticks(flip) + 64);
    let off = nose_off(&check, plan.brake);
    assert!(off < 0.2, "{off}");

    let at_end = finish(&mut vessel, 0.0);
    let elapsed = clock.elapsed();
    let day = finish(&mut vessel, DAY);
    println!(
        "flight {:.2} days in {elapsed:?}; largest deviation en route {worst_pos:.0} m, \
         {worst_vel:.3} m/s \
         (after the first hour {:.0} m, {:.3} m/s); arrival {:.1} m, {:.4} m/s; after 1 day {:.1} m, {:.4} m/s; \
         propellant {:.1} t",
        plan.duration() / DAY,
        later.0,
        later.1,
        at_end.0,
        at_end.1,
        day.0,
        day.1,
        vessel.ship().propellant / 1e3
    );
}

/// Angle between nose and `dir` in degrees.
fn nose_off(v: &Vessel, dir: Vec3) -> f64 {
    angle_between(v.attitude().rotate(NOSE), dir).to_degrees()
}

/// The flip in flight takes as long as [`turn_time`] says, well within the 120
/// s planned for, and so does the first alignment at the start.
#[test]
fn flip_is_flown_in_turn_time() {
    let (mut v, plan, target) = mission();
    v.engage(plan, target);
    let limits = v.limits();
    let [(boost_end, _), (flip_end, _), _] = plan.phases();
    let epoch = plan.start.t;
    let first = angle_between(v.attitude().rotate(NOSE), plan.boost);
    v.advance_to(ticks(turn_time(first, limits) + 2.0));
    assert!(nose_off(&v, plan.boost) < 0.2, "{}", nose_off(&v, plan.boost));
    v.advance_to(ticks(boost_end - epoch) - 128);
    let turn = turn_time(angle_between(v.attitude().rotate(NOSE), plan.brake), limits);
    let begin = v.ticks();
    // First instant from which braking would be possible.
    let mut reached = None;
    while v.ticks() < ticks(flip_end - epoch) {
        v.advance_to(v.ticks() + 64);
        if reached.is_none() && nose_off(&v, plan.brake) < 5.0 {
            reached =
                Some((v.ticks() - begin) as f64 / 64.0 - (boost_end - epoch - begin as f64 / 64.0));
        }
    }
    let reached = reached.unwrap();
    println!(
        "first alignment {:.0}°, flip {turn:.1} s, in the thrust cone after {reached:.1} s",
        first.to_degrees()
    );
    assert!(reached < turn + 1.0, "{reached} {turn}");
    assert!(nose_off(&v, plan.brake) < 0.2);
}

#[test]
fn activity_tells_what_the_next_step_does() {
    let (mut v, plan, target) = mission();
    assert_eq!(v.activity(), Activity::default());
    v.engage(plan, target);
    // Query and then fly: consumption and rotation rates must match.
    let check = |v: &mut Vessel, step: u64| {
        let before = bits(v);
        let a = v.activity();
        assert_eq!(bits(v), before);
        let (rates, dv) = (v.rates(), v.ship().delta_v());
        v.advance_to(v.ticks() + step);
        let h = step as f64 / 64.0;
        let used = dv - v.ship().delta_v();
        let said = (a.main * v.max_accel() + a.rcs.length()) * h;
        assert!((used - said).abs() < 1e-6, "{used} {said}");
        assert!((v.rates() - rates - a.turn * h).length() < 1e-12);
        a
    };
    let first = check(&mut v, 64);
    assert!(first.turn.length() > 0.0);
    v.advance_to(64 * 1000);
    let cruise = check(&mut v, 64);
    assert!(cruise.main > 0.9 && cruise.rcs.length() <= sim::vessel::RCS_ACCEL);

    v.set_mode(Mode::Manual);
    v.set_input(ManualInput {
        throttle: 0.5,
        translate: Vec3::new(0.0, 0.0, 1.0),
        rotate: Vec3::new(0.0, 0.0, 1.0),
        hold: true,
        full: false,
    });
    let manual = check(&mut v, 8);
    assert!((manual.main - 0.5).abs() < 1e-12);
    assert!((manual.rcs - Vec3::new(0.0, 0.0, sim::vessel::RCS_MANUAL)).length() < 1e-12);
    // Across that, `hold` still brakes the tiny residual rates of the
    // autopilot.
    assert!((manual.turn - Vec3::new(0.0, 0.0, v.limits().accel)).length() < 1e-6);
    v.set_mode(Mode::Coast);
    assert_eq!(v.activity(), Activity::default());

    // Empty tank: no thrust, turning still works. A remainder suffices in
    // proportion.
    let start = v.state();
    for (propellant, full) in [(0.0, false), (1e-3, false), (1e3, true)] {
        let mut v = Vessel::new(start, Ship { propellant, ..Ship::default() }, MAX_ACCEL);
        v.set_mode(Mode::Manual);
        v.set_input(ManualInput {
            throttle: 1.0,
            translate: Vec3::new(0.0, 1.0, 0.0),
            rotate: Vec3::new(1.0, 0.0, 0.0),
            hold: false,
            full: false,
        });
        let a = v.activity();
        assert!(a.turn.x > 0.0);
        if full {
            assert_eq!(a.main, 1.0);
        } else if propellant == 0.0 {
            assert_eq!((a.main, a.rcs), (0.0, Vec3::ZERO));
        } else {
            assert!(a.main > 0.0 && a.main < 1.0);
        }
        check(&mut v, 8);
    }
}

fn bits(v: &Vessel) -> Vec<u64> {
    let (s, q, w) = (v.state(), v.attitude(), v.rates());
    let p = v.ship().propellant;
    [
        s.t, s.pos.x, s.pos.y, s.pos.z, s.vel.x, s.vel.y, s.vel.z, q.w, q.x, q.y, q.z, w.x, w.y,
        w.z, p,
    ]
    .map(f64::to_bits)
    .to_vec()
}

#[test]
fn state_is_independent_of_call_splitting() {
    let manual = ManualInput {
        throttle: 0.4,
        rotate: Vec3::new(0.1, -0.3, 0.2),
        translate: Vec3::new(0.0, 1.0, -0.5),
        hold: false,
        full: false,
    };
    let hold = ManualInput { hold: true, ..ManualInput::default() };
    // (tick, action): changes in the middle of a one-second step.
    let events: [(u64, Option<(Mode, ManualInput)>); 5] = [
        (100_003, Some((Mode::Manual, manual))),
        (140_001, Some((Mode::Manual, hold))),
        (150_077, Some((Mode::Autopilot, hold))),
        (300_005, Some((Mode::Coast, hold))),
        (400_000, None),
    ];
    let run = |chunk: &dyn Fn(u64) -> u64| {
        let (mut v, plan, target) = mission();
        v.engage(plan, target);
        let mut now = 0;
        let mut seen = Vec::new();
        for (at, change) in events {
            let mut n = 0;
            while now < at {
                now = at.min(now + chunk(n));
                n += 1;
                v.advance_to(now);
                // The display must not change anything.
                if n % 97 == 0 {
                    let before = bits(&v);
                    v.render_state(now + 40);
                    assert_eq!(bits(&v), before);
                }
            }
            seen.push(bits(&v));
            if let Some((mode, input)) = change {
                v.set_mode(mode);
                v.set_input(input);
            }
        }
        seen
    };
    let whole = run(&|_| u64::MAX / 2);
    assert_eq!(run(&|_| 1), whole);
    assert_eq!(run(&|_| 63), whole);
    assert_eq!(run(&|n| 1 + (n * 7919) % 500), whole);
}

#[test]
fn render_state_is_continuous() {
    let (mut v, plan, target) = mission();
    v.engage(plan, target);
    v.advance_to(64 * 1000);
    let (a, _) = v.render_state(64 * 1000 + 63);
    let (b, q) = v.render_state(64 * 1001);
    v.advance_to(64 * 1001);
    assert_eq!((b, q), (v.state(), v.attitude()));
    assert!((b.pos - a.pos - b.vel * (1.0 / 64.0)).length() < 1.0);
}

#[test]
fn recovers_from_manual_interference() {
    for (index, fraction) in [0.1, 0.3, 0.5, 0.7, 0.9].into_iter().enumerate() {
        for direction in ["across", "forward", "backward"] {
            let (mut v, plan, target) = mission();
            v.engage(plan, target);
            let flip = plan.phases();
            let at = if index == 2 {
                0.5 * (flip[0].0 + flip[1].0) - plan.start.t
            } else {
                fraction * plan.duration()
            };
            v.advance_to(ticks(at));
            let vel = v.state().vel - Body::Sun.state(v.state().t).vel;
            let aim = match direction {
                "across" => vel.cross(Vec3::Z),
                "forward" => vel,
                _ => -vel,
            };
            v.set_attitude(Quat::look_along(aim, Vec3::Z));
            v.set_mode(Mode::Manual);
            v.set_input(ManualInput { throttle: 0.2 * G0 / MAX_ACCEL, ..Default::default() });
            let from = v.ticks();
            v.advance_to(from + 3600 * 64);
            // Finally set it tumbling as well.
            v.set_input(ManualInput { rotate: Vec3::new(0.5, 1.0, -0.7), ..Default::default() });
            v.advance_to(from + 3610 * 64);
            v.set_input(ManualInput::default());
            assert!(v.needs_replan(), "{fraction} {direction}");

            let new = replan(&v, &target).unwrap();
            v.engage(new, target);
            // The flip fits into the waiting time: at the start of the plan
            // burning is allowed.
            let mut probe = v.clone();
            let epoch = probe.state().t - probe.ticks() as f64 / 64.0;
            // The step after the start of the plan, from then on it burns
            // fully.
            probe.advance_to(ticks(new.start.t - epoch) + 128);
            let off = nose_off(&probe, new.boost);
            assert!(off < 0.2, "{fraction} {direction}: {off}° at the start of the plan");
            assert!(probe.activity().main > 0.9, "{:?}", probe.activity());
            let miss = finish(&mut v, 0.0);
            println!(
                "disturbance at {:.0} % {direction}: new flight {:.2} days, Δv {:.0} km/s, \
                 arrival {:.1} m, {:.4} m/s, left {:.0} t",
                100.0 * fraction,
                new.duration() / DAY,
                new.delta_v() / 1e3,
                miss.0,
                miss.1,
                v.ship().propellant / 1e3
            );
        }
    }
}

/// Linear congruential generator, values in [0, 1).
fn random(seed: &mut u64) -> f64 {
    *seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
    (*seed >> 11) as f64 / (1u64 << 53) as f64
}

fn random_vector(seed: &mut u64, length: f64) -> Vec3 {
    loop {
        let v =
            Vec3::new(random(seed), random(seed), random(seed)) * 2.0 - Vec3::new(1.0, 1.0, 1.0);
        if (0.01..1.0).contains(&v.length()) {
            return v.normalize() * (random(seed) * length);
        }
    }
}

/// First body whose surface the path cuts. Between two points of the path the
/// relative motion is taken as straight.
fn collision(plan: &Plan) -> Option<Body> {
    let track = sim::Track::from_plan(plan);
    Body::ALL.into_iter().find(|&body| {
        track.states().windows(2).any(|w| {
            let a = w[0].pos - body.position(w[0].t);
            let d = w[1].pos - body.position(w[1].t) - a;
            let k = (-a.dot(d) / d.dot(d).max(f64::MIN_POSITIVE)).clamp(0.0, 1.0);
            (a + d * k).length() < body.radius()
        })
    })
}

#[test]
fn replan_from_random_perturbations() {
    let (_, plan, target) = mission();
    let track = sim::Track::from_plan(&plan);
    let mut seed = 1;
    let (cases, mut found, mut flown) = (400, 0, 0);
    let (mut gentle, mut collisions) = (0, 0);
    let (mut max_dv, mut slowest) = (0.0_f64, std::time::Duration::ZERO);
    for case in 0..cases {
        let mut s: State = track.sample(plan.start.t + random(&mut seed) * track.duration());
        s.pos += random_vector(&mut seed, 1e9);
        s.vel += random_vector(&mut seed, 200e3);
        let mut v = Vessel::new(s, Ship::default(), MAX_ACCEL);
        v.set_attitude(Quat::look_along(random_vector(&mut seed, 1.0), Vec3::Z));
        let clock = Instant::now();
        let result = replan(&v, &target);
        slowest = slowest.max(clock.elapsed());
        let Ok(new) = result else {
            println!("case {case}: no trajectory");
            continue;
        };
        found += 1;
        max_dv = max_dv.max(new.delta_v());
        gentle += usize::from(new.accel < v.plan_accel());
        if let Some(body) = collision(&new) {
            println!("case {case}: path leads through {body:?}");
            collisions += 1;
        }
        // Sample: actually fly it as well.
        if case % 20 == 0 {
            v.engage(new, target);
            finish(&mut v, 0.0);
            flown += 1;
        }
    }
    println!(
        "{found}/{cases} trajectories, {flown} of them flown, {gentle} with reduced thrust, \
         {collisions} through a body, largest Δv {:.0} km/s, slowest planning {slowest:?}",
        max_dv / 1e3
    );
    assert_eq!(found, cases);
}

#[test]
fn propellant_follows_rocket_equation_and_runs_out() {
    let start = Body::Mars.state(from_date(2035, 1, 1));
    let start = State { pos: start.pos * 3.0, ..start };
    let full = Ship::default();
    let burn = ManualInput { throttle: 1.0, ..Default::default() };
    let mut v = Vessel::new(start, full, MAX_ACCEL);
    v.set_mode(Mode::Manual);
    v.set_input(burn);
    v.advance_to(3600 * 64);
    let expected =
        full.mass() * (-MAX_ACCEL * 3600.0 / full.exhaust_velocity).exp() - full.dry_mass;
    assert!((v.ship().propellant - expected).abs() < 1e-3, "{}", v.ship().propellant - expected);

    // Thrusters: the same equation.
    let before = *v.ship();
    v.set_input(ManualInput { translate: Vec3::new(0.0, 3.0, 4.0), ..Default::default() });
    v.advance_to(7200 * 64);
    let used = before.delta_v() - v.ship().delta_v();
    // 28,800 steps, each with a rounding error of 1e-10 kg: up to 2e-5 m/s.
    assert!((used - sim::vessel::RCS_MANUAL * 3600.0).abs() < 2e-5, "{used}");

    // Empty tank: exactly the Δv available, then nothing more.
    let small = Ship { propellant: 1e3, ..full };
    let mut v = Vessel::new(start, small, MAX_ACCEL);
    let mut free = Vessel::new(start, small, MAX_ACCEL);
    v.set_mode(Mode::Manual);
    free.set_mode(Mode::Manual);
    v.set_input(burn);
    let end = 7200 * 64;
    v.advance_to(end);
    free.advance_to(end);
    assert_eq!(v.ship().propellant, 0.0);
    let gained = (v.state().vel - free.state().vel).length();
    assert!((gained / small.delta_v() - 1.0).abs() < 1e-3, "{gained} {}", small.delta_v());
    let speed = v.state().vel - free.state().vel;
    v.advance_to(2 * end);
    free.advance_to(2 * end);
    assert!((v.state().vel - free.state().vel - speed).length() < 0.1);
}

/// Unpowered for 60 revolutions around Mars: the energy varies with the Sun and
/// the step size but does not run away.
#[test]
fn coasting_energy_does_not_drift() {
    let target = Target::circular_orbit(Body::Mars, 10_000e3, Vec3::new(1.0, 0.0, 0.0), Vec3::Z);
    let mut v = Vessel::new(target.state(from_date(2035, 1, 1)), Ship::default(), MAX_ACCEL);
    let energy = |s: State| {
        let m = Body::Mars.state(s.t);
        let w = s.vel - m.vel;
        0.5 * w.dot(w) - Body::Mars.mu() / (s.pos - m.pos).length()
    };
    let e0 = energy(v.state());
    let period = std::f64::consts::TAU * (10_000e3_f64.powi(3) / Body::Mars.mu()).sqrt();
    let samples = 60 * 100;
    let mut worst = [0.0_f64; 2];
    for i in 1..=samples {
        v.advance_to(ticks(period * f64::from(i) / 100.0));
        let slot = usize::from(i > samples / 2);
        worst[slot] = worst[slot].max((energy(v.state()) / e0 - 1.0).abs());
    }
    println!("relative energy error: first half {:.2e}, second {:.2e}", worst[0], worst[1]);
    assert!(worst[0] < 1e-4 && worst[1] < 1.5 * worst[0], "{worst:?}");
}

#[test]
fn predict_coast_matches_flight() {
    let (mut v, _, _) = mission();
    let path = v.predict_coast(3600.0);
    v.advance_to(3600 * 64);
    let end = path.last().unwrap();
    assert_eq!(end.t, v.state().t);
    assert!((end.pos - v.state().pos).length() < 10.0);
}
