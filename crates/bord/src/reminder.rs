//! When the line with the projects shows in the flight view: for a while, not all the time.

use crate::Progress;

/// How long the line stays, s.
pub const SHOWN_FOR: f64 = 12.0;
/// No frame counts for more than this, s: a hitch while loading must not use up the time.
const LONGEST_FRAME: f64 = 0.1;

/// Counts how long the line with the projects has been in view. It comes at the start of a game
/// and again whenever a task is solved.
#[derive(Clone, Copy, Debug, Default)]
pub struct Reminder {
    /// The progress last shown; `None` before the first time.
    progress: Option<Progress>,
    /// Time left, s.
    left: f64,
}

impl Reminder {
    /// Whether the line shows in this frame. To be asked only while nothing covers its place;
    /// `seconds` is the real time since the last frame.
    pub fn shows(&mut self, progress: Progress, seconds: f64) -> bool {
        if self.progress != Some(progress) {
            *self = Self { progress: Some(progress), left: SHOWN_FOR };
        }
        let shows = self.left > 0.0;
        self.left -= seconds.min(LONGEST_FRAME);
        shows
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Seconds the line stays at 60 pictures per second.
    fn stays(reminder: &mut Reminder, progress: Progress) -> f64 {
        (0..6000).take_while(|_| reminder.shows(progress, 1.0 / 60.0)).count() as f64 / 60.0
    }

    #[test]
    fn the_line_goes_and_comes_back_with_progress() {
        let (mut reminder, mut progress) = (Reminder::default(), Progress::default());
        assert!((stays(&mut reminder, progress) - SHOWN_FOR).abs() < 0.1);
        assert_eq!(stays(&mut reminder, progress), 0.0, "stays away");
        progress[5][1] = true;
        assert!((stays(&mut reminder, progress) - SHOWN_FOR).abs() < 0.1);
    }

    #[test]
    fn a_hitch_does_not_use_up_the_time() {
        let (mut reminder, progress) = (Reminder::default(), Progress::default());
        assert!(reminder.shows(progress, 30.0) && reminder.shows(progress, 30.0));
    }
}
