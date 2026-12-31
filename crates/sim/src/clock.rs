//! Simulation time as whole ticks.
//!
//! Summing up seconds since J2000 in `f64` loses precision. The clock therefore
//! counts ticks since its epoch; 1/64 s is exactly representable. Real frame
//! times are multiplied by the time warp and turned into whole ticks, the
//! fraction is carried to the next frame. So the simulated state depends on the
//! tick number alone, not on how the time was divided into frames.

/// Ticks in one second of simulation time.
pub const TICKS_PER_SECOND: u32 = 64;
/// Selectable time warp factors, simulated seconds per real second.
pub const WARP_LEVELS: [u32; 6] = [1, 10, 100, 1_000, 10_000, 100_000];

/// Clock of a flight: epoch, elapsed ticks, time warp, pause and an optional
/// limit at which it stops.
#[derive(Clone, Copy, Debug)]
pub struct SimClock {
    epoch: f64,
    ticks: u64,
    /// Fraction of the tick in progress, always in `[0, 1)`.
    remainder: f64,
    level: usize,
    paused: bool,
    limit: Option<u64>,
}

/// All values of a [`SimClock`], for saving.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ClockSnapshot {
    /// Time of tick 0 in seconds since J2000.
    pub epoch: f64,
    /// Whole ticks since the epoch.
    pub ticks: u64,
    /// Fraction of the tick in progress, in `[0, 1)`.
    pub remainder: f64,
    /// Index into [`WARP_LEVELS`].
    pub level: usize,
    /// The clock stands still.
    pub paused: bool,
    /// Tick at which the clock stops.
    pub limit: Option<u64>,
}

impl SimClock {
    /// The values to save.
    pub fn snapshot(&self) -> ClockSnapshot {
        let Self { epoch, ticks, remainder, level, paused, limit } = *self;
        ClockSnapshot { epoch, ticks, remainder, level, paused, limit }
    }

    /// A clock from saved values; `None` if they do not make a clock (epoch not
    /// finite, remainder or level out of range).
    pub fn restore(s: ClockSnapshot) -> Option<Self> {
        let ClockSnapshot { epoch, ticks, remainder, level, paused, limit } = s;
        let ok = epoch.is_finite() && (0.0..1.0).contains(&remainder) && level < WARP_LEVELS.len();
        ok.then_some(Self { epoch, ticks, remainder, level, paused, limit })
    }

    /// A clock at `epoch` (seconds since J2000) that runs at once with 1x.
    pub fn new(epoch: f64) -> Self {
        Self { epoch, ticks: 0, remainder: 0.0, level: 0, paused: false, limit: None }
    }

    /// Advances by `real_dt` seconds of real time times the time warp and
    /// returns the number of whole ticks. The rest counts in the next call.
    /// Nothing happens while paused or for a negative or non-finite `real_dt`.
    pub fn advance(&mut self, real_dt: f64) -> u64 {
        if self.paused || !real_dt.is_finite() || real_dt < 0.0 {
            return 0;
        }
        let total = self.remainder + real_dt * f64::from(self.warp() * TICKS_PER_SECOND);
        let mut whole = total.floor() as u64;
        self.remainder = total.fract();
        // `total` can become infinite for a huge `real_dt`.
        if !self.remainder.is_finite() {
            self.remainder = 0.0;
        }
        if let Some(limit) = self.limit {
            let room = limit.saturating_sub(self.ticks);
            if whole >= room {
                whole = room;
                self.remainder = 0.0;
            }
        }
        whole = whole.min(u64::MAX - self.ticks);
        self.ticks += whole;
        whole
    }

    /// Current time in seconds since J2000.
    pub fn time(&self) -> f64 {
        self.epoch + self.elapsed()
    }
    /// Seconds since the epoch.
    pub fn elapsed(&self) -> f64 {
        self.ticks as f64 / f64::from(TICKS_PER_SECOND)
    }
    /// Whole ticks since the epoch.
    pub fn ticks(&self) -> u64 {
        self.ticks
    }
    /// Current time warp factor.
    pub fn warp(&self) -> u32 {
        WARP_LEVELS[self.level]
    }
    /// Selects the next higher warp level, up to the highest.
    pub fn faster(&mut self) {
        self.level = (self.level + 1).min(WARP_LEVELS.len() - 1);
    }
    /// Selects the next lower warp level, down to 1x.
    pub fn slower(&mut self) {
        self.level = self.level.saturating_sub(1);
    }
    /// Whether the clock is paused.
    pub fn is_paused(&self) -> bool {
        self.paused
    }
    /// Pauses or resumes.
    pub fn toggle_pause(&mut self) {
        self.paused = !self.paused;
    }
    /// Sets the time back to `epoch`. Warp and pause stay, the limit is dropped
    /// because it referred to the old epoch.
    pub fn reset(&mut self, epoch: f64) {
        *self = Self { level: self.level, paused: self.paused, ..Self::new(epoch) };
    }

    /// Sets the clock forward to `ticks` (never back), at once: the time a jump takes. The limit
    /// still holds; pause and warp stay.
    pub fn skip_to(&mut self, ticks: u64) {
        let end = self.limit.map_or(ticks, |l| ticks.min(l));
        if end > self.ticks {
            self.ticks = end;
            self.remainder = 0.0;
        }
    }

    /// Takes the clock back to `ticks` (never forward) and holds it there until
    /// [`SimClock::reset`] or a new limit.
    pub fn stop_at(&mut self, ticks: u64) {
        self.ticks = self.ticks.min(ticks);
        self.remainder = 0.0;
        self.limit = Some(self.ticks);
    }

    /// Largest elapsed time in s, rounded up to a tick. `None` or a non-finite
    /// value lifts the limit. The clock never jumps back.
    pub fn set_limit(&mut self, limit: Option<f64>) {
        self.limit = limit
            .filter(|s| s.is_finite())
            .map(|s| (s * f64::from(TICKS_PER_SECOND)).ceil() as u64);
        if self.at_limit() {
            self.remainder = 0.0;
        }
    }
    /// Whether the limit is reached.
    pub fn at_limit(&self) -> bool {
        self.limit.is_some_and(|l| self.ticks >= l)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_fraction_across_frames() {
        let mut c = SimClock::new(0.0);
        // A quarter tick per frame, exactly representable.
        let n: u64 = (0..1000).map(|_| c.advance(1.0 / 256.0)).sum();
        assert_eq!((n, c.ticks()), (250, 250));
        assert_eq!(c.elapsed(), 250.0 / 64.0);
    }

    #[test]
    fn ignores_invalid_and_paused_frames() {
        let mut c = SimClock::new(10.0);
        for dt in [-1.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            assert_eq!(c.advance(dt), 0);
        }
        c.toggle_pause();
        assert!(c.is_paused());
        assert_eq!(c.advance(1.0), 0);
        c.toggle_pause();
        assert_eq!(c.advance(1.0), 64);
        assert_eq!(c.time(), 11.0);
    }

    #[test]
    fn warp_saturates() {
        let mut c = SimClock::new(0.0);
        c.slower();
        assert_eq!(c.warp(), 1);
        for _ in 0..10 {
            c.faster();
        }
        assert_eq!(c.warp(), 100_000);
        assert_eq!(c.advance(0.5), 3_200_000);
        c.reset(5.0);
        assert_eq!((c.ticks(), c.time(), c.warp()), (0, 5.0, 100_000));
    }

    #[test]
    fn limit_rounds_up_and_drops_remainder() {
        let mut c = SimClock::new(0.0);
        c.set_limit(Some(1.01)); // 64.64 ticks
        assert_eq!(c.advance(100.0), 65);
        assert!(c.at_limit());
        assert_eq!(c.advance(100.0), 0);
        c.set_limit(None);
        assert_eq!(c.advance(0.9 / 64.0), 0);
        c.set_limit(Some(0.5)); // already passed
        assert_eq!((c.advance(1.0), c.ticks()), (0, 65));
        c.set_limit(None);
        assert_eq!(c.advance(0.2 / 64.0), 0); // the rest of 0.9 is discarded
        c.set_limit(Some(f64::MAX));
        assert!(c.advance(f64::MAX) > 0);
    }
}
