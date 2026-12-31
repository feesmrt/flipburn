//! The defence as part of a [`Voyage`]: when swarms are due and allowed, the alarm, time warp,
//! hits and the end of the ship, the player's actions and the practice of the learning mode.
//!
//! While something is flying, ship and swarm are advanced tick by tick; otherwise the ship flies
//! as ever and at most stops at the tick at which a swarm is due.

use super::{DRILL_AMMUNITION, Defence, DrillReport, Env, Event, Frequency, Gunner, HULL, swarm};
use crate::{Crash, Voyage, fleet::design, flight::Phase, station::Site};
use lang::Text;
use sim::{Body, Mode, Obstacle, Vec3, clock::TICKS_PER_SECOND, docking};
use std::sync::Arc;

/// Scheduled swarms only come further than this from the surface of every planet, and so from
/// every station, m.
pub const SWARM_DISTANCE: f64 = 1e8;
/// A practice alarm needs this much distance from the hatch to every station, m.
pub const PRACTICE_DISTANCE: f64 = 1e4;
/// A swarm that is due at a bad moment is tried again after this many ticks (one minute).
const LATER: u64 = 60 * TICKS_PER_SECOND as u64;

/// Hint: a swarm is here.
pub const ALARM_HINT: Text = Text::new("Asteroidenalarm!", "Asteroid alarm!");
/// Hint: a rock has struck.
pub const HIT_HINT: Text = Text::new("Treffer am Rumpf", "Hull hit");
/// Hint: the swarm has passed.
pub const OVER_HINT: Text = Text::new("Schwarm vorbei", "The swarm has passed");
/// Hint: no rounds left.
pub const EMPTY_HINT: Text = Text::new("Munition verschossen", "Out of ammunition");
/// Hint: no practice alarm here and now.
pub const NO_PRACTICE_HINT: Text = Text::new(
    "Probealarm nur im freien Flug, fern von Stationen",
    "Practice alarm only in free flight away from stations",
);

impl Voyage {
    /// Guns, hull and swarm.
    pub fn defence(&self) -> &Defence {
        &self.defence
    }

    /// Switches scheduled swarms on; without this call there are none. The game passes the
    /// player's setting.
    pub fn set_swarms(&mut self, frequency: Frequency) {
        self.defence.frequency = frequency;
    }

    /// Whether the guns are at the player's command: not after a crash, and in the learning mode
    /// only once the chapter about them is done ([`crate::Systems::guns`]).
    pub fn armed(&self) -> bool {
        self.crash.is_none() && (!self.learning() || self.systems.is_some_and(|s| s.guns))
    }

    /// Switches the automatic defence on or off.
    pub fn toggle_automatic(&mut self) {
        if self.armed() {
            self.defence.set_automatic(!self.defence.automatic);
        }
    }

    /// Chooses the next rock in the order of urgency, or the one before.
    pub fn select_next_rock(&mut self, back: bool) {
        if self.armed() {
            self.defence.select_next(back);
        }
    }

    /// Chooses the rock with this id, as a click on its mark does.
    pub fn select_rock(&mut self, rock: u32) {
        if self.armed() {
            self.defence.select(rock);
        }
    }

    /// The fire key, every frame: whether it is held.
    pub fn set_fire(&mut self, held: bool) {
        self.defence.set_fire(held && self.armed());
    }

    /// Sparks, breaking rocks and hits since the last call.
    pub fn take_defence_events(&mut self) -> Vec<Event> {
        self.defence.take_events()
    }

    /// Calls a swarm now, in free flight away from stations; otherwise a hint and `false`.
    pub fn practice_alarm(&mut self) -> bool {
        if self.crash.is_some() || self.learning() {
            return false;
        }
        let (ship, attitude) = self.render_state();
        let near = Site::ALL.iter().any(|&site| {
            docking::distance(self.ship_id(), &self.station(site), ship, attitude)
                < PRACTICE_DISTANCE
        });
        let busy = self.vessel.docking().is_some()
            || self.departing()
            || self.is_replanning()
            || self.defence.running();
        if near || busy {
            self.show_hint(NO_PRACTICE_HINT);
            return false;
        }
        self.defence.practice += 1;
        let seed = swarm::seed(&[self.leg_seed(), self.defence.practice]);
        let now = self.clock.ticks();
        // Nothing has moved the swarm clock while there was nothing to move.
        self.defence.idle(now, false);
        self.alarm(seed, now);
        true
    }

    /// The practice of the learning mode: a small swarm that crosses the view, and the ship never
    /// explodes. A `gunner` takes the guns. It ends by itself; [`Voyage::take_drill_report`] then
    /// tells how it went. Only in the learning mode; `number` picks the swarm.
    pub fn start_drill(&mut self, number: u64, gunner: Option<Arc<dyn Gunner>>) {
        if !self.learning() || self.crash.is_some() {
            return;
        }
        let defence = &mut self.defence;
        defence.clear();
        (defence.drill, defence.hull, defence.ammunition) = (true, HULL, DRILL_AMMUNITION);
        (defence.automatic, defence.fire) = (true, false);
        defence.set_gunner(gunner);
        defence.practice = number;
        defence.report = None;
        defence.record = Default::default();
        let now = self.clock.ticks();
        self.defence.idle(now, false);
        let seed = swarm::seed(&[number]);
        self.defence.drill_thrust = swarm::drill_thrust(seed);
        self.alarm(seed, now);
    }

    /// How the practice went that ended since the last call, if one did.
    pub fn take_drill_report(&mut self) -> Option<DrillReport> {
        self.defence.take_report()
    }

    /// Ends the practice: rocks gone, hull whole.
    pub fn stop_drill(&mut self) {
        if !self.defence.drill {
            return;
        }
        let defence = &mut self.defence;
        defence.clear();
        defence.set_gunner(None);
        let rounds = design(defence.ship).ammunition;
        (defence.drill, defence.hull, defence.ammunition) = (false, HULL, rounds);
        defence.automatic = true;
    }

    /// What tells this leg apart from all others.
    fn leg_seed(&self) -> u64 {
        swarm::seed(&[self.origin.plan.start.t.to_bits(), self.defence.schedule.leg])
    }

    /// A swarm appears at tick `tick`, where clock and ship are.
    fn alarm(&mut self, seed: u64, tick: u64) {
        self.hold_warp_at_one();
        let thrust = self.defence_thrust();
        let attitude = self.vessel.render_state(tick).1;
        self.defence.start_swarm(seed, tick, thrust, attitude);
        self.prediction_age = None;
        self.show_hint(ALARM_HINT);
    }

    /// The acceleration the swarm feels: that of the ship, in a practice the pretended one.
    fn defence_thrust(&self) -> Vec3 {
        if self.defence.drill { self.defence.drill_thrust } else { self.vessel.thrust_ahead() }
    }

    fn hold_warp_at_one(&mut self) {
        while self.clock.warp() > 1 {
            self.clock.slower();
        }
    }

    /// While a swarm is around, time runs at 1x.
    pub(crate) fn hold_for_swarm(&mut self) {
        if self.defence.running() {
            self.hold_warp_at_one();
        }
    }

    /// Makes the list of due ticks for this leg, once per leg and setting.
    fn plan_swarms(&mut self) {
        let frequency = self.defence.frequency;
        if frequency == Frequency::Off {
            (self.defence.schedule.planned, self.defence.schedule.due) = (None, Vec::new());
            return;
        }
        if self.defence.schedule.planned == Some(frequency) || self.learning() {
            return;
        }
        let epoch = self.clock.time() - self.clock.elapsed();
        let plan = &self.flight.plan;
        let tick = |t: f64| ((t - epoch).max(0.0) * f64::from(TICKS_PER_SECOND)).ceil() as u64;
        let [(boost, _), (flip, _), (end, _)] = plan.phases();
        let windows = [(tick(plan.start.t), tick(boost)), (tick(flip), tick(end))];
        let mut due = swarm::due(self.leg_seed(), frequency, windows);
        // What lies behind is over.
        let now = self.defence.tick;
        due.retain(|&t| t > now);
        (self.defence.schedule.planned, self.defence.schedule.due) = (Some(frequency), due);
    }

    /// Whether a scheduled swarm may come at `tick`, where the ship is.
    pub(super) fn swarm_allowed(&self, tick: u64) -> bool {
        let (ship, _) = self.vessel.render_state(tick);
        let flying = self.mode() == Mode::Autopilot
            && self.vessel.docking().is_none()
            && self.vessel.ship().propellant > 0.0
            && matches!(self.flight.phase(ship.t), Phase::Boost | Phase::Brake)
            && ship.t >= self.flight.plan.start.t;
        flying
            && Body::ALL.into_iter().filter(|&b| b != Body::Sun).all(|body| {
                (ship.pos - body.position(ship.t)).length() - body.radius() > SWARM_DISTANCE
            })
    }

    /// Flies the ship to the clock, with whatever is around it.
    pub(crate) fn fly_defended(&mut self) {
        // No guns at a station, none in the learning mode outside its practice.
        if self.defence.active()
            && (self.vessel.docking().is_some() || (self.learning() && !self.defence.drill))
        {
            self.defence.clear();
        }
        self.plan_swarms();
        let stopped = |v: &Self| v.vessel.impact().is_some() || v.vessel.departed();
        loop {
            let target = self.clock.ticks();
            if self.defence.active() {
                if self.defence.tick >= target || stopped(self) || self.crash.is_some() {
                    break;
                }
                self.defended_tick();
                continue;
            }
            let due = self.defence.schedule.due.first().copied().filter(|&t| t <= target);
            let Some(due) = due else {
                self.fly_to(target);
                // An impact holds the clock at its tick later on.
                let served = self.vessel.secured();
                self.defence.idle(target, served);
                break;
            };
            self.fly_to(due);
            if stopped(self) {
                break;
            }
            let served = self.vessel.secured();
            self.defence.idle(due, served);
            if self.swarm_allowed(due) {
                self.defence.schedule.due.remove(0);
                let seed = swarm::seed(&[self.leg_seed(), due]);
                // The clock stops exactly there, whatever the frame was.
                let limit = self.clock.snapshot().limit;
                self.clock.stop_at(due);
                self.clock.set_limit(limit.map(|l| l as f64 / f64::from(TICKS_PER_SECOND)));
                self.alarm(seed, due);
                break;
            }
            // Later, if the leg still goes on then.
            let later = due + LATER;
            let epoch = self.clock.time() - self.clock.elapsed();
            let time = epoch + later as f64 / f64::from(TICKS_PER_SECOND);
            self.defence.schedule.due.remove(0);
            if time < self.flight.plan.phases()[2].0 {
                let due = &mut self.defence.schedule.due;
                let at = due.partition_point(|&t| t < later);
                due.insert(at, later);
            }
        }
    }

    /// One tick of ship and swarm.
    fn defended_tick(&mut self) {
        let tick = self.defence.tick + 1;
        let env = Env {
            thrust: self.defence_thrust(),
            from: self.vessel.render_state(tick - 1).1,
            to: self.vessel.render_state(tick).1,
        };
        self.fly_to(tick);
        let out = self.defence.tick(env);
        if out.empty {
            self.show_hint(EMPTY_HINT);
        }
        if out.over {
            self.show_hint(OVER_HINT);
        }
        if out.strike.is_some() {
            self.show_hint(HIT_HINT);
            self.defence.record.hit();
        }
        // The ship of the learning mode never explodes: its practice just ends.
        if self.defence.drill {
            if out.over || self.defence.hull == 0 {
                let fired = DRILL_AMMUNITION - self.defence.ammunition;
                let report = self.defence.record.report(self.defence.hull, fired);
                self.defence.report = Some(report);
                self.stop_drill();
            }
            return;
        }
        let Some(strike) = out.strike else { return };
        if self.defence.hull > 0 {
            return;
        }
        self.wreck(
            Crash {
                obstacle: Obstacle::Rock,
                velocity: strike.velocity,
                normal: Vec3::ZERO,
                since: 0.0,
            },
            tick,
        );
    }
}
