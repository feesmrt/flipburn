//! Fine control: flying with the thrusters alone, holding to the free point, a station or a place
//! of a field.

use sim::{
    Aim, Anchor, Assist, Body, Choice, Local, ManualInput, Mode, Path, ShipId, Spot, State,
    Station, Vec3, Vessel,
    ship::Ship,
    time::from_date,
    vessel::{FINE_CATCH, STEP_MANUAL},
};

const MINUTE: u64 = 60 * 64;

/// A 400 km orbit around the Earth, inclined.
fn orbit() -> State {
    let t = from_date(2035, 9, 10);
    let center = Body::Earth.state(t);
    let r = Body::Earth.radius() + 400e3;
    let v = (Body::Earth.mu() / r).sqrt();
    State {
        t,
        pos: center.pos + Vec3::new(r, 0.0, 0.0),
        vel: center.vel + Vec3::new(0.0, 0.8, 0.6) * v,
    }
}

fn ships() -> impl Iterator<Item = ShipId> {
    ShipId::ALL.iter().copied().filter(|s| s.code() != "probe")
}

fn held() -> ManualInput {
    ManualInput { hold: true, ..ManualInput::default() }
}

fn vessel(ship: ShipId) -> Vessel {
    let mut v = Vessel::new(orbit(), Ship::new(ship), 3.0);
    v.set_mode(Mode::Manual);
    v.set_input(held());
    v
}

fn fine(ship: ShipId) -> Vessel {
    let mut v = vessel(ship);
    v.set_fine(true);
    assert!(v.fine());
    v
}

fn run(v: &mut Vessel, ticks: u64) {
    let end = v.ticks() + ticks;
    v.advance_to(end);
}

fn point(v: &Vessel) -> State {
    v.snapshot().fine.unwrap()
}

/// Speed (m/s) and distance (m) from the free point.
fn off(v: &Vessel) -> (f64, f64) {
    let (s, p) = (v.state(), point(v));
    ((s.vel - p.vel).length(), (s.pos - p.pos).length())
}

fn bits(s: State) -> [u64; 7] {
    [s.t, s.pos.x, s.pos.y, s.pos.z, s.vel.x, s.vel.y, s.vel.z].map(f64::to_bits)
}

fn push(v: &mut Vessel, translate: Vec3, ticks: u64) {
    v.set_input(ManualInput { translate, ..held() });
    run(v, ticks);
    v.set_input(held());
}

#[test]
fn an_hour_without_keys_stays_on_the_point_which_falls_like_a_coasting_ship() {
    for ship in ships() {
        let mut v = fine(ship);
        // The same ship without fine control, whose thrusters do nothing.
        let mut coasting = vessel(ship);
        for _ in 0..60 {
            run(&mut v, MINUTE);
            let (speed, away) = off(&v);
            assert!(speed < 0.01 && away < 1.0, "{ship:?} {speed} {away}");
        }
        run(&mut coasting, 60 * MINUTE);
        assert_eq!(bits(v.state()), bits(coasting.state()), "{ship:?}");
        assert_eq!(bits(point(&v)), bits(coasting.state()), "{ship:?}");
        assert_eq!(v.ship().propellant, coasting.ship().propellant);
    }
}

/// How the time is divided does not matter, not even while braking.
#[test]
fn the_division_of_the_time_does_not_matter() {
    let mut a = fine(ShipId::Kestrel);
    push(&mut a, Vec3::new(0.0, 1.0, 0.0), 64 * 10);
    let mut b = a.clone();
    let end = a.ticks() + 10 * MINUTE;
    a.advance_to(end);
    let (mut step, mut at) = (1, b.ticks());
    while at < end {
        at = (at + step).min(end);
        step = step % 97 + 13;
        b.render_state(at + 5);
        b.advance_to(at);
    }
    assert_eq!(bits(a.state()), bits(b.state()));
    assert_eq!(bits(point(&a)), bits(point(&b)));
}

/// A pulse of the thruster keys: 10 s of acceleration `a`, then braking over `v²/2a`, so the ship
/// comes to rest `a·T²` from the point.
#[test]
fn a_pulse_comes_to_rest_beside_the_point_after_the_braking_distance() {
    for ship in ships() {
        let mut v = fine(ship);
        let coast = {
            let mut c = vessel(ship);
            run(&mut c, 20 * MINUTE);
            c.state()
        };
        let a = ship.spec().dock_accel;
        let seconds = 10.0;
        push(&mut v, Vec3::new(0.0, 0.0, 1.0), 64 * 10);
        let (speed, away) = off(&v);
        assert!((speed - a * seconds).abs() < 1e-3, "{ship:?} {speed}");
        let braking = speed * speed / (2.0 * a);
        let mut ticks = 0;
        while off(&v).0 > 1e-3 {
            run(&mut v, STEP_MANUAL);
            ticks += STEP_MANUAL;
            assert!(ticks < 5 * MINUTE);
        }
        let (_, rest) = off(&v);
        println!(
            "{ship:?}: {speed:.3} m/s, braked over {:.2} m (v²/2a {braking:.2} m) in {:.1} s",
            rest - away,
            ticks as f64 / 64.0
        );
        assert!((rest - away - braking).abs() < 0.05, "{ship:?} {rest} {away} {braking}");
        assert!((rest - a * seconds * seconds).abs() < 0.1, "{ship:?} {rest}");
        let left = 20 * MINUTE - v.ticks();
        run(&mut v, left);
        let (speed, later) = off(&v);
        assert!(speed < 0.01 && (later - rest).abs() < 1.0, "{ship:?} {speed} {later} {rest}");
        // The point took no notice of the keys.
        assert_eq!(bits(point(&v)), bits(coast), "{ship:?}");
    }
}

#[test]
fn shift_brakes_with_full_force_and_without_hold_the_ship_drifts() {
    let mut v = fine(ShipId::Kestrel);
    v.set_input(ManualInput { translate: Vec3::Z, full: true, ..held() });
    run(&mut v, 64 * 4);
    assert!((off(&v).0 - 4.0 * ShipId::Kestrel.spec().rcs_manual).abs() < 1e-3);
    v.set_input(ManualInput::default());
    let speed = off(&v).0;
    run(&mut v, MINUTE);
    assert!((off(&v).0 - speed).abs() < 0.01, "{}", off(&v).0);
    v.set_input(held());
    run(&mut v, MINUTE);
    assert!(off(&v).0 < 0.01);
}

#[test]
fn the_main_engine_stays_off_whatever_the_lever_says() {
    let mut v = fine(ShipId::Kestrel);
    v.set_input(ManualInput { throttle: 1.0, ..held() });
    v.set_assist(Some(Assist { aim: Aim::Retrograde, body: Body::Earth, station: None }));
    let tank = v.ship().propellant;
    for _ in 0..600 {
        run(&mut v, 64);
        assert_eq!((v.main_engine(), v.activity().main), (0.0, 0.0));
    }
    assert_eq!(v.ship().propellant, tank);
    // The aid only turns the nose.
    let dir = Aim::Retrograde.direction(v.state(), Body::Earth).unwrap();
    assert!(v.attitude().rotate(sim::attitude::NOSE).dot(dir) > 0.999);
}

/// A rock that moves at `vel` relative to its field from `pos` near the ship.
fn rock(v: &Vessel, vel: Vec3, ahead: f64) -> Spot {
    let now = v.state();
    let station = Station::new(now, Vec3::ZERO);
    let centre = station.alongside(now.t, ahead).state(now.t);
    let pos = now.pos + Vec3::new(200.0, 0.0, 0.0) - centre.pos;
    Spot { station, ahead, path: Path::Line { t: now.t, pos, vel: now.vel - centre.vel + vel } }
}

fn reference(v: &mut Vessel, spot: Spot) {
    v.set_local(Some(Local { speed: spot, target: spot }));
}

fn apart(v: &Vessel, spot: Spot) -> f64 {
    (v.state().vel - spot.state(v.state().t).vel).length()
}

#[test]
fn in_a_field_it_brakes_gently_to_the_rock_and_to_the_next() {
    for ship in ships() {
        let mut v = fine(ship);
        let first = rock(&v, Vec3::new(1.5, -0.5, 0.2), 0.0);
        let second = rock(&v, Vec3::new(-2.0, 0.0, 1.0), 0.0);
        for spot in [first, second] {
            reference(&mut v, spot);
            assert!(matches!(v.fine_reference(), Some(Some(_))));
            let before = apart(&v, spot);
            assert!(before > 1.0);
            run(&mut v, STEP_MANUAL);
            // Gently: no jump, at most the fine thrusters.
            assert!(before - apart(&v, spot) <= ship.spec().dock_accel * 0.125 + 1e-6);
            run(&mut v, 3 * MINUTE);
            assert!(apart(&v, spot) < 0.01, "{ship:?} {}", apart(&v, spot));
            assert_eq!(v.main_engine(), 0.0);
        }
        // Without the field the ship goes on as it moves: no way back.
        let moving = v.state();
        v.set_local(None);
        run(&mut v, STEP_MANUAL);
        assert!((v.state().vel - moving.vel).length() < 2.0);
        assert!(off(&v).0 < 0.01 && off(&v).1 < 1.0, "{:?}", off(&v));
    }
}

#[test]
fn a_reference_more_than_50_m_per_s_away_is_left_alone() {
    let mut v = fine(ShipId::Kestrel);
    let fast = rock(&v, Vec3::new(0.0, FINE_CATCH + 0.5, 0.0), 0.0);
    reference(&mut v, fast);
    assert_eq!(v.fine_reference(), Some(None));
    assert!(v.fine_too_fast());
    let tank = v.ship().propellant;
    run(&mut v, 10 * MINUTE);
    assert_eq!(v.ship().propellant, tank);
    assert!(off(&v).0 < 0.01);
    // Just within it, the ship follows.
    let mut v = fine(ShipId::Kestrel);
    let near = rock(&v, Vec3::new(0.0, FINE_CATCH - 0.5, 0.0), 0.0);
    reference(&mut v, near);
    assert!(matches!(v.fine_reference(), Some(Some(_))) && !v.fine_too_fast());
    let before = apart(&v, near);
    run(&mut v, MINUTE);
    let braked = before - apart(&v, near);
    let most = 60.0 * ShipId::Kestrel.spec().dock_accel;
    assert!(braked > 0.9 * most && braked <= most + 1e-3, "{braked} {most}");
    // The orbit chosen instead: the free point, which starts with the ship's motion.
    let anchor = Anchor { choice: Choice::Orbit, ..v.anchor() };
    v.set_anchor(anchor);
    assert_eq!(v.fine_reference(), Some(None));
    let now = v.state();
    run(&mut v, STEP_MANUAL);
    assert!((v.state().vel - now.vel).length() < 2.0 && off(&v).0 < 0.01);
}

/// A way to end fine control: its name and what does it.
type Way = (&'static str, fn(&mut Vessel));

#[test]
fn every_change_of_mode_ends_it() {
    let end: [Way; 6] = [
        ("off", |v| v.set_fine(false)),
        ("coast", |v| v.set_mode(Mode::Coast)),
        ("autopilot", |v| v.set_mode(Mode::Autopilot)),
        ("orbit", |v| assert!(v.enter_orbit(Body::Earth))),
        ("program", |v| v.burn_along(Vec3::Z, 1.0)),
        ("jump", |v| {
            let s = v.state();
            assert!(v.jump(v.ticks(), s.pos, s.vel, v.attitude()));
        }),
    ];
    for (name, end) in end {
        let mut v = fine(ShipId::Kestrel);
        end(&mut v);
        assert!(!v.fine(), "{name}");
        assert_eq!(v.snapshot().fine, None, "{name}");
    }
}

#[test]
fn a_saved_ship_goes_on_bit_for_bit_in_the_middle_of_braking() {
    let mut v = fine(ShipId::Kestrel);
    push(&mut v, Vec3::new(0.0, 1.0, 1.0), 64 * 20);
    run(&mut v, 64 * 5);
    assert!(off(&v).0 > 0.1, "still braking");
    let mut restored = Vessel::restore(v.snapshot(), 1).unwrap();
    assert!(restored.fine());
    run(&mut v, 5 * MINUTE);
    run(&mut restored, 5 * MINUTE);
    assert_eq!(bits(v.state()), bits(restored.state()));
    assert_eq!(bits(point(&v)), bits(point(&restored)));
}
