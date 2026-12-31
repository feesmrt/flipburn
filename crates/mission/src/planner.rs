//! Flight planning in a thread of its own, so that the picture does not freeze. [`Planner`] runs
//! [`Flight::new`] in the background and is polled once per frame.

use crate::{
    Flight, FlightConfig,
    hud::{Cause, PlanFailure},
};
use sim::autopilot::PlanError;
use std::{
    sync::mpsc::{Receiver, TryRecvError, channel},
    thread,
};

/// Holds at most one job. Each has its own channel: a new one drops the old receiver, so outdated
/// results never arrive.
#[derive(Default)]
pub struct Planner {
    job: Option<(FlightConfig, Receiver<Result<Flight, PlanError>>)>,
}

impl Planner {
    /// Replaces a running job. Its thread still computes to the end.
    pub fn request(&mut self, config: FlightConfig) {
        self.spawn(config, move || Flight::new(config));
    }

    /// Discards the running job.
    pub fn cancel(&mut self) {
        self.job = None;
    }

    pub(crate) fn spawn(
        &mut self,
        config: FlightConfig,
        work: impl FnOnce() -> Result<Flight, PlanError> + Send + 'static,
    ) {
        let (sender, receiver) = channel();
        // A send error only means that the job was replaced.
        thread::spawn(move || drop(sender.send(work())));
        self.job = Some((config, receiver));
    }

    /// Whether a job is waiting for its result.
    pub fn is_planning(&self) -> bool {
        self.job.is_some()
    }

    /// Does not block. Delivers each result exactly once, the reason in case of an error.
    pub fn poll(&mut self) -> Option<Result<Flight, PlanFailure>> {
        let (config, receiver) = self.job.as_ref()?;
        let result = match receiver.try_recv() {
            Ok(result) => result.map_err(|e| PlanFailure::new(*config, e)),
            Err(TryRecvError::Empty) => return None,
            // The thread panicked.
            Err(TryRecvError::Disconnected) => {
                Err(PlanFailure { cause: Cause::Aborted, replanning: false })
            }
        };
        self.job = None;
        Some(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim::{Body, time::from_date};
    use std::{sync::mpsc, time::Duration};

    fn config(body: Body) -> FlightConfig {
        let destination = crate::Destination::usual(body);
        FlightConfig { date: from_date(2035, 9, 10), g: 0.3, destination }
    }

    fn wait(planner: &mut Planner) -> Result<Flight, PlanFailure> {
        for _ in 0..6000 {
            if let Some(result) = planner.poll() {
                return result;
            }
            thread::sleep(Duration::from_millis(10));
        }
        panic!("no result");
    }

    #[test]
    fn delivers_once() {
        let mut planner = Planner::default();
        assert!(!planner.is_planning() && planner.poll().is_none());
        planner.request(config(Body::Mars));
        assert!(planner.is_planning());
        assert_eq!(wait(&mut planner).unwrap().config, config(Body::Mars));
        assert!(!planner.is_planning() && planner.poll().is_none());
    }

    #[test]
    fn newer_job_wins() {
        let mut planner = Planner::default();
        // The old job finishes only after the new one.
        let (go, gate) = mpsc::channel::<()>();
        planner.spawn(config(Body::Venus), move || {
            gate.recv().ok();
            Err(PlanError::NoConvergence)
        });
        assert!(planner.poll().is_none());
        planner.request(config(Body::Mars));
        go.send(()).unwrap();
        assert_eq!(wait(&mut planner).unwrap().config.destination.body(), Body::Mars);
        assert!(planner.poll().is_none());
    }

    #[test]
    fn failures_end_planning_with_a_message() {
        let mut planner = Planner::default();
        planner.request(FlightConfig { date: f64::NAN, ..config(Body::Mars) });
        assert_eq!(wait(&mut planner).unwrap_err(), "Startdatum außerhalb 1800 bis 2050");
        planner.spawn(config(Body::Mars), || panic!("on purpose"));
        assert_eq!(wait(&mut planner).unwrap_err(), "Planung abgebrochen");
        assert!(!planner.is_planning());
    }
}
