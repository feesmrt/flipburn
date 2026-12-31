//! Celestial bodies on analytic paths and their gravity field. Positions are
//! heliocentric ecliptic J2000 in m, time is seconds since J2000.
//!
//! Planets: approximate Keplerian elements of JPL, valid 1800 to 2050
//! (<https://ssd.jpl.nasa.gov/planets/approx_pos.html>); outside that range
//! nothing is checked. The error for the inner planets is of the order of
//! 10,000 km. What matters for the game is above all that paths and gravity
//! field fit each other. Moon: mean elements without perturbation terms, so
//! considerably coarser.
//!
//! The four large asteroids ([`Body::SMALL`]) run on two-body ellipses with the osculating
//! elements of JPL Horizons at 1 January 2038 (TDB), solutions JPL#48 (Ceres), 36 (Vesta),
//! 74 (Pallas) and 129 (Hygiea) of the Small-Body Database, whose GM and diameters are used too
//! (<https://ssd-api.jpl.nasa.gov/sbdb.api>). The disturbance by Jupiter is left out; 2028 to
//! 2050 the places are off by up to 3 million km (Ceres), 3.7 (Vesta), 7.2 (Pallas) and 11.4
//! (Hygiea), see `tests/asteroids.rs`.
//!
//! The paths are prescribed, the bodies do not pull on each other numerically.
//! The Sun stays at the origin, and [`gravity`] accounts for that with indirect
//! terms. Bodies are point masses: no oblateness, no other moons, only these four asteroids.
//!
//! An asteroid pulls so weakly that it is left out of the gravity where its pull is below
//! [`PULL_FLOOR`]: the full pull up to that distance, fading to nothing at twice of it. Its
//! indirect term (below 1e-12 m/s²) is left out altogether. Both depend on the place and the
//! time alone.

use crate::{AU, State, Vec3, time::DAY};
use std::cell::Cell;

/// The bodies of the simulation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Body {
    /// The Sun, at the origin.
    Sun,
    /// Mercury.
    Mercury,
    /// Venus.
    Venus,
    /// The Earth, offset from the Earth-Moon barycentre.
    Earth,
    /// The Earth's Moon.
    Moon,
    /// Mars.
    Mars,
    /// Jupiter.
    Jupiter,
    /// Saturn.
    Saturn,
    /// Uranus.
    Uranus,
    /// Neptune.
    Neptune,
    /// Ceres, the largest body of the asteroid belt.
    Ceres,
    /// Vesta.
    Vesta,
    /// Pallas.
    Pallas,
    /// Hygiea.
    Hygiea,
}

/// The acceleration in m/s² below which the pull of an asteroid does not count. At the distance
/// where it is reached (Ceres: 7.9 million km) it moves a ship by 4 m in a day.
pub const PULL_FLOOR: f64 = 1e-9;

/// Where [`positions_near`] puts an asteroid too far away to matter: further than any body is
/// ever seen.
pub const FAR_AWAY: Vec3 = Vec3::new(1e30, 0.0, 0.0);

/// No asteroid moves faster around the Sun than this, in m/s (Pallas at perihelion: 23 km/s).
const SMALL_SPEED: f64 = 30e3;

thread_local! {
    /// Time and place of each asteroid as last computed by [`positions_near`], by its number in
    /// [`Body::SMALL`]. It only saves work: whether a body is left out never depends on it.
    static SEEN: [Cell<(f64, Vec3)>; 4] =
        const { [const { Cell::new((f64::NAN, Vec3::ZERO)) }; 4] };
}

/// Mass of the Moon / (mass of Earth + mass of Moon).
const MOON_FRACTION: f64 = 1.0 / 82.300_57;

impl Body {
    /// All bodies, Sun first; the order of [`positions`].
    pub const ALL: [Self; 14] = [
        Self::Sun,
        Self::Mercury,
        Self::Venus,
        Self::Earth,
        Self::Moon,
        Self::Mars,
        Self::Jupiter,
        Self::Saturn,
        Self::Uranus,
        Self::Neptune,
        Self::Ceres,
        Self::Vesta,
        Self::Pallas,
        Self::Hygiea,
    ];

    /// The asteroids, the last ones of [`Body::ALL`].
    pub const SMALL: [Self; 4] = [Self::Ceres, Self::Vesta, Self::Pallas, Self::Hygiea];

    /// Whether it is an asteroid.
    pub fn is_small(self) -> bool {
        matches!(self, Self::Ceres | Self::Vesta | Self::Pallas | Self::Hygiea)
    }

    /// Gravitational parameter GM in m³/s².
    pub fn mu(self) -> f64 {
        match self {
            Self::Sun => 1.327_124_400_18e20,
            Self::Mercury => 2.203_2e13,
            Self::Venus => 3.248_59e14,
            Self::Earth => 3.986_004_418e14,
            Self::Moon => 4.904_869_5e12,
            Self::Mars => 4.282_837e13,
            Self::Jupiter => 1.266_865_34e17,
            Self::Saturn => 3.793_118_7e16,
            Self::Uranus => 5.793_939e15,
            Self::Neptune => 6.836_529e15,
            Self::Ceres => 6.262_84e10,
            Self::Vesta => 1.728_828_44e10,
            Self::Pallas => 1.363e10,
            Self::Hygiea => 7.0e9,
        }
    }

    /// Mean radius in m.
    pub fn radius(self) -> f64 {
        match self {
            Self::Sun => 6.957e8,
            Self::Mercury => 2.439_7e6,
            Self::Venus => 6.051_8e6,
            Self::Earth => 6.371_0e6,
            Self::Moon => 1.737_4e6,
            Self::Mars => 3.389_5e6,
            Self::Jupiter => 6.991_1e7,
            Self::Saturn => 5.823_2e7,
            Self::Uranus => 2.536_2e7,
            Self::Neptune => 2.462_2e7,
            Self::Ceres => 4.697e5,
            Self::Vesta => 2.613_85e5,
            Self::Pallas => 2.565e5,
            Self::Hygiea => 2.035_6e5,
        }
    }

    /// Heliocentric position in m at time `t` (seconds since J2000).
    pub fn position(self, t: f64) -> Vec3 {
        let cy = t / (36_525.0 * DAY);
        match self {
            Self::Sun => Vec3::ZERO,
            Self::Mercury => MERCURY.position(cy),
            Self::Venus => VENUS.position(cy),
            Self::Earth => EARTH_MOON.position(cy) - MOON.position(cy) * MOON_FRACTION,
            Self::Moon => EARTH_MOON.position(cy) + MOON.position(cy) * (1.0 - MOON_FRACTION),
            Self::Mars => MARS.position(cy),
            Self::Jupiter => JUPITER.position(cy),
            Self::Saturn => SATURN.position(cy),
            Self::Uranus => URANUS.position(cy),
            Self::Neptune => NEPTUNE.position(cy),
            Self::Ceres => CERES.position(t),
            Self::Vesta => VESTA.position(t),
            Self::Pallas => PALLAS.position(t),
            Self::Hygiea => HYGIEA.position(t),
        }
    }

    /// Position and velocity. The velocity is the central difference quotient
    /// over ±60 s and so fits exactly the prescribed path.
    pub fn state(self, t: f64) -> State {
        const H: f64 = 60.0;
        State {
            t,
            pos: self.position(t),
            vel: (self.position(t + H) - self.position(t - H)) * (0.5 / H),
        }
    }
}

/// Gravitational acceleration of all bodies in m/s² at the place `pos` at time
/// `t`.
///
/// The origin (the Sun) is itself accelerated by the planets. The indirect term
/// `-mu·r/|r|³` with the position `r` of each planet makes up for that. The
/// result is not defined at the centre of a body.
pub fn gravity(t: f64, pos: Vec3) -> Vec3 {
    gravity_from(&positions_near(t, pos), pos)
}

/// Positions of all bodies at time `t`, in the order of [`Body::ALL`].
pub fn positions(t: f64) -> [Vec3; Body::ALL.len()] {
    Body::ALL.map(|body| body.position(t))
}

/// [`positions`] as a ship at `pos` needs them: an asteroid so far from there that neither its
/// pull nor its surface or shadow counts stands at [`FAR_AWAY`], which saves computing it.
pub fn positions_near(t: f64, pos: Vec3) -> [Vec3; Body::ALL.len()] {
    let mut out = [FAR_AWAY; Body::ALL.len()];
    for (place, body) in out.iter_mut().zip(Body::ALL).take(PLANETS) {
        *place = body.position(t);
    }
    SEEN.with(|seen| {
        for ((place, body), seen) in out[PLANETS..].iter_mut().zip(Body::SMALL).zip(seen) {
            let (then, at) = seen.get();
            let limit = reach(body);
            // Too far even if it had come straight this way since it was last computed.
            let bound = limit + SMALL_SPEED * (t - then).abs();
            if (pos - at).dot(pos - at) > bound * bound {
                continue;
            }
            let at = body.position(t);
            seen.set((t, at));
            if (pos - at).dot(pos - at) <= limit * limit {
                *place = at;
            }
        }
    });
    out
}

/// The number of bodies before the asteroids in [`Body::ALL`].
const PLANETS: usize = Body::ALL.len() - Body::SMALL.len();

/// Beyond this distance in m an asteroid does not count: twice that at which its pull is
/// [`PULL_FLOOR`], `2·√(mu/PULL_FLOOR)`. Zero for the other bodies.
pub fn reach(body: Body) -> f64 {
    match body {
        Body::Ceres => 1.582_762e10,
        Body::Vesta => 8.315_837e9,
        Body::Pallas => 7.383_766e9,
        Body::Hygiea => 5.291_503e9,
        _ => 0.0,
    }
}

/// [`gravity`] from [`positions`] or [`positions_near`] already computed.
pub fn gravity_from(bodies: &[Vec3; Body::ALL.len()], pos: Vec3) -> Vec3 {
    let mut acc = Vec3::ZERO;
    for (body, b) in Body::ALL.into_iter().zip(*bodies).take(PLANETS) {
        acc += attraction(body.mu(), b - pos);
        if body != Body::Sun {
            acc += -attraction(body.mu(), b);
        }
    }
    for (body, &b) in Body::SMALL.into_iter().zip(&bodies[PLANETS..]) {
        if b != FAR_AWAY {
            acc += faint(body, b - pos);
        }
    }
    acc
}

/// The pull of an asteroid at the offset `d` as far as it counts, see [`PULL_FLOOR`]. No step
/// in it: the integrators would have to search for the edge.
pub(crate) fn faint(body: Body, d: Vec3) -> Vec3 {
    let limit = reach(body);
    let r2 = d.dot(d);
    if r2 >= limit * limit {
        return Vec3::ZERO;
    }
    // 1 up to half the reach, then smoothly down to 0.
    let x = (2.0 * r2.sqrt() / limit - 1.0).clamp(0.0, 1.0);
    attraction(body.mu(), d) * (1.0 - x * x * (3.0 - 2.0 * x))
}

/// Newtonian acceleration `mu·d/|d|³` towards a point mass at offset `d`.
fn attraction(mu: f64, d: Vec3) -> Vec3 {
    let r2 = d.dot(d);
    d * (mu / (r2 * r2.sqrt()))
}

/// Keplerian elements at J2000 and their change per Julian century: semi-major
/// axis a, eccentricity e, inclination I, mean longitude L, longitude of
/// perihelion, longitude of the ascending node (angles in degrees).
struct Elements {
    /// Metres per unit of the semi-major axis.
    unit: f64,
    base: [f64; 6],
    rate: [f64; 6],
}

impl Elements {
    /// Position relative to the central body, `cy` in Julian centuries since
    /// J2000.
    fn position(&self, cy: f64) -> Vec3 {
        // Argument of perihelion = longitude of perihelion - node; mean anomaly
        // = L - longitude of perihelion, brought to -180°..180°.
        let el = |i: usize| self.base[i] + self.rate[i] * cy;
        let (a, e) = (el(0) * self.unit, el(1));
        let (inc, node) = (el(2).to_radians(), el(5).to_radians());
        let arg = (el(4) - el(5)).to_radians();
        let mean = ((el(3) - el(4) + 180.0).rem_euclid(360.0) - 180.0).to_radians();

        on_ellipse(a, e, mean, arg, inc, node)
    }
}

/// The place on the ellipse with the Sun in its focus: semi-major axis `a` (m), eccentricity
/// `e`, mean anomaly, argument of perihelion, inclination and node in radians.
#[inline]
fn on_ellipse(a: f64, e: f64, mean: f64, arg: f64, inc: f64, node: f64) -> Vec3 {
    // Position in the orbital plane with +x to the perihelion, from the
    // eccentric anomaly.
    let ecc = solve_kepler(mean, e);
    let x = a * (ecc.cos() - e);
    let y = a * (1.0 - e * e).sqrt() * ecc.sin();

    // Rotate into the ecliptic: by the argument of perihelion, the
    // inclination and the node.
    let (sw, cw) = arg.sin_cos();
    let (so, co) = node.sin_cos();
    let (si, ci) = inc.sin_cos();
    Vec3::new(
        (cw * co - sw * so * ci) * x + (-sw * co - cw * so * ci) * y,
        (cw * so + sw * co * ci) * x + (-sw * so + cw * co * ci) * y,
        sw * si * x + cw * si * y,
    )
}

/// Solves Kepler's equation `M = E - e·sin E` for the eccentric anomaly with
/// Newton's method.
fn solve_kepler(mean: f64, e: f64) -> f64 {
    let mut ecc = mean + e * mean.sin();
    for _ in 0..20 {
        let step = (ecc - e * ecc.sin() - mean) / (1.0 - e * ecc.cos());
        ecc -= step;
        if step.abs() < 1e-15 {
            break;
        }
    }
    ecc
}

const MERCURY: Elements = Elements {
    unit: AU,
    base: [0.38709927, 0.20563593, 7.00497902, 252.25032350, 77.45779628, 48.33076593],
    rate: [0.00000037, 0.00001906, -0.00594749, 149472.67411175, 0.16047689, -0.12534081],
};
const VENUS: Elements = Elements {
    unit: AU,
    base: [0.72333566, 0.00677672, 3.39467605, 181.97909950, 131.60246718, 76.67984255],
    rate: [0.00000390, -0.00004107, -0.00078890, 58517.81538729, 0.00268329, -0.27769418],
};
const EARTH_MOON: Elements = Elements {
    unit: AU,
    base: [1.00000261, 0.01671123, -0.00001531, 100.46457166, 102.93768193, 0.0],
    rate: [0.00000562, -0.00004392, -0.01294668, 35999.37244981, 0.32327364, 0.0],
};
const MARS: Elements = Elements {
    unit: AU,
    base: [1.52371034, 0.09339410, 1.84969142, -4.55343205, -23.94362959, 49.55953891],
    rate: [0.00001847, 0.00007882, -0.00813131, 19140.30268499, 0.44441088, -0.29257343],
};
const JUPITER: Elements = Elements {
    unit: AU,
    base: [5.20288700, 0.04838624, 1.30439695, 34.39644051, 14.72847983, 100.47390909],
    rate: [-0.00011607, -0.00013253, -0.00183714, 3034.74612775, 0.21252668, 0.20469106],
};
const SATURN: Elements = Elements {
    unit: AU,
    base: [9.53667594, 0.05386179, 2.48599187, 49.95424423, 92.59887831, 113.66242448],
    rate: [-0.00125060, -0.00050991, 0.00193609, 1222.49362201, -0.41897216, -0.28867794],
};
const URANUS: Elements = Elements {
    unit: AU,
    base: [19.18916464, 0.04725744, 0.77263783, 313.23810451, 170.95427630, 74.01692503],
    rate: [-0.00196176, -0.00004397, -0.00242939, 428.48202785, 0.40805281, 0.04240589],
};
const NEPTUNE: Elements = Elements {
    unit: AU,
    base: [30.06992276, 0.00859048, 1.77004347, -55.12002969, 44.96476227, 131.78422574],
    rate: [0.00026291, 0.00005105, 0.00035372, 218.45945325, -0.32241464, -0.00508664],
};
/// Geocentric orbit of the Moon, mean elements; a in km.
const MOON: Elements = Elements {
    unit: 1e3,
    base: [384_400.0, 0.0549, 5.145, 218.316, 83.353, 125.045],
    rate: [0.0, 0.0, 0.0, 481_267.881, 4_069.014, -1_934.136],
};

/// Osculating elements of an asteroid: semi-major axis in m, eccentricity, inclination,
/// longitude of the ascending node, argument of perihelion, mean anomaly (degrees, ecliptic
/// J2000) and mean motion (degrees per day) at the Julian date `epoch` (TDB).
struct Ellipse {
    epoch: f64,
    a: f64,
    e: f64,
    inclination: f64,
    node: f64,
    argument: f64,
    mean: f64,
    motion: f64,
}

/// Julian date of J2000.
const J2000: f64 = 2_451_545.0;

impl Ellipse {
    /// Heliocentric position at `t` seconds since J2000.
    fn position(&self, t: f64) -> Vec3 {
        let days = t / DAY - (self.epoch - J2000);
        let mean =
            ((self.mean + self.motion * days + 180.0).rem_euclid(360.0) - 180.0).to_radians();
        on_ellipse(
            self.a,
            self.e,
            mean,
            self.argument.to_radians(),
            self.inclination.to_radians(),
            self.node.to_radians(),
        )
    }
}
/// (1) Ceres.
const CERES: Ellipse = Ellipse {
    epoch: 2_465_424.5,
    a: 4.140577e+11,
    e: 0.075541614,
    inclination: 10.5949578,
    node: 79.9436648,
    argument: 74.4437620,
    mean: 97.8188281,
    motion: 0.2140428975,
};
/// (4) Vesta.
const VESTA: Ellipse = Ellipse {
    epoch: 2_465_424.5,
    a: 3.531625e+11,
    e: 0.090557057,
    inclination: 7.1401558,
    node: 103.5970267,
    argument: 150.7459757,
    mean: 149.3185311,
    motion: 0.2717254500,
};
/// (2) Pallas.
const PALLAS: Ellipse = Ellipse {
    epoch: 2_465_424.5,
    a: 4.144629e+11,
    e: 0.230096864,
    inclination: 34.9053722,
    node: 172.8370873,
    argument: 310.3498920,
    mean: 78.3508331,
    motion: 0.2137291302,
};
/// (10) Hygiea.
const HYGIEA: Ellipse = Ellipse {
    epoch: 2_465_424.5,
    a: 4.717003e+11,
    e: 0.100085202,
    inclination: 3.8457789,
    node: 282.4590896,
    argument: 319.2663828,
    mean: 270.2628224,
    motion: 0.1760325630,
};
