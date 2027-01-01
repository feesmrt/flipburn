//! Data of the orbit around a body, and the orbital periods of the bodies. Positions and velocities
//! are in the ecliptic frame; heights are metres above the body's mean radius. Perturbations by
//! other bodies are ignored: the values describe the Kepler orbit that the ship would follow from
//! this instant on.

use sim::{Body, State, Vec3, time::DAY};

/// Osculating Kepler orbit around a body.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Orbit {
    /// Current height above the surface in m.
    pub altitude: f64,
    /// Height of the lowest point of the orbit in m, negative below the surface.
    pub periapsis: f64,
    /// Height of the highest point in m; `None` on an escape trajectory.
    pub apoapsis: Option<f64>,
    /// Orbital period in s; `None` on an escape trajectory.
    pub period: Option<f64>,
    /// Eccentricity: 0 for a circle, 1 for a parabola or a straight fall.
    pub eccentricity: f64,
}

/// The orbit from position (m) and velocity (m/s) relative to the centre of a body with
/// gravitational parameter `mu` (m^3/s^2) and radius `radius` (m).
pub fn osculating(pos: Vec3, vel: Vec3, mu: f64, radius: f64) -> Orbit {
    let r = pos.length();
    let speed = vel.dot(vel);
    // Eccentricity vector: accurate for nearly circular orbits too.
    let e = ((pos * (speed - mu / r) - vel * pos.dot(vel)) * (1.0 / mu)).length();
    let h = pos.cross(vel);
    let low = h.dot(h) / mu / (1.0 + e);
    let energy = 0.5 * speed - mu / r;
    // Just below zero is practically a parabola.
    let a = (energy < -1e-9 * mu / r).then(|| -0.5 * mu / energy);
    Orbit {
        altitude: r - radius,
        periapsis: low - radius,
        apoapsis: a.map(|a| a * (1.0 + e) - radius),
        period: a.map(|a| std::f64::consts::TAU * (a * a * a / mu).sqrt()),
        eccentricity: e,
    }
}

/// The orbit of the ship around `body`; `ship` is heliocentric.
pub fn around(body: Body, ship: State) -> Orbit {
    let center = body.state(ship.t);
    let offset = ship.pos - center.pos;
    let orbit = osculating(offset, ship.vel - center.vel, body.mu(), body.radius());
    // The altitude is over the ground below, which on an uneven asteroid is not the mean radius;
    // periapsis and apoapsis stay over the mean radius, so that they do not turn with the body.
    Orbit { altitude: offset.length() - body.surface_radius(ship.t, offset), ..orbit }
}

/// Orbital period in s from the rate of the mean longitude in the orbital elements. `None` for the
/// Sun.
pub fn period(body: Body) -> Option<f64> {
    let days = match body {
        Body::Sun => return None,
        Body::Mercury => 87.969,
        Body::Venus => 224.701,
        Body::Earth => 365.256,
        Body::Moon => 27.321_58,
        Body::Mars => 686.980,
        Body::Jupiter => 4_332.82,
        Body::Saturn => 10_755.7,
        Body::Uranus => 30_687.5,
        Body::Neptune => 60_190.0,
        // From the mean motion of the elements in `sim::ephemeris`.
        Body::Ceres => 1_681.91,
        Body::Vesta => 1_324.87,
        Body::Pallas => 1_684.37,
        Body::Hygiea => 2_045.08,
    };
    Some(days * DAY)
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim::{
        ephemeris::gravity,
        integrator::{Tolerance, dopri5},
        time::from_date,
    };

    const MU: f64 = 3.986_004_418e14;
    const R: f64 = 6.371e6;

    fn at(r: f64, radial: f64, across: f64) -> Orbit {
        osculating(Vec3::new(r, 0.0, 0.0), Vec3::new(radial, across, 0.0), MU, R)
    }

    fn circular(r: f64) -> f64 {
        (MU / r).sqrt()
    }

    #[test]
    fn known_orbits() {
        // Geostationary: one sidereal day.
        let geo = at(42_164e3, 0.0, circular(42_164e3));
        assert!((geo.period.unwrap() / 3600.0 - 23.93).abs() < 0.01, "{geo:?}");
        assert!(geo.eccentricity < 1e-12);
        assert!((geo.periapsis - geo.altitude).abs() < 1e-3);
        assert!((geo.apoapsis.unwrap() - geo.altitude).abs() < 1e-3);
        // ISS at 420 km: 92.9 minutes.
        let iss = at(R + 420e3, 0.0, circular(R + 420e3));
        assert!((iss.period.unwrap() / 60.0 - 92.9).abs() < 0.2, "{iss:?}");
        // Hohmann transfer from 300 km to geostationary, at the lowest point.
        let (low, high) = (R + 300e3, 42_164e3);
        let v = circular(low) * (2.0 * high / (low + high)).sqrt();
        let hohmann = at(low, 0.0, v);
        assert!((hohmann.periapsis - 300e3).abs() < 1e-3, "{hohmann:?}");
        assert!((hohmann.apoapsis.unwrap() - (high - R)).abs() < 1.0);
        assert!((hohmann.eccentricity - (high - low) / (high + low)).abs() < 1e-12);
        assert!((hohmann.period.unwrap() / 3600.0 - 10.55).abs() < 0.02);
    }

    #[test]
    fn degenerate_orbits() {
        let r = 10_000e3;
        // Vertical fall from rest: the highest point is the start.
        let fall = at(r, 0.0, 0.0);
        assert!((fall.eccentricity - 1.0).abs() < 1e-12);
        assert!((fall.periapsis + R).abs() < 1e-3);
        assert!((fall.apoapsis.unwrap() - (r - R)).abs() < 1e-3);
        // Around the escape velocity.
        let escape = circular(r) * 2.0_f64.sqrt();
        for factor in [1.0 - 1e-12, 1.0, 1.0 + 1e-12, 1.5] {
            let o = at(r, 0.0, escape * factor);
            assert!(o.apoapsis.is_none() && o.period.is_none(), "{factor}: {o:?}");
            assert!((o.periapsis - (r - R)).abs() < 1.0 || factor > 1.1, "{factor}: {o:?}");
            assert!(o.eccentricity.is_finite() && o.periapsis.is_finite());
        }
        let near = at(r, 0.0, escape * 0.999);
        assert!(near.apoapsis.unwrap().is_finite() && near.eccentricity < 1.0);
        let radial = at(r, 2.0 * escape, 0.0);
        assert!(radial.apoapsis.is_none() && (radial.periapsis + R).abs() < 1e-3);
    }

    /// The figures agree with the orbit flown numerically.
    #[test]
    fn matches_flown_orbit() {
        let t = from_date(2035, 3, 1);
        let body = Body::Earth.state(t);
        let r = R + 800e3;
        let start = State {
            t,
            pos: body.pos + Vec3::new(r, 0.0, 0.0),
            vel: body.vel + Vec3::new(300.0, circular(r) * 1.15, 500.0),
        };
        let orbit = around(Body::Earth, start);
        let (mut low, mut high) = (f64::INFINITY, 0.0_f64);
        let mut s = start;
        let period = orbit.period.unwrap();
        for _ in 0..period as u32 {
            s = dopri5(s, s.t + 1.0, Tolerance::default(), gravity, |_| {});
            let altitude = (s.pos - Body::Earth.position(s.t)).length() - R;
            low = low.min(altitude);
            high = high.max(altitude);
        }
        assert!((low - orbit.periapsis).abs() < 2e3, "{low} {}", orbit.periapsis);
        assert!((high - orbit.apoapsis.unwrap()).abs() < 2e3, "{high} {orbit:?}");
    }

    /// One period later the body really is almost back where it was.
    #[test]
    fn periods_close_the_orbit() {
        let t = from_date(2035, 9, 10);
        for body in Body::ALL.into_iter().filter(|&b| b != Body::Sun) {
            let around = |s| match body {
                Body::Moon => body.position(s) - Body::Earth.position(s),
                _ => body.position(s),
            };
            let gap = (around(t + period(body).unwrap()) - around(t)).length();
            let limit = if body == Body::Moon { 1e-2 } else { 1e-3 };
            assert!(gap < limit * around(t).length(), "{body:?}: {gap:e}");
        }
        assert_eq!(period(Body::Sun), None);
    }
}
