//! The flight preview against analytic cases and against the ship really flown.

use sim::{
    Aim, Assist, Body, G0, ManualInput, Mode, ShipId, State, Vec3, Vessel,
    clock::TICKS_PER_SECOND,
    preview::{self, Braking, Goal, Refusal},
    ship::Ship,
    time::{DAY, from_date},
};

/// Radius of the sphere of influence in m, as the game takes it.
fn sphere(body: Body) -> f64 {
    match body {
        Body::Mars => 5.77e8,
        Body::Earth => 9.25e8,
        _ => unreachable!(),
    }
}

fn goal(body: Body) -> Goal {
    Goal { body, limit: 0.25 * sphere(body), wide: sphere(body) }
}

fn date() -> f64 {
    from_date(2035, 9, 10)
}

/// A ship far from `body` that would pass its centre at `aside` m with the speed `speed`,
/// coming from the direction `from` (degrees in the ecliptic), `lead` m before it.
fn approaching(body: Body, speed: f64, aside: f64, lead: f64, from: f64) -> State {
    let t = date();
    let center = body.state(t);
    let angle = from.to_radians();
    let along = Vec3::new(angle.cos(), angle.sin(), 0.0);
    let off = along.cross(Vec3::Z).normalize();
    State { t, pos: center.pos - along * lead + off * aside, vel: center.vel + along * speed }
}

/// The coast from `now` as the game computes it: ten days of the exact path, then the extension.
fn coast(now: State, body: Body) -> (Vec<State>, Option<Body>) {
    let mut path = sim::vessel::coast_path(now, now.t + 10.0 * DAY, u64::MAX).unwrap();
    let hit = sim::impact::find_impact(&path, |_| Vec3::ZERO);
    if let Some(hit) = hit {
        path.retain(|s| s.t < hit.t);
        let at = preview::sample(&path, hit.t);
        path.push(State { t: hit.t, ..at });
        return (path, hit.obstacle.body());
    }
    let struck = preview::extend_coast(&mut path, body, goal(body).limit);
    (path, struck)
}

fn brake(now: State, body: Body, g: f64) -> Result<Braking, Refusal> {
    let (path, strike) = coast(now, body);
    preview::braking(&path, strike, goal(body), g * G0, 5.0 * G0, Ship::new(ShipId::Kestrel))
}

fn low_of(state: State, body: Body) -> Option<preview::Extent> {
    let center = body.state(state.t);
    preview::extent(state.pos - center.pos, state.vel - center.vel, body.mu())
}

/// Flies the ship by hand as the preview shows it: aid 6 with the body as reference from ten
/// minutes before (the ship starts turned the wrong way), throttle from `start` to `end`.
fn fly_by_hand(now: State, body: Body, g: f64, start: f64, end: f64) -> State {
    let full = 5.0 * G0;
    let mut ship = Vessel::new(now, Ship::new(ShipId::Kestrel), full);
    let tick = |t: f64| ((t - now.t) * f64::from(TICKS_PER_SECOND)).round() as u64;
    ship.set_mode(Mode::Manual);
    ship.advance_to(tick((start - 600.0).max(now.t)));
    ship.set_assist(Some(Assist { aim: Aim::Retrograde, body, station: None }));
    ship.advance_to(tick(start));
    ship.set_input(ManualInput { throttle: g * G0 / full, ..ManualInput::default() });
    ship.advance_to(tick(end));
    ship.set_input(ManualInput::default());
    ship.advance_to(tick(end) + 64);
    assert!(ship.impact().is_none(), "struck: {:?}", ship.impact());
    ship.state()
}

struct Case {
    body: Body,
    speed: f64,
    aside: f64,
    from: f64,
    moon: bool,
}

/// Mars, the Earth, and the Earth on a way that leads past the Moon.
fn cases() -> [Case; 5] {
    let case = |body, speed, aside, from| Case { body, speed, aside, from, moon: false };
    [
        case(Body::Mars, 60e3, 1.5e7, 35.0),
        case(Body::Mars, 4e3, 3e7, 100.0),
        case(Body::Earth, 40e3, 3e7, 200.0),
        case(Body::Earth, 20e3, 4e7, 300.0),
        Case { moon: true, ..case(Body::Earth, 20e3, 1.5e7, 0.0) },
    ]
}

fn lead(case: &Case, g: f64) -> f64 {
    (1.6 * case.speed * case.speed / (2.0 * g * G0)).max(2e9)
}

/// The start of a case. Past the Moon: from where the Moon will stand when the ship, braking, gets
/// there.
fn start(case: &Case, g: f64) -> State {
    let &Case { body, speed, aside, from, moon } = case;
    let lead = lead(case, g);
    let mut from = from;
    if moon {
        let (a, far) = (g * G0, 3.84e8);
        let stop = speed * speed / (2.0 * a);
        let arrival = date()
            + if far > stop {
                (lead - far) / speed
            } else {
                (lead - stop) / speed + (speed - (2.0 * a * far).sqrt()) / a
            };
        let there = Body::Moon.position(arrival) - Body::Earth.position(arrival);
        from = there.y.atan2(there.x).to_degrees() + 180.0;
    }
    approaching(body, speed, aside, lead, from)
}

#[test]
fn flown_as_shown_the_ship_reaches_the_shown_orbit() {
    for case in cases() {
        for g in [0.1, 0.3] {
            let Case { body, speed, moon, .. } = case;
            let now = start(&case, g);
            let braking = brake(now, body, g).unwrap_or_else(|why| panic!("{body:?}: {why:?}"));
            let burn = braking.burns[0];
            let shown = braking.orbit;
            let end = fly_by_hand(now, body, g, burn.start, burn.end);
            let flown = low_of(end, body).expect("captured");
            let altitude = |o: preview::Extent| o.low - body.radius();
            println!(
                "{body:?} {} km/s {g} g: burn {:.0} s, starts in {:.0} s, low shown {:.1} km \
                 flown {:.1} km ({:.3} %), high {:.0} / {:.0} km",
                speed / 1e3,
                burn.end - burn.start,
                burn.start - now.t,
                altitude(shown) / 1e3,
                altitude(flown) / 1e3,
                100.0 * (altitude(flown) / altitude(shown) - 1.0).abs(),
                shown.high / 1e3,
                flown.high / 1e3,
            );
            if moon {
                let (mut path, _) = coast(now, body);
                path.retain(|s| s.t < burn.start);
                path.extend_from_slice(&braking.path);
                let past = preview::closest_approach(&path, Body::Moon).unwrap();
                println!("  passes the Moon at {:.0} km", past.distance / 1e3);
                assert!(past.distance < 6.6e7, "{}", past.distance);
            }
            assert!(shown.high <= goal(body).limit * 1.001);
            assert!(altitude(shown) > 30e3, "{}", altitude(shown));
            assert!((altitude(flown) / altitude(shown) - 1.0).abs() < 0.05);
            assert!(flown.high < sphere(body));
        }
    }
}

/// Starting a little earlier still works. Later starts give ever lower orbits and then none: no
/// later one reaches an orbit as good as the shown one.
#[test]
fn the_shown_start_is_the_latest() {
    for case in cases() {
        let g = 0.3;
        let now = start(&case, g);
        let body = case.body;
        let braking = brake(now, body, g).unwrap();
        let (shown, low) = (braking.burns[0].start, braking.orbit.low);
        let (path, _) = coast(now, body);
        let narrow = Goal { wide: goal(body).limit, ..goal(body) };
        let flown = |t: f64| {
            let ship = Ship::new(ShipId::Kestrel);
            let braking = preview::burn_now(preview::sample(&path, t), narrow, g * G0, ship)?;
            Some(braking.unwrap().orbit.low)
        };
        let name = format!("{body:?} {} m/s", case.speed);
        assert!((flown(shown).unwrap() - low).abs() < 0.02 * low, "{name}");
        assert!(flown(shown - 30.0).is_some(), "{name}");
        let mut last = None;
        for k in 1..=1440 {
            let later = 10.0 * f64::from(k);
            if let Some(at) = flown(shown + later) {
                assert!(at < low, "{name}: {later} s later reaches {at}");
                last = Some(later);
            }
        }
        println!("{name}: the last start that works at all is {last:?} s later");
        assert!(last.is_none_or(|s| s < 3600.0), "{name}");
    }
}

#[test]
fn too_far_and_hits_are_refused() {
    let far = approaching(Body::Mars, 40e3, 4e9, 1e10, 35.0);
    match brake(far, Body::Mars, 0.3) {
        Err(Refusal::TooFar { distance }) => assert!((distance - 4e9).abs() < 2e8, "{distance}"),
        other => panic!("{:?}", other.map(|b| b.orbit)),
    }
    let hit = approaching(Body::Mars, 40e3, 1e6, 1e10, 35.0);
    assert_eq!(brake(hit, Body::Mars, 0.3).unwrap_err(), Refusal::Hits(Body::Mars));
}

#[test]
fn too_late_says_whether_the_full_thrust_would_do() {
    // At 60 km/s and 0.1 g it takes 1.8 million km to stop.
    let now = approaching(Body::Mars, 60e3, 1.5e7, 5e8, 35.0);
    assert_eq!(brake(now, Body::Mars, 0.1).unwrap_err(), Refusal::TooLate { full: true });
    let now = approaching(Body::Mars, 200e3, 1.5e7, 2e7, 35.0);
    assert_eq!(brake(now, Body::Mars, 0.1).unwrap_err(), Refusal::TooLate { full: false });
}

#[test]
fn an_empty_tank_is_refused_with_what_is_missing() {
    let now = approaching(Body::Mars, 60e3, 1.5e7, 1e10, 35.0);
    let (path, strike) = coast(now, Body::Mars);
    let full = Ship::new(ShipId::Kestrel);
    let braking =
        preview::braking(&path, strike, goal(Body::Mars), 0.3 * G0, 5.0 * G0, full).unwrap();
    let used = full.propellant - braking.propellant;
    let low = Ship { propellant: 0.5 * used, ..full };
    match preview::braking(&path, strike, goal(Body::Mars), 0.3 * G0, 5.0 * G0, low) {
        Err(Refusal::Propellant { missing }) => {
            // By the rocket equation for the lighter ship.
            let dv = 0.3 * G0 * (braking.burns[0].end - braking.burns[0].start);
            let needed = low.mass() * -(-dv / low.exhaust_velocity).exp_m1();
            assert!((missing - (needed - low.propellant)).abs() < 0.02 * needed, "{missing}");
        }
        other => panic!("{:?}", other.map(|b| b.orbit)),
    }
}

/// A path at constant velocity past Mars, and a hyperbola around it.
#[test]
fn closest_approach_against_the_analytic_one() {
    let t0 = date();
    let node = |t: f64, pos: Vec3, vel: Vec3| {
        let mars = Body::Mars.state(t);
        State { t, pos: mars.pos + pos, vel: mars.vel + vel }
    };
    let (from, speed) = (Vec3::new(-1e9, 2e7, 0.0), Vec3::new(3e4, 0.0, 0.0));
    let line: Vec<State> = (0..=40)
        .map(|k| f64::from(k) * 1700.0)
        .map(|s| node(t0 + s, from + speed * s, speed))
        .collect();
    let near = preview::closest_approach(&line, Body::Mars).unwrap();
    // The interpolated sky and path are good to some ten metres.
    assert!((near.distance - 2e7).abs() < 100.0, "{}", near.distance);
    assert!((near.t - (t0 + 1e9 / 3e4)).abs() < 0.01, "{}", near.t - t0);
    assert!((near.speed - 3e4).abs() < 1.0 && !near.receding);
    let away = preview::closest_approach(&line[30..], Body::Mars).unwrap();
    assert!(away.receding && away.t == line[30].t);

    // x = a(e − cosh H), y = a √(e² − 1) sinh H, t = √(a³/μ) (e sinh H − H).
    let (mu, infinity, e) = (Body::Mars.mu(), 5e3, 6.0);
    let a: f64 = mu / (infinity * infinity);
    let root = (e * e - 1.0_f64).sqrt();
    let hyperbola: Vec<State> = (-60..=61)
        .map(|k| f64::from(k) * 0.1 + 0.037)
        .map(|h: f64| {
            let t = (a * a * a / mu).sqrt() * (e * h.sinh() - h);
            let rate = (mu / (a * a * a)).sqrt() / (e * h.cosh() - 1.0);
            let pos = Vec3::new(a * (e - h.cosh()), a * root * h.sinh(), 0.0);
            let vel = Vec3::new(-a * h.sinh(), a * root * h.cosh(), 0.0) * rate;
            node(t0 + 1e6 + t, pos, vel)
        })
        .collect();
    let near = preview::closest_approach(&hyperbola, Body::Mars).unwrap();
    let low: f64 = a * (e - 1.0);
    let fastest = (infinity * infinity + 2.0 * mu / low).sqrt();
    // The sampled sky is good to about 100 m.
    assert!((near.distance - low).abs() < 300.0, "{} {low}", near.distance);
    assert!((near.t - (t0 + 1e6)).abs() < 1.0, "{}", near.t - t0 - 1e6);
    assert!((near.speed / fastest - 1.0).abs() < 1e-5);
}

#[test]
fn a_list_of_burns_is_flown_with_the_rocket_equation() {
    use preview::{Burn, Rule};
    let now = approaching(Body::Mars, 30e3, 1.5e7, 2e9, 35.0);
    let ship = Ship::new(ShipId::Kestrel);
    let burn = |start: f64, end: f64| Burn {
        start: now.t + start,
        end: now.t + end,
        accel: G0,
        body: Body::Mars,
        rule: Rule::AgainstVelocity,
    };
    let one = preview::fly(now, &[burn(100.0, 1100.0)], now.t + 3000.0, ship);
    let two = preview::fly(now, &[burn(100.0, 400.0), burn(400.0, 1100.0)], now.t + 3000.0, ship);
    let (a, b) = (one.path[one.path.len() - 1], two.path[two.path.len() - 1]);
    assert!((a.pos - b.pos).length() < 10.0 && (a.vel - b.vel).length() < 0.01);
    let mut paid = ship;
    assert!(paid.burn(1000.0 * G0));
    assert!((one.propellant - paid.propellant).abs() < 1.0);
    assert!(one.strike.is_none());
}

/// What one update of the preview costs beyond the coast the game computes anyway. Run with
/// `cargo test --release -p sim --test preview -- --ignored --nocapture`.
#[test]
#[ignore = "a measurement, not a test"]
fn cost_of_an_update() {
    let mut worst: f64 = 0.0;
    let mut measure = |name: String, now: State, body: Body, g: f64| {
        let mut exact = sim::vessel::coast_path(now, now.t + 10.0 * DAY, u64::MAX).unwrap();
        if let Some(hit) = sim::impact::find_impact(&exact, |_| Vec3::ZERO) {
            exact.retain(|s| s.t < hit.t);
        }
        let run = || {
            let mut path = exact.clone();
            let strike = preview::extend_coast(&mut path, body, goal(body).limit);
            let ship = Ship::new(ShipId::Kestrel);
            preview::braking(&path, strike, goal(body), g * G0, 5.0 * G0, ship)
        };
        let began = std::time::Instant::now();
        for _ in 0..50 {
            std::hint::black_box(run().ok());
        }
        let ms = began.elapsed().as_secs_f64() * 1e3 / 50.0;
        worst = worst.max(ms);
        println!("{name}: {ms:.2} ms ({:?})", run().map(|b| b.orbit.high > 0.0));
    };
    for case in cases() {
        for g in [0.1, 0.3] {
            let name = format!("{:?} {} km/s {g} g", case.body, case.speed / 1e3);
            measure(name, start(&case, g), case.body, g);
        }
    }
    let mars = |speed, aside, lead| approaching(Body::Mars, speed, aside, lead, 35.0);
    measure("too far".into(), mars(40e3, 4e9, 1e10), Body::Mars, 0.3);
    measure("hits".into(), mars(40e3, 1e6, 1e10), Body::Mars, 0.3);
    measure("hits, slow".into(), mars(3e3, 1e6, 1e9), Body::Mars, 0.1);
    measure("too late".into(), mars(60e3, 1.5e7, 5e8), Body::Mars, 0.1);
    measure("near the limit".into(), mars(40e3, 1.4e8, 1e10), Body::Mars, 0.3);
    measure("past the limit".into(), mars(40e3, 2.2e8, 1e10), Body::Mars, 0.3);
    measure("grazing".into(), mars(10e3, 3.6e6, 1e9), Body::Mars, 0.3);
    measure("months away".into(), mars(3e3, 3e7, 3e10), Body::Mars, 0.1);
    println!("worst {worst:.2} ms");
}
