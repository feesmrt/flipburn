use super::*;
use sim::{ShipId, clock::TICKS_PER_SECOND, ship::Ship, time::from_date};

#[test]
fn orders_are_brought_within_limits() {
    let along = Vec3::new(0.0, 3.0, 0.0);
    let burn = |g, seconds| Order::Burn { along, g, seconds }.cleaned(0.4);
    let unit = Vec3::new(0.0, 1.0, 0.0);
    assert_eq!(burn(9.0, 1e9), Order::Burn { along: unit, g: 0.4, seconds: 3600.0 });
    assert_eq!(burn(-1.0, 0.0), Order::Burn { along: unit, g: 0.0, seconds: 1.0 });
    assert_eq!(burn(f64::NAN, f64::NAN), Order::Burn { along: unit, g: 0.0, seconds: 1.0 });
    let nowhere = Order::Burn { along: Vec3::ZERO, g: 0.1, seconds: 10.4 };
    assert_eq!(nowhere.cleaned(1.0), Order::Coast { seconds: 10.0 });
    assert_eq!(Order::Coast { seconds: 2.5 }.ticks(), 3 * STEP);
}

/// A classic Runge-Kutta flight of a constant acceleration, independent of the ship's steps.
fn fine(start: State, accel: Vec3, seconds: f64, step: f64) -> State {
    let mut s = start;
    let pull = |t: f64, pos: Vec3| gravity(t, pos) + accel;
    let end = start.t + seconds;
    while s.t < end - 1e-6 {
        let h = step.min(end - s.t);
        let (p, v) = (s.pos, s.vel);
        let (k1p, k1v) = (v, pull(s.t, p));
        let (k2p, k2v) = (v + k1v * (h / 2.0), pull(s.t + h / 2.0, p + k1p * (h / 2.0)));
        let (k3p, k3v) = (v + k2v * (h / 2.0), pull(s.t + h / 2.0, p + k2p * (h / 2.0)));
        let (k4p, k4v) = (v + k3v * h, pull(s.t + h, p + k3p * h));
        s.pos = p + (k1p + k2p * 2.0 + k3p * 2.0 + k4p) * (h / 6.0);
        s.vel = v + (k1v + k2v * 2.0 + k3v * 2.0 + k4v) * (h / 6.0);
        s.t += h;
    }
    s
}

#[test]
fn a_long_burn_matches_a_fine_independent_integration() {
    let date = from_date(2035, 9, 10);
    let station = crate::voyage::station_of(
        &crate::Flight::new(crate::FlightConfig {
            date,
            g: 0.1,
            destination: crate::Destination::usual(Body::Mars),
        })
        .unwrap(),
        crate::station::Site::Harbor1,
    );
    let start = destination(&station, station.alongside(date, 0.0).state(date).t);
    let a = 0.1 * G0;
    // Along the nose from the start: nothing to turn.
    let along = start.vel.normalize();
    let mut vessel = Vessel::new(start, Ship::new(ShipId::Kestrel), 5.0 * G0);
    vessel.burn_along(along, a);
    // Two days around the Earth and away from it.
    let seconds = 2.0 * 86_400.0;
    vessel.advance_to(seconds as u64 * u64::from(TICKS_PER_SECOND));
    let flown = vessel.state();
    let exact = fine(start, along * a, seconds, 0.25);
    let (pos, vel) = ((flown.pos - exact.pos).length(), (flown.vel - exact.vel).length());
    let way = (exact.pos - start.pos).length();
    println!("way {way:.3e} m, error {pos:.1} m, {vel:.5} m/s");
    assert!(pos < 2000.0 && vel < 1.0, "{pos} {vel}");
    assert!(vessel.impact().is_none());
}
