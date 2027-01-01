//! The four large asteroids: their places against JPL Horizons, the rule that leaves their pull
//! out far away, an orbit around Ceres and an impact on a small body.

use sim::{
    Body, G0, Obstacle, State, Vec3, Vessel,
    ephemeris::{PULL_FLOOR, gravity, positions_near, reach},
    integrator::{Tolerance, dopri5},
    ship::Ship,
    time::from_date,
};

/// Heliocentric positions in m, ecliptic J2000, on 1 January 00:00 TDB of 2030, 2035, 2040 and
/// 2050, from JPL Horizons (fetched 2026-12-31, bodies `1;`, `4;`, `2;` and `10;`), and how far
/// the two-body ellipse of each may be off in m: a little above what was measured.
#[rustfmt::skip]
const HORIZONS: [(Body, [[f64; 3]; 4], [f64; 4]); 4] = [
    (Body::Ceres, [
        [4.227234e11, -1.158180e11, -8.152202e10],
        [4.217147e11, 9.205209e10, -7.459684e10],
        [3.194718e11, 2.757906e11, -4.980697e10],
        [-9.247171e10, 3.790814e11, 2.949101e10],
    ], [2.8e9, 1.0e9, 0.6e9, 2.0e9]),
    (Body::Vesta, [
        [3.250582e11, -1.185901e11, -3.607179e10],
        [-7.298701e10, 3.742229e11, -2.140864e9],
        [-1.626624e11, -2.771488e11, 2.793862e10],
        [-2.917037e11, 2.120142e11, 2.930135e10],
    ], [1.4e9, 0.9e9, 1.2e9, 3.0e9]),
    (Body::Pallas, [
        [2.571688e11, -3.714943e11, 2.352285e11],
        [3.858837e11, -2.815445e11, 1.616805e11],
        [4.540852e11, -1.489982e11, 6.357015e10],
        [3.294176e11, 1.635535e11, -1.427895e11],
    ], [1.1e9, 0.5e9, 0.5e9, 1.9e9]),
    (Body::Hygiea, [
        [4.947724e11, 6.012509e10, 3.310487e10],
        [4.119514e11, -2.231653e11, 2.348216e10],
        [1.384561e11, -4.138020e11, 3.095832e9],
        [-4.224782e11, -1.070260e11, -2.944601e10],
    ], [5.4e9, 10.0e9, 1.2e9, 11.6e9]),
];

#[test]
fn places_agree_with_horizons() {
    // The dates are in TDB, `from_date` counts in the same seconds since J2000 (noon).
    for (body, places, limits) in HORIZONS {
        for ((year, place), limit) in [2030, 2035, 2040, 2050].into_iter().zip(places).zip(limits) {
            let t = from_date(year, 1, 1);
            let [x, y, z] = place;
            let error = (body.position(t) - Vec3::new(x, y, z)).length();
            println!("{body:?} {year}: {:.2} million km", error / 1e9);
            assert!(error < limit, "{body:?} {year}: {error:e} m, limit {limit:e}");
        }
    }
}

#[test]
fn the_pull_of_an_asteroid_ends_where_it_is_below_the_floor() {
    let t = from_date(2035, 3, 1);
    for body in Body::SMALL {
        let (at, far) = (body.position(t), reach(body));
        // Where the pull is half the floor, to the part in a thousand.
        assert!((body.mu() / (far * far) / (PULL_FLOOR / 4.0) - 1.0).abs() < 1e-3, "{body:?}");
        let pull = |d: f64| {
            let pos = at + Vec3::new(0.0, 0.0, d);
            // Without this body: the same place computed with it out of reach.
            let all = gravity(t, pos);
            let others = Body::ALL.into_iter().filter(|&b| b != body).fold(Vec3::ZERO, |sum, b| {
                let to = b.position(t) - pos;
                let near = to * (b.mu() / to.length().powi(3));
                let sun = b.position(t);
                // Planets also pull the Sun; asteroids do not, and only within their reach.
                let indirect = match () {
                    () if b == Body::Sun => Vec3::ZERO,
                    () if b.is_small() => Vec3::ZERO,
                    () => sun * (b.mu() / sun.length().powi(3)),
                };
                if b.is_small() && to.length() > reach(b) { sum } else { sum + near - indirect }
            });
            (all - others).length()
        };
        let full = body.mu() / (0.4 * far).powi(2);
        assert!((pull(0.4 * far) / full - 1.0).abs() < 0.01, "{body:?}");
        // Smoothly down to nothing.
        let mut last = pull(0.5 * far);
        for k in 1..=10 {
            let next = pull(far * (0.5 + 0.05 * f64::from(k)));
            assert!(next <= last + 1e-13, "{body:?} {k}: {next} after {last}");
            last = next;
        }
        assert!(pull(1.01 * far) < 1e-13, "{body:?}");
        // And not looked for at all further away.
        let index = Body::ALL.iter().position(|&b| b == body).unwrap();
        let seen = positions_near(t, at + Vec3::new(2.0 * far, 0.0, 0.0))[index];
        assert_eq!(seen, sim::ephemeris::FAR_AWAY, "{body:?}");
        assert_eq!(positions_near(t, at + Vec3::new(0.5 * far, 0.0, 0.0))[index], at, "{body:?}");
    }
}

#[test]
fn an_orbit_around_ceres_stays_bound() {
    let t = from_date(2035, 3, 1);
    let body = Body::Ceres.state(t);
    let radius: f64 = 900e3;
    let speed = (Body::Ceres.mu() / radius).sqrt();
    let start = State {
        t,
        pos: body.pos + Vec3::new(radius, 0.0, 0.0),
        vel: body.vel + Vec3::new(0.0, speed, 0.0),
    };
    let tol = Tolerance { pos: 1e-3, vel: 1e-6 };
    // Ten days, about 100 revolutions.
    let (mut least, mut most) = (f64::MAX, 0.0_f64);
    let mut s = start;
    for k in 1..=2400 {
        s = dopri5(s, t + 360.0 * f64::from(k), tol, gravity, |_| {});
        let d = (s.pos - Body::Ceres.position(s.t)).length();
        (least, most) = (least.min(d), most.max(d));
    }
    println!("{least:.0} to {most:.0} m");
    assert!(least > 0.99 * radius && most < 1.01 * radius, "{least} {most}");
}

/// The ship falls onto each small body from rest, and the impact is found on its surface.
#[test]
fn one_can_hit_a_small_body() {
    let t = from_date(2035, 3, 1);
    for body in Body::SMALL {
        let at = body.state(t);
        let height = 0.5 * body.radius();
        let state =
            State { t, pos: at.pos + Vec3::new(0.0, 0.0, body.radius() + height), vel: at.vel };
        let mut vessel = Vessel::new(state, Ship::default(), 0.3 * G0);
        vessel.advance_to(64 * 20_000);
        let impact = vessel.impact().unwrap_or_else(|| panic!("{body:?}: no impact"));
        assert_eq!(impact.obstacle, Obstacle::Body(body));
        let there = vessel.state();
        let offset = there.pos - body.position(there.t);
        // On the ground of its shape, which on the asteroids is not the mean radius.
        let ground = body.surface_radius(there.t, offset);
        let off = offset.length() - ground;
        assert!(off.abs() < 1.0, "{body:?}: {off} m");
        // Energy: v^2/2 = mu (1/R - 1/(R + h)).
        let expected = (2.0 * body.mu() * (1.0 / ground - 1.0 / (body.radius() + height))).sqrt();
        assert!((impact.velocity.length() / expected - 1.0).abs() < 0.01, "{body:?}");
    }
}
