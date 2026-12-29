//! Triebwerksprogramm bei einem Systemausfall: Das Programm des Spielers gibt
//! je Regelschritt den Schub vor, dazu ein einfaches Temperaturmodell. Die
//! Flugphysik in `sim` weiß davon nichts.

use sim::clock::TICKS_PER_SECOND;
use std::fmt::Debug;

/// Das Programm hinter dem Triebwerk. Die Antwort darf nur von den Werten des
/// Aufrufs abhängen, wie beim `Helm`; `None`: keine.
pub trait Program: Send + Sync + Debug {
    /// Schub 0 bis 1 bei diesem seit der Zündung gewonnenen Tempo und Ziel in
    /// m/s und dieser Temperatur in °C.
    fn thrust(&self, gained: f64, goal: f64, temperature: f64) -> Option<f64>;
}

/// Temperatur ohne Schub und was voller Schub dazugibt, in °C.
pub const COLD: f64 = 20.0;
pub const HEAT: f64 = 1380.0;
/// Zeitkonstante in s.
pub const TAU: f64 = 20.0;
/// Ab hier schaltet der Schutz ab, erst darunter wird wieder gezündet.
pub const LIMIT: f64 = 1000.0;
pub const RESTART: f64 = 600.0;
/// Ab hier warnt die Anzeige.
pub const WARM: f64 = 850.0;
/// Das Ziel in Sekunden voller Beschleunigung: Das kurze bleibt mit Vollschub
/// kühl, das lange ist doppelt so weit, wie Vollschub bis zur Abschaltung
/// reicht (24,8 s).
pub const SHORT: f64 = 15.0;
pub const LONG: f64 = 50.0;
/// So lange 0.0 am Ziel beendet das Programm, in Takten (3 s).
const QUIET: u64 = 3 * TICKS_PER_SECOND as u64;
/// So lange zeigt die Anzeige einen beendeten Lauf noch, in Takten (10 s).
const SHOWN: u64 = 10 * TICKS_PER_SECOND as u64;

/// Die Temperatur nach `seconds` mit gleichem Schub, exakt: Die Schrittweite
/// ändert nichts.
pub fn temperature(from: f64, thrust: f64, seconds: f64) -> f64 {
    let goal = COLD + HEAT * thrust;
    goal + (from - goal) * (-seconds / TAU).exp()
}

/// Warum ein Lauf zu Ende ist.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    /// Das Ziel ist erreicht und das Programm gibt Ruhe.
    Done,
    /// Abgebrochen oder von Hand übernommen.
    Abort,
    /// Schutzabschaltung.
    Overheat,
}

/// Ein Lauf des Programms ab der Zündung.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Burn {
    /// Aus dem tatsächlichen Schub gewonnenes Tempo in m/s; Schwerkraft zählt
    /// nicht.
    pub gained: f64,
    pub goal: f64,
    /// Mit dem weiten Ziel gezündet.
    pub long: bool,
    /// Schub im letzten Schritt, 0 bis 1.
    pub thrust: f64,
    /// Dauer in Takten.
    pub ticks: u64,
    /// Höchste Temperatur.
    pub peak: f64,
    pub end: Option<End>,
    /// Das Programm hat im letzten Schritt 0.0 verlangt.
    pub(crate) rest: bool,
}

impl Burn {
    pub fn seconds(&self) -> f64 {
        self.ticks as f64 / f64::from(TICKS_PER_SECOND)
    }

    /// Tempo über dem Ziel in m/s, sonst 0.
    pub fn over(&self) -> f64 {
        (self.gained - self.goal).max(0.0)
    }
}

/// Temperatur und Lauf des Haupttriebwerks.
#[derive(Clone, Debug)]
pub struct Engine {
    pub(crate) temperature: f64,
    /// Der laufende oder letzte Lauf.
    pub(crate) burn: Option<Burn>,
    /// So lange gibt das Programm am Ziel schon Ruhe, in Takten.
    pub(crate) quiet: u64,
    /// Seit dem Ende des Laufs, in Takten.
    pub(crate) idle: u64,
    /// Nach einer Schutzabschaltung, bis es kühl genug ist.
    pub(crate) locked: bool,
    /// Beendete Läufe, die noch niemand abgeholt hat.
    pub(crate) finished: Vec<Burn>,
}

impl Default for Engine {
    fn default() -> Self {
        Self { temperature: COLD, burn: None, quiet: 0, idle: 0, locked: false, finished: vec![] }
    }
}

impl Engine {
    pub fn temperature(&self) -> f64 {
        self.temperature
    }

    /// Nach der Schutzabschaltung noch zu heiß zum Zünden.
    pub fn locked(&self) -> bool {
        self.locked
    }

    pub fn burning(&self) -> Option<Burn> {
        self.burn.filter(|b| b.end.is_none())
    }

    /// Für die Anzeige: der laufende Lauf, der letzte noch kurz und solange
    /// nicht wieder gezündet werden kann.
    pub fn shown(&self) -> Option<Burn> {
        self.burn.filter(|b| b.end.is_none() || self.idle < SHOWN || self.locked)
    }

    pub fn take_finished(&mut self) -> Vec<Burn> {
        std::mem::take(&mut self.finished)
    }

    pub fn start(&mut self, goal: f64, long: bool) {
        self.quiet = 0;
        self.burn = Some(Burn {
            gained: 0.0,
            goal,
            long,
            thrust: 0.0,
            ticks: 0,
            peak: self.temperature,
            end: None,
            rest: false,
        });
    }

    /// Beendet den laufenden Lauf; ohne einen passiert nichts.
    pub fn stop(&mut self, end: End) {
        let Some(burn) = self.burn.as_mut().filter(|b| b.end.is_none()) else { return };
        (burn.end, burn.thrust) = (Some(end), 0.0);
        self.finished.push(*burn);
        self.idle = 0;
    }

    /// Fragt das Programm nach dem Schub für den nächsten Schritt. Keine oder
    /// keine endliche Antwort ist Schub 0.
    pub fn ask(&mut self, program: Option<&dyn Program>) -> f64 {
        let temperature = self.temperature;
        let Some(burn) = self.burn.as_mut().filter(|b| b.end.is_none()) else { return 0.0 };
        let answer = program
            .and_then(|p| p.thrust(burn.gained, burn.goal, temperature))
            .filter(|t| t.is_finite())
            .map(|t| t.clamp(0.0, 1.0));
        burn.thrust = answer.unwrap_or(0.0);
        burn.rest = answer == Some(0.0);
        burn.thrust
    }

    /// Ein geflogener Schritt von `ticks` Takten; `fuel`: Der Schub aus
    /// [`Engine::ask`] kam an. `true`, wenn der Lauf damit endet.
    pub fn step(&mut self, max_accel: f64, ticks: u64, fuel: bool) -> bool {
        let seconds = ticks as f64 / f64::from(TICKS_PER_SECOND);
        let thrust = self.burning().map_or(0.0, |b| if fuel { b.thrust } else { 0.0 });
        self.temperature = temperature(self.temperature, thrust, seconds);
        self.locked &= self.temperature >= RESTART;
        self.idle = self.idle.saturating_add(ticks);
        let Some(burn) = self.burn.as_mut().filter(|b| b.end.is_none()) else { return false };
        burn.gained += thrust * max_accel * seconds;
        burn.ticks += ticks;
        burn.peak = burn.peak.max(self.temperature);
        let quiet = burn.rest && burn.gained >= burn.goal;
        self.quiet = if quiet { self.quiet + ticks } else { 0 };
        let end = if self.temperature >= LIMIT {
            self.locked = true;
            End::Overheat
        } else if self.quiet >= QUIET {
            End::Done
        } else {
            return false;
        };
        self.stop(end);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug)]
    struct Fixed(f64);
    impl Program for Fixed {
        fn thrust(&self, _: f64, _: f64, _: f64) -> Option<f64> {
            Some(self.0)
        }
    }

    fn run(program: &dyn Program, step: u64, ticks: u64) -> Engine {
        let mut engine = Engine::default();
        engine.start(1e9, false);
        for _ in 0..ticks / step {
            engine.ask(Some(program));
            engine.step(3.0, step, true);
        }
        engine
    }

    #[test]
    fn temperature_follows_the_closed_solution_at_any_step() {
        for thrust in [0.0, 0.3, 0.7] {
            let goal = 20.0 + 1380.0 * thrust;
            for step in [1, 8, 64] {
                let engine = run(&Fixed(thrust), step, 64 * 40);
                let exact = goal + (20.0 - goal) * f64::exp(-40.0 / 20.0);
                assert!((engine.temperature() - exact).abs() < 1e-9, "{thrust} {step}");
            }
        }
        // Abkühlen ohne Lauf: ebenso.
        assert!((temperature(1000.0, 0.0, 20.0) - (20.0 + 980.0 / 1f64.exp())).abs() < 1e-9);
    }

    #[test]
    fn full_thrust_from_cold_trips_after_almost_25_seconds() {
        // 20 ln(1380 / 400)
        let exact = 20.0 * (1380.0_f64 / 400.0).ln();
        let mut engine = run(&Fixed(1.0), 8, 64 * 60);
        let burn = engine.take_finished()[0];
        assert_eq!(burn.end, Some(End::Overheat));
        assert!(burn.seconds() >= exact && burn.seconds() < exact + 0.125, "{}", burn.seconds());
        assert!((burn.gained - 3.0 * burn.seconds()).abs() < 1e-9);
        // 0,71 ginge dauerhaft.
        let engine = run(&Fixed(0.71), 8, 64 * 1000);
        assert!(engine.burning().is_some() && engine.temperature() < LIMIT);
    }

    #[test]
    fn answers_are_limited_and_missing_ones_are_off() {
        for (answer, thrust) in [(7.0, 1.0), (-3.0, 0.0), (f64::NAN, 0.0), (f64::INFINITY, 0.0)] {
            let mut engine = Engine::default();
            engine.start(0.0, false);
            assert_eq!(engine.ask(Some(&Fixed(answer))), thrust, "{answer}");
        }
        let mut engine = Engine::default();
        engine.start(0.0, false);
        assert_eq!(engine.ask(None), 0.0);
        // Ohne Antwort endet nichts von selbst.
        for _ in 0..1000 {
            engine.ask(None);
            assert!(!engine.step(3.0, 8, true));
        }
    }

    #[test]
    fn three_quiet_seconds_at_the_goal_end_it_and_heat_locks_until_600() {
        let mut engine = Engine::default();
        engine.start(0.0, false);
        for i in 1..=24 {
            engine.ask(Some(&Fixed(0.0)));
            assert_eq!(engine.step(3.0, 8, true), i == 24);
        }
        assert_eq!(engine.take_finished()[0].end, Some(End::Done));
        assert!(!engine.locked());
        // Nach 10 s verschwindet die Anzeige.
        assert!(engine.shown().is_some());
        engine.step(3.0, SHOWN, true);
        assert!(engine.shown().is_none());

        let mut engine = run(&Fixed(1.0), 8, 64 * 30);
        assert!(engine.locked());
        let mut waited = 0;
        while engine.locked() {
            engine.step(3.0, 8, true);
            waited += 1;
        }
        assert!(engine.temperature() < RESTART);
        // 20 ln(980 / 580) = 10,5 s, abzüglich der seither gekühlten 5 s.
        assert!(f64::from(waited) * 0.125 < 10.6);
    }
}
