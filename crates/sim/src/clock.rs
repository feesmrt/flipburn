//! Simulationszeit als ganze Takte.
//!
//! Sekunden seit J2000 in `f64` aufzusummieren verliert Genauigkeit. Die Uhr
//! zählt deshalb Takte seit der Epoche; 1/64 s ist exakt darstellbar.

pub const TICKS_PER_SECOND: u32 = 64;
pub const WARP_LEVELS: [u32; 6] = [1, 10, 100, 1_000, 10_000, 100_000];

#[derive(Clone, Copy, Debug)]
pub struct SimClock {
    epoch: f64,
    ticks: u64,
    /// Angebrochener Takt, immer in `[0, 1)`.
    remainder: f64,
    level: usize,
    paused: bool,
    limit: Option<u64>,
}

/// Alle Werte einer [`SimClock`], zum Speichern.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ClockSnapshot {
    pub epoch: f64,
    pub ticks: u64,
    pub remainder: f64,
    /// Stelle in [`WARP_LEVELS`].
    pub level: usize,
    pub paused: bool,
    pub limit: Option<u64>,
}

impl SimClock {
    pub fn snapshot(&self) -> ClockSnapshot {
        let Self { epoch, ticks, remainder, level, paused, limit } = *self;
        ClockSnapshot { epoch, ticks, remainder, level, paused, limit }
    }

    /// `None`, wenn die Werte keine Uhr ergeben.
    pub fn restore(s: ClockSnapshot) -> Option<Self> {
        let ClockSnapshot { epoch, ticks, remainder, level, paused, limit } = s;
        let ok = epoch.is_finite() && (0.0..1.0).contains(&remainder) && level < WARP_LEVELS.len();
        ok.then_some(Self { epoch, ticks, remainder, level, paused, limit })
    }

    /// `epoch` in Sekunden seit J2000. Die Uhr läuft sofort mit 1x.
    pub fn new(epoch: f64) -> Self {
        Self { epoch, ticks: 0, remainder: 0.0, level: 0, paused: false, limit: None }
    }

    /// Schreitet um `real_dt` Sekunden Echtzeit mal Zeitraffer fort und
    /// liefert die Zahl der vollen Takte. Der Rest zählt beim nächsten Aufruf.
    pub fn advance(&mut self, real_dt: f64) -> u64 {
        if self.paused || !real_dt.is_finite() || real_dt < 0.0 {
            return 0;
        }
        let total = self.remainder + real_dt * f64::from(self.warp() * TICKS_PER_SECOND);
        let mut whole = total.floor() as u64;
        self.remainder = total.fract();
        // `total` kann bei riesigem `real_dt` unendlich werden.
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

    /// Sekunden seit J2000.
    pub fn time(&self) -> f64 {
        self.epoch + self.elapsed()
    }
    /// Sekunden seit der Epoche.
    pub fn elapsed(&self) -> f64 {
        self.ticks as f64 / f64::from(TICKS_PER_SECOND)
    }
    pub fn ticks(&self) -> u64 {
        self.ticks
    }
    pub fn warp(&self) -> u32 {
        WARP_LEVELS[self.level]
    }
    pub fn faster(&mut self) {
        self.level = (self.level + 1).min(WARP_LEVELS.len() - 1);
    }
    pub fn slower(&mut self) {
        self.level = self.level.saturating_sub(1);
    }
    pub fn is_paused(&self) -> bool {
        self.paused
    }
    pub fn toggle_pause(&mut self) {
        self.paused = !self.paused;
    }
    /// Setzt die Zeit auf `epoch` zurück. Zeitraffer und Pause bleiben, das
    /// Limit entfällt, weil es sich auf die alte Epoche bezog.
    pub fn reset(&mut self, epoch: f64) {
        *self = Self { level: self.level, paused: self.paused, ..Self::new(epoch) };
    }

    /// Stellt die Uhr auf `ticks` zurück und hält sie dort an, bis
    /// [`SimClock::reset`] oder ein neues Limit kommt.
    pub fn stop_at(&mut self, ticks: u64) {
        self.ticks = self.ticks.min(ticks);
        self.remainder = 0.0;
        self.limit = Some(self.ticks);
    }

    /// Größte verstrichene Zeit in s, aufgerundet auf einen Takt. `None` oder
    /// ein nicht endlicher Wert hebt das Limit auf. Die Uhr springt nie zurück.
    pub fn set_limit(&mut self, limit: Option<f64>) {
        self.limit = limit
            .filter(|s| s.is_finite())
            .map(|s| (s * f64::from(TICKS_PER_SECOND)).ceil() as u64);
        if self.at_limit() {
            self.remainder = 0.0;
        }
    }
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
        // Viertel Takt pro Bild, exakt darstellbar.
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
        c.set_limit(Some(1.01)); // 64,64 Takte
        assert_eq!(c.advance(100.0), 65);
        assert!(c.at_limit());
        assert_eq!(c.advance(100.0), 0);
        c.set_limit(None);
        assert_eq!(c.advance(0.9 / 64.0), 0);
        c.set_limit(Some(0.5)); // schon überschritten
        assert_eq!((c.advance(1.0), c.ticks()), (0, 65));
        c.set_limit(None);
        assert_eq!(c.advance(0.2 / 64.0), 0); // der Rest von 0,9 ist verworfen
        c.set_limit(Some(f64::MAX));
        assert!(c.advance(f64::MAX) > 0);
    }
}
