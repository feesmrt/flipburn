//! Aufteilung des HUD der Schiffsansicht in logischen Pixeln. Die Maße sind
//! Entwurfspunkte bei 1280×720 und wachsen mit [`Layout::scale`].

use crate::screen::Rect;

/// Radius der Kurslinse.
pub const LENS: f64 = 100.0;
/// Halbe Kante der Zeichenfläche mit Bögen.
pub const HALF: f64 = 124.0;
/// Abstand der Bögen von der Mitte.
pub const ARC: f64 = LENS + 14.0;
/// Die Spalten neben der Linse beginnen so weit von ihrer Mitte.
pub const COLUMN: f64 = LENS + 34.0;
/// Breite einer Spalte.
pub const COLUMN_WIDTH: f64 = 230.0;
/// Ausrichtleiste: Taste, Abstand und Höhe.
pub const BUTTON: [f64; 2] = [106.0, 30.0];
const GAP: f64 = 6.0;
pub const BUTTONS: usize = 5;
/// Rand zum Fenster.
pub const MARGIN: f64 = 12.0;
/// Höhe einer Zeile über der Linse.
const ALERT_LINE: f64 = 34.0;
/// Breite der Tafel des Bordcomputers, wenn Platz ist.
const BOARD_WIDTH: f64 = 470.0;
const BOARD_GAP: f64 = 6.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layout {
    pub window: [f64; 2],
    pub scale: f64,
    /// Mitte der Kurslinse.
    pub center: [f64; 2],
}

impl Layout {
    /// Große Fenster wachsen gedämpft, kleine behalten lesbare Schrift, solange
    /// die Spalten hineinpassen.
    pub fn new(window: [f64; 2]) -> Self {
        let [w, h] = window;
        let base = (w / 1280.0).min(h / 720.0);
        let wanted = if base > 1.0 { 1.0 + 0.6 * (base - 1.0) } else { base.max(0.85) };
        let fits = (w / (2.0 * (COLUMN + COLUMN_WIDTH) + 2.0 * MARGIN)).min(h / 620.0);
        let scale = wanted.min(fits).clamp(0.6, 2.0);
        let below = MARGIN + BUTTON[1] + 8.0 + HALF - 4.0;
        Self { window, scale, center: [0.5 * w, h - below * scale] }
    }

    /// Punkt mit dem Versatz in Entwurfspunkten von der Linsenmitte.
    pub fn at(&self, x: f64, y: f64) -> [f64; 2] {
        [self.center[0] + x * self.scale, self.center[1] + y * self.scale]
    }

    /// Schriftgröße; nie unlesbar klein.
    pub fn font(&self, size: f64) -> f64 {
        (size * self.scale).max(9.5)
    }

    fn around(&self, x: f64, y: f64, w: f64, h: f64) -> Rect {
        Rect { min: self.at(x, y), size: [w * self.scale, h * self.scale] }
    }

    /// Linse samt Bögen.
    pub fn lens(&self) -> Rect {
        let r = LENS + 20.0;
        self.around(-r, -r, 2.0 * r, 2.0 * r)
    }

    /// Spalte links bzw. rechts der Linse.
    pub fn columns(&self) -> [Rect; 2] {
        [-COLUMN - COLUMN_WIDTH, COLUMN].map(|x| self.around(x, -80.0, COLUMN_WIDTH, 180.0))
    }

    pub fn button(&self, index: usize) -> Rect {
        let [w, h] = BUTTON.map(|v| v * self.scale);
        let gap = GAP * self.scale;
        let total = BUTTONS as f64 * (w + gap) - gap;
        let x = 0.5 * (self.window[0] - total) + index as f64 * (w + gap);
        Rect { min: [x, self.window[1] - MARGIN * self.scale - h], size: [w, h] }
    }

    /// Datum und Modus oben links.
    pub fn top_left(&self) -> Rect {
        let s = self.scale;
        Rect { min: [MARGIN, MARGIN], size: [290.0 * s, 92.0 * s] }
    }

    /// Tafel des Bordcomputers: links zwischen Datum und linker Spalte, so
    /// schmal, dass sie neben der Linse bleibt.
    pub fn board(&self) -> Rect {
        let top_left = self.top_left();
        let top = top_left.min[1] + top_left.size[1] + BOARD_GAP;
        let bottom = self.columns()[0].min[1] - BOARD_GAP;
        let width = (BOARD_WIDTH * self.scale).min(self.lens().min[0] - MARGIN - BOARD_GAP);
        Rect { min: [MARGIN, top], size: [width, bottom - top] }
    }

    /// Ziel oben rechts, unter allem, was bis `below` reicht.
    pub fn target(&self, below: f64) -> Rect {
        let size = [230.0 * self.scale, 82.0 * self.scale];
        let top = if below > 0.0 { below + 8.0 } else { MARGIN };
        Rect { min: [self.window[0] - MARGIN - size[0], top], size }
    }

    /// Unterkante der Meldungen.
    pub fn alerts_bottom(&self) -> f64 {
        self.at(0.0, -(LENS + 8.0))[1]
    }

    /// Alles Belegte, damit Marken und Namen ausweichen.
    pub fn blocked(&self, below: f64, alerts: usize) -> Vec<Rect> {
        let mut out = vec![self.lens(), self.top_left(), self.target(below)];
        out.extend(self.columns());
        out.extend((0..BUTTONS).map(|i| self.button(i)));
        if alerts > 0 {
            let height = alerts as f64 * ALERT_LINE * self.scale;
            let width = (520.0 * self.scale).min(self.window[0]);
            let min = [0.5 * (self.window[0] - width), self.alerts_bottom() - height];
            out.push(Rect { min, size: [width, height] });
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WINDOWS: [[f64; 2]; 6] = [
        [1280.0, 720.0],
        [1440.0, 900.0],
        [1920.0, 1080.0],
        [2560.0, 1440.0],
        [800.0, 900.0],
        [700.0, 520.0],
    ];

    #[test]
    fn fits_every_window() {
        assert_eq!(Layout::new([1280.0, 720.0]).scale, 1.0);
        assert!((Layout::new([2560.0, 1440.0]).scale - 1.6).abs() < 1e-12);
        for window in WINDOWS {
            let l = Layout::new(window);
            let rects = l.blocked(0.0, 0);
            for r in &rects {
                for i in 0..2 {
                    assert!(
                        r.min[i] >= 0.0 && r.min[i] + r.size[i] <= window[i],
                        "{window:?} {r:?}"
                    );
                }
            }
            for (i, a) in rects.iter().enumerate() {
                assert!(rects[i + 1..].iter().all(|b| !a.overlaps(b)), "{window:?} {a:?}");
            }
            // Die Bildmitte mit dem Schiff bleibt frei.
            if window[1] >= 720.0 {
                assert!(l.alerts_bottom() > 0.5 * window[1] + 40.0, "{window:?}");
            }
        }
    }

    #[test]
    fn board_keeps_clear_of_the_hud() {
        for window in WINDOWS.into_iter().chain([[1024.0, 640.0]]) {
            let l = Layout::new(window);
            let board = l.board();
            assert!(board.size[0] >= 200.0 && board.size[1] >= 150.0, "{window:?} {board:?}");
            for i in 0..2 {
                assert!(board.min[i] >= 0.0 && board.min[i] + board.size[i] <= window[i]);
            }
            for r in l.blocked(0.0, 0) {
                assert!(!board.overlaps(&r), "{window:?} {board:?} {r:?}");
            }
        }
    }

    #[test]
    fn target_moves_below_the_performance_panel() {
        let l = Layout::new([1280.0, 720.0]);
        assert_eq!(l.target(0.0).min[1], MARGIN);
        assert_eq!(l.target(200.0).min[1], 208.0);
        assert!(l.blocked(0.0, 2).len() == l.blocked(0.0, 0).len() + 1);
    }
}
