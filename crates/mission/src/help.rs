//! The help (key 0): tabs, rows, keys and texts as data together with their layout. `game` only
//! draws.
//!
//! Everything lies in design points (x right, y down, origin top left) on a panel of fixed size
//! that is scaled into the window as a whole; so nothing is cut off anywhere. [`page`] builds the
//! elements of one tab, [`place`] says where the panel goes. With programs (the learning mode and
//! the free game after it), keys whose system is not repaired yet are dimmed and name what is
//! missing.

use crate::{
    Systems,
    docking::keys::ThrusterKey,
    menu::wrap,
    modes::Kind,
    screen::{Rect, ViewKind},
};
use lang::{Text, t};
use sim::Aim;

/// Size of the panel in design points.
pub const SIZE: [f64; 2] = [880.0, 470.0];
const PAD: f64 = 22.0;
const INNER: f64 = SIZE[0] - 2.0 * PAD;
/// The content of a tab stands between these heights.
const TOP: f64 = 92.0;
const BOTTOM: f64 = 422.0;
const COLUMN_GAP: f64 = 26.0;
/// Character width per point of font size; Fira Mono has a fixed width.
const CHAR: f64 = 0.6;
/// Font sizes.
const BODY: f64 = 13.0;
const SMALL: f64 = 11.5;
const KEY: f64 = 12.0;
const CAP: f64 = 20.0;
const ROW: f64 = 23.0;
const HEADING: f64 = 22.0;

/// A tab of the help.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    /// First steps.
    Start,
    /// Flying by hand.
    Fly,
    /// The aiming aids.
    Aim,
    /// Docking at a station; not in learning mode.
    Dock,
    /// Asteroids and the guns; not in learning mode.
    Defence,
    /// The map.
    Map,
    /// Planning a flight.
    Plan,
    /// Only with programs.
    Terminal,
}

/// The tabs in their order. `outage`: the story with its programs; `open`: its free game.
pub fn tabs(outage: bool, open: bool) -> &'static [Tab] {
    const NORMAL: [Tab; 7] =
        [Tab::Start, Tab::Fly, Tab::Aim, Tab::Dock, Tab::Defence, Tab::Map, Tab::Plan];
    const OUTAGE: [Tab; 7] =
        [Tab::Start, Tab::Fly, Tab::Aim, Tab::Defence, Tab::Map, Tab::Plan, Tab::Terminal];
    const OPEN: [Tab; 8] = [
        Tab::Start,
        Tab::Fly,
        Tab::Aim,
        Tab::Dock,
        Tab::Defence,
        Tab::Map,
        Tab::Plan,
        Tab::Terminal,
    ];
    match (outage, open) {
        (true, true) => &OPEN,
        (true, false) => &OUTAGE,
        (false, _) => &NORMAL,
    }
}

impl Tab {
    /// The caption of the tab.
    pub fn title(self) -> Text {
        match self {
            Self::Start => Text::new("Erste Schritte", "First steps"),
            Self::Fly => Text::new("Fliegen", "Flying"),
            Self::Aim => Text::new("Ausrichten", "Pointing"),
            Self::Dock => Text::new("Andocken", "Docking"),
            Self::Defence => Text::new("Abwehr", "Defence"),
            Self::Map => Text::new("Karte", "Map"),
            Self::Plan => Text::new("Flug planen", "Plan a flight"),
            Self::Terminal => Text::new("Bordterminal", "Terminal"),
        }
    }

    /// The tab the help opens with.
    pub fn first(view: ViewKind, manual: bool, outage: bool, open: bool) -> Self {
        match view {
            ViewKind::Map => Self::Map,
            _ if manual => Self::Fly,
            _ if outage && !open => Self::Terminal,
            _ => Self::Start,
        }
    }

    /// The neighbour, going round.
    pub fn step(self, forward: bool, outage: bool, open: bool) -> Self {
        let tabs = tabs(outage, open);
        let i = tabs.iter().position(|&t| t == self).unwrap_or(0);
        let n = tabs.len();
        tabs[(i + if forward { 1 } else { n - 1 }) % n]
    }
}

/// A key or a gesture of the mouse.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Input {
    /// The space bar.
    Space,
    /// Enter.
    Enter,
    /// Escape.
    Escape,
    /// The tabulator key.
    Tab,
    /// The delete key.
    Delete,
    /// The shift key.
    Shift,
    /// Cmd or Ctrl.
    Command,
    /// Cursor up.
    Up,
    /// Cursor down.
    Down,
    /// Cursor left.
    Left,
    /// Cursor right.
    Right,
    /// The comma key.
    Comma,
    /// The period key.
    Period,
    /// F1.
    F1,
    /// F3.
    F3,
    /// A digit of the number row, 0 to 9.
    Digit(u8),
    /// A letter key, as an upper-case letter.
    Letter(char),
    /// The mouse wheel.
    Wheel,
    /// Dragging with the mouse.
    Drag,
    /// A mouse click.
    Click,
}

impl Input {
    /// Name of the `KeyCode` in Bevy; the mouse and Cmd have none.
    pub fn code(self) -> Option<String> {
        let fixed = match self {
            Self::Space => "Space",
            Self::Enter => "Enter",
            Self::Escape => "Escape",
            Self::Tab => "Tab",
            Self::Delete => "Delete",
            Self::Shift => "ShiftLeft",
            Self::Up => "ArrowUp",
            Self::Down => "ArrowDown",
            Self::Left => "ArrowLeft",
            Self::Right => "ArrowRight",
            Self::Comma => "Comma",
            Self::Period => "Period",
            Self::F1 => "F1",
            Self::F3 => "F3",
            Self::Digit(n) => return Some(format!("Digit{n}")),
            Self::Letter(c) => return Some(format!("Key{c}")),
            Self::Command | Self::Wheel | Self::Drag | Self::Click => return None,
        };
        Some(fixed.into())
    }

    /// Caption of the key cap.
    pub fn label(self) -> String {
        match self {
            Self::Space => t!("Leertaste", "Space").into(),
            Self::Enter => "Enter".into(),
            Self::Escape => "Esc".into(),
            Self::Tab => "Tab".into(),
            Self::Delete => t!("Entf", "Del").into(),
            Self::Shift => "Shift".into(),
            Self::Command if cfg!(target_os = "macos") => "Cmd".into(),
            Self::Command => t!("Strg", "Ctrl").into(),
            Self::Up => "↑".into(),
            Self::Down => "↓".into(),
            Self::Left => "←".into(),
            Self::Right => "→".into(),
            Self::Comma => ",".into(),
            Self::Period => ".".into(),
            Self::F1 => "F1".into(),
            Self::F3 => "F3".into(),
            Self::Digit(n) => n.to_string(),
            Self::Letter(c) => c.to_string(),
            Self::Wheel => t!("Mausrad", "Wheel").into(),
            Self::Drag => t!("Ziehen", "Drag").into(),
            Self::Click => t!("Klick", "Click").into(),
        }
    }

    /// Whether it is a gesture of the mouse rather than a key.
    pub fn mouse(self) -> bool {
        matches!(self, Self::Wheel | Self::Drag | Self::Click)
    }
}

/// What has to be repaired first in learning mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Need {
    /// Always available.
    Nothing,
    /// Any part of the manual control.
    Manual,
    /// The yaw thrusters.
    Yaw,
    /// The other control thrusters.
    Thrusters,
    /// Holding the attitude.
    Hold,
    /// The throttle.
    Throttle,
    /// Full throttle.
    Boost,
    /// The aiming aids.
    Aim,
    /// The engine program.
    Engine,
    /// The guns, at the player's command after the chapter about them.
    Guns,
    /// Practice rocks, from the chapter about the guns on.
    Drill,
    /// The exercise of the solar arrays, from the chapter about them on.
    Arrays,
    /// Autopilot and orbit do not come back.
    Autopilot,
}

impl Need {
    /// Is this missing right now? `None` in the normal game.
    fn missing(self, systems: Option<Systems>, open: bool) -> bool {
        let Some(s) = systems else { return false };
        !match self {
            Self::Nothing => true,
            Self::Manual => s.manual(),
            Self::Yaw => s.yaw,
            Self::Thrusters => s.thrusters,
            Self::Hold => s.hold,
            Self::Throttle => s.throttle,
            Self::Boost => s.boost,
            Self::Aim => s.aim,
            Self::Engine => s.engine,
            Self::Guns => s.guns,
            Self::Drill => s.drill,
            Self::Arrays => s.arrays,
            // The emergency autopilot of the free game.
            Self::Autopilot => open,
        }
    }

    /// The name of the missing system.
    pub fn system(self) -> &'static str {
        match self {
            Self::Aim => t!("Lageregelung", "Attitude control"),
            Self::Engine => t!("Triebwerk", "Engine"),
            Self::Autopilot => "Autopilot",
            Self::Guns | Self::Drill => t!("Abwehr", "Defence"),
            Self::Arrays => t!("Solarzellen", "Solar arrays"),
            _ => t!("Handsteuerung", "Manual control"),
        }
    }

    fn tag(self) -> String {
        t!(format!("gesperrt: {}", self.system()), format!("locked: {}", self.system()))
    }
}

/// What the help has to know about the game.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Context {
    /// The story: there are programs and a terminal.
    pub outage: bool,
    /// The story after its prologue, flown freely ([`crate::Stage::Open`]).
    pub open: bool,
    /// The systems repaired so far; `None` in the normal game.
    pub systems: Option<Systems>,
    /// Opened from the pause menu.
    pub from_menu: bool,
}

/// The role of a text, from which `game` chooses its colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    /// The title.
    Title,
    /// A heading.
    Heading,
    /// Ordinary text.
    Text,
    /// Secondary text.
    Dim,
    /// Barely visible text.
    Faint,
    /// Dimmed because locked.
    Off,
    /// "gesperrt: …" ("locked: …").
    Lock,
    /// Name of an aiming aid in its colour.
    Aim(Aim),
}

/// What a click does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Click {
    /// Show this tab.
    Tab(Tab),
    /// Close the help.
    Close,
}

/// One thing to draw, in design points.
#[derive(Clone, Debug, PartialEq)]
pub enum Element {
    /// A line of text.
    Text {
        /// Its box.
        rect: Rect,
        /// The words.
        text: String,
        /// Font size.
        size: f64,
        /// Colour role.
        tone: Tone,
        /// Centred instead of left-aligned.
        center: bool,
    },
    /// Box of a key; the caption is a text of its own on top.
    Cap {
        /// Its box.
        rect: Rect,
        /// Drawn as a mouse gesture rather than a key.
        mouse: bool,
        /// Dimmed because locked.
        locked: bool,
    },
    /// The symbol of an aiming aid.
    Symbol {
        /// Its box.
        rect: Rect,
        /// Which direction.
        aim: Aim,
        /// Dimmed because locked.
        locked: bool,
    },
    /// Dividing line.
    Rule(Rect),
    /// Something to click.
    Button {
        /// Its box.
        rect: Rect,
        /// Its caption.
        label: String,
        /// Font size.
        size: f64,
        /// What a click does.
        click: Click,
        /// Whether it is the one selected.
        chosen: bool,
    },
}

/// A whole page of the help.
pub struct Page {
    /// What to draw.
    pub elements: Vec<Element>,
    /// All keys named, for the completeness test.
    pub inputs: Vec<Input>,
}

fn rect(x: f64, y: f64, w: f64, h: f64) -> Rect {
    Rect { min: [x, y], size: [w, h] }
}

fn width(text: &str, size: f64) -> f64 {
    CHAR * size * text.chars().count() as f64
}

fn cap_width(label: &str) -> f64 {
    (width(label, KEY) + 12.0).max(24.0).ceil()
}

struct Sheet {
    page: Page,
    context: Context,
}

/// A column that is filled from top to bottom.
struct Column {
    x: f64,
    w: f64,
    /// Room for the key caps before the text.
    keys: f64,
    y: f64,
}

impl Column {
    fn new(x: f64, w: f64, keys: f64) -> Self {
        Self { x, w, keys, y: TOP }
    }
}

impl Sheet {
    fn missing(&self, need: Need) -> bool {
        need.missing(self.context.systems, self.context.open)
    }

    /// The learning mode as such, not the free game after it.
    fn lessons(&self) -> bool {
        self.context.outage && !self.context.open
    }

    fn text(&mut self, r: Rect, text: impl Into<String>, size: f64, tone: Tone, center: bool) {
        let text = text.into();
        self.page.elements.push(Element::Text { rect: r, text, size, tone, center });
    }

    /// Wrapped text from `(x, y)`; returns its height.
    fn lines(&mut self, x: f64, y: f64, w: f64, text: &str, size: f64, tone: Tone) -> f64 {
        let line = (1.35 * size).ceil();
        let lines = wrap(text, (w / (CHAR * size)) as usize);
        for (i, l) in lines.iter().enumerate() {
            self.text(rect(x, y + i as f64 * line, w, line), l.clone(), size, tone, false);
        }
        lines.len() as f64 * line
    }

    fn paragraph(&mut self, c: &mut Column, text: &str, tone: Tone) {
        c.y += self.lines(c.x, c.y, c.w, text, BODY, tone) + 8.0;
    }

    fn heading(&mut self, c: &mut Column, text: &str) {
        if c.y > TOP {
            c.y += 8.0;
        }
        self.text(rect(c.x, c.y, c.w, HEADING - 4.0), text, BODY, Tone::Heading, false);
        c.y += HEADING;
    }

    fn cap(&mut self, x: f64, y: f64, input: Input, locked: bool) -> f64 {
        let label = input.label();
        let w = cap_width(&label);
        let r = rect(x, y, w, CAP);
        self.page.elements.push(Element::Cap { rect: r, mouse: input.mouse(), locked });
        let tone = if locked { Tone::Off } else { Tone::Text };
        self.text(r, label, KEY, tone, true);
        self.page.inputs.push(input);
        w
    }

    /// Keys side by side; a plus stands after Shift and Cmd.
    fn caps(&mut self, x: f64, y: f64, keys: &[Input], locked: bool) {
        let mut x = x;
        for (i, &key) in keys.iter().enumerate() {
            x += self.cap(x, y, key, locked) + 4.0;
            if i + 1 < keys.len() && matches!(key, Input::Shift | Input::Command) {
                self.text(rect(x - 3.0, y, 9.0, CAP), "+", KEY, Tone::Dim, true);
                x += 7.0;
            }
        }
    }

    /// Keys and what they do; if locked, the missing system is named on the right.
    fn row(&mut self, c: &mut Column, keys: &[Input], text: &str, need: Need) {
        let locked = self.missing(need);
        self.caps(c.x, c.y, keys, locked);
        let tag = if locked { need.tag() } else { String::new() };
        let tag_width = if locked { width(&tag, SMALL) + 8.0 } else { 0.0 };
        let (x, w) = (c.x + c.keys, c.w - c.keys - tag_width);
        let tone = if locked { Tone::Off } else { Tone::Text };
        // One line is centred on the cap.
        let h = self.lines(x, c.y + 1.0, w, text, BODY, tone);
        if locked {
            let r = rect(c.x + c.w - tag_width + 8.0, c.y + 1.0, tag_width - 8.0, CAP - 2.0);
            self.text(r, tag, SMALL, Tone::Lock, false);
        }
        c.y += ROW.max(h + 5.0);
    }

    /// One sentence per row, with plenty of air: "First steps".
    fn step(&mut self, c: &mut Column, keys: &[Input], text: &str) {
        self.caps(c.x, c.y, keys, false);
        let h = self.lines(c.x + c.keys, c.y + 1.0, c.w - c.keys, text, 14.0, Tone::Text);
        c.y += h.max(CAP) + 22.0;
    }

    /// Keys arranged as on the keyboard, with the movement below.
    fn pad(&mut self, c: &mut Column, keys: [[(char, Text, Need); 3]; 2]) {
        const SIZE: [f64; 2] = [94.0, 46.0];
        for (line, row) in keys.into_iter().enumerate() {
            for (i, (letter, name, need)) in row.into_iter().enumerate() {
                let locked = self.missing(need);
                // The lower row is offset as on the keyboard.
                let x = c.x + i as f64 * (SIZE[0] + 4.0) + line as f64 * 12.0;
                let y = c.y + line as f64 * (SIZE[1] + 4.0);
                let r = rect(x, y, SIZE[0], SIZE[1]);
                self.page.elements.push(Element::Cap { rect: r, mouse: false, locked });
                let tone = if locked { Tone::Off } else { Tone::Text };
                let dim = if locked { Tone::Off } else { Tone::Dim };
                self.text(rect(x, y + 4.0, SIZE[0], 20.0), letter.to_string(), 15.0, tone, true);
                self.text(rect(x, y + 25.0, SIZE[0], 16.0), name.get(), SMALL, dim, true);
                self.page.inputs.push(Input::Letter(letter));
            }
        }
        c.y += 2.0 * SIZE[1] + 4.0;
    }

    fn start(&mut self) {
        use Input as I;
        let mut c = Column::new(PAD, INNER, 170.0);
        c.y += 6.0;
        let intro = if self.context.open {
            t!(
                "Der Notautopilot (höchstens 0,1 g) bringt dich zum Ziel, Enter fliegt weiter. Deine Programme liegen im Terminal (Punkt).",
                "The emergency autopilot (0.1 g at most) can take you there, Enter flies on. Your programs are in the terminal (period)."
            )
        } else if self.context.outage {
            t!(
                "Die Bordsysteme sind ausgefallen und dein Schiff treibt. Du schreibst sie Schritt für Schritt neu.",
                "The ship's systems have failed and you are drifting. You will rewrite them step by step."
            )
        } else {
            t!(
                "Der Autopilot bringt dich allein zum Ziel (oben rechts): Gas geben, wenden, bremsen. Danach fliegt Enter weiter.",
                "The autopilot can take you to the target (top right) alone: speed up, flip, brake. Then Enter flies on."
            )
        };
        c.y += self.lines(c.x, c.y, c.w, intro, 14.0, Tone::Text) + 24.0;
        if self.lessons() {
            self.step(
                &mut c,
                &[I::Period],
                t!(
                    "Der Punkt öffnet das Bordterminal. Dort steht deine nächste Aufgabe.",
                    "The period key opens the terminal. Your next task is waiting there."
                ),
            );
        }
        self.step(
            &mut c,
            &[I::Drag, I::Wheel],
            t!(
                "Umsehen: mit gedrückter Maustaste ziehen. Das Mausrad holt dich näher heran.",
                "Look around: drag with the mouse button held. The wheel zooms."
            ),
        );
        self.step(
            &mut c,
            &[I::Up, I::Down, I::Space],
            t!(
                "Die Zeit schneller oder langsamer laufen lassen. Die Leertaste hält sie an.",
                "Make time run faster or slower. Space stops it."
            ),
        );
        self.step(
            &mut c,
            &[I::Letter('M')],
            t!(
                "M zeigt die Karte mit der ganzen Reise. Noch einmal M bringt dich zurück zum Schiff.",
                "M shows the map with the whole journey. M again takes you back to the ship."
            ),
        );
        if !self.lessons() {
            self.step(
                &mut c,
                &[I::Letter(Kind::Manual.key()), I::Letter(Kind::Autopilot.key())],
                t!(
                    "Selbst fliegen: N. Zurück zum Autopiloten: P. Rechts am Rand stehen beide auch als Schalter.",
                    "Fly yourself: N. Back to the autopilot: P. Both are also switches at the right edge."
                ),
            );
        }
        self.step(
            &mut c,
            &[I::Escape],
            t!(
                "Das Menü: speichern, laden, Einstellungen (auch der Ton).",
                "The menu: save, load, settings (sound too)."
            ),
        );
    }

    fn fly(&mut self) {
        use Input as I;
        use Need as N;
        let right = 306.0;
        let mut c = Column::new(PAD, INNER - right - COLUMN_GAP, 90.0);
        self.heading(&mut c, t!("Wer steuert?", "Who is flying?"));
        let autopilot = if self.lessons() { N::Autopilot } else { N::Nothing };
        for (keys, text, need) in [
            (I::Letter(Kind::Autopilot.key()), t!("Autopilot", "Autopilot"), autopilot),
            (
                I::Letter(Kind::Manual.key()),
                t!("Selbst steuern / antriebslos", "Fly by hand / coast"),
                N::Manual,
            ),
            (
                I::Digit(4),
                t!("In eine Umlaufbahn einschwenken", "Settle into an orbit"),
                N::Autopilot,
            ),
            (
                I::Letter('H'),
                t!("Drehung selbst bremsen an / aus", "Stop spinning by itself on/off"),
                N::Hold,
            ),
        ] {
            // After the prologue Shift on the same key is the trade captain.
            let text = if self.context.open && keys == I::Letter('H') {
                t!("Drehbremse; Shift: Kapitän", "spin brake; Shift: captain")
            } else {
                text
            };
            self.row(&mut c, &[keys], text, need);
        }
        if self.context.outage {
            let text = t!("Triebwerksprogramm an / aus", "Engine program on / off");
            let keys: &[I] = if self.context.open { &[I::Shift, I::Comma] } else { &[I::Comma] };
            self.row(&mut c, keys, text, N::Engine);
        }
        self.heading(&mut c, t!("Haupttriebwerk (Schub)", "Main engine (thrust)"));
        let more = t!("mehr / weniger Schub", "more / less thrust");
        self.row(&mut c, &[I::Letter('V'), I::Letter('C')], more, N::Throttle);
        self.row(&mut c, &[I::Letter('B')], t!("voller Schub", "full thrust"), N::Boost);
        self.row(&mut c, &[I::Letter('X')], t!("Schub aus", "thrust off"), N::Nothing);
        let text = t!("Bremsschub der Vorschau", "thrust of the preview");
        self.row(&mut c, &[I::Shift, I::Letter('X')], text, N::Boost);
        if self.context.outage {
            let text = t!("Übung der Solarzellen an / aus", "Solar array exercise on / off");
            self.row(&mut c, &[I::Letter('T')], text, N::Arrays);
        }
        if self.context.open {
            self.time(&mut c);
        } else if !self.context.outage {
            // Their names say enough without a heading of their own.
            c.y += 8.0;
            self.time(&mut c);
            let text = t!("Solarzellen aus- / einklappen", "Solar arrays open / fold");
            self.row(&mut c, &[I::Letter('T')], text, N::Nothing);
        }

        let mut c = Column::new(PAD + INNER - right, right, 0.0);
        self.heading(&mut c, t!("Drehen", "Turning"));
        let turn = |de, en| Text::new(de, en);
        self.pad(
            &mut c,
            [
                [
                    ('Q', turn("Rollen links", "roll left"), N::Thrusters),
                    ('W', turn("Nase runter", "nose down"), N::Thrusters),
                    ('E', turn("Rollen rechts", "roll right"), N::Thrusters),
                ],
                [
                    ('A', turn("Nase links", "nose left"), N::Yaw),
                    ('S', turn("Nase hoch", "nose up"), N::Thrusters),
                    ('D', turn("Nase rechts", "nose right"), N::Yaw),
                ],
            ],
        );
        self.heading(&mut c, t!("Schieben (Steuerdüsen)", "Shifting (thrusters)"));
        let t = N::Thrusters;
        self.pad(
            &mut c,
            [
                [
                    ('U', turn("hoch", "up"), t),
                    ('I', turn("vor", "forward"), t),
                    ('O', turn("runter", "down"), t),
                ],
                [
                    ('J', turn("links", "left"), t),
                    ('K', turn("zurück", "back"), t),
                    ('L', turn("rechts", "right"), t),
                ],
            ],
        );
        // Not in the prologue, which has no station keys.
        if !self.lessons() {
            c.y += 8.0;
            c.keys = 34.0;
            let text = t!("Feinsteuerung (nah: Andocken)", "Fine control (near: docking)");
            self.row(&mut c, &[I::Letter('G')], text, N::Nothing);
        }
        if self.missing(N::Thrusters) {
            let note = t!("Gedämpft = gesperrt: Handsteuerung", "Dimmed = locked: Manual control");
            self.text(rect(c.x, c.y + 8.0, c.w, 16.0), note, SMALL, Tone::Lock, false);
        }
    }

    fn time(&mut self, c: &mut Column) {
        use Input as I;
        let faster = t!("Zeit schneller / langsamer", "time faster / slower");
        self.row(c, &[I::Up, I::Down], faster, Need::Nothing);
        self.row(c, &[I::Space], t!("Pause", "pause"), Need::Nothing);
    }

    fn aim(&mut self) {
        use Input as I;
        let mut c = Column::new(PAD, INNER, 0.0);
        self.paragraph(
            &mut c,
            t!(
                "Die Nase dreht sich in die gewählte Richtung und bleibt dort. Dieselbe Taste noch einmal schaltet ab. Die Zeichen findest du auch in der Anzeige unten.",
                "The nose turns to the chosen direction and stays there. Press the same key again to stop. You find the same symbols on the display below."
            ),
            Tone::Text,
        );
        let locked = self.missing(Need::Aim);
        if locked {
            self.paragraph(&mut c, &Need::Aim.tag(), Tone::Lock);
        }
        let shift = |n| vec![I::Shift, I::Digit(n)];
        let digit = |n| vec![I::Digit(n)];
        let rows = [
            (
                digit(5),
                Aim::Prograde,
                Text::new("Prograd", "Prograde"),
                Text::new(
                    "in Flugrichtung: Schub macht dich schneller",
                    "along your path: thrust speeds you up",
                ),
            ),
            (
                digit(6),
                Aim::Retrograde,
                Text::new("Retrograd", "Retrograde"),
                Text::new(
                    "gegen die Flugrichtung: Schub bremst dich",
                    "against your path: thrust slows you down",
                ),
            ),
            (
                digit(7),
                Aim::Target,
                Text::new("Zum Ziel", "Target"),
                Text::new("direkt auf dein Flugziel", "straight at your destination"),
            ),
            (
                shift(7),
                Aim::AntiTarget,
                Text::new("Vom Ziel weg", "Antitarget"),
                Text::new("genau vom Flugziel weg", "straight away from your destination"),
            ),
            (
                digit(8),
                Aim::Normal,
                Text::new("Normal", "Normal"),
                Text::new(
                    "quer zur Bahnebene: Schub kippt deine Bahn",
                    "across your orbit plane: thrust tilts your path",
                ),
            ),
            (
                shift(8),
                Aim::AntiNormal,
                Text::new("Antinormal", "Antinormal"),
                Text::new("die Gegenrichtung von Normal", "the opposite of normal"),
            ),
            (
                digit(9),
                Aim::RadialOut,
                Text::new("Radial", "Radial"),
                Text::new(
                    "weg vom Körper, den du gerade umkreist",
                    "away from the body you are circling",
                ),
            ),
            (
                shift(9),
                Aim::RadialIn,
                Text::new("Radial innen", "Radial in"),
                Text::new("zu diesem Körper hin", "towards that body"),
            ),
        ];
        c.y += 4.0;
        for (keys, aim, name, what) in rows {
            self.caps(c.x, c.y, &keys, locked);
            let symbol = rect(c.x + 86.0, c.y + 1.0, 18.0, 18.0);
            self.page.elements.push(Element::Symbol { rect: symbol, aim, locked });
            let tone = if locked { Tone::Off } else { Tone::Aim(aim) };
            self.text(rect(c.x + 112.0, c.y + 1.0, 120.0, 18.0), name.get(), BODY, tone, false);
            let tone = if locked { Tone::Off } else { Tone::Text };
            let r = rect(c.x + 240.0, c.y + 1.0, c.w - 240.0, 18.0);
            self.text(r, what.get(), BODY, tone, false);
            c.y += 27.0;
        }
        c.y += 6.0;
        if !self.lessons() {
            self.caps(c.x, c.y, &[I::Comma], false);
            let text = t!(
                "Prograd und Retrograd: gegen die Bahn oder eine nahe Station",
                "Prograde and retrograde: the orbit or a station near you"
            );
            let r = rect(c.x + 112.0, c.y + 1.0, c.w - 112.0, 18.0);
            self.text(r, text, BODY, Tone::Text, false);
            c.y += 27.0;
        }
        self.paragraph(
            &mut c,
            t!(
                "Sie meinen das Tempo links: unterwegs zum Ziel, nahe einer Station zu ihr, im Abbaufeld zum Feld oder gewählten Brocken (Tab, Klick). Dort bremst Retrograd mit Schub bis 0.",
                "They mean the speed on the left: to the destination on the way, to a station near it, in a field to the field or chosen rock (Tab, click). There retrograde with thrust brakes to 0."
            ),
            Tone::Dim,
        );
    }

    fn dock(&mut self) {
        let both = |a: ThrusterKey, b: ThrusterKey| {
            vec![Input::Letter(a.letter()), Input::Letter(b.letter())]
        };
        use Input as I;
        use Need::Nothing as free;
        let [mut l, mut r] = Self::columns(124.0);
        r.keys = 0.0;
        self.heading(&mut l, t!("Tasten", "Keys"));
        // After the prologue the dock also trades, on the next key.
        let mut services = vec![I::Digit(5), I::Digit(6), I::Digit(7)];
        let mut served = t!("angedockt: Stationsdienste", "docked: station services");
        if self.context.open {
            services.push(I::Digit(8));
            served = t!("angedockt: Dienste, Handel", "docked: services, trade");
        }
        let mut rows = vec![
            (vec![I::Letter('G')], t!("Andocken, ablegen; fern: fein", "dock, undock; far: fine")),
            (services, served),
            (vec![I::Digit(7)], t!("Schiff zum Dock drehen", "turn the ship to the dock")),
            (
                both(ThrusterKey::J, ThrusterKey::L),
                t!("nach links / rechts", "to the left / right"),
            ),
            (both(ThrusterKey::I, ThrusterKey::K), t!("nach oben / unten", "up / down")),
            (both(ThrusterKey::O, ThrusterKey::U), t!("näher / weiter weg", "closer / away")),
            (
                vec![I::Shift],
                t!("halten: volle Kraft, schneller drehen", "hold: full force, faster turns"),
            ),
            (vec![I::Digit(1)], t!("Blick aus der Luke an / aus", "view from the hatch on / off")),
            (
                vec![I::Shift, I::Letter('G')],
                t!("Pfeile am Schiff an / aus", "arrows at the ship on / off"),
            ),
            (vec![I::Tab], t!("nächstes Dock; Shift: voriges", "next dock; Shift: previous")),
            (vec![I::Letter('H')], t!("Bremsen an / aus", "braking on / off")),
            (vec![I::Enter], t!("angedockt: weiterfliegen", "docked: fly on")),
        ];
        if self.context.open {
            // One row for both: the column has no room for another.
            let both = t!("zum Dock drehen; Programm", "turn to dock; program");
            rows[2] = (vec![I::Digit(7), I::Digit(8)], both);
        }
        for (keys, text) in rows {
            self.row(&mut l, &keys, text, free);
        }
        self.heading(&mut r, t!("So geht es", "How to do it"));
        self.paragraph(
            &mut r,
            t!(
                "Unter 5 km vor einer Station (Erde, Mars, Ceres, Vesta). Die Scheibe blickt aus der Luke, der Bug ist links, außen ebenso.",
                "Within 5 km of a station (Earth, Mars, Ceres, Vesta). The disc looks out of the hatch, nose left, and so does the outside view."
            ),
            Tone::Text,
        );
        self.paragraph(
            &mut r,
            t!(
                "1. Taste 7: das Schiff dreht sich passend, der Ring kommt in die Mitte.",
                "1. Press 7: the ship turns the right way, the ring moves to the middle."
            ),
            Tone::Text,
        );
        self.paragraph(
            &mut r,
            t!(
                "2. Zum Kreuz fliegen: die helle Taste am Rand oder am Pfeil.",
                "2. Fly to the cross: the lit key on the rim or on its arrow."
            ),
            Tone::Text,
        );
        self.paragraph(
            &mut r,
            t!(
                "3. Mit O näher, ohne Taste wird gebremst. Prograd auf dem Dock: Kurs stimmt.",
                "3. O: closer, no key: braking. Prograde on the dock: your course is good."
            ),
            Tone::Text,
        );
        self.heading(&mut r, t!("Kontakt", "Contact"));
        self.paragraph(
            &mut r,
            t!(
                "Andocken: höchstens 0,3 m/s, 0,5 m daneben, 5 Grad schief, 0,1 m/s seitlich.",
                "To dock: at most 0.3 m/s, 0.5 m aside, 5 degrees tilted, 0.1 m/s sideways."
            ),
            Tone::Text,
        );
        self.paragraph(
            &mut r,
            t!(
                "Sonst prallst du ab und erfährst warum. Über 2 m/s ist es ein Absturz.",
                "Otherwise you bounce and are told why. Over 2 m/s it is a crash."
            ),
            Tone::Text,
        );
    }

    fn defence(&mut self) {
        use Input as I;
        use Need::Nothing as free;
        let [mut l, mut r] = Self::columns(112.0);
        r.keys = 0.0;
        self.heading(&mut l, t!("Tasten", "Keys"));
        let (lessons, open) = (self.context.outage, self.context.open);
        let guns = if lessons && !open { Need::Guns } else { free };
        let automatic = if lessons { Need::Guns } else { free };
        let (practice, needed) = if lessons {
            (t!("Probe mit Brocken an / aus", "start / stop a trial"), Need::Drill)
        } else {
            (t!("Übungsalarm", "practice alarm"), free)
        };
        for (keys, text, need) in [
            (vec![I::Letter('F')], t!("halten: feuern", "hold: fire"), guns),
            (
                vec![I::Tab],
                t!("Brocken wählen (Shift: zurück)", "choose a rock (Shift: back)"),
                guns,
            ),
            (vec![I::Click], t!("auf eine Marke: wählen", "on a mark: choose it"), guns),
            (
                vec![I::Shift, I::Letter('P')],
                t!("Automatik an / aus", "automatic on / off"),
                automatic,
            ),
            (vec![I::Shift, I::Letter('B')], practice, needed),
            (
                vec![I::Shift, I::Letter('T')],
                t!("Traktorstrahl an / aus", "tractor beam on / off"),
                free,
            ),
        ] {
            self.row(&mut l, &keys, text, need);
        }
        self.paragraph(
            &mut l,
            t!(
                "Die Automatik beginnt eingeschaltet. Solange du feuerst, schießt du selbst: auf den gewählten Brocken, sonst auf den dringendsten. Reichweite 3 km.",
                "The automatic defence starts on. While you hold fire you shoot yourself: at the chosen rock, else at the most urgent one. Range 3 km."
            ),
            Tone::Text,
        );
        let note = if open {
            t!(
                "Von Hand schießt du jederzeit. Die Automatik braucht das Vorhaben Abwehr; dann kommen auch echte Schwärme. Die Probe kostet nichts.",
                "You can always fire by hand. The automatic needs the defence project; from then on real swarms come too. A trial costs nothing."
            )
        } else if lessons {
            t!(
                "Die Geschütze gehören dir nach Kapitel 6. In der Probe lenkt sie dein Programm, und das Schiff geht nie verloren.",
                "The guns are yours after chapter 6. In a trial your program aims them, and the ship is never lost."
            )
        } else {
            t!(
                "Übungsalarm: nur im freien Flug, weiter als 10 km von einer Station.",
                "Practice alarm: only in free flight, more than 10 km from a station."
            )
        };
        self.paragraph(&mut l, note, Tone::Dim);

        self.heading(&mut r, t!("Die Marken", "The marks"));
        self.paragraph(
            &mut r,
            t!(
                "Rot mit Entfernung und Sekunden: trifft das Schiff. Klein und grau: fliegt vorbei. Doppelt: gewählt. Pfeil am Rand: außerhalb des Bildes.",
                "Red with distance and seconds: will strike the ship. Small and grey: passes by. Double: chosen. Arrow at the edge: out of view."
            ),
            Tone::Text,
        );
        // There are no swarms under way in the lessons, only trials.
        if lessons && !open {
            return;
        }
        self.heading(&mut r, t!("Treffer", "Hits"));
        self.paragraph(
            &mut r,
            t!(
                "Jeder Treffer kostet Rumpf; bei 0 ist das Schiff verloren. Angedockt reparierst du und lädst Munition nach.",
                "Every hit costs hull; at 0 the ship is lost. Docked, you repair and reload."
            ),
            Tone::Text,
        );
        self.heading(&mut r, t!("Schwärme", "Swarms"));
        if open {
            return self.paragraph(
                &mut r,
                t!(
                    "Sie kommen erst, wenn die Abwehr gelöst ist. Esc, Einstellungen: aus, selten oder oft.",
                    "They only come once the defence is solved. Esc, Settings: off, rare or often."
                ),
                Tone::Text,
            );
        }
        self.paragraph(
            &mut r,
            t!(
                "Erfunden, damit unterwegs etwas passiert: echte Asteroiden sind so weit auseinander, dass man keinem begegnet. Esc, Einstellungen: aus, selten oder oft.",
                "Invented, so that something happens on the way: real asteroids are so far apart that you would never meet one. Esc, Settings: off, rare or often."
            ),
            Tone::Text,
        );
    }

    fn columns(keys: f64) -> [Column; 2] {
        let w = (INNER - COLUMN_GAP) / 2.0;
        [Column::new(PAD, w, keys), Column::new(PAD + w + COLUMN_GAP, w, keys)]
    }

    fn map(&mut self) {
        use Input as I;
        use Need::Nothing as free;
        let [mut l, mut r] = Self::columns(104.0);
        self.heading(&mut l, t!("Ansicht wechseln", "Switch view"));
        self.row(&mut l, &[I::Letter('M')], t!("Karte auf / zu", "map open / closed"), free);
        self.row(&mut l, &[I::Digit(1)], t!("Schiffsansicht", "ship view"), free);
        self.row(&mut l, &[I::Digit(2)], t!("Karte", "map"), free);
        self.heading(&mut l, t!("Mit der Maus", "With the mouse"));
        self.row(
            &mut l,
            &[I::Drag],
            t!("drehen, in der Karte auch kippen", "rotate, on the map also tilt"),
            free,
        );
        self.row(&mut l, &[I::Wheel], t!("näher heran / weiter weg", "zoom in / out"), free);
        let pick = if self.lessons() {
            t!("Karte: Körper oder Schiff wählen", "map: pick a body or the ship")
        } else {
            t!("Karte: anklicken, dann „Fliegen“", "map: click, then “Fly there”")
        };
        self.row(&mut l, &[I::Click], pick, free);
        self.row(
            &mut l,
            &[I::Tab],
            t!("Karte: zum nächsten springen", "map: jump to the next one"),
            free,
        );
        self.row(
            &mut l,
            &[I::Shift, I::Tab],
            t!("Karte: zum vorigen springen", "map: jump to the previous"),
            free,
        );
        if !self.context.outage || self.context.open {
            let others = t!("Karte: andere Schiffe an / aus", "map: other ships on / off");
            self.row(&mut l, &[I::Period], others, free);
        }
        self.paragraph(
            &mut l,
            t!(
                "Die Punkte im Asteroidengürtel sind nur ein Bild.",
                "The dots of the asteroid belt are only a picture."
            ),
            Tone::Dim,
        );

        self.heading(&mut r, t!("Zeit", "Time"));
        self.time(&mut r);
        self.heading(&mut r, t!("Menü und Anzeige", "Menu and display"));
        self.row(&mut r, &[I::Escape], t!("Menü: speichern, laden …", "menu: save, load …"), free);
        self.row(
            &mut r,
            &[I::Delete],
            t!("im Menü: Spielstand löschen", "in the menu: delete a save"),
            free,
        );
        self.row(&mut r, &[I::Digit(0), I::F1], t!("diese Hilfe", "this help"), free);
        // In learning mode 3 uncovers a hint.
        let speed: &[I] = if self.context.outage { &[I::F3] } else { &[I::Digit(3), I::F3] };
        let show = t!("Bildrate anzeigen an / aus", "show frame rate on / off");
        self.row(&mut r, speed, show, free);
        let key = if self.context.outage { I::F3 } else { I::Digit(3) };
        let vsync = t!("dann: VSync aus / an", "then: VSync off / on");
        self.row(&mut r, &[I::Shift, key], vsync, free);
    }

    /// The next leg, the fresh journey and starting over.
    fn plan(&mut self) {
        if self.lessons() {
            return self.plan_lesson();
        }
        use Input as I;
        use Need::Nothing as free;
        let [mut l, mut r] = Self::columns(124.0);
        r.keys = 118.0;
        self.heading(&mut l, t!("Weiterfliegen", "Flying on"));
        self.paragraph(
            &mut l,
            t!(
                "Oben links steht, wohin Enter fliegt (Klick: Liste der Ziele), wie lange und mit wie viel Treibstoff. Los geht es, wo du bist.",
                "Top left shows where Enter flies (click: list of targets), how long and the propellant. You set off from where you are."
            ),
            Tone::Dim,
        );
        let target = t!("Ziel (Z oder Y, egal)", "target (Z or Y)");
        self.row(&mut l, &[I::Letter('Z'), I::Letter('Y')], target, free);
        let thrust = if self.context.open {
            t!("Schub, höchstens 0,1 g", "thrust, 0.1 g at most")
        } else {
            t!("Schub des Autopiloten", "thrust of the autopilot")
        };
        self.row(&mut l, &[I::Shift, I::Letter('V'), I::Letter('C')], thrust, free);
        self.row(&mut l, &[I::Enter], t!("losfliegen", "set off"), free);
        self.paragraph(
            &mut l,
            t!(
                "Ziel ist eine Station oder ein Planet selbst, mit eigener, tieferer Umlaufbahn.",
                "The target is a station, or a planet itself, with an orbit of its own further down."
            ),
            Tone::Dim,
        );
        self.heading(&mut l, t!("Tank zu klein?", "Tank too small?"));
        self.paragraph(
            &mut l,
            t!(
                "Die Zeile wird rot. Weniger Schub (Shift+C) spart Treibstoff, dauert aber länger. Sonst an einer Station auftanken.",
                "The line turns red. Less thrust (Shift+C) saves propellant but takes longer. Otherwise refuel at a station."
            ),
            Tone::Dim,
        );

        self.heading(&mut r, t!("Neu beginnen", "Starting afresh"));
        let day = t!("Startdatum", "start date");
        self.row(&mut r, &[I::Left, I::Right], day, free);
        let month = t!("30 Tage", "30 days");
        self.row(&mut r, &[I::Shift, I::Left, I::Right], month, free);
        let fresh = t!("neue Reise von der Erde", "new journey from Earth");
        self.row(&mut r, &[I::Shift, I::Enter], fresh, free);
        let over = t!("nach einem Absturz: zurück", "after a crash: back");
        self.row(&mut r, &[I::Letter('R')], over, free);
        r.y += 6.0;
        self.paragraph(
            &mut r,
            t!(
                "Shift+Enter fragt nach: zweimal drücken. R führt zum letzten Dock zurück. Von vorn beginnen: im Menü (Esc).",
                "Shift+Enter asks: press twice. R returns to the last dock. Starting over: in the menu (Esc)."
            ),
            Tone::Dim,
        );
        let resume = t!("Autopilot: weiter", "autopilot: resume");
        self.row(&mut r, &[I::Letter(Kind::Autopilot.key())], resume, Need::Autopilot);
        r.y += 6.0;
        self.paragraph(
            &mut r,
            t!(
                "Beim Planen steht die Zeit. Muss der Autopilot erst auf seiner Bahn warten, sagt die Anzeige, wie lange.",
                "Time stops while planning. If the autopilot must first wait on its orbit, the display says how long."
            ),
            Tone::Dim,
        );
    }

    /// In the learning mode Enter keeps planning a fresh journey.
    fn plan_lesson(&mut self) {
        use Input as I;
        use Need::Nothing as free;
        let [mut l, mut r] = Self::columns(124.0);
        // On the right there are only single keys.
        r.keys = 44.0;
        self.heading(&mut l, t!("Neuen Flug wählen", "Choose a new flight"));
        self.paragraph(
            &mut l,
            t!(
                "Oben links steht deine Wahl („Neuer Flug“), ein Klick zeigt alle Ziele. Sie gilt erst mit Enter.",
                "Your choice is shown top left (“New flight”), a click lists the targets. It counts with Enter."
            ),
            Tone::Dim,
        );
        let target = t!("nächstes Ziel (Z oder Y, egal)", "next target (Z or Y, both work)");
        self.row(&mut l, &[I::Letter('Z'), I::Letter('Y')], target, free);
        let day = t!("Start 1 Tag früher / später", "start 1 day earlier / later");
        self.row(&mut l, &[I::Left, I::Right], day, free);
        let month = t!("Start 30 Tage früher / später", "start 30 days earlier / later");
        self.row(&mut l, &[I::Shift, I::Left, I::Right], month, free);
        let thrust = t!("mehr / weniger Schub (g)", "more / less thrust (g)");
        self.row(&mut l, &[I::Shift, I::Letter('V'), I::Letter('C')], thrust, free);
        self.row(&mut l, &[I::Enter], t!("planen und losfliegen", "plan and go"), free);

        self.heading(&mut r, t!("Laufender Flug", "Current flight"));
        let again = t!("derselbe Flug von vorn, voller Tank", "same flight again, full tank");
        self.row(&mut r, &[I::Letter('R')], again, free);
        r.y += 6.0;
        self.paragraph(
            &mut r,
            t!(
                "Während neu geplant wird, steht die Zeit. Klappt es nicht, bleibt der alte Flug.",
                "Time stands still while replanning. If planning fails, the old flight remains."
            ),
            Tone::Dim,
        );
        self.paragraph(
            &mut r,
            t!(
                "Ein Flug zu einer Station endet 3 km hinter ihr, dort bleibt der Autopilot. Kurz vor der Ankunft läuft die Zeit 1x.",
                "A flight to a station ends 3 km behind it, where the autopilot stays. Just before arrival time runs at 1x."
            ),
            Tone::Dim,
        );
        self.paragraph(
            &mut r,
            t!(
                "Braucht ein Flug mehr Treibstoff, als der Tank fasst, kommt er nie an.",
                "A flight that needs more propellant than the tank holds never arrives."
            ),
            Tone::Dim,
        );
    }

    fn terminal(&mut self) {
        use Input as I;
        use Need::Nothing as free;
        let mut c = Column::new(PAD, INNER, 120.0);
        let intro = if self.context.open {
            t!(
                "Scanner, Abwehr, Solarzellen, Strahl und die Projekte (Andocken, Kapitän, Autopilot) schreibst du in Rust. Was gelöst ist, tut im Flug seinen Dienst; Beim Autopiloten wählst du: deiner oder der eingebaute.",
                "You write scanner, defence, arrays, beam and the projects (docking, captain, autopilot) in Rust. What is solved does its job in flight; For the autopilot you choose: yours or the built-in one."
            )
        } else {
            t!(
                "Die ausgefallenen Systeme schreibst du neu, in der Programmiersprache Rust. Ist eine Aufgabe geschafft, kommt die Taste zurück.",
                "You rewrite the failed systems in the Rust programming language. Solve a task and its key comes back."
            )
        };
        self.paragraph(&mut c, intro, Tone::Text);
        c.y += 6.0;
        self.row(&mut c, &[I::Period], t!("Bordterminal öffnen", "open the terminal"), free);
        let save = t!(
            "speichern: das Schiff lädt deinen Code sofort",
            "save: the ship loads your code at once"
        );
        self.row(&mut c, &[I::Command, I::Letter('S')], save, free);
        let ask = t!(
            "zwischen Code und Frage an den Bordcomputer wechseln",
            "switch between code and asking the computer"
        );
        self.row(&mut c, &[I::Command, I::Letter('E')], ask, free);
        self.row(
            &mut c,
            &[I::Escape],
            t!("Terminal schließen, zurück zum Flug", "close the terminal, back to flying"),
            free,
        );
        let hint = t!(
            "nächsten Tipp aufdecken (bei offenem Terminal: Knopf „Tipp“)",
            "show the next hint (terminal open: button “Tip”)"
        );
        self.row(&mut c, &[I::Digit(3)], hint, free);
        let engine = t!("Triebwerksprogramm zünden / abbrechen", "start / stop the engine program");
        let keys: &[I] = if self.context.open { &[I::Shift, I::Comma] } else { &[I::Comma] };
        self.row(&mut c, keys, engine, Need::Engine);
        c.y += 10.0;
        self.paragraph(
            &mut c,
            t!(
                "Rechts neben dem Terminal beantwortet der Bordcomputer Fragen. Die Lösung verrät er nicht.",
                "Next to the terminal the board computer answers questions. It will not give away the solution."
            ),
            Tone::Dim,
        );
    }
}

/// The page for the tab.
pub fn page(tab: Tab, context: Context) -> Page {
    let mut s = Sheet { page: Page { elements: Vec::new(), inputs: Vec::new() }, context };
    s.text(rect(PAD, 12.0, 200.0, 28.0), t!("HILFE", "HELP"), 20.0, Tone::Title, false);
    let close = if context.from_menu {
        t!("Zurück zum Menü · Esc", "Back to menu · Esc")
    } else {
        t!("Schließen · Esc", "Close · Esc")
    };
    let w = width(close, KEY) + 24.0;
    s.page.elements.push(Element::Button {
        rect: rect(PAD + INNER - w, 13.0, w, 26.0),
        label: close.into(),
        size: KEY,
        click: Click::Close,
        chosen: false,
    });
    let mut x = PAD;
    for &t in tabs(context.outage, context.open) {
        let label = t.title().get();
        let w = width(label, BODY) + 24.0;
        s.page.elements.push(Element::Button {
            rect: rect(x, 48.0, w, 28.0),
            label: label.into(),
            size: BODY,
            click: Click::Tab(t),
            chosen: t == tab,
        });
        x += w + 6.0;
    }
    s.page.elements.push(Element::Rule(rect(PAD, 82.0, INNER, 1.0)));
    match tab {
        Tab::Start => s.start(),
        Tab::Fly => s.fly(),
        Tab::Aim => s.aim(),
        Tab::Dock => s.dock(),
        Tab::Defence => s.defence(),
        Tab::Map => s.map(),
        Tab::Plan => s.plan(),
        Tab::Terminal => s.terminal(),
    }
    s.page.elements.push(Element::Rule(rect(PAD, BOTTOM + 4.0, INNER, 1.0)));
    let foot = t!(
        "← → oder Tab: Reiter wechseln    Esc oder 0: schließen    Der Flug ruht.",
        "← → or Tab: switch tabs    Esc or 0: close    The flight is paused."
    );
    s.text(rect(PAD, BOTTOM + 10.0, INNER, 17.0), foot, KEY, Tone::Dim, false);
    for key in [Input::Left, Input::Right, Input::Tab, Input::Escape, Input::Digit(0)] {
        s.page.inputs.push(key);
    }
    let license = t!(
        "Planetenkarten: Solar System Scope, CC BY 4.0, bearbeitet",
        "Planet maps: Solar System Scope, CC BY 4.0, edited"
    );
    s.text(rect(PAD, BOTTOM + 28.0, INNER, 15.0), license, SMALL - 1.0, Tone::Faint, false);
    s.page
}

/// Scale and top left corner of the panel in the window (logical pixels). `size` is the chosen size
/// of the displays.
pub fn place(window: [f64; 2], size: f64) -> (f64, [f64; 2]) {
    let fits = ((window[0] - 16.0) / SIZE[0]).min((window[1] - 16.0) / SIZE[1]);
    let scale = (crate::layout::wanted(window) * size).min(fits).max(0.1);
    (scale, [0.5 * (window[0] - scale * SIZE[0]), 0.5 * (window[1] - scale * SIZE[1])])
}

#[cfg(test)]
mod tests;
