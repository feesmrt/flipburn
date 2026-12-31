use super::*;
use crate::{
    Destination, Flight, FlightConfig, Systems,
    map::{Eye, MapCam, Pose, chart, info},
    voyage::MANUAL_WARP,
};
use lang::Lang;
use sim::{Aim, Quat, Vec3, time::from_date};

fn voyage() -> Voyage {
    let config = FlightConfig {
        date: from_date(2035, 9, 10),
        g: 0.3,
        destination: Destination::Planet(Body::Mars),
    };
    let mut v = Voyage::new(Flight::new(config).unwrap());
    v.coast();
    v
}

/// Puts the ship where, relative to `body`, it would pass `aside` m from the centre at `speed`,
/// `lead` m before that, and lets the preview be computed.
fn stage(v: &mut Voyage, body: Body, speed: f64, aside: f64, lead: f64) {
    let now = v.vessel.state().t;
    let center = body.state(now);
    let along = Vec3::new(0.8, 0.6, 0.0);
    let off = along.cross(Vec3::Z).normalize();
    let pos = center.pos - along * lead + off * aside;
    let ticks = v.vessel.ticks();
    assert!(v.vessel.jump(ticks, pos, center.vel + along * speed, Quat::default()));
    v.prediction_age = None;
    v.advance(0.0);
}

fn labels(v: &Voyage, window: [f64; 2], focus: Vec3, distance: f64) -> Vec<String> {
    let pose = Pose { distance, point: focus, pitch: 1.2, ..Pose::default() };
    let mut cam = MapCam::new(pose, None);
    cam.settle(None);
    let eye: Eye = cam.eye(window, v.clock().time());
    let style =
        chart::Style { scale: 1.0, lesson: false, selected: None, blocked: vec![], plain: false };
    chart::draw(v, &eye, &style).labels.into_iter().map(|l| l.text).collect()
}

/// The map looking at the ship and the destination from far above.
fn wide(v: &Voyage) -> Vec<String> {
    let ship = v.render_state().0.pos;
    let there = Body::Mars.position(v.clock().time());
    labels(v, [1280.0, 720.0], (ship + there) * 0.5, 2.5 * (ship - there).length())
}

#[test]
fn by_hand_the_map_shows_the_preview_and_not_the_old_plan() {
    let mut v = voyage();
    stage(&mut v, Body::Mars, 60e3, 1.5e7, 1e10);
    assert_eq!(info::flight(&v, false), None);
    let preview = v.preview().unwrap();
    assert!(preview.plan.is_ok() && !preview.burning, "{:?}", preview.plan);
    assert!((preview.throttle - 0.3 / 5.0).abs() < 1e-12);
    let now = v.clock().time();
    let text = preview.burn_text(now).unwrap();
    assert!(text.starts_with("Bremsen in ") && text.ends_with("· 0,30 g"), "{text}");
    let names = wide(&v);
    assert!(names.contains(&text), "{names:?}");
    assert!(names.iter().any(|n| n.ends_with("Tage") || n.contains(" h")), "{names:?}");
    assert!(!names.iter().any(|n| n.starts_with("Ankunft") || n.starts_with("Wende")));
    let panel = info::preview(&v).unwrap();
    assert_eq!(panel.title, "VORSCHAU · MARS");
    let rows: Vec<&str> = panel.rows.iter().map(|r| r.0.as_str()).collect();
    assert_eq!(
        rows,
        [
            "Abstand",
            "Tempo dort",
            "Bis dahin",
            "Bremsen in",
            "Brenndauer",
            "Schub ⇧X",
            "Tiefster",
            "Höchster",
            "Rest im Tank"
        ]
    );
    assert_eq!((panel.rows[5].1.as_str(), panel.red), ("0,30 g · 6 %", None));
    lang::with(Lang::English, || {
        let preview = v.preview().unwrap();
        let text = preview.burn_text(now).unwrap();
        assert!(text.starts_with("Brake in ") && text.ends_with("· 0.30 g"), "{text}");
        assert_eq!(info::preview(&v).unwrap().title, "PREVIEW · MARS");
    });
    // Close to Mars the same marks, around it.
    let there = Body::Mars.position(now);
    let close = labels(&v, [1280.0, 720.0], there, 6e8);
    assert!(close.iter().any(|n| n.starts_with("tief ")), "{close:?}");
    assert!(close.iter().any(|n| n.starts_with("hoch ")), "{close:?}");
}

#[test]
fn every_reason_is_told_in_red_in_both_languages() {
    let mut v = voyage();
    let cases = [
        (60e3, 4e9, 1e10, "Zu weit weg: ", "Passes "),
        (60e3, 1e6, 1e10, "Trifft Mars", "Hits Mars"),
        (60e3, 1.5e7, 1e8, "Zu spät zum Bremsen", "Too late to brake"),
        (60e3, 1.5e7, 1e10, "Treibstoff reicht nicht", "Not enough propellant"),
    ];
    for (speed, aside, lead, german, english) in cases {
        if german.starts_with("Treibstoff") {
            let mut snapshot = v.vessel.snapshot();
            snapshot.ship.propellant = 2e3;
            v.vessel = sim::Vessel::restore(snapshot, u64::MAX).unwrap();
        }
        stage(&mut v, Body::Mars, speed, aside, lead);
        let text = v.preview().unwrap().refusal_text().unwrap();
        assert!(text.starts_with(german), "{text}");
        let names = wide(&v);
        assert!(names.contains(&text), "{names:?}");
        let panel = info::preview(&v).unwrap();
        assert_eq!(panel.rows[panel.red.unwrap()].0, text);
        lang::with(Lang::English, || {
            let text = v.preview().unwrap().refusal_text().unwrap();
            assert!(text.starts_with(english), "{text}");
        });
    }
    let text = v.preview().unwrap().remedy_text().unwrap();
    assert!(text.starts_with("es fehlen "), "{text}");
    stage(&mut v, Body::Mars, 60e3, 1.5e7, 1e8);
    assert_eq!(v.preview().unwrap().remedy_text().unwrap(), "Voller Schub reicht noch");
}

/// The path is one line from the ship past Mars, also while the ship is still leaving the Earth,
/// and the autopilot or the learning mode before the engine works show none.
#[test]
fn leaving_the_earth_the_path_goes_on() {
    let mut v = voyage();
    let now = v.vessel.state().t;
    let earth = Body::Earth.state(now);
    let toward = (Body::Mars.position(now + 4e5) - earth.pos).normalize();
    let pos = earth.pos + toward.cross(Vec3::Z).normalize() * 3e7 + toward * 3e7;
    let ticks = v.vessel.ticks();
    assert!(v.vessel.jump(ticks, pos, earth.vel + toward * 60e3, Quat::default()));
    v.advance(0.0);
    assert_eq!(chart::bound(&v), Some(Body::Earth), "still inside the sphere of the Earth");
    let preview = v.preview().unwrap();
    let coast = &preview.coast;
    assert_eq!(coast[0].pos, v.vessel.state().pos);
    assert!(coast.windows(2).all(|w| w[1].t > w[0].t));
    assert!(coast[coast.len() - 1].t > preview.approach.t + 3600.0);
    assert!(preview.approach.t > now + 1e5);
    let names = wide(&v);
    assert!(names.iter().any(|n| n.contains("km/s")), "{names:?}");

    v.autopilot();
    v.advance(0.0);
    assert!(v.preview().is_none());
}

#[test]
fn no_preview_in_an_orbit_nor_before_the_engine_is_repaired() {
    let mut v = voyage();
    v.advance(0.0);
    assert!(v.preview().is_none(), "beside Harbor 1 the ship is in orbit around the Earth");
    stage(&mut v, Body::Mars, 60e3, 1.5e7, 1e10);
    let all = Systems { thrusters: true, engine: true, ..Systems::default() };
    v.set_systems(Some(all));
    v.advance(0.0);
    assert!(v.preview().is_none());
    v.set_systems(Some(Systems { repaired: true, ..all }));
    v.advance(1.0);
    assert!(v.preview().is_some());
}

/// Outside every sphere of influence retrograde means the destination while the ship heads for it.
#[test]
fn prograde_and_retrograde_mean_the_destination_on_the_way_there() {
    let mut v = voyage();
    stage(&mut v, Body::Mars, 30e3, 1.5e7, 1e10);
    assert_eq!(v.reference(), Body::Mars);
    v.aim(Aim::Retrograde);
    assert_eq!(v.assist().unwrap().body, Body::Mars);
    // Away from it, the Sun as before.
    let mut v = voyage();
    stage(&mut v, Body::Mars, -30e3, 1.5e7, 1e10);
    assert_eq!(v.reference(), Body::Sun);
}

/// Flown through the voyage as shown: aid 6, the throttle of the panel, from the shown time to the
/// shown end. While the burn runs the preview counts from now and never turns red.
#[test]
fn while_braking_the_preview_counts_from_now_and_ends_in_the_orbit() {
    // Also so late that only twice the shown throttle still does it.
    for (late, factor) in [(0.0, 1.0), (120.0, 1.0), (1500.0, 2.0)] {
        let mut v = voyage();
        stage(&mut v, Body::Mars, 40e3, 1.5e7, 5e9);
        v.aim(Aim::Retrograde);
        let preview = v.preview().unwrap();
        let braking = preview.plan.clone().unwrap();
        let (burn, throttle) = (braking.burns[0], preview.throttle);
        let shown = braking.orbit;
        while v.clock.warp() < MANUAL_WARP {
            v.faster();
        }
        while v.clock.time() < burn.start + late {
            let left = burn.start + late - v.clock.time();
            v.advance((left / f64::from(v.clock.warp())).clamp(1.0 / 64.0, 0.25));
        }
        v.set_throttle(factor * throttle);
        // The preview looks at the engine before the clock moves: two frames until it sees it.
        v.advance(0.25);
        v.advance(0.25);
        let mut end = f64::INFINITY;
        while v.clock.time() < end {
            let left = end - v.clock.time();
            // Before the burn the warp fell to 1x; the pilot speeds up again until its end is near.
            if left > 60.0 && v.clock.warp() < MANUAL_WARP {
                v.faster();
            }
            v.advance((left / f64::from(v.clock.warp())).clamp(1.0 / 64.0, 0.25));
            let Some(preview) = v.preview() else { break };
            let braking = preview
                .plan
                .as_ref()
                .unwrap_or_else(|why| panic!("{late} s late, {factor} x: {why:?}"));
            if preview.burning {
                end = braking.burns[0].end;
            }
        }
        v.set_throttle(0.0);
        v.advance(0.25);
        let ship = v.vessel.state();
        let center = Body::Mars.state(ship.t);
        let flown =
            preview::extent(ship.pos - center.pos, ship.vel - center.vel, Body::Mars.mu()).unwrap();
        let height = |o: preview::Extent| o.low - Body::Mars.radius();
        println!(
            "{late} s late, {factor} x: shown low {:.0} km, flown {:.0} km, high {:.0} / {:.0} km",
            height(shown) / 1e3,
            height(flown) / 1e3,
            shown.high / 1e3,
            flown.high / 1e3
        );
        assert!(height(flown) > 0.0 && flown.high < soi_radius(Body::Mars).unwrap());
        if late == 0.0 && factor == 1.0 {
            assert!((height(flown) / height(shown) - 1.0).abs() < 0.05);
        }
        v.advance(0.25);
        assert!(v.preview().is_none(), "in orbit the orbit is shown as always");
    }
}

/// Shift+X gives exactly the shown acceleration, also from coasting, and nothing without a burn.
#[test]
fn the_key_sets_the_shown_throttle() {
    let mut v = voyage();
    stage(&mut v, Body::Mars, 40e3, 1.5e7, 5e9);
    v.set_preview_throttle();
    v.advance(1.0);
    assert_eq!(v.mode(), Mode::Manual);
    let g = v.vessel.main_engine() / G0;
    assert!((g / 0.3 - 1.0).abs() < 1e-9, "{g} g, full {}", v.vessel.max_accel() / G0);
    // Too late: there is nothing to set.
    let mut v = voyage();
    stage(&mut v, Body::Mars, 300e3, 1.5e7, 5e9);
    assert!(v.preview().unwrap().plan.is_err());
    v.set_preview_throttle();
    v.advance(1.0);
    assert_eq!(v.vessel.main_engine(), 0.0);
}

/// Before the moment to brake the time warp falls to 1x, with time left to turn the ship, and once
/// there the pilot is free to speed up again.
#[test]
fn the_time_warp_falls_before_the_burn() {
    let mut v = voyage();
    stage(&mut v, Body::Mars, 40e3, 1.5e7, 5e9);
    let start = v.preview().unwrap().plan.as_ref().unwrap().burns[0].start;
    while v.clock.warp() < MANUAL_WARP {
        v.faster();
    }
    while v.clock.warp() > 1 && v.clock.time() < start {
        v.advance(1.0 / 60.0);
    }
    let left = start - v.clock.time();
    assert!((80.0..100.0).contains(&left), "{left} s left");
    while start - v.clock.time() > 85.0 {
        v.advance(1.0 / 60.0);
    }
    v.faster();
    v.advance(1.0 / 60.0);
    assert_eq!(v.clock.warp(), 10);
}

/// Too late for the chosen thrust, the pilot gives much more, too early to stop from now with it:
/// instead of staying red the preview shows the burn still to come with that thrust.
#[test]
fn braking_harder_than_planned_shows_the_burn_with_that_thrust() {
    let mut v = voyage();
    stage(&mut v, Body::Mars, 40e3, 1.5e7, 5e9);
    v.aim(Aim::Retrograde);
    let preview = v.preview().unwrap();
    let (burn, throttle) = (preview.plan.as_ref().unwrap().burns[0], preview.throttle);
    while v.clock.warp() < MANUAL_WARP {
        v.faster();
    }
    while v.clock.time() < burn.start + 1500.0 {
        let left = burn.start + 1500.0 - v.clock.time();
        v.advance((left / f64::from(v.clock.warp())).clamp(1.0 / 64.0, 0.25));
    }
    v.advance(0.25);
    let why = v.preview().unwrap().plan.as_ref().err().copied();
    assert_eq!(why, Some(Refusal::TooLate { full: true }));
    v.set_throttle(8.0 * throttle);
    v.advance(0.25);
    v.advance(0.25);
    let preview = v.preview().unwrap();
    assert!(preview.plan.is_ok() && !preview.burning, "{:?}", preview.plan);
    assert!((preview.g - 8.0 * 0.3).abs() < 1e-9, "{}", preview.g);
    let text = preview.burn_text(v.clock().time()).unwrap();
    assert!(text.starts_with("Bremsen in ") && text.ends_with("· 2,40 g"), "{text}");
}
