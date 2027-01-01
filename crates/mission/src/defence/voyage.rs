//! The defence as part of a [`Voyage`]: when swarms are due and allowed, the alarm, time warp,
//! hits and the end of the ship, the player's actions and the practice of the learning mode.
//!
//! While something is flying, ship and swarm are advanced tick by tick; otherwise the ship flies
//! as ever and at most stops at the tick at which a swarm is due.

use super::{DRILL_AMMUNITION, Defence, DrillReport, Env, Event, Frequency, Gunner, swarm};
use crate::{Crash, Voyage, flight::Phase, station::Site};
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
/// Hint: the story has no automatic defence yet.
pub const NO_AUTOMATIC_HINT: Text =
    Text::new("Automatik erst mit dem Abwehrprogramm", "Automatic only with the defence program");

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

    /// Whether the guns are at the player's command: not after a crash and not in the prologue.
    /// In the free game after it they are so by hand from the start, except in a practice, which
    /// is the program's until the defence is there ([`Voyage::defended`]).
    pub fn armed(&self) -> bool {
        let by_hand = self.stage != crate::Stage::Outage && !self.defence.drill;
        self.crash.is_none() && (by_hand || self.defended())
    }

    /// Whether the guns can work by themselves: always in the free flight, in the story once the
    /// chapter about them is done ([`crate::Systems::guns`]) or the defence is bought.
    pub fn defended(&self) -> bool {
        let solved = self.systems.is_some_and(|s| s.guns);
        !self.story() || solved || self.bought(crate::trade::Program::Defence)
    }

    /// Switches the automatic defence on or off; a hint if there is none yet.
    pub fn toggle_automatic(&mut self) {
        if !self.armed() {
            return;
        }
        if self.defended() {
            self.defence.set_automatic(!self.defence.automatic);
        } else {
            self.show_hint(NO_AUTOMATIC_HINT);
        }
    }

    /// Chooses the next rock in the order of urgency, or the one before.
    pub fn select_next_rock(&mut self, back: bool) {
        if self.crash.is_none() && self.in_field() && !self.defence.running() {
            self.select_next_boulder(back);
        } else if self.armed() {
            self.defence.select_next(back);
        }
    }

    /// Chooses the rock with this id, as a click on its mark does; in a field also a piece, and
    /// there a second click lets go of it.
    pub fn select_rock(&mut self, rock: u32) {
        if self.crash.is_none() && self.in_field() && !self.defence.running() {
            if self.field_pick() == Some(rock) {
                self.unpick_in_field();
            } else {
                self.pick_in_field(rock);
            }
        } else if self.armed() {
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

    /// Calls a swarm now, in free flight away from stations; otherwise a hint and `false`. With
    /// programs there are only the harmless practices ([`Voyage::start_drill`]).
    pub fn practice_alarm(&mut self) -> bool {
        if self.crash.is_some() || self.story() {
            return false;
        }
        let (ship, attitude) = self.render_state();
        let near = self.mining.running()
            || Site::ALL.iter().any(|&site| {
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
    /// tells how it went. Hull, rounds, automatic and gunner are afterwards what they were
    /// before. Only with programs ([`Voyage::story`]); `number` picks the swarm. `false` if it
    /// cannot run now: docking or a real swarm.
    pub fn start_drill(&mut self, number: u64, gunner: Option<Arc<dyn Gunner>>) -> bool {
        let real = self.defence.running() && !self.defence.drill;
        if !self.story()
            || self.crash.is_some()
            || self.vessel.docking().is_some()
            || self.departing()
            || real
            || self.in_field()
            || self.trying_beam()
        {
            return false;
        }
        self.defence.start_drill(number, gunner);
        let now = self.clock.ticks();
        self.defence.idle(now, false);
        let seed = swarm::seed(&[number]);
        self.defence.drill_thrust = swarm::drill_thrust(seed);
        self.alarm(seed, now);
        true
    }

    /// Puts the player's program behind the guns, or takes it away. Handing over the same one
    /// again changes nothing, so it may be done every frame. A practice keeps its own.
    pub fn set_gunner(&mut self, gunner: Option<Arc<dyn Gunner>>) {
        if !self.defence.drill {
            self.defence.set_gunner(gunner);
        }
    }

    /// The player's program behind the guns has crashed: the automatic defence goes off and the
    /// guns are the player's. `true` if it was on.
    pub fn gunner_failed(&mut self) -> bool {
        let on = self.defence.automatic && !self.defence.drill;
        if on {
            self.defence.set_automatic(false);
        }
        on
    }

    /// How the practice went that ended since the last call, if one did.
    pub fn take_drill_report(&mut self) -> Option<DrillReport> {
        self.defence.take_report()
    }

    /// Ends the practice: rocks gone, hull and rounds as before.
    pub fn stop_drill(&mut self) {
        if !self.defence.drill {
            return;
        }
        self.defence.end_drill();
        // Swarms that fell due during the practice come later.
        let now = self.defence.tick;
        for due in &mut self.defence.schedule.due {
            if *due <= now {
                *due = now + LATER;
            }
        }
        self.defence.schedule.due.sort_unstable();
    }

    /// What tells this leg apart from all others.
    fn leg_seed(&self) -> u64 {
        swarm::seed(&[self.origin.plan.start.t.to_bits(), self.defence.schedule.leg])
    }

    /// A swarm appears at tick `tick`, where clock and ship are.
    fn alarm(&mut self, seed: u64, tick: u64) {
        self.hold_warp_at_one();
        // Real rocks end an exercise.
        if !self.defence.drill {
            self.stop_exercise();
        }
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
        // Whoever cannot defend the ship yet gets no swarms.
        let defenceless = self.stage == crate::Stage::Open && !self.defended();
        if frequency == Frequency::Off || defenceless {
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
        let planned = [(tick(plan.start.t), tick(boost)), (tick(flip), tick(end))];
        // The own autopilot has no plan: its flight is guessed at the start.
        let windows = self.own_windows().map_or(planned, |w| w.0);
        let mut due = swarm::due(self.leg_seed(), frequency, windows);
        // What lies behind is over.
        let now = self.defence.tick;
        due.retain(|&t| t > now);
        (self.defence.schedule.planned, self.defence.schedule.due) = (Some(frequency), due);
    }

    /// Whether a scheduled swarm may come at `tick`, where the ship is.
    pub(super) fn swarm_allowed(&self, tick: u64) -> bool {
        let (ship, _) = self.vessel.render_state(tick);
        let burning = match self.mode() {
            Mode::Autopilot => {
                matches!(self.flight.phase(ship.t), Phase::Boost | Phase::Brake)
                    && ship.t >= self.flight.plan.start.t
            }
            Mode::Program => self.vessel.main_engine() > 0.0,
            _ => false,
        };
        let flying =
            burning && self.vessel.docking().is_none() && self.vessel.ship().propellant > 0.0;
        flying
            && Body::ALL.into_iter().filter(|&b| b != Body::Sun).all(|body| {
                (ship.pos - body.position(ship.t)).length() - body.radius() > SWARM_DISTANCE
            })
    }

    /// Flies the ship to the clock, with whatever is around it.
    pub(crate) fn fly_defended(&mut self) {
        // A practice ends at a station.
        if self.defence.drill && self.vessel.docking().is_some() {
            self.stop_drill();
        }
        // No guns at a station, none in the learning mode outside its practice.
        if self.defence.active()
            && (self.vessel.docking().is_some() || (self.learning() && !self.defence.drill))
        {
            self.defence.clear();
        }
        self.plan_swarms();
        let stopped = |v: &Self| v.vessel.impact().is_some() || v.vessel.departed();
        self.find_field();
        self.hold_for_field();
        loop {
            let mut target = self.clock.ticks();
            // The captain looks at its order at its own ticks, wherever the frame ends. A ship
            // that has left its port holds the clock first.
            let captain = self.captain.due().filter(|&n| n <= target);
            if let Some(next) = captain {
                let reached = if self.defence.active() || self.mining.running() {
                    self.defence.tick_now() >= next
                } else {
                    self.vessel.ticks() + self.vessel.step_ticks() > next
                };
                if reached && !stopped(self) && self.crash.is_none() {
                    self.captain_look(next);
                    if self.is_replanning() {
                        break;
                    }
                    continue;
                }
                target = next;
            }
            if self.mining.running() && !self.defence.active() {
                if stopped(self) || self.crash.is_some() {
                    break;
                }
                if self.defence.tick_now() >= target {
                    // The captain's tick is reached before the end of the frame.
                    if captain.is_some() {
                        continue;
                    }
                    break;
                }
                self.mining_tick();
                continue;
            }
            if self.defence.active() {
                if stopped(self) || self.crash.is_some() {
                    break;
                }
                if self.defence.tick >= target {
                    if captain.is_some() {
                        continue;
                    }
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
                if captain.is_some() && !stopped(self) {
                    self.captain_look(target);
                    if self.is_replanning() {
                        break;
                    }
                    continue;
                }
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
            let arrival = self.own_windows().map_or(self.flight.plan.phases()[2].0, |w| w.1);
            if time < arrival {
                let due = &mut self.defence.schedule.due;
                let at = due.partition_point(|&t| t < later);
                due.insert(at, later);
            }
        }
    }

    /// One tick of ship and swarm.
    fn defended_tick(&mut self) {
        // The rocks of a swarm are never the reference.
        if self.field_pick().is_some() {
            if let Some(active) = &mut self.mining.active {
                active.pick = None;
            }
            self.lose_pick();
        }
        self.sync_reference();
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
