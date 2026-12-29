//! Independent cross-checks of the orientation: axial tilt against the orbit,
//! known rotation periods, position of the Sun over the Earth and the locked
//! rotation of the Moon. The reference values do not come from the IAU
//! formulas.

use sim::{Body, Vec3, attitude::angle_between, time::DAY, time::from_date};

/// Direction in the body-fixed frame as (longitude, latitude) in degrees.
fn lon_lat(body: Body, t: f64, ecliptic: Vec3) -> (f64, f64) {
    let v = body.orientation(t).inverse().rotate(ecliptic.normalize());
    (v.y.atan2(v.x).to_degrees(), v.z.asin().to_degrees())
}

/// Instantaneous axis of rotation (angular velocity) and angle after `dt`.
fn spin(body: Body, t: f64, dt: f64) -> (Vec3, f64) {
    let q = body.orientation(t + dt) * body.orientation(t).inverse();
    let sign = if q.w < 0.0 { -1.0 } else { 1.0 };
    let v = Vec3::new(q.x, q.y, q.z) * sign;
    (v.normalize(), 2.0 * v.length().atan2(q.w.abs()))
}

fn orbit_normal(body: Body, t: f64) -> Vec3 {
    let s = body.state(t);
    s.pos.cross(s.vel).normalize()
}

#[test]
fn axes_are_tilted_like_the_real_ones() {
    // Obliquity between sense of rotation and orbit normal (NASA fact sheets).
    let known = [
        (Body::Mercury, 0.03, 0.1),
        (Body::Venus, 177.36, 0.1),
        (Body::Earth, 23.44, 0.05),
        (Body::Mars, 25.19, 0.1),
        (Body::Jupiter, 3.13, 0.1),
        (Body::Saturn, 26.73, 0.1),
        (Body::Uranus, 97.77, 0.1),
        (Body::Neptune, 28.32, 0.3),
    ];
    for (body, tilt, tolerance) in known {
        let (axis, _) = spin(body, 0.0, 60.0);
        let measured = angle_between(axis, orbit_normal(body, 0.0)).to_degrees();
        assert!((measured - tilt).abs() < tolerance, "{body:?}: {measured}");
    }
    // The Sun is tilted 7.25° to the ecliptic.
    let (axis, _) = spin(Body::Sun, 0.0, 60.0);
    assert!((angle_between(axis, Vec3::Z).to_degrees() - 7.25).abs() < 0.05);
    // The direction of the equinox: the Earth's axis tilts towards ecliptic
    // longitude 90°.
    let pole = Body::Earth.orientation(0.0).rotate(Vec3::Z);
    assert!(pole.y > 0.39 && pole.x.abs() < 1e-3, "{pole:?}");
}

#[test]
fn one_sidereal_period_is_one_turn() {
    const HOUR: f64 = 3600.0;
    let known = [
        (Body::Sun, 25.38 * DAY),
        (Body::Mercury, 58.646 * DAY),
        (Body::Venus, 243.02 * DAY),
        (Body::Earth, 86_164.09),
        (Body::Mars, 24.622_96 * HOUR),
        (Body::Jupiter, 9.925 * HOUR),
        (Body::Saturn, 10.656 * HOUR),
        (Body::Uranus, 17.24 * HOUR),
        (Body::Neptune, 15.966 * HOUR),
    ];
    let t = from_date(2035, 9, 10);
    for (body, period) in known {
        // A tenth per step stays unambiguously below 180°.
        let (_, angle) = spin(body, t, 0.1 * period);
        let measured = period * 36.0 / angle.to_degrees();
        assert!((measured / period - 1.0).abs() < 2e-4, "{body:?}: {measured} {period}");
    }
}

#[test]
fn the_sun_stands_where_it_should_over_the_earth() {
    let subsolar = |t: f64| lon_lat(Body::Earth, t, -Body::Earth.position(t));
    let hour = 3600.0;
    // March equinox 2000: March 20, 07:35 UTC, the Sun above the equator.
    let equinox = from_date(2000, 3, 20) + 7.0 * hour + 35.0 * 60.0;
    let (lon, lat) = subsolar(equinox);
    assert!(lat.abs() < 0.05, "{lat}");
    // 07:35 UTC plus the equation of time of -7.4 min: noon at 68° east.
    assert!((lon - 68.1).abs() < 0.6, "{lon}");
    // At 12:00 UTC the Sun stands near longitude 0, offset by the equation of
    // time (minutes, apparent minus mean solar time; 4 min = 1°).
    for (y, m, d, eot) in [
        (2000, 2, 11, -14.2),
        (2000, 5, 14, 3.7),
        (2000, 7, 26, -6.5),
        (2000, 11, 3, 16.4),
        (2035, 2, 11, -14.2),
        (2035, 11, 3, 16.4),
    ] {
        let (lon, _) = subsolar(from_date(y, m, d) + 12.0 * hour);
        assert!((lon + eot / 4.0).abs() < 0.6, "{y}-{m}-{d}: {lon}");
    }
    // Solstices.
    let (_, june) = subsolar(from_date(2035, 6, 21) + 12.0 * hour);
    let (_, december) = subsolar(from_date(2035, 12, 22));
    assert!((june - 23.43).abs() < 0.05 && (december + 23.43).abs() < 0.05, "{june} {december}");
}

/// The Moon always shows the Earth the same side. In its frame (+X towards the
/// mean direction of the Earth) the direction to the Earth only varies by the
/// libration: in longitude by the eccentricity of the orbit (2e = 6.3°, in
/// reality with perturbations up to 7.9°), in latitude by the inclination of
/// orbit plus axis (6.7°). The Moon's orbit in `sim` is just the ellipse, so
/// tighter bounds suffice.
#[test]
fn the_moon_keeps_one_face_to_the_earth() {
    let (mut east, mut north) = (0.0_f64, 0.0_f64);
    let (mut lon_sum, mut n) = (0.0, 0);
    let mut t = from_date(2000, 1, 1);
    while t < from_date(2050, 1, 1) {
        let (lon, lat) = lon_lat(Body::Moon, t, Body::Earth.position(t) - Body::Moon.position(t));
        east = east.max(lon.abs());
        north = north.max(lat.abs());
        lon_sum += lon;
        n += 1;
        t += 0.7 * DAY;
    }
    assert!((5.5..7.5).contains(&east), "longitude up to {east}°");
    assert!((6.0..7.2).contains(&north), "latitude up to {north}°");
    assert!((lon_sum / f64::from(n)).abs() < 0.5);
}

#[test]
fn orientation_depends_only_on_the_time() {
    for body in Body::ALL {
        let t = from_date(2049, 6, 1);
        let q = body.orientation(t);
        assert_eq!(q, body.orientation(t));
        let n = q.w * q.w + q.x * q.x + q.y * q.y + q.z * q.z;
        assert!((n - 1.0).abs() < 1e-12);
        // Right-handed: east is pole cross prime meridian.
        let [x, y, z] =
            [Vec3::new(1.0, 0.0, 0.0), Vec3::new(0.0, 1.0, 0.0), Vec3::Z].map(|v| q.rotate(v));
        assert!((z.cross(x) - y).length() < 1e-12);
    }
}
