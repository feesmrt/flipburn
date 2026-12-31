//! Handing the ship over after a jump: the running journey goes on from the new place.

use crate::{Voyage, trail::Trail, voyage::TRAIL_TICKS};
use sim::{ManualInput, Mode, Quat, State};

impl Voyage {
    /// The ship is at `to` with `attitude` at the tick `ticks` of the clock, without any thrust or
    /// rotation, and is flown by hand with attitude hold; from here on the journey goes on as ever.
    /// `to.t` is not used, the time follows from the ticks. `false`, and nothing changes, if the
    /// ship is destroyed or docked, or a plan is still being computed.
    ///
    /// The plan the ship had is void: nothing flies it on. A new flight is planned from the new
    /// place with [`Voyage::fly_there`] or [`Voyage::depart`].
    pub fn warp_jump(&mut self, ticks: u64, to: State, attitude: Quat) -> bool {
        if self.crash.is_some() || self.is_replanning() {
            return false;
        }
        self.clock.skip_to(ticks);
        let ticks = self.clock.ticks();
        if !self.vessel.jump(ticks, to.pos, to.vel, attitude) {
            return false;
        }
        self.vessel.set_mode(Mode::Manual);
        self.input = ManualInput { hold: true, ..ManualInput::default() };
        self.vessel.set_input(self.input);
        self.lever = None;
        self.trail = Trail::new(to.pos);
        self.next_trail = (ticks / TRAIL_TICKS + 1) * TRAIL_TICKS;
        self.plan_path.clear();
        self.plan_hit = None;
        self.coast_hit = None;
        self.probe = None;
        self.prediction.clear();
        self.prediction_age = None;
        self.disturbed = true;
        self.left_plan = true;
        self.legs.flown = true;
        self.sync_reference();
        self.activity = self.vessel.activity();
        true
    }
}
