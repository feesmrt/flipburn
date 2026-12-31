//! The map as a saving mode: when the game draws less, when it slows down, when it gives the
//! memory of the ship view back and when the clock must wait for the models to return. The game
//! only carries out what [`Saver`] says; nothing here touches the flight itself.

/// So long after the last input the map still draws at the full rate, in s.
pub const REST: f64 = 1.5;
/// So long on the map until models, textures and sky are freed, in s.
pub const FREE: f64 = 30.0;
/// Time between two pictures of a resting map, in s.
pub const PACE: f64 = 0.1;
/// An impact nearer than this in real time counts as an alarm, in s.
pub const IMPACT: f64 = 60.0;

/// What is going on in this frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Now {
    /// The map is shown.
    pub map: bool,
    /// The player wants the map to save (setting).
    pub enabled: bool,
    /// The player moves, clicks or types.
    pub active: bool,
    /// Rocks are around, an impact is near or has happened: draw at the full rate and have the
    /// ship view ready.
    pub alarm: bool,
    /// The models of the ship view are there.
    pub loaded: bool,
}

/// Decides how much the game saves; [`update`](Self::update) once per frame.
#[derive(Clone, Debug, Default)]
pub struct Saver {
    saving: bool,
    alarm: bool,
    map: bool,
    /// Real time since the last input, in s.
    rest: f64,
    /// Real time on the saving map without an alarm, in s.
    calm: f64,
    freed: bool,
    /// Freed models are on their way back.
    returning: bool,
}

impl Saver {
    /// One frame of `dt` seconds of real time.
    pub fn update(&mut self, dt: f64, now: Now) {
        (self.map, self.alarm) = (now.map, now.alarm);
        self.saving = now.map && now.enabled;
        self.rest = if now.active { 0.0 } else { self.rest + dt };
        self.calm = if self.saving && !now.alarm { self.calm + dt } else { 0.0 };
        let freed = self.calm >= FREE;
        if self.freed && !freed {
            self.returning = true;
        } else if freed || now.loaded {
            self.returning = false;
        }
        self.freed = freed;
    }

    /// The map is drawn plainly: black sky and discs.
    pub fn plain(&self) -> bool {
        self.saving
    }

    /// Few pictures per second are enough.
    pub fn slow(&self) -> bool {
        self.saving && !self.alarm && self.rest >= REST
    }

    /// Models, textures and sky of the ship view shall not be in memory.
    pub fn freed(&self) -> bool {
        self.freed
    }

    /// The ship view is shown but its models are not back yet: the clock stands.
    pub fn waiting(&self) -> bool {
        self.returning && !self.map
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MAP: Now = Now { map: true, enabled: true, active: false, alarm: false, loaded: true };
    const SHIP: Now = Now { map: false, ..MAP };

    fn after(seconds: f64, now: Now) -> Saver {
        let mut s = Saver::default();
        run(&mut s, seconds, now);
        s
    }

    fn run(s: &mut Saver, seconds: f64, now: Now) {
        for _ in 0..(seconds * 10.0).round() as u32 {
            s.update(0.1, now);
        }
    }

    #[test]
    fn only_a_resting_map_slows_down() {
        let mut s = after(1.0, MAP);
        assert!(s.plain() && !s.slow());
        run(&mut s, 1.0, MAP);
        assert!(s.slow());
        s.update(0.1, Now { active: true, ..MAP });
        assert!(s.plain() && !s.slow());
        let s = after(100.0, SHIP);
        assert!(!s.plain() && !s.slow() && !s.freed());
    }

    #[test]
    fn an_alarm_wakes_the_map_at_once_and_fetches_the_models() {
        let mut s = after(40.0, MAP);
        assert!(s.slow() && s.freed());
        s.update(0.1, Now { alarm: true, loaded: false, ..MAP });
        assert!(s.plain() && !s.slow() && !s.freed());
        // The clock runs on the map, but not in a ship view without a ship.
        assert!(!s.waiting());
        s.update(0.1, Now { alarm: true, loaded: false, ..SHIP });
        assert!(s.waiting());
    }

    #[test]
    fn the_memory_goes_after_thirty_seconds_even_while_the_player_moves() {
        let busy = Now { active: true, ..MAP };
        assert!(!after(29.0, busy).freed());
        assert!(after(31.0, busy).freed());
    }

    #[test]
    fn the_clock_waits_for_the_models_only_in_the_ship_view() {
        let mut s = after(40.0, MAP);
        let loading = Now { loaded: false, ..SHIP };
        run(&mut s, 2.0, loading);
        assert!(s.waiting() && !s.freed());
        // Back to the map while they load, and to the ship again.
        s.update(0.1, Now { loaded: false, ..MAP });
        assert!(!s.waiting());
        s.update(0.1, loading);
        assert!(s.waiting());
        s.update(0.1, SHIP);
        assert!(!s.waiting());
        // At the start of the game nothing was freed: the clock never waited.
        assert!(!after(5.0, loading).waiting());
    }

    #[test]
    fn switched_off_the_map_saves_nothing_and_gets_everything_back() {
        let off = Now { enabled: false, ..MAP };
        let s = after(100.0, off);
        assert!(!s.plain() && !s.slow() && !s.freed());
        let mut s = after(40.0, MAP);
        s.update(0.1, off);
        assert!(!s.freed() && !s.plain());
    }
}
