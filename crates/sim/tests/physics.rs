use sim::{
    AU, Body, G0, State, Vec3,
    autopilot::{Target, flip_and_burn},
    ephemeris::gravity,
    integrator::{Tolerance, dopri5, leapfrog},
    time::{DAY, from_date},
};

fn sun_only(_: f64, p: Vec3) -> Vec3 {
    let r = p.length();
    p * (-Body::Sun.mu() / (r * r * r))
}

fn energy(s: &State, mu: f64) -> f64 {
    0.5 * s.vel.dot(s.vel) - mu / s.pos.length()
}

/// Exzentrische Bahn mit Start im Perihel, dazu die Umlaufzeit.
fn eccentric_orbit() -> (State, f64) {
    let (a, e, mu) = (AU, 0.3_f64, Body::Sun.mu());
    let s = State {
        t: 0.0,
        pos: Vec3::new(a * (1.0 - e), 0.0, 0.0),
        vel: Vec3::new(0.0, (mu / a * (1.0 + e) / (1.0 - e)).sqrt(), 0.0),
    };
    (s, std::f64::consts::TAU * (a.powi(3) / mu).sqrt())
}

/// Bekannter Referenzwert: Am 27.08.2003 war der Mars der Erde mit rund
/// 55,76 Mio. km so nah wie seit Jahrtausenden nicht.
#[test]
fn mars_close_approach_2003() {
    let dist = |t| (Body::Mars.position(t) - Body::Earth.position(t)).length();
    let (day, d) = (0..365)
        .map(|i| (i, dist(from_date(2003, 1, 1) + (i as f64 + 0.5) * DAY)))
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .unwrap();
    assert!((d - 55.758e9).abs() < 0.1e9, "Abstand {d:e}");
    assert!((237..=239).contains(&day), "Tag {day}"); // 238 = 27. August
}

#[test]
fn moon_distance_is_plausible() {
    for i in 0..1000 {
        let t = i as f64 * DAY;
        let d = (Body::Moon.position(t) - Body::Earth.position(t)).length();
        assert!((3.55e8..4.10e8).contains(&d));
    }
}

#[test]
fn adaptive_integrator_closes_kepler_orbit() {
    let (s, period) = eccentric_orbit();
    let end = dopri5(s, period, Tolerance::default(), sun_only, |_| {});
    assert!((end.pos - s.pos).length() < 1e3, "{}", (end.pos - s.pos).length());
}

#[test]
fn leapfrog_energy_does_not_drift() {
    let (mut s, period) = eccentric_orbit();
    let e0 = energy(&s, Body::Sun.mu());
    let h = period / 2000.0;
    let mut worst = [0.0_f64; 2];
    for orbit in 0..100 {
        for _ in 0..2000 {
            s = leapfrog(s, h, sun_only);
            let err = (energy(&s, Body::Sun.mu()) / e0 - 1.0).abs();
            let slot = usize::from(orbit >= 50);
            worst[slot] = worst[slot].max(err);
        }
    }
    assert!(worst[0] < 1e-4);
    // Die zweite Hälfte ist nicht schlechter als die erste: kein Drift.
    assert!(worst[1] < worst[0] * 1.01, "{worst:?}");
}

/// Prüft, ob Planetenbahn und Schwerefeld zusammenpassen: Ein Satellit in
/// 400 km Höhe muss bei der Erde bleiben, obwohl heliozentrisch gerechnet wird.
#[test]
fn low_earth_orbit_is_stable() {
    let r = Body::Earth.radius() + 400e3;
    let s = Target::circular_orbit(Body::Earth, r, Vec3::new(1.0, 0.0, 0.0), Vec3::Z)
        .state(from_date(2035, 1, 1));
    let mut worst = 0.0_f64;
    dopri5(s, s.t + 10.0 * DAY, Tolerance { pos: 1e-3, vel: 1e-6 }, gravity, |s| {
        let alt = (s.pos - Body::Earth.position(s.t)).length();
        worst = worst.max((alt - r).abs());
    });
    assert!(worst < 1e3, "Abweichung {worst} m");
}

fn mission(accel: f64, date: f64) -> (sim::autopilot::Plan, Target) {
    let los = Body::Mars.position(date) - Body::Earth.position(date);
    let side = los.cross(Vec3::Z);
    let start = Target::circular_orbit(Body::Earth, 42_164e3, side, Vec3::Z).state(date);
    let target = Target::circular_orbit(Body::Mars, 20_428e3, side, Vec3::Z);
    (flip_and_burn(start, &target, accel, 120.0).unwrap(), target)
}

#[test]
fn flip_and_burn_reaches_mars() {
    for g in [0.1, 0.3, 1.0] {
        // 15.01.2036 führt bei 0,1 g nur mit Schrittdämpfung zum Ziel.
        for date in [from_date(2035, 9, 10), from_date(2036, 1, 15), from_date(2036, 4, 1)] {
            let (plan, target) = mission(g * G0, date);
            let end = plan.fly(|_| {});
            let goal = target.state(end.t);
            assert!((end.pos - goal.pos).length() < 10.0);
            assert!((end.vel - goal.vel).length() < 0.01);
        }
    }
}

/// Unabhängige Gegenprobe: denselben Plan mit dem anderen Integrator fliegen.
/// Leapfrog hat 2. Ordnung, die Abweichung muss sich also bei halber
/// Schrittweite vierteln. Dann stammt sie vom Schritt und nicht vom Plan.
#[test]
fn plan_holds_with_other_integrator() {
    let (plan, target) = mission(0.3 * G0, from_date(2035, 9, 10));
    let miss = |step: f64| {
        let mut s = plan.start;
        for (end, thrust) in plan.phases() {
            while s.t < end {
                s = leapfrog(s, step.min(end - s.t), |t, p| gravity(t, p) + thrust);
            }
        }
        (s.pos - target.state(s.t).pos).length()
    };
    let (coarse, fine) = (miss(20.0), miss(10.0));
    println!("20 s: {coarse} m, 10 s: {fine} m, 5 s: {} m, 1 s: {} m", miss(5.0), miss(1.0));
    assert!((3.5..4.5).contains(&(coarse / fine)), "{coarse} m / {fine} m");
    assert!(fine < 10e3);
}

#[test]
fn rejects_invalid_thrust() {
    let target = Target { body: Body::Mars, offset: Vec3::ZERO, velocity: Vec3::ZERO };
    let start = Body::Earth.state(0.0);
    assert!(flip_and_burn(start, &target, 0.0, 0.0).is_err());
    assert!(flip_and_burn(start, &target, f64::NAN, 0.0).is_err());
}
