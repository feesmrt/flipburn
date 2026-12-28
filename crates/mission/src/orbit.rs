//! Bahnlinien für die Karte und die Daten der Bahn um einen Körper.

use sim::{Body, State, Vec3, time::DAY};

/// Oskulierende Keplerbahn um einen Körper.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Orbit {
    /// Jetzige Höhe über der Oberfläche in m.
    pub altitude: f64,
    /// Höhe des tiefsten Bahnpunkts in m, unter der Oberfläche negativ.
    pub periapsis: f64,
    /// Höhe des höchsten Bahnpunkts; `None` auf einer Fluchtbahn.
    pub apoapsis: Option<f64>,
    /// Umlaufzeit in s; `None` auf einer Fluchtbahn.
    pub period: Option<f64>,
    pub eccentricity: f64,
}

/// Bahn aus Ort und Geschwindigkeit relativ zum Körpermittelpunkt.
pub fn osculating(pos: Vec3, vel: Vec3, mu: f64, radius: f64) -> Orbit {
    let r = pos.length();
    let speed = vel.dot(vel);
    // Exzentrizitätsvektor: auch bei fast kreisförmiger Bahn genau.
    let e = ((pos * (speed - mu / r) - vel * pos.dot(vel)) * (1.0 / mu)).length();
    let h = pos.cross(vel);
    let low = h.dot(h) / mu / (1.0 + e);
    let energy = 0.5 * speed - mu / r;
    // Knapp unter null ist praktisch eine Parabel.
    let a = (energy < -1e-9 * mu / r).then(|| -0.5 * mu / energy);
    Orbit {
        altitude: r - radius,
        periapsis: low - radius,
        apoapsis: a.map(|a| a * (1.0 + e) - radius),
        period: a.map(|a| std::f64::consts::TAU * (a * a * a / mu).sqrt()),
        eccentricity: e,
    }
}

/// Bahn des Schiffs um `body`.
pub fn around(body: Body, ship: State) -> Orbit {
    let center = body.state(ship.t);
    osculating(ship.pos - center.pos, ship.vel - center.vel, body.mu(), body.radius())
}

/// Umlaufzeit in s aus der Rate der mittleren Länge in den Bahnelementen.
/// `None` für die Sonne.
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
    };
    Some(days * DAY)
}

/// Ein voller Umlauf in `n` Strecken ab dem Ort zur Zeit `t`, geschlossen
/// (`n + 1` Punkte). Der Mond läuft um die Erde an ihrem Ort zur Zeit `t`.
/// Leer für die Sonne.
pub fn orbit_points(body: Body, t: f64, n: usize) -> Vec<Vec3> {
    let Some(period) = period(body) else { return Vec::new() };
    let n = n.max(3);
    let first = body.position(t);
    let mut points = vec![first];
    points.extend((1..n).map(|i| {
        let s = t + period * i as f64 / n as f64;
        match body {
            Body::Moon => Body::Earth.position(t) + (body.position(s) - Body::Earth.position(s)),
            _ => body.position(s),
        }
    }));
    points.push(first);
    points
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
        // Geostationär: ein Sterntag.
        let geo = at(42_164e3, 0.0, circular(42_164e3));
        assert!((geo.period.unwrap() / 3600.0 - 23.93).abs() < 0.01, "{geo:?}");
        assert!(geo.eccentricity < 1e-12);
        assert!((geo.periapsis - geo.altitude).abs() < 1e-3);
        assert!((geo.apoapsis.unwrap() - geo.altitude).abs() < 1e-3);
        // ISS in 420 km: 92,9 Minuten.
        let iss = at(R + 420e3, 0.0, circular(R + 420e3));
        assert!((iss.period.unwrap() / 60.0 - 92.9).abs() < 0.2, "{iss:?}");
        // Hohmann von 300 km nach geostationär, am tiefsten Punkt.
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
        // Senkrechter Fall aus der Ruhe: höchster Punkt ist der Start.
        let fall = at(r, 0.0, 0.0);
        assert!((fall.eccentricity - 1.0).abs() < 1e-12);
        assert!((fall.periapsis + R).abs() < 1e-3);
        assert!((fall.apoapsis.unwrap() - (r - R)).abs() < 1e-3);
        // Rund um die Fluchtgeschwindigkeit.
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

    /// Die Kennwerte stimmen mit der numerisch geflogenen Bahn überein.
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

    #[test]
    fn orbits_start_at_body_and_close() {
        let t = from_date(2035, 9, 10);
        for body in Body::ALL {
            let points = orbit_points(body, t, 360);
            if body == Body::Sun {
                assert!(points.is_empty());
                continue;
            }
            assert_eq!(points.len(), 361);
            assert_eq!(points[0], body.position(t));
            assert_eq!(points[360], points[0]);
            // Ein Umlauf später steht der Körper wirklich wieder fast dort.
            let around = |s| match body {
                Body::Moon => body.position(s) - Body::Earth.position(s),
                _ => body.position(s),
            };
            let gap = (around(t + period(body).unwrap()) - around(t)).length();
            let limit = if body == Body::Moon { 1e-2 } else { 1e-3 };
            assert!(gap < limit * around(t).length(), "{body:?}: {gap:e}");
        }
    }
}
