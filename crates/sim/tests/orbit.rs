//! In den Orbit einschwenken.

use sim::{Body, G0, Mode, State, Vec3, Vessel, ship::Ship, time::from_date, vessel::orbit_floor};

/// Schiff um `body` bei `radii` Körperradien mit Steig- und Quergeschwindigkeit
/// in Vielfachen der Kreisbahngeschwindigkeit, die Bahn um 20° geneigt.
fn vessel(body: Body, radii: f64, radial: f64, across: f64, accel: f64) -> Vessel {
    let r = radii * body.radius();
    let speed = (body.mu() / r).sqrt();
    let b = body.state(from_date(2035, 3, 1));
    let (sin, cos) = 20.0_f64.to_radians().sin_cos();
    let state = State {
        t: b.t,
        pos: b.pos + Vec3::new(r, 0.0, 0.0),
        vel: b.vel + Vec3::new(radial, across * cos, across * sin) * speed,
    };
    Vessel::new(state, Ship::default(), accel)
}

/// (Höhe, Exzentrizität, Bahnnormale) relativ zum Körper.
fn elements(body: Body, v: &Vessel) -> (f64, f64, Vec3) {
    let s = v.state();
    let b = body.state(s.t);
    let (r, w) = (s.pos - b.pos, s.vel - b.vel);
    let mu = body.mu();
    let e = (r * (w.dot(w) - mu / r.length()) - w * r.dot(w)) * (1.0 / mu);
    (r.length() - body.radius(), e.length(), r.cross(w).normalize())
}

struct Run {
    seconds: f64,
    delta_v: f64,
    lowest: f64,
}

/// Schwenkt ein, bis die Kreisbahn gehalten wird, und prüft drei Umläufe.
fn insert(label: &str, body: Body, mut v: Vessel) -> Run {
    let normal = elements(body, &v).2;
    let (dv, floor) = (v.ship().delta_v(), orbit_floor(body) - body.radius());
    let mut lowest = elements(body, &v).0;
    assert!(v.enter_orbit(body));
    let mut ticks = 0;
    while v.orbit_radius().is_none() {
        ticks += 64 * 10;
        v.advance_to(ticks);
        assert!(v.impact().is_none(), "{label}: Aufschlag nach {} s", ticks / 64);
        lowest = lowest.min(elements(body, &v).0);
        assert!(ticks < 64 * 200_000, "{label}: nicht fertig, {:?}", elements(body, &v));
    }
    let run = Run { seconds: ticks as f64 / 64.0, delta_v: dv - v.ship().delta_v(), lowest };
    // Eine Minute für die Düsen, dann drei Umläufe.
    v.advance_to(ticks + 64 * 60);
    let radius = v.orbit_radius().unwrap();
    let period = std::f64::consts::TAU * (radius.powi(3) / body.mu()).sqrt();
    let used = v.ship().delta_v();
    let (mut worst, mut low, mut high) = (0.0_f64, f64::INFINITY, 0.0_f64);
    for i in 0..=300 {
        v.advance_to(ticks + 64 * (60 + (period * f64::from(i) / 100.0) as u64));
        let (altitude, e, n) = elements(body, &v);
        (worst, low, high) = (worst.max(e), low.min(altitude), high.max(altitude));
        // Die Bahnebene bleibt.
        if normal.length() > 0.5 {
            assert!(n.dot(normal) > 0.99, "{label}: {n:?} {normal:?}");
        }
    }
    println!(
        "{label}: {:.0} s, Δv {:.0} m/s, tiefste Höhe {:.0} km, Bahn {:.0} km, e {worst:.1e}, \
         Schwankung {:.0} m, Halten {:.2} m/s",
        run.seconds,
        run.delta_v,
        run.lowest / 1e3,
        (radius - body.radius()) / 1e3,
        high - low,
        used - v.ship().delta_v()
    );
    assert!(worst < 0.005, "{label}: e {worst}");
    assert!(low > floor - 2e3, "{label}: {low}");
    run
}

const ACCEL: f64 = 0.3 * G0;

#[test]
fn ellipse_hyperbola_and_crash_course() {
    for body in [Body::Earth, Body::Mars, Body::Moon, Body::Jupiter] {
        let ellipse = vessel(body, 2.0, 0.1, 1.2, ACCEL);
        insert(&format!("{body:?} Ellipse"), body, ellipse);
        let hyperbola = vessel(body, 3.0, -0.8, 1.3, ACCEL);
        insert(&format!("{body:?} Hyperbel"), body, hyperbola);
        let radii = if body == Body::Jupiter { 8.0 } else { 4.0 };
        let mut falling = vessel(body, radii, -0.5, 0.3, ACCEL);
        // Ohne Eingriff schlägt es auf.
        let mut free = falling.clone();
        free.advance_to(64 * 400_000);
        assert!(free.impact().is_some(), "{body:?}: {:?}", elements(body, &free));
        falling.set_mode(Mode::Coast);
        insert(&format!("{body:?} Absturzkurs"), body, falling);
    }
}

#[test]
fn degenerate_cases() {
    // Senkrechter Fall ohne Bahnebene, senkrechter Steigflug, rückläufig, und
    // eine Bahn knapp über der Oberfläche.
    insert("Mond senkrechter Fall", Body::Moon, vessel(Body::Moon, 3.0, -0.2, 0.0, ACCEL));
    insert("Mars Steigflug", Body::Mars, vessel(Body::Mars, 1.5, 0.6, 0.0, ACCEL));
    insert("Erde rückläufig", Body::Earth, vessel(Body::Earth, 2.0, 0.0, -0.8, ACCEL));
    let low = insert("Mond in 5 km", Body::Moon, vessel(Body::Moon, 1.003, 0.0, 1.0, ACCEL));
    assert!(low.lowest > 4e3, "erst Höhe verloren: {}", low.lowest);
    insert("Mars auf Kreisbahn", Body::Mars, vessel(Body::Mars, 2.0, 0.0, 1.0, ACCEL));
}

/// Zu langsame niedrige Bahn: Der tiefste Punkt liegt unter der Oberfläche,
/// der Schub reicht zum Retten, auch bei der Erde mit mehr Schwere als Schub.
#[test]
fn saves_a_slow_low_orbit() {
    for (body, radii, across) in
        [(Body::Earth, 1.063, 0.95), (Body::Mars, 1.06, 0.9), (Body::Moon, 1.05, 0.8)]
    {
        let v = vessel(body, radii, 0.0, across, ACCEL);
        let mut free = v.clone();
        free.advance_to(64 * 20_000);
        assert!(free.impact().is_some(), "{body:?}");
        let run = insert(&format!("{body:?} zu langsam"), body, v);
        assert!(run.lowest > 0.0);
    }
}

/// Zu spät: Die Vorabrechnung an einer Kopie sagt den Aufschlag genau voraus,
/// und das Manöver verliert dabei nicht zuerst Höhe.
#[test]
fn too_late_is_known_in_advance() {
    let mut v = vessel(Body::Earth, 1.15, -0.5, 0.2, ACCEL);
    assert!(v.enter_orbit(Body::Earth));
    let mut probe = v.clone();
    probe.advance_to(64 * 40_000);
    let expected = probe.impact().expect("sollte nicht reichen");
    v.advance_to(64 * 40_000);
    assert_eq!(v.impact(), Some(expected));
}

#[test]
fn not_around_the_sun() {
    let mut v = vessel(Body::Earth, 2.0, 0.0, 1.0, ACCEL);
    assert!(!v.enter_orbit(Body::Sun));
    assert_eq!((v.mode(), v.orbit_body()), (Mode::Coast, None));
}

/// Gleiches Ergebnis bei jeder Aufteilung der Zeit.
#[test]
fn independent_of_call_splitting() {
    let run = |chunk: u64| {
        let mut v = vessel(Body::Mars, 2.0, -0.3, 1.2, ACCEL);
        v.enter_orbit(Body::Mars);
        let end = 64 * 3000 + 17;
        let mut now = 0;
        while now < end {
            now = end.min(now + chunk);
            v.advance_to(now);
            v.render_state(now + 40);
        }
        assert!(v.orbit_radius().is_some());
        let (s, q) = v.render_state(end);
        [s.pos.x, s.vel.y, q.w, v.ship().propellant, v.orbit_radius().unwrap()].map(f64::to_bits)
    };
    let whole = run(u64::MAX / 2);
    for chunk in [1, 63, 500, 640_000] {
        assert_eq!(run(chunk), whole, "{chunk}");
    }
}
