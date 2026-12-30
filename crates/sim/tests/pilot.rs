//! Failed attitude control: a [`Pilot`] points the ship by hand.

use sim::{
    Aim, Assist, Body, G0, ManualInput, Mode, Pilot, Quat, State, Vec3, Vessel,
    attitude::{Limits, NOSE, angle_between},
    autopilot::Target,
    ship::Ship,
    time::from_date,
    vessel::STEP_MANUAL,
};
use std::sync::Arc;

const DEG: f64 = std::f64::consts::PI / 180.0;

#[derive(Debug)]
struct Law(fn(f64, f64) -> Option<f64>);

impl Pilot for Law {
    fn steer(&self, angle: f64, rate: f64) -> Option<f64> {
        (self.0)(angle, rate)
    }
}

const PD: Law = Law(|angle, rate| Some(angle * 0.2 - rate * 0.7));

/// Ship at 400 km height under manual control, the nose `yaw` degrees off the
/// direction of flight.
fn vessel(law: Option<Law>, yaw: f64) -> Vessel {
    let date = from_date(2035, 9, 10);
    let start = Target::circular_orbit(Body::Earth, 6_778e3, NOSE, Vec3::Z).state(date);
    let mut v = Vessel::new(start, Ship::default(), 0.3 * G0);
    let earth = Body::Earth.state(date);
    let (up, ahead) = (start.pos - earth.pos, start.vel - earth.vel);
    let normal = up.cross(ahead);
    let turn = Quat::from_axis_angle(normal, yaw * DEG);
    v.set_attitude(turn * Quat::look_along(ahead, normal));
    v.set_attitude_failure(true);
    v.set_pilot(law.map(|l| Arc::new(l) as Arc<dyn Pilot>));
    v.set_mode(Mode::Manual);
    v
}

fn aim(v: &mut Vessel, aim: Aim) {
    v.set_assist(Some(Assist { aim, body: Body::Earth, station: None }));
}

fn off_target(v: &Vessel) -> f64 {
    let a = v.assist().unwrap();
    let dir = a.aim.direction(v.state(), a.body).unwrap();
    angle_between(v.attitude().rotate(NOSE), dir) / DEG
}

/// Flies `steps` control steps and checks the limits in each.
fn fly(v: &mut Vessel, steps: u64, mut each: impl FnMut(&Vessel)) {
    let limits = Limits::default();
    for _ in 0..steps {
        let before = v.rates();
        v.advance_to(v.ticks() + STEP_MANUAL);
        assert!((v.rates() - before).length() <= limits.accel / 8.0 * (1.0 + 1e-9));
        assert!(v.rates().length() <= limits.rate * (1.0 + 1e-9));
        each(v);
    }
}

fn bits(v: &Vessel, ticks: u64) -> Vec<u64> {
    let (s, q) = v.render_state(ticks);
    let w = v.rates();
    let (angle, rate) = v.steering().unwrap_or_default();
    [s.pos.x, s.pos.y, s.pos.z, s.vel.x, q.w, q.x, q.y, q.z, w.x, w.y, w.z, angle, rate]
        .map(f64::to_bits)
        .to_vec()
}

#[test]
fn result_does_not_depend_on_frames() {
    let end = 64 * 200 + 3;
    let run = |frame: u64| {
        let mut v = vessel(Some(PD), 130.0);
        aim(&mut v, Aim::Prograde);
        let mut t = 0;
        let mut seed = 7_u64;
        while t < end {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            t = (t + 1 + (seed >> 40) % frame).min(end);
            v.advance_to(t);
            v.render_state(t);
            v.activity();
        }
        bits(&v, end)
    };
    let fine = run(3);
    for frame in [17, 500, 100_000] {
        assert_eq!(run(frame), fine, "frames of up to {frame} ticks");
    }
}

#[test]
fn normal_case_ignores_the_pilot() {
    let run = |pilot: bool| {
        let mut v = vessel(pilot.then_some(Law(|_, _| Some(1.0))), 90.0);
        v.set_attitude_failure(false);
        aim(&mut v, Aim::Prograde);
        v.advance_to(64 * 60);
        assert_eq!(v.steering(), None);
        assert!(off_target(&v) < 0.1);
        bits(&v, v.ticks())
    };
    assert_eq!(run(true), run(false));
}

#[test]
fn without_answer_the_ship_keeps_turning() {
    let silent: [Option<Law>; 3] = [None, Some(Law(|_, _| None)), Some(Law(|_, _| Some(f64::NAN)))];
    for law in silent {
        let mut v = vessel(law, 90.0);
        let spin = ManualInput { rotate: Vec3::new(1.0, 1.0, 1.0), ..ManualInput::default() };
        v.set_input(spin);
        v.advance_to(64);
        v.set_input(ManualInput::default());
        aim(&mut v, Aim::Prograde);
        let rates = v.rates();
        assert!(rates.length() > 0.01);
        fly(&mut v, 80, |v| assert_eq!(v.rates(), rates));
    }
}

#[test]
fn passing_the_target_turns_the_angle_negative() {
    for yaw in [60.0, -60.0] {
        let mut v =
            vessel(Some(Law(|a, r| Some(if r.abs() < 5.0 { a.signum() } else { 0.0 }))), yaw);
        aim(&mut v, Aim::Prograde);
        let (start, _) = v.steering().unwrap();
        assert!((start.abs() - 60.0).abs() < 0.1, "{start}");
        // The sign follows the side on which the target lies.
        assert_eq!(start > 0.0, yaw < 0.0);
        let mut v = vessel(Some(Law(|_, _| Some(0.0))), yaw);
        aim(&mut v, Aim::Prograde);
        let push = start.signum();
        v.set_pilot(Some(Arc::new(Law(if push > 0.0 {
            |_, r| Some(if r < 5.0 { 1.0 } else { 0.0 })
        } else {
            |_, r| Some(if r > -5.0 { -1.0 } else { 0.0 })
        }))));
        fly(&mut v, 8 * 20, |_| {});
        let (angle, rate) = v.steering().unwrap();
        assert!(angle * push < -10.0 && rate * push > 4.9, "{angle} {rate}");
    }
}

#[test]
fn opposite_directions_lie_on_opposite_sides() {
    let angle = |a: Aim| {
        let mut v = vessel(None, 0.0);
        aim(&mut v, a);
        v.steering().unwrap().0
    };
    assert!((angle(Aim::RadialOut) + angle(Aim::RadialIn)).abs() < 0.1);
    assert!((angle(Aim::RadialOut).abs() - 90.0).abs() < 0.1);
    assert!((angle(Aim::Retrograde).abs() - 180.0).abs() < 0.1);
}

/// Over two revolutions the direction of flight turns by 720°: the nose stays
/// with it, also across the plane in which the axis was chosen.
#[test]
fn follows_a_wandering_target() {
    for (which, yaw) in [(Aim::Prograde, 40.0), (Aim::Normal, 0.0), (Aim::RadialIn, 120.0)] {
        let mut v = vessel(Some(PD), yaw);
        // Tilted, so that the plane of the axis is not the orbital plane.
        v.set_attitude(Quat::from_axis_angle(Vec3::new(1.0, 1.0, 0.0), 0.7) * v.attitude());
        aim(&mut v, which);
        fly(&mut v, 8 * 100, |_| {});
        let mut worst = 0.0_f64;
        fly(&mut v, 8 * 11_000, |v| worst = worst.max(off_target(v)));
        println!("{which:?}: at most {worst:.3}° off");
        assert!(worst < 1.0, "{which:?}: {worst}");
    }
}

/// Switched on while tumbling: across the axis the ship calms down, and the
/// pilot brings the nose onto the target.
#[test]
fn settles_from_a_tumble() {
    let limits = Limits::default();
    let mut seed = 3_u64;
    let mut random = || {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        (seed >> 11) as f64 / (1u64 << 53) as f64 * 2.0 - 1.0
    };
    for _ in 0..100 {
        let mut v = vessel(Some(PD), 0.0);
        let rotate = Vec3::new(random(), random(), random());
        v.set_input(ManualInput { rotate, ..ManualInput::default() });
        v.advance_to(64 * (1 + (random().abs() * 6.0) as u64));
        v.set_input(ManualInput::default());
        assert!(v.rates().length() <= limits.rate * (1.0 + 1e-9));
        aim(&mut v, Aim::Retrograde);
        // Silent at first: meanwhile the target wanders far out of the chosen
        // plane.
        v.set_pilot(None);
        fly(&mut v, 1 + (random().abs() * 400.0) as u64, |_| {});
        v.set_pilot(Some(Arc::new(PD)));
        fly(&mut v, 8 * 120, |_| {});
        assert!(off_target(&v) < 1.0, "{}", off_target(&v));
    }
}

#[test]
fn steering_is_only_reported_while_the_pilot_is_asked() {
    let mut v = vessel(None, 30.0);
    assert_eq!(v.steering(), None);
    aim(&mut v, Aim::Prograde);
    assert!(v.steering().is_some());
    v.set_mode(Mode::Coast);
    assert_eq!(v.steering(), None);
    let rest = State { vel: Vec3::ZERO, ..v.state() };
    assert!(Vessel::new(rest, Ship::default(), G0).steering().is_none());
}
