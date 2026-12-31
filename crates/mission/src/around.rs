//! A way round a body that stands in the path of a plan: the same flight, leaning to the side
//! during the first half of the boost ([`sim::autopilot::Plan::tilt`]) and solved again, so that
//! it arrives where and as it should. Planets and asteroids are gone round; the Sun stays a
//! refusal. Everything here is a function of the plan and the goal alone.

use crate::Flight;
use sim::{
    Body, State, Vec3,
    autopilot::{Plan, sidestep},
};

/// Tangents of the angles by which a plan is made to lean, the smallest first.
const TILTS: [f64; 4] = [0.02, 0.05, 0.12, 0.3];

/// The body, other than the Sun, that the flight passes too closely: its safe distance are
/// 1.05 radii from the centre, as in [`Flight::warnings`].
pub(crate) fn obstacle(flight: &Flight) -> Option<Body> {
    flight.warnings().into_iter().find(|w| w.body != Body::Sun).map(|w| w.body)
}

/// The first leaning plan that keeps clear of all bodies but the Sun: to either side of the
/// boost, above and below it, by ever more. `goal` is the state wanted at the time of arrival.
pub(crate) fn go_around(flight: &Flight, goal: impl Fn(f64) -> State) -> Option<Flight> {
    let plan: Plan = flight.plan;
    let along = plan.boost.normalize();
    let mut side = along.cross(Vec3::Z);
    if side.length() < 1e-6 {
        side = along.cross(Vec3::new(1.0, 0.0, 0.0));
    }
    let side = side.normalize();
    let up = along.cross(side);
    TILTS.into_iter().find_map(|lean| {
        [side, -side, up, -up].into_iter().find_map(|to| {
            let plan = sidestep(&plan, &goal, to * lean).ok()?;
            let round = Flight::from_plan(flight.config, plan).ok()?;
            obstacle(&round).is_none().then(|| round.aimed(flight.target()))
        })
    })
}

/// The flight itself, or if it passes a body too closely a way round it where one is found.
pub(crate) fn clear(flight: Flight, goal: impl Fn(f64) -> State) -> Flight {
    if obstacle(&flight).is_none() {
        return flight;
    }
    go_around(&flight, goal).unwrap_or(flight)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Destination, FlightConfig, closest};
    use sim::{G0, autopilot::Target, autopilot::flip_and_burn, time::from_date};

    /// A straight path from one side of a body to the other leads through it; the way found
    /// keeps clear of it and ends as exactly as before. The same every time.
    #[test]
    fn a_path_through_a_planet_goes_around() {
        let date = from_date(2035, 9, 10);
        for body in [Body::Mars, Body::Earth, Body::Ceres] {
            let center = body.state(date);
            let x = Vec3::new(1.0, 0.0, 0.0);
            // At rest beside the body, close to the line through its middle.
            let off = Vec3::new(0.0, 0.05 * body.radius(), 0.0);
            let start = State { t: date, pos: center.pos - x * 1e9 + off, vel: center.vel };
            let target = Target { body, offset: x * 1e9 + off, velocity: Vec3::ZERO };
            let goal = |t| target.state(t);
            let plan = flip_and_burn(start, &target, G0, 120.0).unwrap();
            let config = FlightConfig { date, g: 1.0, destination: Destination::Planet(body) };
            let flight = Flight::from_plan(config, plan).unwrap().aimed(target);
            assert_eq!(obstacle(&flight), Some(body), "the test needs a path through {body:?}");

            let round = clear(flight.clone(), goal);
            assert_ne!(round.plan.tilt, Vec3::ZERO, "{body:?}");
            assert_eq!(obstacle(&round), None, "{body:?}");
            assert!(closest(round.track.states(), body) > 1.05 * body.radius(), "{body:?}");
            let end = round.track.end();
            assert!((end.pos - goal(end.t).pos).length() < 10.0, "{body:?}");
            assert!((end.vel - goal(end.t).vel).length() < 0.01, "{body:?}");
            assert_eq!(clear(flight, goal).plan.tilt, round.plan.tilt);
        }
    }
}
