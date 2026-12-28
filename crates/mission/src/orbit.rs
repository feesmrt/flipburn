//! Bahnlinien für die Karte.

use sim::{Body, Vec3, time::DAY};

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
    use sim::time::from_date;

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
