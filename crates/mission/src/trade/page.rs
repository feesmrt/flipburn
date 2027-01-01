//! The trade page: goods and programs of the dock as texts and buttons with their places, and
//! where the keyboard is on it. `game` only draws; the menu keeps [`PageState`], and while the
//! page is open the clock stands.
//!
//! Everything lies in design points on a panel of [`SIZE`] that is scaled into the window as a
//! whole, like the help ([`crate::help::place`]).

use super::{Program, market::Good};
use crate::{Voyage, hud, screen::Rect, station::Site};
use lang::t;

/// Size of the panel in design points.
pub const SIZE: [f64; 2] = [880.0, 470.0];
const PAD: f64 = 22.0;
const INNER: f64 = SIZE[0] - 2.0 * PAD;
const BODY: f64 = 13.0;
const SMALL: f64 = 12.0;
const ROW: f64 = 30.0;
/// The amount of "all".
pub const ALL_TONNES: u32 = u32::MAX;

/// The two halves of the page.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    /// Buying and selling.
    #[default]
    Goods,
    /// Buying programs.
    Programs,
}

/// What a button does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    /// Buy so many tonnes.
    Buy(Good, u32),
    /// Sell so many tonnes.
    Sell(Good, u32),
    /// Buy this program.
    Program(Program),
    /// Show the other half.
    Tab(Tab),
    /// Back to the flight.
    Close,
}

/// A key the page understands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    /// Cursor up.
    Up,
    /// Cursor down.
    Down,
    /// Cursor left.
    Left,
    /// Cursor right.
    Right,
    /// Press the button under the cursor.
    Enter,
    /// The other tab.
    Tab,
    /// Close.
    Escape,
}

/// Tab and cursor.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PageState {
    /// The half shown.
    pub tab: Tab,
    /// Row of the cursor.
    pub row: usize,
    /// Button in that row.
    pub column: usize,
}

/// Buttons of a goods row, in order.
const AMOUNTS: [(bool, u32); 6] =
    [(true, 1), (true, 10), (true, ALL_TONNES), (false, 1), (false, 10), (false, ALL_TONNES)];

impl PageState {
    /// Moves the cursor or the tab; returns what was chosen.
    pub fn press(&mut self, key: Key) -> Option<Action> {
        let (rows, columns) = match self.tab {
            Tab::Goods => (Good::ALL.len(), AMOUNTS.len()),
            Tab::Programs => (Program::ALL.len(), 1),
        };
        let (row, column) = (self.row.min(rows - 1), self.column.min(columns - 1));
        match key {
            Key::Up => self.row = (row + rows - 1) % rows,
            Key::Down => self.row = (row + 1) % rows,
            Key::Left => self.column = column.saturating_sub(1),
            Key::Right => self.column = (column + 1).min(columns - 1),
            Key::Tab => {
                let other = match self.tab {
                    Tab::Goods => Tab::Programs,
                    Tab::Programs => Tab::Goods,
                };
                self.open(other);
            }
            Key::Enter => {
                return Some(match self.tab {
                    Tab::Goods => {
                        let (buy, n) = AMOUNTS[column];
                        let good = Good::ALL[row];
                        if buy { Action::Buy(good, n) } else { Action::Sell(good, n) }
                    }
                    Tab::Programs => Action::Program(Program::ALL[row]),
                });
            }
            Key::Escape => return Some(Action::Close),
        }
        None
    }

    /// Shows a tab with the cursor on its first button.
    pub fn open(&mut self, tab: Tab) {
        *self = Self { tab, row: 0, column: 0 };
    }

    /// The mouse points at the button of `action`.
    pub fn point(&mut self, action: Action) {
        match action {
            Action::Buy(good, n) | Action::Sell(good, n) => {
                let buy = matches!(action, Action::Buy(..));
                if let Some(column) = AMOUNTS.iter().position(|&a| a == (buy, n)) {
                    (self.row, self.column) = (good.index(), column);
                }
            }
            Action::Program(program) => (self.row, self.column) = (program.index(), 0),
            Action::Tab(_) | Action::Close => {}
        }
    }
}

/// How a text looks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    /// The page's title.
    Title,
    /// A heading of a column.
    Heading,
    /// Normal.
    Text,
    /// Less important.
    Dim,
    /// Good news.
    Good,
    /// Bad news.
    Bad,
}

/// A part of the page.
#[derive(Clone, Debug, PartialEq)]
pub enum Element {
    /// A line of text.
    Text {
        /// Where.
        rect: Rect,
        /// What.
        text: String,
        /// Font size in design points.
        size: f64,
        /// How it looks.
        tone: Tone,
    },
    /// A button.
    Button {
        /// Where.
        rect: Rect,
        /// Caption.
        label: String,
        /// Font size in design points.
        size: f64,
        /// What it does; `None`: dimmed.
        action: Option<Action>,
        /// The cursor is on it, or it is the tab shown.
        chosen: bool,
    },
    /// A thin horizontal line.
    Rule(Rect),
}

/// The page, ready to draw.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Page {
    /// Its parts.
    pub elements: Vec<Element>,
}

fn rect(x: f64, y: f64, w: f64, h: f64) -> Rect {
    Rect { min: [x, y], size: [w, h] }
}

impl Page {
    fn text(&mut self, x: f64, y: f64, w: f64, text: impl Into<String>, size: f64, tone: Tone) {
        let element =
            Element::Text { rect: rect(x, y, w, 1.35 * size), text: text.into(), size, tone };
        self.elements.push(element);
    }

    fn button(&mut self, r: Rect, label: impl Into<String>, action: Option<Action>, chosen: bool) {
        let element = Element::Button { rect: r, label: label.into(), size: SMALL, action, chosen };
        self.elements.push(element);
    }
}

fn credits(x: u64) -> String {
    format!("{} Cr", hud::grouped(x as f64, 0))
}

/// The page of the dock for the cursor `state`; `None` if there is no dock to trade at.
pub fn page(voyage: &Voyage, state: PageState) -> Option<Page> {
    let (site, _) = voyage.market_here()?;
    let trade = voyage.trade()?;
    let mut p = Page::default();
    let name = site.name();
    p.text(
        PAD,
        12.0,
        400.0,
        t!(format!("HANDEL · {name}"), format!("TRADE · {name}")),
        20.0,
        Tone::Title,
    );
    let close = rect(PAD + INNER - 150.0, 13.0, 150.0, 26.0);
    p.button(close, t!("Schließen · Esc", "Close · Esc"), Some(Action::Close), false);

    let money = credits(trade.money());
    let (load, hold) = (trade.load(), voyage.hold_tonnes());
    let dv = hud::speed(voyage.vessel().ship().delta_v());
    let mut line = t!(
        format!("Geld {money}   Laderaum {load}/{hold} t   Δv {dv}"),
        format!("Money {money}   Hold {load}/{hold} t   Δv {dv}")
    );
    if trade.debt() > 0 {
        let debt = credits(trade.debt());
        line += &t!(format!("   Schulden {debt}"), format!("   Debt {debt}"));
    }
    p.text(PAD, 48.0, INNER, line, BODY, Tone::Text);

    let tabs = [(Tab::Goods, t!("Waren", "Goods")), (Tab::Programs, t!("Programme", "Programs"))];
    for (i, (tab, label)) in tabs.into_iter().enumerate() {
        let r = rect(PAD + i as f64 * 126.0, 72.0, 120.0, 26.0);
        p.button(r, label, Some(Action::Tab(tab)), tab == state.tab);
    }
    p.elements.push(Element::Rule(rect(PAD, 104.0, INNER, 1.0)));
    match state.tab {
        Tab::Goods => goods(&mut p, voyage, state, site),
        Tab::Programs => programs(&mut p, voyage, state),
    }
    p.elements.push(Element::Rule(rect(PAD, 426.0, INNER, 1.0)));
    let foot = t!(
        "Pfeile: wählen   Enter: ausführen   Tab: Reiter   Esc: schließen   Der Flug ruht.",
        "Arrows: choose   Enter: do it   Tab: tabs   Esc: close   The flight is paused."
    );
    p.text(PAD, 434.0, INNER, foot, SMALL, Tone::Dim);
    Some(p)
}

/// Left edge and width of the columns of the goods.
const NAME: [f64; 2] = [PAD, 170.0];
const BUY: [f64; 2] = [196.0, 54.0];
const SELL: [f64; 2] = [254.0, 62.0];
const ABOARD: [f64; 2] = [320.0, 62.0];
/// Left edges and widths of the six buttons.
const KNOBS: [[f64; 2]; 6] =
    [[384.0, 34.0], [422.0, 40.0], [466.0, 44.0], [520.0, 34.0], [558.0, 40.0], [602.0, 44.0]];
const SEEN: [f64; 2] = [656.0, SIZE[0] - PAD - 656.0];

fn goods(p: &mut Page, voyage: &Voyage, state: PageState, site: Site) {
    let (Some(trade), Some(at)) = (voyage.trade(), voyage.dealer()) else { return };
    let (market, t) = (at.market, at.t);
    let headings = [
        (NAME, t!("Ware", "Goods")),
        (BUY, t!("Kauf", "Buy")),
        (SELL, t!("Verkauf", "Sell")),
        (ABOARD, t!("an Bord", "aboard")),
        ([KNOBS[0][0], 126.0], t!("kaufen (t)", "buy (t)")),
        ([KNOBS[3][0], 126.0], t!("verkaufen (t)", "sell (t)")),
        (SEEN, t!("zuletzt anderswo", "last seen elsewhere")),
    ];
    for ([x, w], text) in headings {
        p.text(x, 112.0, w, text, SMALL, Tone::Heading);
    }
    let room = voyage.hold_tonnes().saturating_sub(trade.load());
    let power = trade.buying_power(at.size);
    for (i, good) in Good::ALL.into_iter().enumerate() {
        let y = 134.0 + i as f64 * ROW;
        let taken = trade.taken(market, good, t);
        let (buy, sell) = (at.buy_price(good, taken), at.sell_price(good, taken));
        let chosen = state.row == i;
        let name_tone = if chosen { Tone::Title } else { Tone::Text };
        p.text(NAME[0], y + 4.0, NAME[1], good.name(), BODY, name_tone);
        p.text(BUY[0], y + 4.0, BUY[1], hud::grouped(buy as f64, 0), BODY, Tone::Text);
        p.text(SELL[0], y + 4.0, SELL[1], hud::grouped(sell as f64, 0), BODY, Tone::Text);
        let aboard = trade.cargo(good);
        let aboard_text = if aboard > 0 { format!("{aboard} t") } else { "–".into() };
        p.text(ABOARD[0], y + 4.0, ABOARD[1], aboard_text, BODY, Tone::Text);
        let can_buy = room > 0 && at.available(good, taken) > 0 && power >= buy;
        let can_sell = aboard > 0 && at.wanted(good, taken) > 0;
        for (column, ((buying, n), [x, w])) in AMOUNTS.into_iter().zip(KNOBS).enumerate() {
            let label = match n {
                ALL_TONNES if buying => "max".into(),
                ALL_TONNES => t!("alle", "all").into(),
                n => format!("{}{n}", if buying { "+" } else { "−" }),
            };
            let action = if buying { Action::Buy(good, n) } else { Action::Sell(good, n) };
            let can = if buying { can_buy } else { can_sell };
            let on = chosen && state.column == column;
            p.button(rect(x, y, w, 26.0), label, can.then_some(action), on);
        }
        // The other station seen last.
        let other = Site::ALL
            .into_iter()
            .filter(|&s| s != site)
            .filter_map(|s| Some((s, trade.seen(super::market::market_of(s))?)))
            .max_by(|a, b| a.1.t.total_cmp(&b.1.t));
        if let Some((other, seen)) = other {
            let (name, price) = (other.name(), hud::grouped(seen.sell[i] as f64, 0));
            // What it brought there, against what it costs here.
            let tone = if seen.sell[i] > buy { Tone::Good } else { Tone::Dim };
            p.text(SEEN[0], y + 5.0, SEEN[1], format!("{name}: {price}"), SMALL, tone);
        } else {
            p.text(SEEN[0], y + 5.0, SEEN[1], "–", SMALL, Tone::Dim);
        }
    }
    let good = Good::ALL[state.row.min(Good::ALL.len() - 1)];
    let taken = trade.taken(market, good, t);
    let (stock, wanted) = (at.available(good, taken), at.wanted(good, taken));
    let (name, here) = (good.name(), site.name());
    if power > trade.free_money() {
        let credit = credits(power);
        let text = t!(
            format!("Ohne Geld: Waren bis {credit} auf Kredit."),
            format!("Short of money: goods up to {credit} on credit.")
        );
        p.text(PAD, 406.0, INNER, text, SMALL, Tone::Bad);
    }
    let text = t!(
        format!("{name}: {here} verkauft noch {stock} t und nimmt noch {wanted} t."),
        format!("{name}: {here} still sells {stock} t and buys {wanted} t.")
    );
    p.text(PAD, 326.0, INNER, text, BODY, Tone::Text);
    let mut y = 350.0;
    for other in Site::ALL.into_iter().filter(|&s| s != site) {
        let Some(seen) = trade.seen(super::market::market_of(other)) else { continue };
        let (name, date) = (other.name(), hud::date(seen.t));
        let buy = hud::grouped(seen.buy[good.index()] as f64, 0);
        let sell = hud::grouped(seen.sell[good.index()] as f64, 0);
        let text = t!(
            format!("Gesehen bei {name} am {date}: Kauf {buy} · Verkauf {sell} Cr/t"),
            format!("Seen at {name} on {date}: buy {buy} · sell {sell} Cr/t")
        );
        p.text(PAD, y, INNER, text, SMALL, Tone::Dim);
        y += 18.0;
    }
}

fn programs(p: &mut Page, voyage: &Voyage, state: PageState) {
    let Some(trade) = voyage.trade() else { return };
    for (i, program) in Program::ALL.into_iter().enumerate() {
        let y = 114.0 + i as f64 * 40.0;
        let chosen = state.row == i;
        let tone = if chosen { Tone::Title } else { Tone::Text };
        p.text(PAD, y, 420.0, program.name(), 14.0, tone);
        p.text(PAD, y + 19.0, 560.0, program.does(), SMALL, Tone::Dim);
        p.text(600.0, y + 8.0, 110.0, credits(program.price()), BODY, Tone::Text);
        let owned = trade.owns(program);
        let label = if owned { t!("gekauft", "bought") } else { t!("Kaufen", "Buy") };
        let can = !owned && trade.free_money() >= program.price();
        let r = rect(720.0, y + 4.0, PAD + INNER - 720.0, 28.0);
        p.button(r, label, can.then_some(Action::Program(program)), chosen);
    }
    let lines = [
        t!(
            "Selbst schreiben kostet nichts. Ein gekauftes Programm steht neben deinem eigenen,",
            "Writing your own costs nothing. A bought program sits beside yours,"
        ),
        t!(
            "im Terminal (Punkt) wechselst du zwischen beiden. Lesen kann man es nicht.",
            "and the terminal (period) switches between the two. It cannot be read."
        ),
    ];
    for (i, line) in lines.into_iter().enumerate() {
        p.text(PAD, 362.0 + i as f64 * 20.0, INNER, line, BODY, Tone::Dim);
    }
}
