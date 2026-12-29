//! The performance display: evaluation of the frame times and its text. All times are in
//! milliseconds.

use lang::t;
use std::collections::VecDeque;

/// Time window for the slowest frames, in ms.
const WINDOW: f64 = 8000.0;
/// Time window for the mean, in ms: short, so that it follows changes.
const RECENT: f64 = 1000.0;
/// Longest line of [`text`] in characters.
pub const COLUMNS: usize = 32;

/// The frame times of the last seconds in ms.
#[derive(Default)]
pub struct FrameTimes {
    times: VecDeque<f64>,
    total: f64,
}

/// Key figures of the frame times.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stats {
    /// Mean frame time of the last second in ms.
    pub mean: f64,
    /// Mean of the slowest 1 % (at least one frame) over the whole window.
    pub low: f64,
}

impl FrameTimes {
    /// Accepts only finite times above zero.
    pub fn push(&mut self, ms: f64) {
        if !(ms.is_finite() && ms > 0.0) {
            return;
        }
        self.times.push_back(ms);
        self.total += ms;
        while self.total > WINDOW && self.times.len() > 1 {
            self.total -= self.times.pop_front().unwrap_or(0.0);
        }
    }

    /// Forgets all recorded frames.
    pub fn clear(&mut self) {
        *self = Self::default();
    }

    /// The figures of the recorded frames; `None` before the first one.
    pub fn stats(&self) -> Option<Stats> {
        if self.times.is_empty() {
            return None;
        }
        let (mut sum, mut count) = (0.0, 0);
        for &ms in self.times.iter().rev() {
            sum += ms;
            count += 1;
            if sum >= RECENT {
                break;
            }
        }
        let mut sorted: Vec<f64> = self.times.iter().copied().collect();
        sorted.sort_by(|a, b| b.total_cmp(a));
        let slowest = &sorted[..sorted.len().div_ceil(100)];
        Some(Stats {
            mean: sum / f64::from(count),
            low: slowest.iter().sum::<f64>() / slowest.len() as f64,
        })
    }
}

/// What is shown next to the frame times.
pub struct Info<'a> {
    /// Pixels drawn, width and height.
    pub size: [u32; 2],
    /// Name of the graphics card.
    pub gpu: &'a str,
    /// Whether the frame rate is tied to the screen's refresh.
    pub vsync: bool,
}

/// Lines of fixed width, at most [`COLUMNS`] characters.
pub fn text(stats: Option<Stats>, info: &Info) -> String {
    let frame = |name: &str, ms: Option<f64>| match ms {
        Some(ms) => format!("{name:<6}{:>6.0} FPS{ms:>8.2} ms", 1000.0 / ms),
        None => format!("{name:<6}{:>6} FPS{:>8} ms", "-", "-"),
    };
    let mut lines = vec![
        frame(t!("Bild", "Frame"), stats.map(|s| s.mean)),
        frame("1% low", stats.map(|s| s.low)),
    ];
    let [width, height] = info.size;
    lines.push(format!("Pixel {width:>6} x {height}"));
    let gpu: String = info.gpu.chars().take(COLUMNS - 6).collect();
    lines.push(format!("GPU   {gpu}"));
    let vsync = if info.vsync {
        t!("an, FPS gedeckelt", "on, FPS capped")
    } else {
        t!("aus, ungebremst", "off, uncapped")
    };
    lines.push(format!("Vsync {vsync}"));
    lines.push(t!("Shift+3: Vsync umschalten", "Shift+3: toggle VSync").into());
    lines.join("\n")
}

/// After a change a [`Refresh`] computation runs for this many more finished frames, as a reserve
/// for uploading its source.
const REFRESH_FRAMES: u8 = 4;

/// A computation on the GPU whose result stays: it only has to run after its source has changed.
#[derive(Default)]
pub struct Refresh {
    seen: Option<u64>,
    left: u8,
}

impl Refresh {
    /// Whether it has to run in this frame. `revision` counts the changes of the source; while
    /// `busy` (not ready yet) the frame does not count.
    pub fn due(&mut self, revision: u64, busy: bool) -> bool {
        if self.seen != Some(revision) {
            self.seen = Some(revision);
            self.left = REFRESH_FRAMES;
        }
        let due = self.left > 0;
        if due && !busy {
            self.left -= 1;
        }
        due
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn filled(times: impl IntoIterator<Item = f64>) -> FrameTimes {
        let mut out = FrameTimes::default();
        times.into_iter().for_each(|ms| out.push(ms));
        out
    }

    fn info() -> Info<'static> {
        Info { size: [2560, 1440], gpu: "GPU X", vsync: true }
    }

    #[test]
    fn empty_buffer_has_no_numbers() {
        assert_eq!(FrameTimes::default().stats(), None);
        let out = text(None, &info());
        assert!(out.starts_with("Bild       - FPS       - ms\n1% low     - FPS"), "{out}");
    }

    #[test]
    fn constant_times() {
        let stats = filled([10.0; 300]).stats().unwrap();
        assert_eq!(stats, Stats { mean: 10.0, low: 10.0 });
        let out = text(Some(stats), &info());
        assert!(out.starts_with("Bild     100 FPS   10.00 ms\n1% low   100 FPS"), "{out}");
    }

    #[test]
    fn single_stutter_shows_in_low_and_leaves_the_window() {
        let mut times = filled([10.0; 50]);
        times.push(100.0);
        (0..49).for_each(|_| times.push(10.0));
        let stats = times.stats().unwrap();
        assert_eq!(stats.low, 100.0);
        // Last second: 90 frames of 10 ms and the stutter.
        assert!((stats.mean - 1000.0 / 91.0).abs() < 1e-9, "{}", stats.mean);
        // No longer in the mean after one second, gone completely after eight.
        (0..100).for_each(|_| times.push(10.0));
        let stats = times.stats().unwrap();
        assert_eq!(stats.mean, 10.0);
        assert!(stats.low > 10.0);
        (0..800).for_each(|_| times.push(10.0));
        assert_eq!(times.stats().unwrap().low, 10.0);
    }

    #[test]
    fn one_percent_averages_several_frames() {
        let times = filled([20.0, 30.0].into_iter().chain([10.0; 198]));
        assert_eq!(times.stats().unwrap().low, 25.0);
    }

    #[test]
    fn useless_times_are_ignored() {
        let bad = [0.0, -1.0, f64::NAN, f64::INFINITY];
        assert_eq!(filled(bad).stats(), None);
        let stats = filled(bad.into_iter().chain([5.0])).stats().unwrap();
        assert_eq!(stats, Stats { mean: 5.0, low: 5.0 });
        // A frame longer than the window stays.
        assert_eq!(filled([20_000.0]).stats().unwrap().low, 20_000.0);
    }

    #[test]
    fn lines_fit() {
        let stats = filled([1234.5]).stats();
        let long = Info { gpu: "Eine Grafikkarte mit sehr langem Namen (Metal)", ..info() };
        for info in [info(), long, Info { vsync: false, ..info() }] {
            let out = text(stats, &info);
            assert!(out.lines().all(|l| l.chars().count() <= COLUMNS), "{out}");
            assert!(out.is_ascii() && out.contains("Pixel   2560 x 1440"), "{out}");
        }
    }

    #[test]
    fn refresh_runs_only_after_changes() {
        let mut refresh = Refresh::default();
        // Not ready yet: runs without ever stopping.
        assert!((0..100).all(|_| refresh.due(0, true)));
        assert!((0..REFRESH_FRAMES).all(|_| refresh.due(0, false)));
        assert!(!refresh.due(0, false) && !refresh.due(0, true));
        // A new revision of the source sets it off again.
        assert!(refresh.due(1, false));
    }
}
