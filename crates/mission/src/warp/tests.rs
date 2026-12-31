use super::*;
use crate::{Destination, Flight, FlightConfig, scene::OrbitCamera};
use sim::time::from_date;

pub(super) fn voyage() -> Voyage {
    let config = FlightConfig {
        date: from_date(2035, 9, 10),
        g: 0.3,
        destination: Destination::Station(Site::Depot2),
    };
    Voyage::new(Flight::new(config).expect("the first flight"))
}

/// The voyage at the start of the mode: before the first gate.
fn placed() -> Voyage {
    let mut v = voyage();
    let gate = gates(&v)[0];
    let t = v.clock().time();
    let at = gate.place(t, Vec3::new(-START, 0.0, 0.0));
    assert!(v.warp_jump(v.clock().ticks(), at, gate.attitude));
    v
}

fn jump(v: &Voyage) -> Result<Jump, Refusal> {
    let (ship, attitude) = v.render_state();
    let camera = OrbitCamera::default();
    Jump::new(gates(v), v.clock().time(), ship.pos, attitude, camera.eye(), camera.rotation())
}

fn finish(v: &mut Voyage, j: &Jump) {
    let (state, attitude) = j.end();
    assert!(v.warp_jump(v.clock().ticks() + TICKS, state, attitude));
}

/// Both directions, sampled finely.
fn both() -> [Jump; 2] {
    let mut v = placed();
    let out = jump(&v).expect("at the first gate");
    finish(&mut v, &out);
    let back = jump(&v).expect("at the second gate");
    [out, back]
}

fn samples() -> impl Iterator<Item = f64> {
    (0..=(END * 120.0) as u32).map(|i| f64::from(i) / 120.0)
}

#[test]
fn nothing_jumps() {
    for j in both() {
        let mut last = j.sample(0.0);
        for t in samples().skip(1) {
            let m = j.sample(t);
            // At the change of frame the ship changes its place but nothing else relative to it.
            let change = m.arrived != last.arrived;
            let eye = (m.camera.eye - last.camera.eye).length();
            assert!(eye < 8.0, "eye {t}: {eye}");
            let turn = m.camera.rotation * last.camera.rotation.inverse();
            let angle = 2.0 * turn.w.abs().min(1.0).acos();
            assert!(angle < 0.035, "camera {t}: {angle}");
            if !change {
                assert!((m.ship - last.ship).length() < 3.0, "ship {t}");
                let turn = m.turn * last.turn.inverse();
                assert!(turn.w.abs() > 0.9995, "attitude {t}");
            }
            for i in 0..3 {
                let step = m.rings[i] - last.rings[i];
                assert!(step.abs() < 0.11, "ring {t}: {step}");
                assert!((step * 120.0 - m.rates[i]).abs() < 0.4, "rate {t}");
            }
            // Far through the window nothing of the hole is left in front: the lens goes unseen.
            let open = |l: Lensing| l.window.is_some_and(|(at, shown)| at < -15.0 && shown >= 1.0);
            let (a, b) = (m.lensing, last.lensing);
            if open(a) || open(b) {
                last = m;
                continue;
            }
            if a.distance.is_finite() && b.distance.is_finite() {
                // Near the birth and the end of a hole it is far and small.
                let size = |l: Lensing| lens::shadow_angle(l.distance);
                assert!((size(a) - size(b)).abs() < 0.03, "shadow {t}: {}", size(a) - size(b));
                if size(a) > 0.02 {
                    assert!((a.hole - b.hole).length() < 0.03, "hole {t}");
                }
            } else {
                // The lens appears and vanishes only while it is tiny.
                let seen = if a.distance.is_finite() { a } else { b };
                if seen.distance.is_finite() {
                    assert!(lens::shadow_angle(seen.distance) < 0.005, "lens {t}: {seen:?}");
                }
            }
            last = m;
        }
    }
}

#[test]
fn the_rings_stop_across_the_way_through() {
    for i in 0..3 {
        assert_eq!(ring(i, 0.0), (0.0, 0.0));
        let (angle, rate) = ring(i, END);
        assert!(rate.abs() < 1e-9);
        assert!((angle / TAU - (angle / TAU).round()).abs() < 1e-9, "{angle}");
        // Fast, but no wilder than a sixth of a turn per frame at 30 frames a second.
        let fastest = samples().map(|t| ring(i, t).1.abs()).fold(0.0, f64::max);
        assert!((7.0..11.0).contains(&fastest), "{fastest}");
    }
}

/// No ring comes near the ship or the camera, and no two rings near each other.
#[test]
fn rings_clear_of_ship_camera_and_each_other() {
    let half = rings::HALF_WIDTH.hypot(rings::HALF_DEPTH) + rings::FITTINGS;
    for pair in rings::RADII.windows(2) {
        assert!(pair[0] + half < pair[1] - half, "{pair:?}");
    }
    assert!(rings::RADII[0] - half >= 80.0);
    for j in both() {
        let mut nearest_ship = f64::MAX;
        let mut nearest_eye = f64::MAX;
        for t in samples() {
            let m = j.sample(t);
            if m.dissolved > 0.999 {
                continue;
            }
            // Flown apart they are only larger.
            let scale = rings::dissolved_scale(m.dissolved);
            // The rings turn in the frame of the gate as it stands, the ship may look through it
            // from the other side.
            let here = j.gate(t);
            let base = j.gates[j.legs[usize::from(m.arrived)]];
            let ship = base.local(here.world(m.ship));
            let eye = base.local(here.world(m.ship + m.camera.eye));
            for (i, radius) in rings::RADII.into_iter().enumerate() {
                let turn = Quat::from_axis_angle(RING_AXES[i], m.rings[i]);
                for k in 0..360 {
                    let a = f64::from(k).to_radians();
                    let p = turn.rotate(Vec3::new(0.0, a.cos(), a.sin())) * (radius * scale);
                    nearest_ship = nearest_ship.min((p - ship).length() - half);
                    let gap = (p - eye).length() - half;
                    nearest_eye = nearest_eye.min(gap);
                }
            }
        }
        assert!(nearest_ship > crate::scene::SHIP_RADIUS, "{nearest_ship}");
        assert!(nearest_eye > 20.0, "{nearest_eye}");
    }
}

/// The player gets the ship at rest beside the second gate, 25 s of simulated time later, and can
/// fly on; a second jump leads back.
#[test]
fn arrival_and_back() {
    let mut v = placed();
    let gate = gates(&v);
    let before = v.clock().ticks();
    let out = jump(&v).expect("at the first gate");
    assert_eq!(out.legs, [0, 1]);
    finish(&mut v, &out);
    assert_eq!(v.clock().ticks(), before + TICKS);
    let (ship, attitude) = v.render_state();
    assert_eq!(ship.t, v.clock().time());
    let middle = gate[1].orbit.state(ship.t);
    assert!(((ship.pos - middle.pos).length() - 520.0).abs() < 1e-3);
    assert_eq!((ship.vel - middle.vel).length(), 0.0);
    assert!(
        attitude
            .rotate(Vec3::new(1.0, 0.0, 0.0))
            .dot(gate[1].attitude.rotate(Vec3::new(1.0, 0.0, 0.0)))
            > 0.999_999
    );
    assert_eq!(v.mode(), sim::Mode::Manual);
    assert!(!v.is_replanning() && v.plan_path().is_empty());
    // Mars is where it should be.
    let mars = (ship.pos - Body::Mars.position(ship.t)).length();
    assert!((mars - Site::Depot2.orbit_radius()).abs() < 1e4, "{mars}");
    // At rest beside the gate: after a minute hardly any drift.
    for _ in 0..240 {
        v.advance(0.25);
    }
    let (ship, _) = v.render_state();
    let drift = (ship.pos - gate[1].orbit.state(ship.t).pos).length() - 520.0;
    assert!(drift.abs() < 30.0, "{drift}");
    // Thrust moves it.
    let speed = |v: &Voyage| {
        let (s, _) = v.render_state();
        (s.vel - gate[1].orbit.state(s.t).vel).length()
    };
    let resting = speed(&v);
    v.set_throttle(0.1);
    for _ in 0..40 {
        v.advance(0.25);
    }
    assert!(speed(&v) > resting + 2.0);
    v.set_throttle(0.0);

    let back = jump(&v).expect("at the second gate");
    assert_eq!(back.legs, [1, 0]);
    finish(&mut v, &back);
    let (ship, _) = v.render_state();
    let earth = (ship.pos - Body::Earth.position(ship.t)).length();
    assert!((earth - 42_164e3).abs() < 1e4, "{earth}");
    assert!(v.vessel().docking().is_none());
}

#[test]
fn only_near_a_gate() {
    let v = voyage();
    let gate = gates(&v)[0];
    let t = v.clock().time();
    let at = |x: f64| {
        let ship = gate.place(t, Vec3::new(x, 0.0, 0.0));
        Jump::new(gates(&v), t, ship.pos, gate.attitude, Vec3::new(1.0, 0.0, 0.0), Quat::identity())
    };
    assert_eq!(at(-4000.0).unwrap_err(), Refusal::TooFar);
    assert_eq!(at(100.0).unwrap_err(), Refusal::TooNear);
    // From either side the ship starts on the near side.
    for x in [-700.0, 700.0] {
        let j = at(x).expect("near");
        assert!(j.sample(0.0).ship.x < -600.0);
    }
}

/// The sample is a function of the time alone.
#[test]
fn the_same_time_the_same_picture() {
    let [j, _] = both();
    for t in [0.3, 7.7, 11.0, 15.2, 18.8, 23.0] {
        let (a, b) = (j.sample(t), j.sample(t));
        assert_eq!((a.ship, a.camera, a.lensing), (b.ship, b.camera, b.lensing));
    }
}

/// Planet and Sun in the frames of the gates, for tuning the scene: run with `--nocapture`.
#[test]
fn what_is_seen_from_the_gates() {
    let v = voyage();
    let t = v.clock().time();
    for (i, gate) in gates(&v).into_iter().enumerate() {
        let at = gate.orbit.state(t).pos;
        let planet = gate.local(planet(i).position(t) - at).normalize();
        let sun = gate.local(-at).normalize();
        let station = gate.local(v.station(Site::ALL[i]).state(t).pos - at);
        println!("gate {i}: planet {planet:?} sun {sun:?} station {station:?}");
        assert!(planet.x > 0.8 && planet.z > 0.1, "{planet:?}");
    }
}
