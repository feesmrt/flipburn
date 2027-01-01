//! A flight planned by the autopilot from the Earth to a planet, or one further leg of a journey
//! ([`crate::leg`]): its configuration, plan, track,
//! warnings and phases. Positions are heliocentric in the ecliptic frame (m), times are seconds
//! since J2000. The plan itself comes from [`sim::autopilot`]; landing is left out, a flight ends
//! on a circular parking orbit.

use crate::{Destination, around};
use lang::t;
use sim::{
    AU, Body, G0, State, Track, Vec3,
    autopilot::{PLAN_MARGIN, Plan, PlanError, Target, flip_and_burn, flip_and_burn_near},
    time::from_date,
};

/// Start orbit around the Earth (geostationary radius) in m.
pub const START_RADIUS: f64 = 42_164e3;
/// Duration of the flip manoeuvre in s.
pub const FLIP_TIME: f64 = 120.0;
/// Radius of the parking orbit around the planet in m, on which a flight to the planet itself ends.
/// `None` if the body is no destination. A station has its own radius ([`Site::orbit_radius`]).
pub fn parking_radius(body: Body) -> Option<f64> {
    match body {
        // Measured by the ignored test `parking_orbit_scan` in `leg`.
        Body::Earth => Some(20_000e3),
        Body::Mars => Some(12_000e3),
        // Newton's method misses lower orbits on many dates.
        Body::Venus => Some(40_000e3),
        Body::Mercury => Some(20_000e3),
        // Low orbits around the asteroids, well below their stations and above one and a half
        // radii; see `parking_orbit_scan` in `leg`.
        Body::Ceres => Some(900e3),
        Body::Vesta => Some(500e3),
        Body::Pallas => Some(500e3),
        Body::Hygiea => Some(400e3),
        // About the orbit of Callisto.
        Body::Jupiter => Some(1_882_700e3),
        _ => None,
    }
}

/// Validity of the orbital elements: 1800 to the end of 2049.
pub fn date_in_range(t: f64) -> bool {
    (from_date(1800, 1, 1)..from_date(2050, 1, 1)).contains(&t)
}

/// What a flight is planned from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FlightConfig {
    /// Launch in seconds since J2000.
    pub date: f64,
    /// Thrust in multiples of [`G0`].
    pub g: f64,
    /// Planet or station to fly to, one of [`DESTINATIONS`](crate::DESTINATIONS).
    pub destination: Destination,
}

/// The stage of a flight.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// Accelerating towards the destination.
    Boost,
    /// Turning round, engine off.
    Flip,
    /// Decelerating.
    Brake,
    /// The plan is complete.
    Arrived,
}

impl Phase {
    /// Short name in the current language.
    pub fn label(self) -> &'static str {
        match self {
            Self::Boost => t!("Schub", "Boost"),
            Self::Flip => t!("Wende", "Flip"),
            Self::Brake => t!("Bremsen", "Braking"),
            Self::Arrived => t!("Ankunft", "Arrival"),
        }
    }
}

/// The trajectory passes too close to a body.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Warning {
    /// The body in question.
    pub body: Body,
    /// Smallest distance from its centre in m.
    pub distance: f64,
}

/// Pieces per integration step in the search for the smallest distance.
const CLOSEST_SUBDIVISIONS: u32 = 8;

/// A planned flight with its trajectory.
#[derive(Clone, Debug)]
pub struct Flight {
    /// What it was planned from.
    pub config: FlightConfig,
    /// The autopilot's plan.
    pub plan: Plan,
    /// The integrated trajectory of the plan.
    pub track: Track,
    /// Where the plan ends; see [`Flight::target`].
    pub(crate) target: Target,
    pub(crate) warnings: Vec<Warning>,
}

impl Flight {
    /// Plan for the steerable ship: with [`PLAN_MARGIN`] of the thrust, the rest is left to the
    /// control loop.
    pub fn new(config: FlightConfig) -> Result<Self, PlanError> {
        Self::with_margin(config, PLAN_MARGIN)
    }

    /// Plans with the share `margin` of `config.g`.
    ///
    /// `InvalidInput` also if launch or arrival lie outside [`date_in_range`] or the body is no
    /// destination of a flight from the Earth.
    pub fn with_margin(config: FlightConfig, margin: f64) -> Result<Self, PlanError> {
        let radius = config.destination.orbit_radius().ok_or(PlanError::InvalidInput)?;
        if !date_in_range(config.date) || config.destination.body() == Body::Earth {
            return Err(PlanError::InvalidInput);
        }
        let (start, target) = orbits(config, radius);
        let accel = margin * (config.g * G0);
        // Close to a planet the usual search misses some dates.
        let plan = flip_and_burn(start, &target, accel, FLIP_TIME)
            .or_else(|_| flip_and_burn_near(start, &target, accel, FLIP_TIME))?;
        Ok(around::clear(Self::from_plan(config, plan)?, |t| target.state(t)))
    }

    /// A flight for a finished plan, e.g. after replanning.
    pub fn from_plan(config: FlightConfig, plan: Plan) -> Result<Self, PlanError> {
        Self::from_track(config, plan, Track::from_plan(&plan))
    }

    /// Like [`Flight::from_plan`] with the trajectory already computed.
    pub(crate) fn from_track(
        config: FlightConfig,
        plan: Plan,
        track: Track,
    ) -> Result<Self, PlanError> {
        if !date_in_range(track.end().t) {
            return Err(PlanError::InvalidInput);
        }
        let warnings = find_warnings(&track);
        let target = orbit_target(config);
        Ok(Self { config, plan, track, target, warnings })
    }

    /// The Sun below 0.2 AU, other bodies below 1.05 radii. Computed when planning.
    pub fn warnings(&self) -> Vec<Warning> {
        self.warnings.clone()
    }

    /// The state aimed for on the parking orbit: the point that follows from the configuration,
    /// after replanning possibly another one ([`Flight::aimed`]).
    pub fn target(&self) -> Target {
        self.target
    }

    /// The same flight with a plan that ends at `target`.
    pub(crate) fn aimed(self, target: Target) -> Self {
        Self { target, ..self }
    }

    /// The phase at time `t` (s since J2000).
    pub fn phase(&self, t: f64) -> Phase {
        let [(boost, _), (flip, _), (end, _)] = self.plan.phases();
        match t {
            t if t < boost => Phase::Boost,
            t if t < flip => Phase::Flip,
            t if t < end => Phase::Brake,
            _ => Phase::Arrived,
        }
    }

    /// The trajectory flown until `t` and the rest from `t` on. Both contain the ship's position,
    /// and every step is divided into `subdivisions` pieces so that the long steps do not show as
    /// corners.
    pub fn path(&self, t: f64, subdivisions: u32) -> (Vec<Vec3>, Vec<Vec3>) {
        let ship: State = self.track.sample(t);
        let mut flown = vec![self.track.start().pos];
        let mut remaining = vec![ship.pos];
        for s in times(&self.track, subdivisions).skip(1) {
            let part = if s < ship.t { &mut flown } else { &mut remaining };
            if s != ship.t {
                part.push(self.track.sample(s).pos);
            }
        }
        flown.push(ship.pos);
        (flown, remaining)
    }
}

/// The point of the parking orbit that follows from the configuration.
pub(crate) fn orbit_target(config: FlightConfig) -> Target {
    // The destination has already been checked.
    let radius = config.destination.orbit_radius().unwrap_or_default();
    orbits(config, radius).1
}

/// The start and every step divided into `subdivisions` pieces.
fn times(track: &Track, subdivisions: u32) -> impl Iterator<Item = f64> {
    let n = subdivisions.max(1);
    let steps = track.states().windows(2).flat_map(move |w| {
        (1..=n).map(move |k| {
            if k == n { w[1].t } else { w[0].t + (w[1].t - w[0].t) * f64::from(k) / f64::from(n) }
        })
    });
    std::iter::once(track.start().t).chain(steps)
}

/// Smallest distance of the trajectory from the body's centre. Between two points the relative
/// motion is taken to be a straight line.
pub fn closest(track: &[State], body: Body) -> f64 {
    let rel: Vec<Vec3> = track.iter().map(|s| s.pos - body.position(s.t)).collect();
    rel.windows(2)
        .map(|w| {
            let d = w[1] - w[0];
            let k = (-w[0].dot(d) / d.dot(d).max(f64::MIN_POSITIVE)).clamp(0.0, 1.0);
            (w[0] + d * k).length()
        })
        .fold(f64::INFINITY, f64::min)
}

fn find_warnings(track: &Track) -> Vec<Warning> {
    let states: Vec<State> = times(track, CLOSEST_SUBDIVISIONS).map(|t| track.sample(t)).collect();
    Body::ALL
        .into_iter()
        .filter_map(|body| {
            let limit = if body == Body::Sun {
                0.2 * AU
            } else {
                // An uneven asteroid reaches farther out than its mean radius.
                (1.05 * body.radius()).max(1.02 * body.max_radius())
            };
            let distance = closest(&states, body);
            (distance < limit).then_some(Warning { body, distance })
        })
        .collect()
}

/// Start and target points lie sideways to the direction of flight, so that the trajectory does not
/// lead through one of the planets.
pub(crate) fn orbits(config: FlightConfig, radius: f64) -> (State, Target) {
    let FlightConfig { date, destination, .. } = config;
    let destination = destination.body();
    let mut side = (destination.position(date) - Body::Earth.position(date)).cross(Vec3::Z);
    // For the Earth itself any side will do.
    if destination == Body::Earth {
        side = Vec3::new(1.0, 0.0, 0.0);
    }
    let start = Target::circular_orbit(Body::Earth, START_RADIUS, side, Vec3::Z).state(date);
    (start, Target::circular_orbit(destination, radius, side, Vec3::Z))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::DESTINATIONS;
    use sim::time::DAY;

    fn config(date: f64, body: Body) -> FlightConfig {
        FlightConfig { date, g: 0.3, destination: Destination::usual(body) }
    }

    #[test]
    fn all_destinations_arrive() {
        for to in DESTINATIONS.into_iter().filter(|d| d.body() != Body::Earth) {
            let f = Flight::new(FlightConfig {
                destination: to,
                ..config(from_date(2035, 9, 10), Body::Mars)
            })
            .unwrap();
            let goal = f.target().state(f.track.end().t);
            assert!((f.track.end().pos - goal.pos).length() < 10.0, "{to:?}");
            assert!((f.track.end().vel - goal.vel).length() < 0.01, "{to:?}");
        }
    }

    #[test]
    fn rejects_bad_dates_and_destinations() {
        let err = |date, body| Flight::new(config(date, body)).err();
        let bad = Some(PlanError::InvalidInput);
        assert_eq!(err(from_date(2050, 1, 1), Body::Mars), bad);
        assert_eq!(err(from_date(1799, 12, 31), Body::Mars), bad);
        assert_eq!(err(f64::NAN, Body::Mars), bad);
        // The launch is still valid, the arrival no longer.
        assert_eq!(err(from_date(2049, 12, 31), Body::Mars), bad);
        assert_eq!(err(from_date(2035, 9, 10), Body::Earth), bad);
    }

    #[test]
    fn closest_between_samples() {
        let state = |t, x| State { t, pos: Vec3::new(x, 3.0, 4.0), vel: Vec3::ZERO };
        // The nearest point lies between the samples.
        let track = [state(0.0, -10.0), state(1.0, 30.0)];
        assert!((closest(&track, Body::Sun) - 5.0).abs() < 1e-12);
        assert_eq!(closest(&track[..1], Body::Sun), f64::INFINITY);
    }

    #[test]
    fn warns_close_to_the_sun() {
        let near = Flight::new(config(from_date(2036, 9, 1), Body::Mars)).unwrap();
        let [w] = near.warnings()[..] else { panic!("{:?}", near.warnings()) };
        assert_eq!(w.body, Body::Sun);
        assert!(w.distance < 0.2 * AU);
        // Cross-check: sampled more densely, the same distance comes out.
        let dense: Vec<State> = times(&near.track, 256).map(|t| near.track.sample(t)).collect();
        assert!((closest(&dense, Body::Sun) - w.distance).abs() < 1e-4 * w.distance);
        let far = Flight::new(config(from_date(2035, 9, 10), Body::Mars)).unwrap();
        assert!(far.warnings().is_empty(), "{:?}", far.warnings());
    }

    #[test]
    fn phases_and_path() {
        let f = Flight::new(config(from_date(2035, 9, 10), Body::Mars)).unwrap();
        let [(boost, _), (flip, _), (end, _)] = f.plan.phases();
        assert_eq!(f.phase(f.plan.start.t), Phase::Boost);
        assert_eq!(f.phase(boost), Phase::Flip);
        assert_eq!(f.phase(flip), Phase::Brake);
        assert_eq!(f.phase(end), Phase::Arrived);
        assert_eq!(Phase::Brake.label(), "Bremsen");

        let nodes = f.track.states().len();
        let start = f.plan.start.t;
        for t in [start, start + DAY, boost, end, end + DAY] {
            let ship = f.track.sample(t).pos;
            let (flown, remaining) = f.path(t, 4);
            assert_eq!(flown.last(), Some(&ship));
            assert_eq!(remaining.first(), Some(&ship));
            assert_eq!(flown[0], f.plan.start.pos);
            assert_eq!(*remaining.last().unwrap(), f.track.end().pos);
            assert!(flown.len() + remaining.len() > 4 * (nodes - 1));
        }
    }
}
