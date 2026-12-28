//! Aufschlag: erste Berührung, Vorschau und Unabhängigkeit von der Aufteilung.

use sim::{
    Body, G0, ManualInput, Mode, State, Vec3, Vessel,
    ephemeris::gravity,
    impact::find_impact,
    integrator::{Tolerance, dopri5, leapfrog},
    ship::Ship,
    time::from_date,
    vessel::Activity,
};

fn vessel(state: State) -> Vessel {
    Vessel::new(state, Ship::default(), 0.3 * G0)
}

/// Zustand relativ zu `body`.
fn around(body: Body, pos: Vec3, vel: Vec3) -> State {
    let b = body.state(from_date(2035, 3, 1));
    State { t: b.t, pos: b.pos + pos, vel: b.vel + vel }
}

fn altitude(body: Body, s: State) -> f64 {
    (s.pos - body.position(s.t)).length() - body.radius()
}

fn bits(v: &Vessel, state: State) -> Vec<u64> {
    let i = v.impact();
    let (t, n, w) = i.map(|i| (i.t, i.normal, i.velocity)).unwrap_or_default();
    [t, n.x, n.y, n.z, w.x, w.y, w.z, state.t, state.pos.x, state.pos.y, state.pos.z, state.vel.x]
        .map(f64::to_bits)
        .to_vec()
}

/// Sehr genau nachgerechneter Zeitpunkt der ersten Berührung.
fn exact_contact(body: Body, mut s: State) -> f64 {
    let tol = Tolerance { pos: 1e-5, vel: 1e-8 };
    for step in [1.0, 0.01, 1e-4] {
        loop {
            let next = dopri5(s, s.t + step, tol, gravity, |_| {});
            if altitude(body, next) <= 0.0 {
                break;
            }
            s = next;
        }
    }
    s.t
}

/// Senkrechter Fall, schneller Anflug und Wurf: Körper, Zeit und Ort stimmen.
#[test]
fn contact_time_matches_a_fine_integration() {
    for (body, height, radial, across) in [
        (Body::Earth, 500e3, 0.0, 0.0),
        (Body::Moon, 3_000e3, -500e3, 0.0),
        (Body::Mars, 100e3, 200.0, 2_000.0),
        (Body::Sun, 5e9, -300e3, 50e3),
        (Body::Jupiter, 2e7, -40e3, 10e3),
    ] {
        let r = body.radius() + height;
        let start = around(body, Vec3::new(r, 0.0, 0.0), Vec3::new(radial, across, 0.0));
        let mut v = vessel(start);
        v.advance_to(64 * 100_000);
        let hit = v.impact().expect("kein Aufschlag");
        let exact = exact_contact(body, start);
        println!("{body:?}: nach {:.3} s, Fehler {:.4} s", hit.t - start.t, hit.t - exact);
        assert_eq!(hit.body, body);
        // Der Regelschritt von 1 s bestimmt die Genauigkeit.
        assert!((hit.t - exact).abs() < 0.1, "{body:?}: {}", hit.t - exact);
        assert!(altitude(body, v.state()).abs() < 1e-3);
        assert!(hit.velocity.dot(hit.normal) < 0.0);
        assert!((hit.normal.length() - 1.0).abs() < 1e-12);
    }
}

/// Streifschüsse mit hoher Geschwindigkeit: Der tiefste Punkt liegt mitten in
/// einem Schritt, 50 m darunter trifft, 50 m darüber nicht.
#[test]
fn grazing_shots_do_not_tunnel() {
    for (body, speed) in
        [(Body::Moon, 1_000e3), (Body::Earth, 400e3), (Body::Mars, 30e3), (Body::Earth, 8_200.0)]
    {
        for offset in [-50.0, 50.0] {
            let r = body.radius() + offset;
            // Vom tiefsten Punkt aus zurück, um eine halbe Sekunde versetzt.
            let low = around(body, Vec3::new(r, 0.0, 0.0), Vec3::new(0.0, speed, 0.0));
            let mut s = leapfrog(low, -0.5, gravity);
            for _ in 0..30 {
                s = leapfrog(s, -1.0, gravity);
            }
            let mut v = vessel(s);
            v.advance_to(64 * 40);
            let predicted = find_impact(&v_path(s, 40.0), |_| Vec3::ZERO);
            assert_eq!(v.impact().is_some(), offset < 0.0, "{body:?} {speed} {offset}");
            assert_eq!(predicted.is_some(), offset < 0.0, "Vorschau {body:?} {speed} {offset}");
        }
    }
}

fn v_path(start: State, duration: f64) -> Vec<State> {
    vessel(start).predict_coast(duration)
}

/// Die Vorschau trifft den Aufschlag auf etwa 1 s, auch nach vielen Stunden.
#[test]
fn prediction_matches_the_flight() {
    let r = 42_164e3;
    let circular = (Body::Earth.mu() / r).sqrt();
    for (body, pos, vel) in [
        (Body::Earth, Vec3::new(r, 0.0, 0.0), Vec3::new(0.0, 0.3 * circular, 0.0)),
        // Erster Umlauf knapp darüber vorbei wäre ein Fehlalarm, hier trifft er.
        (Body::Earth, Vec3::new(r, 0.0, 0.0), Vec3::new(0.0, 0.5, 0.0) * circular),
        (Body::Moon, Vec3::new(2e7, 0.0, 0.0), Vec3::new(-300.0, 60.0, 20.0)),
        (Body::Mars, Vec3::new(5e7, 0.0, 0.0), Vec3::new(-5_000.0, 200.0, 0.0)),
    ] {
        let start = around(body, pos, vel);
        let clock = std::time::Instant::now();
        let predicted = find_impact(&v_path(start, 2.0 * 86_400.0), |_| Vec3::ZERO);
        let cost = clock.elapsed();
        let mut v = vessel(start);
        v.advance_to(64 * 2 * 86_400);
        let (Some(p), Some(hit)) = (predicted, v.impact()) else {
            panic!("{body:?}: {predicted:?} {:?}", v.impact())
        };
        println!(
            "{body:?}: Aufschlag nach {:.0} s, Vorschau daneben um {:.2} s, in {cost:?}",
            hit.t - start.t,
            p.t - hit.t
        );
        assert_eq!(p.body, body);
        assert!((p.t - hit.t).abs() < 1.0);
    }
    // Eine stabile Bahn warnt nicht.
    let start = around(Body::Earth, Vec3::new(r, 0.0, 0.0), Vec3::new(0.0, circular, 0.0));
    assert_eq!(find_impact(&v_path(start, 3.0 * 86_400.0), |_| Vec3::ZERO), None);
}

/// Ort und Zeit des Aufschlags hängen nicht von der Aufteilung der Zeit ab,
/// auch nicht in der Anzeige mit angebrochenem Schritt.
#[test]
fn impact_is_independent_of_call_splitting() {
    for mode in [Mode::Coast, Mode::Manual] {
        let start = around(
            Body::Moon,
            Vec3::new(Body::Moon.radius() + 40e3, 0.0, 0.0),
            Vec3::new(-100.0, 1_000.0, 0.0),
        );
        let new = || {
            let mut v = vessel(start);
            v.set_mode(mode);
            v.set_input(ManualInput { throttle: 0.1, hold: true, ..Default::default() });
            v
        };
        let mut reference = new();
        let end = 64 * 2000;
        reference.advance_to(end);
        let expected = bits(&reference, reference.state());
        let hit = reference.impact().expect("kein Aufschlag");
        for chunk in [1, 7, 63, 64, 65, 1000] {
            let mut v = new();
            let mut now = 0;
            while now < end {
                now = end.min(now + chunk);
                let (seen, _) = v.render_state(now);
                v.advance_to(now);
                // Ab demselben Takt zerstört, in Anzeige wie im Flug.
                let crashed = v.impact().is_some();
                assert_eq!(crashed, hit.t <= start.t + now as f64 / 64.0, "{chunk} {now}");
                if crashed {
                    assert_eq!(seen, v.state());
                }
            }
            assert_eq!(bits(&v, v.state()), expected, "{mode:?} {chunk}");
        }
        // Anzeige ohne vorher zu rechnen.
        assert_eq!(bits(&reference, new().render_state(end).0), expected);
    }
}

#[test]
fn wreck_rests_on_the_body_without_engines() {
    let r = Body::Earth.radius() + 1_000.0;
    let mut v = vessel(around(Body::Earth, Vec3::new(r, 0.0, 0.0), Vec3::ZERO));
    v.advance_to(64 * 60);
    let hit = v.impact().unwrap();
    let (attitude, propellant) = (v.attitude(), v.ship().propellant);
    v.set_mode(Mode::Manual);
    v.set_input(ManualInput { throttle: 1.0, rotate: Vec3::Z, ..Default::default() });
    assert!(!v.enter_orbit(Body::Earth));
    assert_eq!(v.activity(), Activity::default());
    v.advance_to(64 * 86_400);
    assert_eq!((v.impact(), v.ticks()), (Some(hit), 64 * 86_400));
    assert_eq!((v.attitude(), v.ship().propellant), (attitude, propellant));
    let offset = v.state().pos - Body::Earth.position(v.state().t);
    assert!((offset - hit.normal * Body::Earth.radius()).length() < 1e-3);
    assert_eq!(v.state().vel, Body::Earth.state(v.state().t).vel);
}
