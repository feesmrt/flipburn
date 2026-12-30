//! Harbor 1: orbit, attitude, ring and the drift of an unpowered ship.

use sim::{
    Body, Quat, State, Vec3, Vessel,
    autopilot::{Target, replan_moving},
    clock::TICKS_PER_SECOND,
    ship::Ship,
    station::{RING_PERIOD, Station},
    time::{DAY, from_date},
};
use std::f64::consts::TAU;

const R: f64 = 42_164e3;

fn start(date: f64, angle: f64) -> State {
    let side = Vec3::new(angle.cos(), angle.sin(), 0.0);
    Target::circular_orbit(Body::Earth, R, side, Vec3::Z).state(date)
}

#[test]
fn starts_at_the_offset_with_almost_the_same_velocity() {
    for (date, angle) in [(from_date(2035, 9, 10), 0.3), (from_date(1987, 2, 1), 4.0)] {
        let ship = start(date, angle);
        for offset in [Vec3::new(1000.0, 0.0, 0.0), Vec3::new(-300.0, 900.0, -300.0)] {
            let station = Station::new(ship, offset);
            let s = station.state(date);
            assert!((s.pos - ship.pos - offset).length() < 0.01);
            // Circular orbit: across the radius, with the speed of its radius.
            let (pos, vel) = station.relative(date);
            assert!((pos.dot(vel) / (pos.length() * vel.length())).abs() < 1e-12);
            assert!((vel.length() - (Body::Earth.mu() / pos.length()).sqrt()).abs() < 1e-6);
            let speed = (s.vel - ship.vel).length();
            assert!(speed > 0.0 && speed < 0.15, "{speed}");
        }
    }
}

#[test]
fn circles_the_earth_with_the_period_of_kepler() {
    let date = from_date(2035, 9, 10);
    let station = Station::new(start(date, 1.0), Vec3::ZERO);
    // With the computed radius: from the heliocentric difference it is only
    // accurate to fractions of a millimetre.
    let period = TAU * (station.radius().powi(3) / Body::Earth.mu()).sqrt();
    let (first, speed) = station.relative(date);
    for k in [1.0, 100.0, 5000.0] {
        let (pos, vel) = station.relative(date + k * period);
        // Even after years: only the rounding of the time itself.
        assert!((pos - first).length() < 0.01, "{k}: {}", (pos - first).length());
        assert!((vel - speed).length() < 1e-5, "{k}");
    }
    let (half, _) = station.relative(date + 0.5 * period);
    assert!((half + first).length() < 0.01);
    assert!((first.length() - R).abs() < 0.01 && first.dot(speed).abs() < 1.0);
    // The revolution really turns and the derivative fits.
    let h = 1.0;
    let (a, _) = station.relative(date + 1000.0 - h);
    let (b, _) = station.relative(date + 1000.0 + h);
    let (_, vel) = station.relative(date + 1000.0);
    assert!(((b - a) * (0.5 / h) - vel).length() < 1e-4);
    // Heliocentric, the Earth is added.
    let s = station.state(date + DAY);
    let earth = Body::Earth.state(date + DAY);
    let (pos, vel) = station.relative(date + DAY);
    assert_eq!((s.pos, s.vel), (earth.pos + pos, earth.vel + vel));
}

#[test]
fn ring_axis_north_wings_to_the_sun() {
    let date = from_date(2035, 9, 10);
    let station = Station::new(start(date, 2.0), Vec3::ZERO);
    for t in [date, date + 123.0, date + 200.0 * DAY] {
        let q: Quat = station.attitude(t);
        let axis = q.rotate(Vec3::new(1.0, 0.0, 0.0));
        assert!((axis - Vec3::Z).length() < 1e-12);
        let wings = q.rotate(Vec3::Z);
        let sun = -station.state(t).pos.normalize();
        assert!(wings.dot(sun) > 0.999_99, "{}", wings.dot(sun));
    }
}

#[test]
fn ring_turns_twice_a_minute() {
    let date = from_date(2035, 9, 10);
    let station = Station::new(start(date, 0.0), Vec3::ZERO);
    assert_eq!(RING_PERIOD, 30.0);
    assert_eq!(station.ring_angle(date), 0.0);
    assert!((station.ring_angle(date + 7.5) - TAU / 4.0).abs() < 1e-6);
    // Whole revolutions after a year, exact to the tick.
    let year = 365.0 * DAY;
    assert!(station.ring_angle(date + year).min(TAU - station.ring_angle(date + year)) < 1e-6);
}

/// Drift of an unpowered ship that starts exactly at the place and speed of the
/// station; numbers in the design document (`--nocapture` shows them).
#[test]
fn drift_of_a_coasting_ship() {
    let mut worst = [0.0_f64; 2];
    for (date, angle) in [
        (from_date(2035, 9, 10), 0.3),
        (from_date(2035, 9, 17), 2.0),
        (from_date(2036, 3, 1), 4.5),
        (from_date(2044, 6, 21), 1.0),
    ] {
        let station = Station::new(start(date, angle), Vec3::ZERO);
        let mut ship = Vessel::new(station.state(date), Ship::default(), 0.3 * sim::G0);
        for (i, minutes) in [10_u64, 60].into_iter().enumerate() {
            let ticks = 60 * minutes * u64::from(TICKS_PER_SECOND);
            ship.advance_to(ticks);
            let now = ship.render_state(ticks).0;
            let there = station.state(now.t);
            let (d, v) = ((now.pos - there.pos).length(), (now.vel - there.vel).length());
            println!("drift {date} {angle}: {minutes} min {d:.3} m, {v:.5} m/s");
            worst[i] = worst[i].max(d);
        }
    }
    assert!(worst[0] < 10.0, "{worst:?}");
    assert!(worst[1] < 100.0, "{worst:?}");
}

const MARS_R: f64 = 20_428e3;

fn depot(epoch: f64) -> Station {
    // Neither vector of unit length, and not quite at right angles.
    let radial = Vec3::new(0.0, 5.0, 0.0);
    Station::circular(Body::Mars, epoch, MARS_R, radial, Vec3::new(-2.0, 1.0, 0.0))
}

#[test]
fn circles_the_body_it_is_given() {
    let date = from_date(2035, 9, 10);
    let station = depot(date);
    let (mu, speed) = (Body::Mars.mu(), (Body::Mars.mu() / MARS_R).sqrt());
    assert_eq!((station.body(), station.radius()), (Body::Mars, MARS_R));
    assert_eq!(station.mean_motion(), (mu / MARS_R.powi(3)).sqrt());
    for dt in [-1e5, 0.0, 1234.5, 3.2e7] {
        // By the angle from +Y, counter-clockwise.
        let a = speed / MARS_R * dt;
        let (pos, vel) = station.relative(date + dt);
        assert!((pos - Vec3::new(-a.sin(), a.cos(), 0.0) * MARS_R).length() < 0.01, "{dt}");
        assert!((vel - Vec3::new(-a.cos(), -a.sin(), 0.0) * speed).length() < 1e-5, "{dt}");
        let (state, mars) = (station.state(date + dt), Body::Mars.state(date + dt));
        assert_eq!((state.pos, state.vel), (mars.pos + pos, mars.vel + vel));
    }
}

#[test]
fn alongside_is_a_place_on_the_same_orbit() {
    let date = from_date(2035, 9, 10);
    let station = depot(date);
    let speed = (Body::Mars.mu() / MARS_R).sqrt();
    for ahead in [3000.0, -3000.0, 0.0] {
        for t in [date, date + 7e4] {
            let target = station.alongside(t, ahead);
            assert_eq!(target.body, Body::Mars);
            // It is where the station is that much time later.
            let (pos, vel) = station.relative(t + ahead / speed);
            assert!((target.offset - pos).length() < 0.01, "{ahead}");
            assert!((target.velocity - vel).length() < 1e-5, "{ahead}");
        }
    }
}

/// Near Mars the goal moves further while the ship is on the way than the ship has to go.
#[test]
fn the_autopilot_meets_a_moving_place() {
    let date = from_date(2035, 9, 10);
    let station = depot(date);
    for (away, speed) in [(1e3, 0.0), (1e4, 100.0), (1e5, 0.0), (1e8, 2000.0)] {
        let at = station.state(date);
        let state = State {
            t: date,
            pos: at.pos + Vec3::new(0.0, 0.0, away),
            vel: at.vel + Vec3::new(speed, 0.0, 0.0),
        };
        let ship = Vessel::new(state, Ship::default(), 0.3 * sim::G0);
        let (plan, goal) = replan_moving(&ship, |t| station.alongside(t, -3000.0)).unwrap();
        let end = plan.fly(|_| {});
        let there = station.state(end.t);
        let off = (end.pos - there.pos).length();
        assert!((off - 3000.0).abs() < 20.0, "{away} {speed}: {off}");
        assert!((end.vel - there.vel).length() < 0.3, "{away} {speed}");
        assert!((goal.state(end.t).pos - end.pos).length() < 20.0, "{away} {speed}");
    }
}
