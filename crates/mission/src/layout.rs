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
/// Breite des Gesprächsfelds höchstens, und so viele Zeichen und Verlaufszeilen
/// braucht es neben der Linse mindestens.
const TALK_WIDTH: f64 = 560.0;
/// So weit bleibt die Bildmitte mit dem Schiff auch bei großen Anzeigen frei.
const SHIP_CLEAR: f64 = 40.0;
/// Unter diesem Maßstab schrumpfen die Kästen schneller als ihre Schrift, die
/// eine Mindestgröße hat.
const SMALLEST: f64 = 0.85;
pub const TALK_CHARS: f64 = 30.0;
pub const TALK_LINES: f64 = 5.0;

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
    /// So viel größer als üblich ist die Schrift des Terminals.
    pub text: f64,
}

impl Desk {
    /// Kopf, Code und Erklärung zusammen: Hier liegt das Gespräch, wenn neben
    /// der Linse kein Platz ist.
    pub fn over(&self) -> Rect {
        let bottom = self.info.min[1] + self.info.size[1];
        Rect { min: self.head.min, size: [self.head.size[0], bottom - self.head.min[1]] }
    }
}

/// Was oben rechts unter dem Ziel zu sehen sein kann.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Readouts {
    None,
    Battery,
    /// Batterie und Anzeige des Triebwerks.
    Engine,
}

/// Knöpfe, die Zeile um Zeile füllen; Lage relativ zum Anfang.
#[derive(Clone, Debug, PartialEq)]
pub struct Flow {
    pub places: Vec<Rect>,
    /// Alle Zeilen samt dem Abstand danach.
    pub height: f64,
}

/// Aufteilung des Gesprächsfelds.
#[derive(Clone, Debug, PartialEq)]
pub struct Talk {
    pub head: Rect,
    /// Der rollbare Verlauf.
    pub view: Rect,
    /// „Du brauchst:“ und die Bausteine. `needs_top` ist ihre Oberkante, wenn
    /// sie fest über dem Verlauf stehen; sonst rollen sie mit ihm.
    pub needs: Flow,
    pub needs_top: Option<f64>,
    /// Ebenso die Vorschläge unter dem Verlauf.
    pub suggestions: Flow,
    pub suggestions_top: Option<f64>,
    pub actions: Vec<Rect>,
    /// Die Eingabezeile.
    pub input: Rect,
    pub left: f64,
    pub font: f64,
    pub button_font: f64,
    /// Zeilenhöhe des Verlaufs.
    pub line: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layout {
    pub window: [f64; 2],
    pub scale: f64,
    /// Mitte der Kurslinse.
    pub center: [f64; 2],
    /// Schriftgröße im Terminal gegenüber der üblichen.
    pub code: f64,
}

/// Aufteilung des Pausenmenüs.
#[derive(Clone, Debug, PartialEq)]
pub struct MenuBox {
    pub panel: Rect,
    pub title: Rect,
    /// Erklärung unter dem Titel.
    pub body: Rect,
    /// Je Zeile der breite Knopf und die schmalen daneben.
    pub rows: Vec<Vec<Rect>>,
    /// Meldung am Fuß.
    pub message: Rect,
    pub font: f64,
    pub title_font: f64,
}

/// Zeilen der Meldung am Fuß; ihr Platz bleibt immer frei, damit nichts springt.
pub const MENU_MESSAGE_LINES: usize = 3;

/// Maße des Menüs in Entwurfspunkten.
const MENU_WIDTH: f64 = 580.0;
const MENU_PAD: f64 = 18.0;
const MENU_TITLE: f64 = 34.0;
const MENU_LINE: f64 = 19.0;
const MENU_ROW: f64 = 30.0;
const MENU_FONT: f64 = 14.0;

/// Der Maßstab, den das Fenster allein verlangt.
pub(crate) fn wanted([w, h]: [f64; 2]) -> f64 {
    let base = (w / 1280.0).min(h / 720.0);
    if base > 1.0 { 1.0 + 0.6 * (base - 1.0) } else { base.max(0.85) }
}

/// Das Pausenmenü, mittig. `rows` nennt je Zeile die Längen der schmalen Knöpfe
/// in Zeichen, `body` die Zeilen der Erklärung, `size` den eingestellten
/// Maßstab. Es ist immer als Ganzes zu sehen.
pub fn menu(window: [f64; 2], size: f64, rows: &[Vec<usize>], body: usize) -> MenuBox {
    let [w, h] = window;
    let body_height = if body > 0 { body as f64 * MENU_LINE + 8.0 } else { 0.0 };
    let message_height = MENU_MESSAGE_LINES as f64 * MENU_LINE;
    let height = 2.0 * MENU_PAD
        + MENU_TITLE
        + body_height
        + rows.len() as f64 * (MENU_ROW + GAP)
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
            top += (MENU_ROW + GAP) * m;
            row
        })
        .collect();
    let message = line(top, message_height);
    MenuBox { panel, title, body: body_rect, rows, message, font, title_font: 20.0 * m }
}

impl Layout {
    /// Große Fenster wachsen gedämpft, kleine behalten lesbare Schrift, solange
    /// die Spalten hineinpassen.
    pub fn new(window: [f64; 2]) -> Self {
        Self::scaled(window, 1.0, 1.0)
    }

    /// Ebenso mit den eingestellten Größen der Anzeigen (`size`) und der
    /// Schrift im Terminal (`code`). Größer wird nur, was noch hineinpasst,
    /// kleiner nichts unter die kleinste Schrift.
    pub fn scaled(window: [f64; 2], size: f64, code: f64) -> Self {
        let [w, h] = window;
        let fits = (w / (2.0 * (COLUMN + COLUMN_WIDTH) + 2.0 * MARGIN)).min(h / 620.0);
        let normal = wanted(window).min(fits).clamp(0.6, 2.0);
        let below = MARGIN + BUTTON[1] + 8.0 + HALF - 4.0;
        let scale = if size > 1.0 {
            // Schmale und niedrige Fenster haben keine Luft nach oben: Terminal,
            // Meldung und Anzeigen stießen sonst aneinander.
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
        let mut code = self.code;
        loop {
            let desk = self.desk_with(labels, tabs, code);
            // Acht Zeilen mit 35 Spalten bleiben, sonst wird die Schrift kleiner.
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

    /// Die Schrift des Codes bei `code`-facher Größe.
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

    /// Höhe eines Knopfs in Terminal und Gespräch.
    fn knob_height(&self, font: f64) -> f64 {
        1.25 * font + 7.0 * self.scale
    }

    /// Knöpfe mit so langen Beschriftungen füllen Zeile um Zeile.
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

    /// Das Gesprächsfeld rechts neben der Kurslinse: unter dem Ziel und dem, was
    /// dort angezeigt wird, über den Messwerten. `None`: dafür ist das Fenster
    /// zu klein, das Gespräch liegt dann über dem Code ([`Desk::over`]).
    pub fn talk(&self, below: f64, shown: Readouts) -> Option<Rect> {
        let s = self.scale;
        let lens = self.lens();
        // Bei kleinen Anzeigen reicht das Terminal mit seiner Mindestbreite
        // weiter nach rechts als die Linse.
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
        // Eine kleinere Schrift macht nirgends Platz, wo vorher keiner war: Dann
        // passte die verschobene Anzeige des Triebwerks nicht mehr.
        let (font, button_font) = (self.code_font(self.code.max(1.0)), self.font(11.0));
        let pad = 8.0 * s;
        // Kopf, zwei Zeilen Knöpfe, Eingabe und der Verlauf.
        let needed = 2.0 * pad
            + 1.5 * font
            + 2.0 * (self.knob_height(button_font) + 5.0 * s)
            + (1.6 * font + 4.0 * s)
            + 10.0 * s
            + TALK_LINES * (1.35 * font).round();
        let fits = width >= TALK_CHARS * 0.6 * font + 2.0 * pad && height >= needed;
        fits.then_some(Rect { min: [left, top], size: [width, height] })
    }

    /// Das Innere des Gesprächsfelds. Die Längen der Beschriftungen in Zeichen:
    /// „Du brauchst:“ samt Bausteinen, Vorschläge und die Knöpfe am Fuß. Reicht
    /// die Höhe nicht für den Verlauf, rollen erst die Vorschläge, dann die
    /// Bausteine mit ihm.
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

    /// Dieselbe Anzeige links neben der Batterie, wenn das Gesprächsfeld ihren
    /// Platz braucht; unter der Meldung, wenn die bis hierher reicht.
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

    /// Wo die Anzeige des Triebwerks steht, neben einem Gesprächsfeld `talk`.
    pub fn gauge(&self, below: f64, talk: Option<Rect>) -> Rect {
        let usual = self.engine(below);
        match talk {
            Some(t) if t.min[0] + t.size[0] > usual.min[0] => self.engine_beside(below),
            _ => usual,
        }
    }

    /// Platz für die Meldung des Bordcomputers: oben, zwischen Datum und Ziel.
    /// Die Höhe ist die höchste, die sie braucht.
    pub fn story(&self) -> Rect {
        let top_left = self.top_left();
        let from = top_left.min[0] + top_left.size[0] + BOARD_GAP;
        let to = self.target(0.0).min[0] - BOARD_GAP;
        let width = (to - from).min(520.0 * self.scale);
        // Mittig, soweit es der Platz erlaubt.
        let x = (0.5 * (self.window[0] - width)).clamp(from, (to - width).max(from));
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

    /// Die einstellbaren Größen der Anzeigen und der Schrift im Terminal.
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
        // Im kleinsten Fenster ist in beide Richtungen Schluss.
        for size in SIZES {
            assert_eq!(Layout::scaled([640.0, 360.0], size, 1.0).scale, 0.6, "{size}");
        }
        let font = |code| Layout::scaled(window, 1.0, code).desk(&[29, 6], &[10]).font;
        assert!((font(1.6) / font(1.0) - 1.6).abs() < 1e-9);
        assert!((font(0.8) / font(1.0) - 0.8).abs() < 1e-9);
    }

    #[test]
    fn the_menu_fits_every_window() {
        let pages: [(usize, Vec<Vec<usize>>); 4] = [
            (0, vec![vec![]; 6]),
            (3, vec![vec![7]; 7]),
            (0, vec![vec![1, 1]; 10]),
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
            // Die Bildmitte mit dem Schiff bleibt frei.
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

    /// Fenster von 640×480 bis 3840×2160, auch sehr breite und sehr schmale.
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
                            // Nur die verschobene: An ihrem Platz drängt sie mit
                            // Leistungsanzeige in niedrigen Fenstern an die Batterie.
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
        // „Du brauchst:“ mit sieben Bausteinen, fünf Vorschläge, drei Knöpfe.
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
