//! Ein Flug von der Erde zu einem Planeten.

use lang::t;
use sim::{
    AU, Body, G0, State, Track, Vec3,
    autopilot::{PLAN_MARGIN, Plan, PlanError, Target, flip_and_burn},
    time::from_date,
};

/// Startbahn um die Erde (geostationärer Radius) in m.
pub const START_RADIUS: f64 = 42_164e3;
/// Dauer des Wendemanövers in s.
pub const FLIP_TIME: f64 = 120.0;
/// Ziele, für die der Autopilot bei 0,3 g im Datumsscan immer eine Bahn fand
/// (261 Startdaten, alle 3 Tage ab 2035).
pub const DESTINATIONS: [Body; 4] = [Body::Mars, Body::Venus, Body::Mercury, Body::Jupiter];

/// Radius der Parkbahn am Ziel in m. `None`, wenn der Körper kein Ziel ist.
pub fn parking_radius(body: Body) -> Option<f64> {
    match body {
        Body::Mars => Some(20_428e3),
        // Niedrigere Bahnen verfehlt das Newton-Verfahren bei vielen Daten.
        Body::Venus => Some(40_000e3),
        Body::Mercury => Some(20_000e3),
        // Etwa die Bahn von Kallisto.
        Body::Jupiter => Some(1_882_700e3),
        _ => None,
    }
}

/// Gültigkeit der Bahnelemente: 1800 bis Ende 2049.
pub fn date_in_range(t: f64) -> bool {
    (from_date(1800, 1, 1)..from_date(2050, 1, 1)).contains(&t)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FlightConfig {
    /// Start in Sekunden seit J2000.
    pub date: f64,
    /// Schub in Vielfachen von [`G0`].
    pub g: f64,
    pub destination: Body,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Boost,
    Flip,
    Brake,
    Arrived,
}

impl Phase {
    pub fn label(self) -> &'static str {
        match self {
            Self::Boost => t!("Schub", "Boost"),
            Self::Flip => t!("Wende", "Flip"),
            Self::Brake => t!("Bremsen", "Braking"),
            Self::Arrived => t!("Ankunft", "Arrival"),
        }
    }
}

/// Die Bahn führt zu nah an einem Körper vorbei.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Warning {
    pub body: Body,
    /// Kleinster Abstand zum Mittelpunkt in m.
    pub distance: f64,
}

/// Stücke je Integrationsschritt bei der Suche nach dem kleinsten Abstand.
const CLOSEST_SUBDIVISIONS: u32 = 8;

#[derive(Clone, Debug)]
pub struct Flight {
    pub config: FlightConfig,
    pub plan: Plan,
    pub track: Track,
    pub(crate) warnings: Vec<Warning>,
}

impl Flight {
    /// Plan für das steuerbare Schiff: mit [`PLAN_MARGIN`] des Schubs, der
    /// Rest bleibt der Regelung.
    pub fn new(config: FlightConfig) -> Result<Self, PlanError> {
        Self::with_margin(config, PLAN_MARGIN)
    }

    /// Plant mit dem Anteil `margin` von `config.g`.
    ///
    /// `InvalidInput` auch dann, wenn Start oder Ankunft außerhalb von
    /// [`date_in_range`] liegen oder der Körper kein Ziel ist.
    pub fn with_margin(config: FlightConfig, margin: f64) -> Result<Self, PlanError> {
        let radius = parking_radius(config.destination).ok_or(PlanError::InvalidInput)?;
        if !date_in_range(config.date) {
            return Err(PlanError::InvalidInput);
        }
        let (start, target) = orbits(config, radius);
        let plan = flip_and_burn(start, &target, margin * (config.g * G0), FLIP_TIME)?;
        Self::from_plan(config, plan)
    }

    /// Flug zu einem fertigen Plan, z. B. nach einer Neuplanung.
    pub fn from_plan(config: FlightConfig, plan: Plan) -> Result<Self, PlanError> {
        Self::from_track(config, plan, Track::from_plan(&plan))
    }

    /// Wie [`Flight::from_plan`] mit schon gerechneter Bahn.
    pub(crate) fn from_track(
        config: FlightConfig,
        plan: Plan,
        track: Track,
    ) -> Result<Self, PlanError> {
        if !date_in_range(track.end().t) {
            return Err(PlanError::InvalidInput);
        }
        let warnings = find_warnings(&track);
        Ok(Self { config, plan, track, warnings })
    }

    /// Sonne unter 0,2 AE, andere Körper unter 1,05 Radien. Beim Planen
    /// berechnet.
    pub fn warnings(&self) -> Vec<Warning> {
        self.warnings.clone()
    }

    /// Der angepeilte Zustand auf der Parkbahn.
    pub fn target(&self) -> Target {
        // `new` hat das Ziel schon geprüft.
        let radius = parking_radius(self.config.destination).unwrap_or_default();
        orbits(self.config, radius).1
    }

    pub fn phase(&self, t: f64) -> Phase {
        let [(boost, _), (flip, _), (end, _)] = self.plan.phases();
        match t {
            t if t < boost => Phase::Boost,
            t if t < flip => Phase::Flip,
            t if t < end => Phase::Brake,
            _ => Phase::Arrived,
        }
    }

    /// Geflogene und restliche Bahn bis bzw. ab `t`. Beide enthalten den
    /// Schiffsort und jeden Schritt in `subdivisions` Stücke geteilt, damit
    /// die langen Schritte nicht als Ecken erscheinen.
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

/// Start und jeder Schritt in `subdivisions` Stücke geteilt.
fn times(track: &Track, subdivisions: u32) -> impl Iterator<Item = f64> {
    let n = subdivisions.max(1);
    let steps = track.states().windows(2).flat_map(move |w| {
        (1..=n).map(move |k| {
            if k == n { w[1].t } else { w[0].t + (w[1].t - w[0].t) * f64::from(k) / f64::from(n) }
        })
    });
    std::iter::once(track.start().t).chain(steps)
}

/// Kleinster Abstand zum Körper. Zwischen zwei Bahnpunkten wird die relative
/// Bewegung als geradlinig angenommen.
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
            let limit = if body == Body::Sun { 0.2 * AU } else { 1.05 * body.radius() };
            let distance = closest(&states, body);
            (distance < limit).then_some(Warning { body, distance })
        })
        .collect()
}

/// Start- und Zielpunkt liegen seitlich zur Flugrichtung, damit die Bahn nicht
/// durch einen der Planeten führt.
fn orbits(config: FlightConfig, radius: f64) -> (State, Target) {
    let FlightConfig { date, destination, .. } = config;
    let side = (destination.position(date) - Body::Earth.position(date)).cross(Vec3::Z);
    let start = Target::circular_orbit(Body::Earth, START_RADIUS, side, Vec3::Z).state(date);
    (start, Target::circular_orbit(destination, radius, side, Vec3::Z))
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim::time::DAY;

    fn config(date: f64, destination: Body) -> FlightConfig {
        FlightConfig { date, g: 0.3, destination }
    }

    #[test]
    fn all_destinations_arrive() {
        for body in DESTINATIONS {
            let f = Flight::new(config(from_date(2035, 9, 10), body)).unwrap();
            let goal = f.target().state(f.track.end().t);
            assert!((f.track.end().pos - goal.pos).length() < 10.0, "{body:?}");
            assert!((f.track.end().vel - goal.vel).length() < 0.01, "{body:?}");
        }
    }

    #[test]
    fn rejects_bad_dates_and_destinations() {
        let err = |date, body| Flight::new(config(date, body)).err();
        let bad = Some(PlanError::InvalidInput);
        assert_eq!(err(from_date(2050, 1, 1), Body::Mars), bad);
        assert_eq!(err(from_date(1799, 12, 31), Body::Mars), bad);
        assert_eq!(err(f64::NAN, Body::Mars), bad);
        // Start noch gültig, Ankunft nicht mehr.
        assert_eq!(err(from_date(2049, 12, 31), Body::Mars), bad);
        assert_eq!(err(from_date(2035, 9, 10), Body::Earth), bad);
    }

    #[test]
    fn closest_between_samples() {
        let state = |t, x| State { t, pos: Vec3::new(x, 3.0, 4.0), vel: Vec3::ZERO };
        // Der nächste Punkt liegt zwischen den Stützstellen.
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
        // Gegenprobe: dichter abgetastet kommt derselbe Abstand heraus.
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
