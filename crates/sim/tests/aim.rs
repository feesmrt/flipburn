//! Ausrichthilfe: Die Nase findet die Richtung, bleibt darauf, und das
//! Ergebnis hängt nicht von der Aufteilung der Zeit ab.

use sim::{
    Aim, Assist, Body, G0, ManualInput, Mode, State, Vec3, Vessel,
    attitude::{NOSE, angle_between},
    ship::Ship,
    time::from_date,
    vessel::STEP_MANUAL,
};

const DEG: f64 = std::f64::consts::PI / 180.0;
const MAX_ACCEL: f64 = 0.3 * G0;

/// Schiff über `body`: Abstand in m, Tempo quer und radial in m/s.
fn above(body: Body, r: f64, across: f64, radial: f64) -> State {
    let t = from_date(2035, 9, 10);
    let center = body.state(t);
    State {
        t,
        pos: center.pos + Vec3::new(r, 0.0, 0.0),
        vel: center.vel + Vec3::new(radial, across * 0.8, across * 0.6),
    }
}

fn orbit(body: Body, height: f64) -> State {
    let r = body.radius() + height;
    above(body, r, (body.mu() / r).sqrt(), 0.0)
}

fn assisted(state: State, aim: Aim, body: Body, input: ManualInput) -> Vessel {
    let mut v = Vessel::new(state, Ship::default(), MAX_ACCEL);
    v.set_mode(Mode::Manual);
    v.set_input(input);
    v.set_assist(Some(Assist { aim, body }));
    v
}

fn off(v: &Vessel) -> f64 {
    let a = v.assist().unwrap();
    let dir = a.aim.direction(v.state(), a.body).unwrap();
    angle_between(v.attitude().rotate(NOSE), dir) / DEG
}

/// Misst in jedem Regelschritt: ab wann die Nase näher als 0,1° bleibt (s),
/// den größten Fehler ab 5 s später, also ohne den Rest des Anflugs (°), und
/// die größte Drehung der Richtung (°/s).
fn run(mut v: Vessel, seconds: u64) -> (f64, f64, f64) {
    let a = v.assist().unwrap();
    let (mut settled, mut worst, mut fastest) = (0.0, 0.0_f64, 0.0_f64);
    let mut last = a.aim.direction(v.state(), a.body).unwrap();
    for i in 1..=seconds * 8 {
        v.advance_to(i * STEP_MANUAL);
        assert_eq!(v.impact(), None);
        let dir = a.aim.direction(v.state(), a.body).unwrap();
        fastest = fastest.max(angle_between(last, dir) / DEG * 8.0);
        last = dir;
        let error = off(&v);
        if error > 0.1 {
            (settled, worst) = (i as f64 / 8.0, 0.0);
        } else if i as f64 / 8.0 > settled + 5.0 {
            worst = worst.max(error);
        }
    }
    assert!(settled < seconds as f64 - 30.0, "nicht eingeschwungen: {settled}");
    (settled, worst, fastest)
}

#[test]
fn follows_every_direction_in_low_orbit() {
    for aim in Aim::ALL {
        let body = if aim.is_target() { Body::Mars } else { Body::Earth };
        let v = assisted(orbit(Body::Earth, 400e3), aim, body, ManualInput::default());
        let start = off(&v);
        let (settled, worst, fastest) = run(v, 600);
        println!(
            "{aim:?}: {start:.0}° -> unter 0,1° nach {settled:.1} s, danach höchstens \
             {worst:.6}°, Richtung wandert bis {fastest:.3} °/s"
        );
        assert!(settled < 30.0 && worst < 0.01, "{aim:?}");
    }
}

/// Dicht an einem Körper vorbei und mit vollem Schub quer: Die Richtung
/// wandert schnell, ein Schleppfehler bleibt trotzdem aus.
#[test]
fn no_lag_when_the_direction_moves_fast() {
    let full = ManualInput { throttle: 1.0, ..Default::default() };
    let side = ManualInput { translate: Vec3::new(0.0, 1.0, 1.0), ..full };
    let none = ManualInput::default();
    // Nach 45 s am nächsten Punkt, 100 km über der Erde.
    let flyby = |speed: f64| {
        let r = Body::Earth.radius() + 100e3;
        let mut state = above(Body::Earth, r, 0.0, 0.0);
        state.pos += Vec3::new(0.0, -45.0 * speed, 0.0);
        state.vel += Vec3::new(0.0, speed, 0.0);
        state
    };
    for (name, state, aim, input) in [
        ("Vorbeiflug 20 km/s", flyby(20e3), Aim::Target, none),
        ("Vorbeiflug 100 km/s", flyby(100e3), Aim::Target, none),
        ("Schub radial", orbit(Body::Earth, 400e3), Aim::RadialOut, full),
        ("Schub normal mit Düsen", orbit(Body::Earth, 400e3), Aim::Normal, side),
    ] {
        let (settled, worst, fastest) = run(assisted(state, aim, Body::Earth, input), 90);
        println!(
            "{name} {aim:?}: unter 0,1° nach {settled:.1} s, danach höchstens {worst:.6}°, \
             Richtung wandert bis {fastest:.3} °/s"
        );
        assert!(worst < 0.1, "{name}");
    }
}

#[test]
fn undefined_directions_hold_still() {
    let r = Body::Earth.radius() + 500e3;
    for (state, aim) in [
        (above(Body::Earth, r, 0.0, 0.0), Aim::Prograde),
        (above(Body::Earth, r, 0.0, -100.0), Aim::Normal),
    ] {
        let mut v = assisted(state, aim, Body::Earth, ManualInput::default());
        let attitude = v.attitude();
        v.advance_to(8);
        assert_eq!((v.rates(), v.attitude()), (Vec3::ZERO, attitude), "{aim:?}");
    }
    // Radial gibt es auch im senkrechten Fall: Die Nase zeigt nach oben.
    let fall = above(Body::Earth, r, 0.0, -100.0);
    let (settled, worst, _) =
        run(assisted(fall, Aim::RadialOut, Body::Earth, ManualInput::default()), 60);
    assert!(settled < 25.0 && worst < 0.1, "{settled} s, {worst}°");
    // Retrograd bis durch den Stillstand: kein NaN, keine Überschläge darüber hinaus.
    let burn = ManualInput { throttle: 1.0, ..Default::default() };
    let slow = above(Body::Earth, 1e9, 30.0, 0.0);
    let mut v = assisted(slow, Aim::Retrograde, Body::Earth, burn);
    for i in 1..=1000 {
        v.advance_to(i * STEP_MANUAL);
        let w = v.rates();
        assert!(w.length() <= v.limits().rate * (1.0 + 1e-9) && v.state().pos.x.is_finite());
    }
}

#[test]
fn turning_by_hand_and_other_modes_end_the_assist() {
    let state = orbit(Body::Earth, 400e3);
    let input = ManualInput::default();
    let turn = ManualInput { rotate: Vec3::Z, ..input };
    let fresh = || assisted(state, Aim::Prograde, Body::Earth, input);
    let mut v = fresh();
    v.set_input(ManualInput { throttle: 1.0, translate: Vec3::Z, ..input });
    assert!(v.assist().is_some());
    v.set_input(turn);
    assert_eq!(v.assist(), None);
    for mode in [Mode::Coast, Mode::Autopilot, Mode::Orbit] {
        let mut v = fresh();
        v.set_mode(mode);
        assert_eq!(v.assist(), None);
    }
    let mut v = fresh();
    assert!(v.enter_orbit(Body::Earth));
    assert_eq!(v.assist(), None);
}

#[test]
fn result_is_independent_of_call_splitting() {
    let input = ManualInput { throttle: 0.7, ..Default::default() };
    let play = |steps: &[u64]| {
        let mut v = assisted(orbit(Body::Earth, 400e3), Aim::Normal, Body::Earth, input);
        let mut t = 0;
        for step in steps.iter().cycle() {
            t = (t + step).min(64 * 120);
            v.render_state(t + 3);
            v.advance_to(t);
            if t == 64 * 120 {
                break;
            }
        }
        let (s, q) = (v.state(), v.attitude());
        [s.pos.x, s.pos.y, s.pos.z, s.vel.x, q.w, q.x, q.y, q.z].map(f64::to_bits)
    };
    let reference = play(&[64 * 120]);
    for steps in [&[1][..], &[7, 1, 13], &[640], &[6400, 3]] {
        assert_eq!(play(steps), reference, "{steps:?}");
    }
}
