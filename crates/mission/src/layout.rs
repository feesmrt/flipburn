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
/// Breite des Terminals höchstens, und so schmal darf es im kleinen Fenster
/// auch über die Linse reichen.
const DESK_WIDTH: f64 = 560.0;
const DESK_MIN_WIDTH: f64 = 250.0;

/// Aufteilung des Bordterminals.
#[derive(Clone, Debug, PartialEq)]
pub struct Desk {
    pub panel: Rect,
    /// Die Reiter, einer je verlangter Länge.
    pub tabs: Vec<Rect>,
    /// Dateiname und Zustand.
    pub head: Rect,
    /// Der Code mit Zeilennummern.
    pub editor: Rect,
    /// Aufgabe, Erklärung und Tipps, auch die Rückfragen.
    pub info: Rect,
    /// Die Knöpfe am Fuß in der verlangten Reihenfolge.
    pub buttons: Vec<Rect>,
    /// Schrift des Codes und der Knöpfe.
    pub font: f64,
    pub button_font: f64,
}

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

    /// Das Bordterminal links: unter dem Datum, über der Ausrichtleiste und
    /// neben der Linse; die linke Spalte deckt es zu. `labels` und `tabs` sind
    /// die Längen der Beschriftungen von Knöpfen und Reitern in Zeichen.
    pub fn desk(&self, labels: &[usize], tabs: &[usize]) -> Desk {
        let s = self.scale;
        let top_left = self.top_left();
        let top = top_left.min[1] + top_left.size[1] + BOARD_GAP;
        let bottom = self.button(0).min[1] - BOARD_GAP;
        let beside = self.lens().min[0] - MARGIN - BOARD_GAP;
        let width = beside.min(DESK_WIDTH * s).max(DESK_MIN_WIDTH.min(0.44 * self.window[0]));
        let panel = Rect { min: [MARGIN, top], size: [width, bottom - top] };
        let pad = 8.0 * s;
        let (left, inner) = (MARGIN + pad, width - 2.0 * pad);
        let font = (12.5 * s).max(11.0);
        let button_font = self.font(11.0);

        // Knöpfe und Reiter füllen Zeile um Zeile.
        let gap = 5.0 * s;
        let height = 1.25 * button_font + 7.0 * s;
        let fill = |lengths: &[usize]| {
            let (mut x, mut row) = (0.0, 0);
            let mut places = Vec::new();
            for &chars in lengths {
                let w = (0.6 * button_font * chars as f64 + 14.0 * s).min(inner);
                if x > 0.0 && x + w > inner {
                    (x, row) = (0.0, row + 1);
                }
                places.push((x, row, w));
                x += w + gap;
            }
            let rows = places.last().map_or(0, |p: &(f64, i32, f64)| p.1 + 1);
            (places, f64::from(rows) * (height + gap))
        };
        let at = |places: Vec<(f64, i32, f64)>, top: f64| -> Vec<Rect> {
            places
                .into_iter()
                .map(|(x, row, w)| Rect {
                    min: [left + x, top + f64::from(row) * (height + gap)],
                    size: [w, height],
                })
                .collect()
        };
        let (places, below) = fill(labels);
        let foot = bottom - pad + gap - below;
        let buttons = at(places, foot);
        let (places, above) = fill(tabs);
        let tabs = at(places, top + pad);

        let head = Rect { min: [left, top + pad + above], size: [inner, 1.6 * font] };
        let body = head.min[1] + head.size[1] + gap;
        let room = foot - gap - body;
        let info = (0.38 * room).clamp(70.0, 250.0 * s);
        let editor = Rect { min: [left, body], size: [inner, room - info - gap] };
        let info = Rect { min: [left, editor.min[1] + editor.size[1] + gap], size: [inner, info] };
        Desk { panel, tabs, head, editor, info, buttons, font, button_font }
    }

    /// Ziel oben rechts, unter allem, was bis `below` reicht.
    pub fn target(&self, below: f64) -> Rect {
        let size = [230.0 * self.scale, 82.0 * self.scale];
        let top = if below > 0.0 { below + 8.0 } else { MARGIN };
        Rect { min: [self.window[0] - MARGIN - size[0], top], size }
    }

    /// Batterie oben rechts unter dem Ziel.
    pub fn battery(&self, below: f64) -> Rect {
        let target = self.target(below);
        let top = target.min[1] + target.size[1] + BOARD_GAP;
        Rect { min: [target.min[0], top], size: [target.size[0], 76.0 * self.scale] }
    }

    /// Knopf „Zünden“ rechts neben der Ausrichtleiste.
    pub fn ignition(&self) -> Rect {
        let last = self.button(BUTTONS - 1);
        let x = last.min[0] + last.size[0] + 2.0 * GAP * self.scale;
        Rect { min: [x, last.min[1]], size: last.size }
    }

    /// Anzeige des Triebwerks: rechts unter der Batterie, über der rechten
    /// Spalte.
    pub fn engine(&self, below: f64) -> Rect {
        let battery = self.battery(below);
        let height = 86.0 * self.scale;
        let lowest = self.columns()[1].min[1] - height - BOARD_GAP;
        let top = (battery.min[1] + battery.size[1] + BOARD_GAP).min(lowest);
        Rect { min: [battery.min[0], top], size: [battery.size[0], height] }
    }

    /// Platz für die Meldung des Bordcomputers: oben, zwischen Datum und Ziel.
    /// Die Höhe ist die höchste, die sie braucht.
    pub fn story(&self) -> Rect {
        let top_left = self.top_left();
        let from = top_left.min[0] + top_left.size[0] + BOARD_GAP;
        let to = self.target(0.0).min[0] - BOARD_GAP;
        let width = (to - from).min(520.0 * self.scale);
        // Mittig, soweit es der Platz erlaubt.
        let x = (0.5 * (self.window[0] - width)).clamp(from, to - width);
        Rect { min: [x, MARGIN], size: [width, 92.0 * self.scale] }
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
    fn desk_keeps_lens_buttons_and_ship_free() {
        let labels = [29, 6, 7, 13, 15];
        let tabs = [10, 15, 14, 9];
        for window in WINDOWS.into_iter().chain([[1024.0, 640.0]]) {
            let l = Layout::new(window);
            let d = l.desk(&labels, &tabs);
            let inside = |r: &Rect, outer: &Rect| {
                (0..2).all(|i| {
                    r.min[i] >= outer.min[i] - 1e-9
                        && r.min[i] + r.size[i] <= outer.min[i] + outer.size[i] + 1e-9
                })
            };
            assert!(inside(&d.panel, &Rect { min: [0.0; 2], size: window }), "{window:?}");
            assert_eq!(d.tabs.len(), tabs.len());
            let parts: Vec<Rect> = [d.head, d.editor, d.info]
                .into_iter()
                .chain(d.buttons.clone())
                .chain(d.tabs.clone())
                .collect();
            for (i, a) in parts.iter().enumerate() {
                assert!(inside(a, &d.panel), "{window:?} {a:?}");
                assert!(parts[i + 1..].iter().all(|b| !a.overlaps(b)), "{window:?} {a:?}");
            }
            // Mindestens acht Zeilen mit 35 Spalten samt Zeilennummern.
            assert!(d.editor.size[1] >= 8.0 * 1.3 * d.font, "{window:?} {d:?}");
            assert!(d.editor.size[0] >= 35.0 * 0.6 * d.font, "{window:?} {d:?}");
            for r in (0..BUTTONS).map(|i| l.button(i)).chain([l.top_left(), l.target(0.0)]) {
                assert!(!d.panel.overlaps(&r), "{window:?} {r:?}");
            }
            let right = d.panel.min[0] + d.panel.size[0];
            // Ab 1024 Pixeln Breite bleibt die Linse ganz frei.
            if window[0] >= 1024.0 {
                assert!(!d.panel.overlaps(&l.lens()), "{window:?}");
                assert!(!d.panel.overlaps(&l.columns()[1]), "{window:?}");
            }
            // Das Schiff in der Mitte bleibt sichtbar.
            assert!(right <= 0.5 * window[0] - 0.05 * window[1], "{window:?} {right}");
        }
    }

    #[test]
    fn story_and_battery_keep_clear() {
        for window in WINDOWS.into_iter().chain([[1024.0, 640.0]]) {
            let l = Layout::new(window);
            let (story, battery) = (l.story(), l.battery(0.0));
            let fixed = [l.lens(), l.top_left(), l.target(0.0)];
            for r in fixed.into_iter().chain(l.columns()).chain((0..BUTTONS).map(|i| l.button(i))) {
                assert!(!battery.overlaps(&r), "{window:?} {battery:?} {r:?}");
                // Im schmalen Fenster bleibt für die Meldung kaum Platz.
                if window[0] >= 1024.0 {
                    assert!(!story.overlaps(&r), "{window:?} {story:?} {r:?}");
                }
            }
            if window[0] >= 1024.0 {
                assert!(story.size[0] >= 380.0, "{window:?} {story:?}");
                assert!(!story.overlaps(&l.desk(&[29, 6], &[10]).panel), "{window:?}");
            }
        }
    }

    #[test]
    fn engine_display_and_ignition_keep_clear() {
        for window in WINDOWS.into_iter().chain([[1024.0, 640.0]]) {
            let l = Layout::new(window);
            let fixed: Vec<Rect> = [l.lens(), l.top_left(), l.target(0.0), l.board()]
                .into_iter()
                .chain(l.columns())
                .chain((0..BUTTONS).map(|i| l.button(i)))
                .collect();
            for new in [l.ignition(), l.engine(0.0)] {
                for i in 0..2 {
                    assert!(new.min[i] >= 0.0 && new.min[i] + new.size[i] <= window[i]);
                }
                for r in &fixed {
                    assert!(!new.overlaps(r), "{window:?} {new:?} {r:?}");
                }
                assert!(!new.overlaps(&l.battery(0.0)), "{window:?} {new:?}");
                if window[0] >= 1024.0 {
                    assert!(!new.overlaps(&l.desk(&[29, 6], &[10]).panel), "{window:?}");
                    assert!(!new.overlaps(&l.story()), "{window:?}");
                }
            }
            assert!(!l.ignition().overlaps(&l.engine(0.0)), "{window:?}");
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
