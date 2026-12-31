//! The flight preview by hand: where the unpowered path leads, when to brake for the destination
//! chosen with `Z`, and the orbit that results. The physics is `sim::preview`; here is when it is
//! shown, with what thrust, and the texts, made only when they are shown.
//!
//! It is computed with the preview of the path, four times a second, from the state of the ship and
//! the choices alone, and nothing of it reaches the flight.

use crate::{
    Voyage, hud,
    scene::{reference_body, soi_radius},
};
use lang::t;
use sim::{
    Body, G0, Mode, State,
    preview::{self, Approach, Braking, Goal, Refusal},
};

/// The highest point of the orbit that braking aims for, as a share of the sphere of influence.
/// A quarter is under a fifth of the Hill radius, where the Sun cannot pull an orbit apart, and
/// for the Earth inside the orbit of the Moon.
pub const LIMIT: f64 = 0.25;
/// Below this time in s the burn is due now.
pub const NOW: f64 = 30.0;
/// The nose this close (cosine of 20°) to retrograde counts as braking.
const ALONG: f64 = 0.94;
/// Heading this close (cosine of 25°) to the destination, prograde and retrograde mean it.
const HEADING: f64 = 0.9;

/// What the preview is computed for; a change computes it anew at once.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Key {
    body: Body,
    /// Acceleration of the shown burn in g.
    g: f64,
    /// The full acceleration in g.
    full: f64,
    /// The acceleration of a braking burn being flown, in m/s².
    burning: Option<f64>,
}

/// What flying on by hand leads to.
#[derive(Clone, Debug)]
pub struct Preview {
    /// The planet braked at; of a station, the one it orbits.
    pub body: Body,
    /// The unpowered path from the ship on, past the closest approach.
    pub coast: Vec<State>,
    /// The closest approach of that path.
    pub approach: Approach,
    /// The braking burn, or why there is none.
    pub plan: Result<Braking, Refusal>,
    /// Acceleration of the burn in g.
    pub g: f64,
    /// The throttle that gives it by hand, 0 to 1.
    pub throttle: f64,
    /// The burn is being flown: the plan counts from the present state.
    pub burning: bool,
}

impl Voyage {
    /// The preview, while the ship is flown by hand or coasts towards another body.
    pub fn preview(&self) -> Option<&Preview> {
        self.preview.as_ref().filter(|_| self.crash.is_none() && self.previewing())
    }

    /// Whether the preview works at all here: by hand, free, and in the learning mode only once
    /// the engine is repaired.
    fn previewing(&self) -> bool {
        matches!(self.mode(), Mode::Coast | Mode::Manual)
            && self.crash.is_none()
            && self.vessel.docking().is_none()
            && !self.departing()
            && !self.is_replanning()
            && (!self.learning() || self.systems.is_some_and(|s| s.repaired))
    }

    /// The body that prograde and retrograde, the speed and their marks refer to while no aid is
    /// on: that of the sphere of influence, and outside all of them the destination while the ship
    /// heads for it, so that retrograde brakes for it.
    pub(crate) fn course_body(&self, ship: State) -> Body {
        let around = reference_body(ship.pos, ship.t);
        let goal = self.pending.destination.body();
        if around != Body::Sun || !self.previewing() {
            return around;
        }
        let there = goal.state(ship.t);
        let (to, relative) = (there.pos - ship.pos, ship.vel - there.vel);
        if relative.dot(to) > HEADING * relative.length() * to.length() { goal } else { around }
    }

    /// The acceleration of the shown burn and the full one, in g.
    fn burn_g(&self) -> (f64, f64) {
        let full =
            if self.learning() { self.flight.config.g } else { self.ship_id().spec().thrust_g.1 };
        (self.pending.g.min(full), full)
    }

    /// What a preview would be computed for now; `None`: there is none, also not in an orbit
    /// around a body.
    pub(crate) fn preview_key(&self) -> Option<Key> {
        if !self.previewing() {
            return None;
        }
        let ship = self.vessel.state();
        let body = self.pending.destination.body();
        let accel = self.vessel.main_engine();
        let burning = (self.mode() == Mode::Manual && accel > 0.0)
            .then(|| (ship.vel - body.state(ship.t).vel).normalize())
            .filter(|&along| self.nose().dot(along) < -ALONG)
            .map(|_| accel);
        // In an orbit there is nothing to brake. A braking burn counts on until it has reached the
        // orbit it aims for.
        let around = reference_body(ship.pos, ship.t);
        if let Some(radius) = soi_radius(around) {
            let center = around.state(ship.t);
            let bound = preview::extent(ship.pos - center.pos, ship.vel - center.vel, around.mu());
            let still = burning.is_some() && around == body;
            if bound.is_some_and(|o| o.high < if still { LIMIT * radius } else { radius }) {
                return None;
            }
        }
        let (g, full) = self.burn_g();
        Some(Key { body, g, full, burning })
    }

    /// Computes the preview from the path just predicted; `None` without one.
    pub(crate) fn look_ahead(&self, key: Key) -> Option<Preview> {
        let Key { body, g, full, burning } = key;
        if self.prediction.is_empty() {
            return None;
        }
        let mut coast = self.prediction.clone();
        let sphere = soi_radius(body).unwrap_or(f64::INFINITY);
        let goal = Goal { body, limit: LIMIT * sphere, wide: sphere };
        // The path ends where it strikes something.
        let strike = if let Some(hit) = self.coast_hit {
            let at = preview::sample(&coast, hit.t);
            coast.retain(|s| s.t < hit.t);
            coast.push(State { t: hit.t, ..at });
            hit.obstacle.body()
        } else {
            preview::extend_coast(&mut coast, body, goal.limit)
        };
        let ship = *self.vessel.ship();
        let now = *coast.first()?;
        let approach = preview::closest_approach(&coast, body).unwrap_or(Approach {
            t: now.t,
            distance: (now.pos - body.position(now.t)).length(),
            speed: (now.vel - body.state(now.t).vel).length(),
            state: now,
            receding: true,
        });
        let present = |accel: f64| {
            preview::burn_now(self.vessel.state(), goal, accel, ship).and_then(Result::ok)
        };
        let flown = burning.and_then(|accel| Some((present(accel)?, accel / G0)));
        let (plan, g, burning) = match flown {
            Some((braking, g)) => (Ok(braking), g, true),
            None => {
                let plan = preview::braking(&coast, strike, goal, g * G0, full * G0, ship).or_else(
                    |why| {
                        // Just past the latest start it still works, with a higher orbit.
                        let late = matches!(why, Refusal::TooLate { .. });
                        late.then(|| present(g * G0)).flatten().ok_or(why)
                    },
                );
                // The pilot brakes harder than planned, too early to stop from now with that:
                // the burn still to come is then shown with this thrust.
                let harder = burning.filter(|&accel| plan.is_err() && accel > g * G0);
                let stronger = harder.and_then(|accel| {
                    let plan =
                        preview::braking(&coast, strike, goal, accel, full * G0, ship).ok()?;
                    Some((Ok(plan), accel / G0, false))
                });
                stronger.unwrap_or((plan, g, false))
            }
        };
        let throttle = (g / full).min(1.0);
        Some(Preview { body, coast, approach, plan, g, throttle, burning })
    }
}

impl Preview {
    /// The closest approach in one line: distance, relative speed, time left.
    pub fn approach_text(&self, now: f64) -> String {
        let (distance, speed) =
            (hud::distance(self.approach.distance), hud::speed(self.approach.speed));
        let left = hud::span((self.approach.t - now).max(0.0));
        format!("{distance} · {speed} · {left}")
    }

    /// "Bremsen in 6 h 12 min · 0,30 g", "Jetzt bremsen", or while braking when to cut the
    /// engine; `None` without a burn.
    pub fn burn_text(&self, now: f64) -> Option<String> {
        let burn = *self.plan.as_ref().ok()?.burns.first()?;
        let g = hud::grouped(self.g, 2);
        Some(if self.burning {
            let left = hud::span((burn.end - now).max(0.0));
            t!(format!("Brennschluss in {left}"), format!("Cut-off in {left}"))
        } else if burn.start - now <= NOW {
            t!(format!("Jetzt bremsen · {g} g"), format!("Brake now · {g} g"))
        } else {
            let left = hud::span(burn.start - now);
            t!(format!("Bremsen in {left} · {g} g"), format!("Brake in {left} · {g} g"))
        })
    }

    /// Why there is no burn, in the current language; `None` with one.
    pub fn refusal_text(&self) -> Option<String> {
        let why = *self.plan.as_ref().err()?;
        Some(match why {
            Refusal::TooLate { .. } => t!("Zu spät zum Bremsen", "Too late to brake").into(),
            Refusal::Propellant { .. } => {
                t!("Treibstoff reicht nicht", "Not enough propellant").into()
            }
            Refusal::TooFar { distance } => {
                let far = hud::distance(distance);
                t!(format!("Zu weit weg: {far}"), format!("Passes {far} away"))
            }
            Refusal::Hits(body) => {
                let name = hud::body_name(body);
                t!(format!("Trifft {name}"), format!("Hits {name}"))
            }
        })
    }

    /// What helps against the refusal, if something does.
    pub fn remedy_text(&self) -> Option<String> {
        match *self.plan.as_ref().err()? {
            Refusal::TooLate { full: true } => {
                Some(t!("Voller Schub reicht noch", "Full thrust would do").into())
            }
            Refusal::Propellant { missing } => {
                let tons = hud::grouped((missing / 1e3).ceil(), 0);
                Some(t!(format!("es fehlen {tons} t"), format!("{tons} t short")))
            }
            _ => None,
        }
    }

    /// Lowest and highest point of the resulting orbit, as heights.
    pub fn heights(&self) -> Option<[String; 2]> {
        let orbit = self.plan.as_ref().ok()?.orbit;
        Some([orbit.low, orbit.high].map(|r| hud::distance(r - self.body.radius())))
    }
}

#[cfg(test)]
mod tests;
