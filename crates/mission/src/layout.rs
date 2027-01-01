//! Division of the HUD of the ship view: where the lens, the columns, the buttons, the board
//! computer's panel, the terminal, the conversation and the pause menu go.
//!
//! All rectangles are screen coordinates in logical pixels, origin top left, y down. The constants
//! are design points at 1280×720 and grow with [`Layout::scale`]. Text widths are estimated as 0.6
//! times the font size per character (monospace font). Only rectangles are computed; drawing is
//! left to `game`.

use crate::screen::Rect;

/// Radius of the course lens.
pub const LENS: f64 = 100.0;
/// Half the edge of the drawing area with the arcs.
pub const HALF: f64 = 124.0;
/// Distance of the arcs from the middle.
pub const ARC: f64 = LENS + 14.0;
/// The columns beside the lens start this far from its middle.
pub const COLUMN: f64 = LENS + 34.0;
/// Width of a column.
pub const COLUMN_WIDTH: f64 = 230.0;
/// Button of the aiming bar: width and height (design points).
pub const BUTTON: [f64; 2] = [106.0, 30.0];
const GAP: f64 = 6.0;
/// Number of buttons in the aiming bar.
pub const BUTTONS: usize = 5;
/// Place in the aiming bar of button 7, which lines the ship up with the dock while docking.
pub const DOCK_BUTTON: usize = 2;
/// Place of the button of the player's docking program, shown while docking in the free game.
pub const PROGRAM_BUTTON: usize = 1;
/// Place of the hatch camera's button while docking: beside it.
pub const HATCH_BUTTON: usize = 3;
/// Place of the button of the arrows at the ship while docking: beside that.
pub const ARROWS_BUTTON: usize = 4;
/// Margin to the window.
pub const MARGIN: f64 = 12.0;
/// Height of one line above the lens.
const ALERT_LINE: f64 = 34.0;
/// Width of the board computer's panel when there is room.
const BOARD_WIDTH: f64 = 470.0;
const BOARD_GAP: f64 = 6.0;
/// Largest width of the terminal, and how narrow it may be in a small window even if it then
/// reaches over the lens.
const DESK_WIDTH: f64 = 560.0;
const DESK_MIN_WIDTH: f64 = 250.0;
/// Largest width of the conversation panel, and how many characters and lines of history it needs
/// beside the lens at least.
const TALK_WIDTH: f64 = 560.0;
/// The middle of the picture with the ship stays this far free even with large displays.
const SHIP_CLEAR: f64 = 40.0;
/// Below this scale the boxes shrink faster than their text, which has a minimum size.
const SMALLEST: f64 = 0.85;
/// Fewest characters per line with which the conversation still goes beside the lens.
pub const TALK_CHARS: f64 = 30.0;
/// Lines of history that the conversation shows at least.
pub const TALK_LINES: f64 = 5.0;

/// Division of the on-board terminal.
#[derive(Clone, Debug, PartialEq)]
pub struct Desk {
    /// The whole terminal.
    pub panel: Rect,
    /// The tabs, one per requested length.
    pub tabs: Vec<Rect>,
    /// File name and state.
    pub head: Rect,
    /// The code with line numbers.
    pub editor: Rect,
    /// Task, explanation and hints, also the confirmation questions.
    pub info: Rect,
    /// The buttons at the foot in the requested order.
    pub buttons: Vec<Rect>,
    /// Font size of the code.
    pub font: f64,
    /// Font size of buttons and tabs.
    pub button_font: f64,
    /// How much larger than usual the font of the terminal is, as a factor.
    pub text: f64,
}

impl Desk {
    /// Head, code and explanation together: the conversation goes here when there is no room beside
    /// the lens.
    pub fn over(&self) -> Rect {
        let bottom = self.info.min[1] + self.info.size[1];
        Rect { min: self.head.min, size: [self.head.size[0], bottom - self.head.min[1]] }
    }
}

/// What can be seen at the top right below the destination.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Readouts {
    /// Nothing.
    None,
    /// The battery display.
    Battery,
    /// Battery and engine display.
    Engine,
}

/// Buttons that fill line after line; positions relative to the start.
#[derive(Clone, Debug, PartialEq)]
pub struct Flow {
    /// One rectangle per button, in the order given.
    pub places: Vec<Rect>,
    /// All lines including the gap after them.
    pub height: f64,
}

/// Division of the conversation panel.
#[derive(Clone, Debug, PartialEq)]
pub struct Talk {
    /// The heading line.
    pub head: Rect,
    /// The scrollable history.
    pub view: Rect,
    /// "Du brauchst:" ("You need:") and the building blocks. `needs_top` is their upper edge if
    /// they stand fixed above the history; otherwise they scroll with it.
    pub needs: Flow,
    /// Upper edge of `needs` if fixed.
    pub needs_top: Option<f64>,
    /// Likewise the suggestions below the history.
    pub suggestions: Flow,
    /// Upper edge of the suggestions if fixed.
    pub suggestions_top: Option<f64>,
    /// The buttons at the foot.
    pub actions: Vec<Rect>,
    /// The input line.
    pub input: Rect,
    /// Left edge of the content.
    pub left: f64,
    /// Font size of the history and the input.
    pub font: f64,
    /// Font size of the buttons.
    pub button_font: f64,
    /// Line height of the history.
    pub line: f64,
}

/// The scale and anchor of the HUD for one window.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layout {
    /// Window size in logical pixels.
    pub window: [f64; 2],
    /// Logical pixels per design point.
    pub scale: f64,
    /// Middle of the course lens.
    pub center: [f64; 2],
    /// Font size in the terminal relative to the usual one.
    pub code: f64,
}

/// Division of the panel of a docked ship.
#[derive(Clone, Debug, PartialEq)]
pub struct DockPanel {
    /// The whole panel.
    pub panel: Rect,
    /// "Angedockt · Dock 2".
    pub title: Rect,
    /// The tank as text.
    pub tank: Rect,
    /// The bar of the tank.
    pub bar: Rect,
    /// One line per action.
    pub rows: Vec<Rect>,
    /// Logical pixels per design point inside the panel. Small windows use a larger one than the
    /// rest of the HUD: without lens and columns there is room.
    pub scale: f64,
}

impl DockPanel {
    /// Font size; never unreadably small.
    pub fn font(&self, size: f64) -> f64 {
        (size * self.scale).max(9.5)
    }
}

/// Dimensions of the docked panel in design points.
const DOCK_WIDTH: f64 = 420.0;
const DOCK_PAD: f64 = 16.0;
const DOCK_TITLE: f64 = 24.0;
const DOCK_TANK: f64 = 18.0;
const DOCK_BAR: f64 = 8.0;
const DOCK_ROW: f64 = 34.0;

/// Longest caption of a button of the defence panel, in characters.
const DEFENCE_CAPTION: usize = 18;
/// Width of a character per point of font size; the font is monospaced.
const CHAR_WIDTH: f64 = 0.6;

/// Division of the defence panel below the destination: alarm, hull and rounds with their bars,
/// and the buttons for fire and the automatic defence.
#[derive(Clone, Debug, PartialEq)]
pub struct Defence {
    /// The whole panel.
    pub panel: Rect,
    /// Count of rocks and time to the first hit.
    pub alarm: Rect,
    /// "Rumpf 82 %" and "Munition 4 812".
    pub gauges: [Rect; 2],
    /// Their bars.
    pub bars: [Rect; 2],
    /// Fire and automatic.
    pub buttons: [Rect; 2],
}

/// Division of the pause menu.
#[derive(Clone, Debug, PartialEq)]
pub struct MenuBox {
    /// The whole menu.
    pub panel: Rect,
    /// The heading.
    pub title: Rect,
    /// Explanation below the title.
    pub body: Rect,
    /// Per row the wide button and the narrow ones beside it.
    pub rows: Vec<Vec<Rect>>,
    /// Message at the foot.
    pub message: Rect,
    /// Font size of the menu.
    pub font: f64,
    /// Font size of the title.
    pub title_font: f64,
}

/// Lines of the message at the foot; their room always stays free, so that nothing jumps.
pub const MENU_MESSAGE_LINES: usize = 3;

/// Dimensions of the menu in design points.
const MENU_WIDTH: f64 = 580.0;
const MENU_PAD: f64 = 18.0;
const MENU_TITLE: f64 = 34.0;
const MENU_LINE: f64 = 19.0;
const MENU_ROW: f64 = 30.0;
const MENU_FONT: f64 = 14.0;

/// The scale that the window alone asks for.
pub(crate) fn wanted([w, h]: [f64; 2]) -> f64 {
    let base = (w / 1280.0).min(h / 720.0);
    if base > 1.0 { 1.0 + 0.6 * (base - 1.0) } else { base.max(0.85) }
}

/// The pause menu, centred. `rows` names per row the lengths of the narrow buttons in characters,
/// `body` the lines of the explanation, `size` the chosen scale. It is always visible as a whole.
pub fn menu(window: [f64; 2], size: f64, rows: &[Vec<usize>], body: usize) -> MenuBox {
    let [w, h] = window;
    let body_height = if body > 0 { body as f64 * MENU_LINE + 8.0 } else { 0.0 };
    let message_height = MENU_MESSAGE_LINES as f64 * MENU_LINE;
    // A long page (the settings) closes its rows up, so that the writing stays readable.
    let between = if rows.len() > 10 { 0.5 * GAP } else { GAP };
    let height = 2.0 * MENU_PAD
        + MENU_TITLE
        + body_height
        + rows.len() as f64 * (MENU_ROW + between)
        + message_height;
    let fits = ((w - 2.0 * MARGIN) / MENU_WIDTH).min((h - 2.0 * MARGIN) / height);
    let m = (wanted(window) * size).min(fits).max(0.1);
    let [width, height] = [MENU_WIDTH * m, height * m];
    let panel = Rect { min: [0.5 * (w - width), 0.5 * (h - height)], size: [width, height] };
    let (left, inner) = (panel.min[0] + MENU_PAD * m, width - 2.0 * MENU_PAD * m);
    let line = |top: f64, height: f64| Rect { min: [left, top], size: [inner, height * m] };
    let title = line(panel.min[1] + MENU_PAD * m, MENU_TITLE);
    let body_rect = line(title.min[1] + title.size[1], body_height);
    let mut top = body_rect.min[1] + body_rect.size[1];
    let font = MENU_FONT * m;
    let rows = rows
        .iter()
        .map(|extras| {
            let widths: Vec<f64> =
                extras.iter().map(|&n| (0.6 * MENU_FONT * n as f64 + 24.0) * m).collect();
            let main = inner - widths.iter().map(|w| w + GAP * m).sum::<f64>();
            let mut x = left;
            let row = [main]
                .into_iter()
                .chain(widths)
                .map(|w| {
                    let r = Rect { min: [x, top], size: [w, MENU_ROW * m] };
                    x += w + GAP * m;
                    r
                })
                .collect();
            top += (MENU_ROW + between) * m;
            row
        })
        .collect();
    let message = line(top, message_height);
    MenuBox { panel, title, body: body_rect, rows, message, font, title_font: 20.0 * m }
}

impl Layout {
    /// Large windows grow at a reduced rate, small ones keep readable text as long as the columns
    /// fit.
    pub fn new(window: [f64; 2]) -> Self {
        Self::scaled(window, 1.0, 1.0)
    }

    /// Likewise with the chosen sizes of the displays (`size`) and of the text in the terminal
    /// (`code`). Only what still fits grows; shrinking never goes below the smallest font.
    pub fn scaled(window: [f64; 2], size: f64, code: f64) -> Self {
        let [w, h] = window;
        let fits = (w / (2.0 * (COLUMN + COLUMN_WIDTH) + 2.0 * MARGIN)).min(h / 620.0);
        let normal = wanted(window).min(fits).clamp(0.6, 2.0);
        let below = MARGIN + BUTTON[1] + 8.0 + HALF - 4.0;
        let scale = if size > 1.0 {
            // Narrow and low windows have no room to spare: terminal, message and displays would
            // otherwise collide.
            let mut limit = fits.min(2.0).min(w / 1100.0).min(h / 640.0);
            if h >= 720.0 {
                limit = limit.min((0.5 * h - SHIP_CLEAR - 1.0) / (below + LENS + 8.0));
            }
            (normal * size).min(limit).max(normal)
        } else {
            (normal * size).max(normal.min(SMALLEST))
        };
        Self { window, scale, center: [0.5 * w, h - below * scale], code }
    }

    /// The point at an offset in design points from the middle of the lens.
    pub fn at(&self, x: f64, y: f64) -> [f64; 2] {
        [self.center[0] + x * self.scale, self.center[1] + y * self.scale]
    }

    /// Font size; never unreadably small.
    pub fn font(&self, size: f64) -> f64 {
        (size * self.scale).max(9.5)
    }

    fn around(&self, x: f64, y: f64, w: f64, h: f64) -> Rect {
        Rect { min: self.at(x, y), size: [w * self.scale, h * self.scale] }
    }

    /// Lens including the arcs.
    pub fn lens(&self) -> Rect {
        let r = LENS + 20.0;
        self.around(-r, -r, 2.0 * r, 2.0 * r)
    }

    /// Column left and right of the lens.
    pub fn columns(&self) -> [Rect; 2] {
        [-COLUMN - COLUMN_WIDTH, COLUMN].map(|x| self.around(x, -80.0, COLUMN_WIDTH, 180.0))
    }

    /// Button `index` of the aiming bar, centred at the bottom.
    pub fn button(&self, index: usize) -> Rect {
        let [w, h] = BUTTON.map(|v| v * self.scale);
        let gap = GAP * self.scale;
        let total = BUTTONS as f64 * (w + gap) - gap;
        let x = 0.5 * (self.window[0] - total) + index as f64 * (w + gap);
        Rect { min: [x, self.window[1] - MARGIN * self.scale - h], size: [w, h] }
    }

    /// Date and mode at the top left.
    pub fn top_left(&self) -> Rect {
        let s = self.scale;
        Rect { min: [MARGIN, MARGIN], size: [290.0 * s, 92.0 * s] }
    }

    /// The board computer's panel: on the left between date and left column, narrow enough to stay
    /// beside the lens.
    pub fn board(&self) -> Rect {
        let top_left = self.top_left();
        let top = top_left.min[1] + top_left.size[1] + BOARD_GAP;
        let bottom = self.columns()[0].min[1] - BOARD_GAP;
        let width = (BOARD_WIDTH * self.scale).min(self.lens().min[0] - MARGIN - BOARD_GAP);
        Rect { min: [MARGIN, top], size: [width, bottom - top] }
    }

    /// The on-board terminal on the left: below the date, above the aiming bar and beside the lens;
    /// it covers the left column. `labels` and `tabs` are the lengths of the captions of buttons
    /// and tabs in characters.
    pub fn desk(&self, labels: &[usize], tabs: &[usize]) -> Desk {
        let mut code = self.code;
        loop {
            let desk = self.desk_with(labels, tabs, code);
            // Eight lines of 35 columns remain, otherwise the font gets smaller.
            if code <= 1.0
                || desk.editor.size[1] >= 8.0 * 1.35 * desk.font
                    && desk.editor.size[0] >= 35.0 * 0.6 * desk.font
            {
                return desk;
            }
            code = (code - 0.05).max(1.0);
        }
    }

    fn desk_width(&self) -> f64 {
        let beside = self.lens().min[0] - MARGIN - BOARD_GAP;
        beside.min(DESK_WIDTH * self.scale).max(DESK_MIN_WIDTH.min(0.44 * self.window[0]))
    }

    /// The font size of the code at `code` times the usual size.
    fn code_font(&self, code: f64) -> f64 {
        let usual = (12.5 * self.scale).max(11.0);
        if code == 1.0 { usual } else { (usual * code).max(9.5) }
    }

    fn desk_with(&self, labels: &[usize], tabs: &[usize], code: f64) -> Desk {
        let s = self.scale;
        let top_left = self.top_left();
        let top = top_left.min[1] + top_left.size[1] + BOARD_GAP;
        let bottom = self.button(0).min[1] - BOARD_GAP;
        let width = self.desk_width();
        let panel = Rect { min: [MARGIN, top], size: [width, bottom - top] };
        let pad = 8.0 * s;
        let (left, inner) = (MARGIN + pad, width - 2.0 * pad);
        let font = self.code_font(code);
        let button_font = self.font(11.0);

        let gap = 5.0 * s;
        let at = |flow: Flow, top: f64| -> Vec<Rect> {
            flow.places
                .into_iter()
                .map(|r| Rect { min: [left + r.min[0], top + r.min[1]], size: r.size })
                .collect()
        };
        let flow = self.flow(labels, inner, button_font);
        let below = flow.height;
        let foot = bottom - pad + gap - below;
        let buttons = at(flow, foot);
        let flow = self.flow(tabs, inner, button_font);
        let above = flow.height;
        let tabs = at(flow, top + pad);

        let head = Rect { min: [left, top + pad + above], size: [inner, 1.6 * font] };
        let body = head.min[1] + head.size[1] + gap;
        let room = foot - gap - body;
        let info = (0.38 * room).clamp(70.0, 250.0 * s);
        let editor = Rect { min: [left, body], size: [inner, room - info - gap] };
        let info = Rect { min: [left, editor.min[1] + editor.size[1] + gap], size: [inner, info] };
        let text = font / self.code_font(1.0);
        Desk { panel, tabs, head, editor, info, buttons, font, button_font, text }
    }

    /// Height of a button in terminal and conversation.
    fn knob_height(&self, font: f64) -> f64 {
        1.25 * font + 7.0 * self.scale
    }

    /// Buttons with captions of these lengths fill line after line.
    fn flow(&self, lengths: &[usize], inner: f64, font: f64) -> Flow {
        let (gap, height) = (5.0 * self.scale, self.knob_height(font));
        let (mut x, mut y) = (0.0, 0.0);
        let mut places = Vec::new();
        for &chars in lengths {
            let w = (0.6 * font * chars as f64 + 14.0 * self.scale).min(inner);
            if x > 0.0 && x + w > inner {
                (x, y) = (0.0, y + height + gap);
            }
            places.push(Rect { min: [x, y], size: [w, height] });
            x += w + gap;
        }
        let height = places.last().map_or(0.0, |p: &Rect| p.min[1] + height + gap);
        Flow { places, height }
    }

    /// The conversation panel right of the course lens: below the destination and what is shown
    /// there, above the readings. `None`: the window is too small for it, and the conversation then
    /// lies over the code ([`Desk::over`]).
    ///
    /// `below` is the lower edge of anything above the destination panel (0 for nothing).
    pub fn talk(&self, below: f64, shown: Readouts) -> Option<Rect> {
        let s = self.scale;
        let lens = self.lens();
        // With small displays the terminal with its minimum width reaches further to the right than
        // the lens.
        let desk = MARGIN + self.desk_width();
        let left = (lens.min[0] + lens.size[0]).max(desk) + BOARD_GAP;
        let width = (self.window[0] - MARGIN - left).min(TALK_WIDTH * s);
        let right = left + width;
        let bottom_of = |r: Rect| r.min[1] + r.size[1] + BOARD_GAP;
        let mut top = MARGIN;
        let target = self.target(below);
        if right > target.min[0] - BOARD_GAP {
            top = bottom_of(target);
            if shown != Readouts::None {
                top = bottom_of(self.battery(below));
            }
            if shown == Readouts::Engine {
                top = top.max(bottom_of(self.engine_beside(below)));
            }
        }
        let story = self.story();
        if left < story.min[0] + story.size[0] && right > story.min[0] {
            top = top.max(bottom_of(story));
        }
        let height = self.columns()[1].min[1] - BOARD_GAP - top;
        // A smaller font creates room nowhere there was none before: the moved engine display would
        // then no longer fit.
        let (font, button_font) = (self.code_font(self.code.max(1.0)), self.font(11.0));
        let pad = 8.0 * s;
        // Heading, two lines of buttons, input and the history.
        let needed = 2.0 * pad
            + 1.5 * font
            + 2.0 * (self.knob_height(button_font) + 5.0 * s)
            + (1.6 * font + 4.0 * s)
            + 10.0 * s
            + TALK_LINES * (1.35 * font).round();
        let fits = width >= TALK_CHARS * 0.6 * font + 2.0 * pad && height >= needed;
        fits.then_some(Rect { min: [left, top], size: [width, height] })
    }

    /// The inside of the conversation panel. The lengths of the captions in characters: "Du
    /// brauchst:" with the building blocks, the suggestions and the buttons at the foot. If the
    /// height is not enough for the history, first the suggestions and then the building blocks
    /// scroll with it.
    pub fn talk_parts(
        &self,
        area: Rect,
        needs: &[usize],
        suggestions: &[usize],
        actions: &[usize],
    ) -> Talk {
        let mut code = self.code;
        loop {
            let talk = self.talk_with(area, needs, suggestions, actions, code);
            if code <= 1.0 || talk.view.size[1] >= TALK_LINES * talk.line {
                return talk;
            }
            code = (code - 0.05).max(1.0);
        }
    }

    fn talk_with(
        &self,
        area: Rect,
        needs: &[usize],
        suggestions: &[usize],
        actions: &[usize],
        code: f64,
    ) -> Talk {
        let s = self.scale;
        let (font, button_font) = (self.code_font(code), self.font(11.0));
        let (pad, gap) = (8.0 * s, 5.0 * s);
        let line = (1.35 * font).round();
        let (left, inner) = (area.min[0] + pad, area.size[0] - 2.0 * pad);
        let head = Rect { min: [left, area.min[1] + pad], size: [inner, 1.5 * font] };
        let height = 1.6 * font + 4.0 * s;
        let input =
            Rect { min: [left, area.min[1] + area.size[1] - pad - height], size: [inner, height] };
        let flow = self.flow(actions, inner, button_font);
        let actions_top = input.min[1] - flow.height;
        let actions = flow
            .places
            .into_iter()
            .map(|r| Rect { min: [left + r.min[0], actions_top + r.min[1]], size: r.size })
            .collect();
        let needs = self.flow(needs, inner, button_font);
        let suggestions = self.flow(suggestions, inner, button_font);
        let top = head.min[1] + head.size[1] + gap;
        let room = actions_top - gap - top;
        let enough = TALK_LINES * line;
        let needs_fixed = room - needs.height >= enough;
        let above = if needs_fixed { needs.height } else { 0.0 };
        let suggestions_fixed = needs_fixed && room - above - suggestions.height >= enough;
        let under = if suggestions_fixed { suggestions.height } else { 0.0 };
        let view = Rect { min: [left, top + above], size: [inner, room - above - under] };
        Talk {
            head,
            view,
            needs_top: needs_fixed.then_some(top),
            needs,
            suggestions_top: suggestions_fixed.then_some(view.min[1] + view.size[1]),
            suggestions,
            actions,
            input,
            left,
            font,
            button_font,
            line,
        }
    }

    /// Destination at the top right, below everything that reaches down to `below`.
    pub fn target(&self, below: f64) -> Rect {
        let size = [230.0 * self.scale, 82.0 * self.scale];
        let top = if below > 0.0 { below + 8.0 } else { MARGIN };
        Rect { min: [self.window[0] - MARGIN - size[0], top], size }
    }

    /// Battery at the top right below the destination.
    pub fn battery(&self, below: f64) -> Rect {
        let target = self.target(below);
        let top = target.min[1] + target.size[1] + BOARD_GAP;
        Rect { min: [target.min[0], top], size: [target.size[0], 76.0 * self.scale] }
    }

    /// The "ignite" button right of the aiming bar.
    pub fn ignition(&self) -> Rect {
        let last = self.button(BUTTONS - 1);
        let x = last.min[0] + last.size[0] + 2.0 * GAP * self.scale;
        Rect { min: [x, last.min[1]], size: last.size }
    }

    /// Engine display: on the right below the battery, above the right column.
    pub fn engine(&self, below: f64) -> Rect {
        let battery = self.battery(below);
        let height = 86.0 * self.scale;
        let lowest = self.columns()[1].min[1] - height - BOARD_GAP;
        let top = (battery.min[1] + battery.size[1] + BOARD_GAP).min(lowest);
        Rect { min: [battery.min[0], top], size: [battery.size[0], height] }
    }

    /// The same display left of the battery when the conversation panel needs its place; below the
    /// message if that reaches this far.
    pub fn engine_beside(&self, below: f64) -> Rect {
        let battery = self.battery(below);
        let x = battery.min[0] - BOARD_GAP - battery.size[0];
        let story = self.story();
        let under = story.min[0] + story.size[0] > x;
        let top = if under {
            battery.min[1].max(story.min[1] + story.size[1] + BOARD_GAP)
        } else {
            battery.min[1]
        };
        Rect { min: [x, top], size: self.engine(below).size }
    }

    /// Where the engine display goes, next to a conversation panel `talk`.
    pub fn gauge(&self, below: f64, talk: Option<Rect>) -> Rect {
        let usual = self.engine(below);
        match talk {
            Some(t) if t.min[0] + t.size[0] > usual.min[0] => self.engine_beside(below),
            _ => usual,
        }
    }

    /// Room for the board computer's message: at the top, between date and destination. The height
    /// is the largest it needs.
    pub fn story(&self) -> Rect {
        let top_left = self.top_left();
        let from = top_left.min[0] + top_left.size[0] + BOARD_GAP;
        let to = self.target(0.0).min[0] - BOARD_GAP;
        let width = (to - from).min(520.0 * self.scale);
        // Centred, as far as the room allows.
        let x = (0.5 * (self.window[0] - width)).clamp(from, (to - width).max(from));
        Rect { min: [x, MARGIN], size: [width, 92.0 * self.scale] }
    }

    /// The defence panel right below the destination (`below` as for [`Layout::target`]). Without
    /// a swarm it only holds hull and rounds.
    pub fn defence(&self, below: f64, swarm: bool) -> Defence {
        let s = self.scale;
        let target = self.target(below);
        let pad = 5.0 * s;
        // Wide enough for the two captions of the buttons at the smallest font.
        let caption = DEFENCE_CAPTION as f64 * CHAR_WIDTH * self.font(10.0);
        let width = target.size[0].max(2.0 * (caption + 4.0) + 6.0 * s + 2.0 * pad);
        let right = target.min[0] + target.size[0];
        let [x, top] = [right - width, target.min[1] + target.size[1] + 3.0 * s];
        let (left, inner) = (x + pad, width - 2.0 * pad);
        let mut y = top + 3.0 * s;
        let mut line = |height: f64, gap: f64| {
            let r = Rect { min: [left, y], size: [inner, height] };
            y += height + gap * s;
            r
        };
        // No line lower than its text.
        let text = |height: f64, points: f64| (height * s).max(1.25 * self.font(points));
        let shown = |height: f64| if swarm { height } else { 0.0 };
        // Two lines of text.
        let alarm = line(shown(2.0 * text(14.0, 11.0)), shown(2.0));
        let gauge = line(text(13.0, 10.5), 1.0);
        let bar = line(3.0 * s, shown(5.0));
        let button = line(shown(text(19.0, 10.0) + 2.0), 0.0);
        let half = |r: Rect, gap: f64| {
            let w = 0.5 * (r.size[0] - gap * s);
            [0.0, w + gap * s].map(|x| Rect { min: [r.min[0] + x, r.min[1]], size: [w, r.size[1]] })
        };
        let height = button.min[1] + button.size[1] + 3.0 * s - top;
        Defence {
            panel: Rect { min: [x, top], size: [width, height] },
            alarm,
            gauges: half(gauge, 10.0),
            bars: half(bar, 10.0),
            buttons: half(button, 6.0),
        }
    }

    /// The close-range display on the map, below the defence panel and as wide as it; `floor` is
    /// how far down it may reach.
    pub fn close_range(&self, defence: &Defence, floor: f64) -> Rect {
        let above = defence.panel;
        let top = above.min[1] + above.size[1] + 4.0 * self.scale;
        let height = (above.size[0] + 18.0 * self.scale).min(floor - top).max(0.0);
        Rect { min: [above.min[0], top], size: [above.size[0], height] }
    }

    /// Lower edge of the messages.
    pub fn alerts_bottom(&self) -> f64 {
        self.at(0.0, -(LENS + 8.0))[1]
    }

    /// The panel of a docked ship with `rows` actions: centred at the bottom, where lens, columns
    /// and aiming bar are otherwise. It stays below date and mode, with room for messages above it.
    pub fn dock_panel(&self, rows: usize) -> DockPanel {
        let [w, h] = self.window;
        let n = rows as f64;
        let height = 2.0 * DOCK_PAD
            + (DOCK_TITLE + GAP)
            + (DOCK_TANK + GAP)
            + (DOCK_BAR + 2.0 * GAP)
            + n * DOCK_ROW
            + (n - 1.0).max(0.0) * GAP;
        let top_left = self.top_left();
        // Two messages fit between the date and the panel, even in the smallest window.
        let messages = 2.0 * ALERT_LINE * self.scale;
        let room = h - top_left.min[1] - top_left.size[1] - MARGIN - BOARD_GAP - messages;
        let scale =
            self.scale.max(SMALLEST).min((w - 2.0 * MARGIN) / DOCK_WIDTH).min(room / height);
        let size = [DOCK_WIDTH * scale, height * scale];
        let min = [0.5 * (w - size[0]), h - MARGIN * self.scale - size[1]];
        let inner = |top: f64, height: f64| Rect {
            min: [min[0] + DOCK_PAD * scale, min[1] + top * scale],
            size: [(DOCK_WIDTH - 2.0 * DOCK_PAD) * scale, height * scale],
        };
        let tank = DOCK_PAD + DOCK_TITLE + GAP;
        let bar = tank + DOCK_TANK + GAP;
        let first = bar + DOCK_BAR + 2.0 * GAP;
        DockPanel {
            panel: Rect { min, size },
            title: inner(DOCK_PAD, DOCK_TITLE),
            tank: inner(tank, DOCK_TANK),
            bar: inner(bar, DOCK_BAR),
            rows: (0..rows).map(|i| inner(first + i as f64 * (DOCK_ROW + GAP), DOCK_ROW)).collect(),
            scale,
        }
    }

    /// Lower edge of the messages above the docked panel.
    pub fn alerts_above(&self, panel: &DockPanel) -> f64 {
        panel.panel.min[1] - BOARD_GAP
    }

    /// Where `alerts` messages stand that end at `bottom`.
    pub(crate) fn alerts_area(&self, bottom: f64, alerts: usize) -> Rect {
        let height = alerts as f64 * ALERT_LINE * self.scale;
        let width = (520.0 * self.scale).min(self.window[0]);
        Rect { min: [0.5 * (self.window[0] - width), bottom - height], size: [width, height] }
    }

    /// Like [`Layout::blocked`] for a docked ship.
    pub fn blocked_docked(&self, below: f64, alerts: usize, panel: &DockPanel) -> Vec<Rect> {
        let mut out = vec![panel.panel, self.top_left(), self.target(below)];
        if alerts > 0 {
            out.push(self.alerts_area(self.alerts_above(panel), alerts));
        }
        out
    }

    /// Like [`Layout::blocked`] on the way into a dock, where of the aiming bar only DOCK and the
    /// buttons of the hatch camera, of the arrows and of the docking program are shown.
    pub fn blocked_docking(&self, below: f64, alerts: usize) -> Vec<Rect> {
        let mut out = self.blocked(below, alerts);
        let hidden: Vec<Rect> = (0..BUTTONS)
            .filter(|i| ![PROGRAM_BUTTON, DOCK_BUTTON, HATCH_BUTTON, ARROWS_BUTTON].contains(i))
            .map(|i| self.button(i))
            .collect();
        out.retain(|r| !hidden.contains(r));
        out
    }

    /// Everything occupied, so that marks and names can give way.
    pub fn blocked(&self, below: f64, alerts: usize) -> Vec<Rect> {
        let mut out = vec![self.lens(), self.top_left(), self.target(below)];
        out.extend(self.columns());
        out.extend((0..BUTTONS).map(|i| self.button(i)));
        if alerts > 0 {
            out.push(self.alerts_area(self.alerts_bottom(), alerts));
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

    /// The adjustable sizes of the displays and of the text in the terminal.
    const SIZES: [f64; 7] = [0.8, 0.9, 1.0, 1.1, 1.2, 1.3, 1.4];
    const CODES: [f64; 4] = [0.8, 1.0, 1.3, 1.6];

    fn layouts(window: [f64; 2]) -> impl Iterator<Item = Layout> {
        SIZES.into_iter().flat_map(move |s| CODES.map(|c| Layout::scaled(window, s, c)))
    }

    #[test]
    fn sizes_change_the_scale_within_what_fits() {
        let window = [1920.0, 1080.0];
        let usual = Layout::new(window).scale;
        assert_eq!(Layout::scaled(window, 1.0, 1.0), Layout::new(window));
        assert!((Layout::scaled(window, 0.8, 1.0).scale - 0.8 * usual).abs() < 1e-12);
        assert!((Layout::scaled(window, 1.2, 1.0).scale - 1.2 * usual).abs() < 1e-12);
        assert!(Layout::scaled([1280.0, 720.0], 1.4, 1.0).scale > 1.1);
        assert!((Layout::scaled([1280.0, 720.0], 0.8, 1.0).scale - 0.85).abs() < 1e-12);
        // In the smallest window it stops in both directions.
        for size in SIZES {
            assert_eq!(Layout::scaled([640.0, 360.0], size, 1.0).scale, 0.6, "{size}");
        }
        let font = |code| Layout::scaled(window, 1.0, code).desk(&[29, 6], &[10]).font;
        assert!((font(1.6) / font(1.0) - 1.6).abs() < 1e-9);
        assert!((font(0.8) / font(1.0) - 0.8).abs() < 1e-9);
    }

    #[test]
    fn the_docked_panel_fits_every_window_and_covers_nothing() {
        let extra = [[640.0, 360.0], [3840.0, 2160.0]];
        for window in WINDOWS.into_iter().chain(extra) {
            for l in layouts(window) {
                for rows in 2..=6 {
                    let p = l.dock_panel(rows);
                    let inside = |a: &Rect, b: &Rect| {
                        (0..2).all(|i| {
                            a.min[i] >= b.min[i] - 1e-9
                                && a.min[i] + a.size[i] <= b.min[i] + b.size[i] + 1e-9
                        })
                    };
                    let screen = Rect { min: [0.0, 0.0], size: window };
                    assert!(inside(&p.panel, &screen), "{window:?} {rows}");
                    assert_eq!(p.rows.len(), rows);
                    let parts = [p.title, p.tank, p.bar];
                    let all: Vec<Rect> = parts.into_iter().chain(p.rows.clone()).collect();
                    for (i, a) in all.iter().enumerate() {
                        assert!(inside(a, &p.panel), "{window:?} {rows} {i}");
                        for b in &all[i + 1..] {
                            assert!(!a.overlaps(b), "{window:?} {rows} {i}");
                        }
                    }
                    assert!(!p.panel.overlaps(&l.top_left()), "{window:?} {rows}");
                    assert!(!p.panel.overlaps(&l.target(0.0)), "{window:?} {rows}");
                    let blocked = l.blocked_docked(0.0, 2, &p);
                    assert!(!blocked[3].overlaps(&p.panel), "{window:?} {rows}");
                }
                // There is room for two messages below the date, also with all services.
                for rows in 2..=6 {
                    let p = l.dock_panel(rows);
                    let alerts = l.blocked_docked(0.0, 2, &p)[3];
                    assert!(!alerts.overlaps(&l.top_left()), "{window:?} {rows}");
                }
                let p = l.dock_panel(2);
                assert!(p.font(13.0) >= 9.5 && p.scale >= l.scale.min(SMALLEST), "{window:?}");
            }
        }
    }

    #[test]
    fn the_defence_panel_keeps_clear() {
        for window in WINDOWS.into_iter().chain([[640.0, 360.0], [2560.0, 1440.0]]) {
            for l in layouts(window) {
                for swarm in [false, true] {
                    let d = l.defence(0.0, swarm);
                    let screen = Rect { min: [0.0; 2], size: window };
                    assert!(inside(&d.panel, &screen), "{window:?} {d:?}");
                    let mut parts = vec![d.alarm];
                    parts.extend(d.gauges);
                    parts.extend(d.bars);
                    parts.extend(d.buttons);
                    for (i, a) in parts.iter().enumerate() {
                        assert!(inside(a, &d.panel), "{window:?} {a:?}");
                        assert!(parts[i + 1..].iter().all(|b| !a.overlaps(b)), "{window:?} {a:?}");
                    }
                    for i in 0..2 {
                        // "Munition 6.000" and "AUTO AUS · Shift+P" fit.
                        let fits = |chars: usize, points: f64, r: Rect| {
                            chars as f64 * CHAR_WIDTH * l.font(points) <= r.size[0] + 0.5
                                && l.font(points) <= r.size[1]
                        };
                        assert!(fits(14, 10.5, d.gauges[i]), "{window:?} {d:?}");
                        assert!(!swarm || fits(18, 10.0, d.buttons[i]), "{window:?} {d:?}");
                    }
                    let others = [l.target(0.0), l.top_left(), l.lens(), l.columns()[1]];
                    for r in others.into_iter().chain((0..BUTTONS).map(|i| l.button(i))) {
                        assert!(!d.panel.overlaps(&r), "{window:?} {swarm} {d:?} {r:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn the_menu_fits_every_window() {
        let pages: [(usize, Vec<Vec<usize>>); 4] = [
            (0, vec![vec![]; 6]),
            (3, vec![vec![7]; 7]),
            (0, vec![vec![1, 1]; 11]),
            (6, vec![vec![]; 3]),
        ];
        let windows = many_windows().chain([[640.0, 360.0], [320.0, 200.0], [2560.0, 1440.0]]);
        for window in windows {
            for size in SIZES {
                for (body, rows) in &pages {
                    let m = menu(window, size, rows, *body);
                    let all = Rect { min: [0.0; 2], size: window };
                    assert!(inside(&m.panel, &all), "{window:?} {m:?}");
                    let mut parts = vec![m.title, m.body, m.message];
                    parts.extend(m.rows.concat());
                    for (i, a) in parts.iter().enumerate() {
                        assert!(inside(a, &m.panel), "{window:?} {a:?}");
                        assert!(parts[i + 1..].iter().all(|b| !a.overlaps(b)), "{window:?} {a:?}");
                    }
                    if window[0] >= 640.0 && window[1] >= 360.0 {
                        assert!(m.font >= 9.5, "{window:?} {size} {}", m.font);
                    }
                }
            }
        }
    }

    #[test]
    fn fits_every_window() {
        assert_eq!(Layout::new([1280.0, 720.0]).scale, 1.0);
        assert!((Layout::new([2560.0, 1440.0]).scale - 1.6).abs() < 1e-12);
        for (window, l) in WINDOWS.into_iter().flat_map(|w| layouts(w).map(move |l| (w, l))) {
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
            // The middle of the picture with the ship stays free.
            if window[1] >= 720.0 {
                assert!(l.alerts_bottom() > 0.5 * window[1] + 40.0, "{window:?}");
            }
        }
    }

    #[test]
    fn board_keeps_clear_of_the_hud() {
        for window in WINDOWS.into_iter().chain([[1024.0, 640.0]]) {
            for l in layouts(window) {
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
    }

    #[test]
    fn desk_keeps_lens_buttons_and_ship_free() {
        let labels = [29, 6, 7, 13, 15];
        let tabs = [10, 15, 14, 9];
        for window in WINDOWS.into_iter().chain([[1024.0, 640.0]]) {
            for l in layouts(window) {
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
                // At least eight lines of 35 columns including line numbers.
                assert!(d.editor.size[1] >= 8.0 * 1.3 * d.font, "{window:?} {d:?}");
                assert!(d.editor.size[0] >= 35.0 * 0.6 * d.font, "{window:?} {d:?}");
                for r in (0..BUTTONS).map(|i| l.button(i)).chain([l.top_left(), l.target(0.0)]) {
                    assert!(!d.panel.overlaps(&r), "{window:?} {r:?}");
                }
                let right = d.panel.min[0] + d.panel.size[0];
                // From 1024 pixels of width on the lens stays completely free.
                if window[0] >= 1024.0 {
                    assert!(!d.panel.overlaps(&l.lens()), "{window:?}");
                    assert!(!d.panel.overlaps(&l.columns()[1]), "{window:?}");
                }
                // The ship in the middle stays visible.
                assert!(right <= 0.5 * window[0] - 0.05 * window[1], "{window:?} {right}");
            }
        }
    }

    #[test]
    fn story_and_battery_keep_clear() {
        for window in WINDOWS.into_iter().chain([[1024.0, 640.0]]) {
            for l in layouts(window) {
                let (story, battery) = (l.story(), l.battery(0.0));
                let fixed = [l.lens(), l.top_left(), l.target(0.0)];
                for r in
                    fixed.into_iter().chain(l.columns()).chain((0..BUTTONS).map(|i| l.button(i)))
                {
                    assert!(!battery.overlaps(&r), "{window:?} {battery:?} {r:?}");
                    // In the narrow window there is hardly room for the message.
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
    }

    #[test]
    fn engine_display_and_ignition_keep_clear() {
        for window in WINDOWS.into_iter().chain([[1024.0, 640.0]]) {
            for l in layouts(window) {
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
    }

    /// Windows from 640×480 to 3840×2160, also very wide and very narrow ones.
    fn many_windows() -> impl Iterator<Item = [f64; 2]> {
        let widths = (640..=3840).step_by(40);
        widths.flat_map(|w| (480..=2160).step_by(40).map(move |h| [f64::from(w), f64::from(h)]))
    }

    fn inside(r: &Rect, outer: &Rect) -> bool {
        (0..2).all(|i| {
            r.min[i] >= outer.min[i] - 1e-9
                && r.min[i] + r.size[i] <= outer.min[i] + outer.size[i] + 1e-9
        })
    }

    #[test]
    fn talk_covers_nothing() {
        let labels = [29, 6, 7, 13, 15];
        let tabs = [10, 15, 14, 9];
        for window in many_windows() {
            for l in layouts(window) {
                let all = Rect { min: [0.0; 2], size: window };
                for shown in [Readouts::None, Readouts::Battery, Readouts::Engine] {
                    for below in [0.0, 150.0] {
                        let Some(talk) = l.talk(below, shown) else { continue };
                        assert!(inside(&talk, &all), "{window:?} {talk:?}");
                        let font = l.desk(&labels, &tabs).font;
                        assert!(talk.size[0] >= TALK_CHARS * 0.6 * font, "{window:?} {talk:?}");
                        let gauge = l.gauge(below, Some(talk));
                        let mut others = vec![
                            l.lens(),
                            l.top_left(),
                            l.target(below),
                            l.desk(&labels, &tabs).panel,
                            l.ignition(),
                        ];
                        others.extend(l.columns());
                        others.extend((0..BUTTONS).map(|i| l.button(i)));
                        if shown != Readouts::None {
                            others.push(l.battery(below));
                        }
                        if shown == Readouts::Engine {
                            others.push(gauge);
                            assert!(inside(&gauge, &all), "{window:?} {gauge:?}");
                            // Only the moved one: in its usual place it crowds the battery in low
                            // windows with the performance display.
                            if gauge != l.engine(below) {
                                for r in [l.lens(), l.desk(&labels, &tabs).panel, l.battery(below)]
                                {
                                    assert!(!gauge.overlaps(&r), "{window:?} {gauge:?} {r:?}");
                                }
                            }
                        }
                        for r in others {
                            assert!(!talk.overlaps(&r), "{window:?} {shown:?} {talk:?} {r:?}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn talk_sits_right_of_the_lens_where_it_fits() {
        let l = Layout::new([1280.0, 720.0]);
        for shown in [Readouts::None, Readouts::Battery, Readouts::Engine] {
            let talk = l.talk(0.0, shown).unwrap();
            assert_eq!((talk.min[0], talk.size[0]), (766.0, 502.0));
            assert_eq!(talk.min[1] + talk.size[1], 464.0);
            assert!(talk.min[1] <= 202.0, "{talk:?}");
        }
        for window in [[1920.0, 1080.0], [900.0, 600.0], [1440.0, 900.0], [3840.0, 2160.0]] {
            assert!(Layout::new(window).talk(0.0, Readouts::Engine).is_some(), "{window:?}");
        }
        assert!(Layout::new([640.0, 480.0]).talk(0.0, Readouts::None).is_none());
    }

    #[test]
    fn talk_keeps_room_for_the_history() {
        // "Du brauchst:" with seven building blocks, five suggestions, three buttons.
        let needs = [12, 24, 9, 7, 16, 14, 9, 9];
        let suggestions = [22, 9, 8, 19, 12];
        let actions = [16, 17, 6];
        for window in many_windows() {
            for l in layouts(window) {
                let desk = l.desk(&[29, 6, 7, 13, 15, 8], &[10, 15, 14, 9]);
                let area = l.talk(0.0, Readouts::Engine).unwrap_or_else(|| desk.over());
                let t = l.talk_parts(area, &needs, &suggestions, &actions);
                assert!(t.view.size[1] >= TALK_LINES * t.line, "{window:?} {t:?}");
                assert!(t.font >= desk.font && t.button_font >= l.font(11.0));
                let mut parts = vec![t.head, t.view, t.input];
                parts.extend(t.actions.clone());
                for (flow, top) in [(&t.needs, t.needs_top), (&t.suggestions, t.suggestions_top)] {
                    let Some(top) = top else { continue };
                    parts.extend(
                        flow.places.iter().map(|r| Rect {
                            min: [t.left + r.min[0], top + r.min[1]],
                            size: r.size,
                        }),
                    );
                }
                for (i, a) in parts.iter().enumerate() {
                    assert!(inside(a, &area), "{window:?} {a:?} {area:?}");
                    assert!(
                        parts[i + 1..].iter().all(|b| !a.overlaps(b)),
                        "{window:?} {a:?} {t:?}"
                    );
                }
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
