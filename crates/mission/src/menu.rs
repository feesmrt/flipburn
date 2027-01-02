//! State machine of the pause menu: pages, cursor, confirmation questions and which lines there
//! are. `game` draws them and carries out the actions; the texts are in [`text`].

pub mod text;

use crate::{
    FlightConfig, Voyage,
    fleet::design,
    settings::{Entry, Settings},
    shipyard::{self, SHIPS},
};
use sim::{Mode, ShipId};

/// Numbered save slots; slot 0 is "Automatic".
pub const PLACES: u8 = 5;
/// Largest number of characters in a line of the explanations.
pub const COLUMNS: usize = 52;
/// This long after the start an unchanged flight counts as the initial state, in s of flight time.
const FRESH: f64 = 60.0;

/// A page of the menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    /// The first page.
    Main,
    /// Choosing a slot to save to.
    Save,
    /// Choosing a slot to load from.
    Load,
    /// The settings.
    Settings,
    /// The settings of the sound, reached from [`Page::Settings`].
    Sound,
    /// Confirmation before overwriting a slot.
    Overwrite(u8),
    /// Confirmation before loading a slot.
    AskLoad(u8),
    /// Confirmation before deleting a slot.
    Delete(u8),
    /// Confirmation before the complete restart.
    Restart,
    /// Choosing the ship of the new journey (free game).
    Ships,
    /// Saving on quit failed: quit anyway?
    QuitFailed,
}

/// What a button does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    /// Close the menu and fly on.
    Resume,
    /// Turn to another page.
    Open(Page),
    /// Go to the page before.
    Back,
    /// Save to this slot.
    Save(u8),
    /// Load this slot.
    Load(u8),
    /// Delete this slot.
    Delete(u8),
    /// Change a setting, forwards (`true`) or back.
    Step(Entry, bool),
    /// The help above the menu.
    Help,
    /// Complete restart, confirmed.
    Restart,
    /// A new journey with this ship.
    Start(ShipId),
    /// Quit the game, saving first.
    Quit,
    /// Quit although saving failed.
    ForceQuit,
}

/// A key the menu understands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    /// Cursor up.
    Up,
    /// Cursor down.
    Down,
    /// Cursor left, or the previous value of a setting.
    Left,
    /// Cursor right, or the next value of a setting.
    Right,
    /// Press the selected button.
    Enter,
    /// Esc.
    Back,
    /// The delete key: deletes the slot under the cursor.
    Delete,
}

/// What a slot holds.
#[derive(Clone, Debug, PartialEq)]
pub enum Place {
    /// Nothing.
    Empty,
    /// A file that cannot be read.
    Unreadable,
    /// With the description.
    Used(String),
}

/// What the menu has to know about the game.
#[derive(Clone, Copy, Debug)]
pub struct Context<'a> {
    /// Learning mode.
    pub outage: bool,
    /// The ship has crashed, there is no flight to save.
    pub crashed: bool,
    /// After loading: programs are still being compiled.
    pub waiting: bool,
    /// "Automatic" and the slots 1 to [`PLACES`].
    pub places: &'a [Place],
    /// The current settings.
    pub settings: &'a Settings,
}

/// One button.
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    /// Its caption.
    pub label: String,
    /// `None`: dimmed, does nothing.
    pub action: Option<Action>,
}

/// The contents of a page, ready to draw.
#[derive(Clone, Debug, PartialEq)]
pub struct Screen {
    /// Heading.
    pub title: &'static str,
    /// Wrapped lines below the title.
    pub body: Vec<String>,
    /// Per row one wide button and at most two narrow ones beside it.
    pub rows: Vec<Vec<Item>>,
}

/// Page and cursor; below it those that "back" leads to.
#[derive(Clone, Debug, PartialEq)]
pub struct Menu {
    stack: Vec<(Page, usize, usize)>,
}

impl Default for Menu {
    fn default() -> Self {
        Self { stack: vec![(Page::Main, 0, 0)] }
    }
}

fn item(label: impl Into<String>, action: Action) -> Item {
    Item { label: label.into(), action: Some(action) }
}

fn maybe(label: impl Into<String>, action: Option<Action>) -> Item {
    Item { label: label.into(), action }
}

/// Breaks the text at spaces into lines of at most `columns` characters.
pub fn wrap(text: &str, columns: usize) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    let mut line = String::new();
    for word in text.split_whitespace() {
        let used = line.chars().count();
        if used > 0 && used + 1 + word.chars().count() > columns {
            lines.push(std::mem::take(&mut line));
        }
        if !line.is_empty() {
            line.push(' ');
        }
        line.push_str(word);
        // A path without spaces is split.
        while line.chars().count() > columns {
            let rest = line.chars().skip(columns).collect();
            lines.push(line.chars().take(columns).collect());
            line = rest;
        }
    }
    if !line.is_empty() {
        lines.push(line);
    }
    lines
}

fn describe(places: &[Place], number: u8) -> String {
    let what = match places.get(usize::from(number)) {
        Some(Place::Used(detail)) => detail.as_str(),
        Some(Place::Unreadable) => text::UNREADABLE.get(),
        _ => text::EMPTY.get(),
    };
    what.into()
}

fn occupied(places: &[Place], number: u8) -> bool {
    places.get(usize::from(number)).is_some_and(|p| *p != Place::Empty)
}

/// The row of a slot with its delete button.
fn place_row(context: &Context, number: u8, action: Option<Action>) -> Vec<Item> {
    let name = if number == 0 { text::AUTO.get().to_string() } else { number.to_string() };
    let label = format!("{name}  {}", describe(context.places, number));
    let delete = occupied(context.places, number).then_some(Action::Open(Page::Delete(number)));
    vec![maybe(label, action), maybe(text::DELETE.get(), delete)]
}

/// One row per setting: its value and the buttons back and forth.
fn setting_rows(entries: &[Entry], settings: &Settings) -> Vec<Vec<Item>> {
    entries
        .iter()
        .map(|&e| {
            let label = format!("{}: {}", e.label(), settings.value(e));
            vec![
                item(label, Action::Step(e, true)),
                item("<", Action::Step(e, false)),
                item(">", Action::Step(e, true)),
            ]
        })
        .collect()
}

/// Yes or cancel; the second is preselected.
fn confirm(yes: &str, action: Action) -> Vec<Vec<Item>> {
    vec![vec![item(yes, action)], vec![item(text::CANCEL.get(), Action::Back)]]
}

impl Menu {
    /// The page shown.
    pub fn page(&self) -> Page {
        self.stack.last().map_or(Page::Main, |s| s.0)
    }

    /// Row and column of the cursor.
    pub fn cursor(&self) -> (usize, usize) {
        self.stack.last().map_or((0, 0), |s| (s.1, s.2))
    }

    /// The mouse points at a button.
    pub fn select(&mut self, row: usize, column: usize) {
        if let Some(top) = self.stack.last_mut() {
            (top.1, top.2) = (row, column);
        }
    }

    /// Turns to `page` and places the cursor: on "cancel" for confirmations, on the first usable
    /// slot when loading.
    pub fn open(&mut self, page: Page, context: &Context) {
        self.stack.push((page, 0, 0));
        let rows = self.screen(context).rows;
        let row = match page {
            Page::Overwrite(_)
            | Page::AskLoad(_)
            | Page::Delete(_)
            | Page::Restart
            | Page::QuitFailed => rows.len() - 1,
            Page::Load => rows.iter().position(|r| r[0].action.is_some()).unwrap_or(0),
            _ => 0,
        };
        // The ship chosen last is under the cursor.
        let column = match page {
            Page::Ships => SHIPS.iter().position(|&s| s == context.settings.ship).unwrap_or(0),
            _ => 0,
        };
        self.select(row, column);
    }

    /// Returns to the page before; on the first page nothing happens.
    pub fn back(&mut self) {
        if self.stack.len() > 1 {
            self.stack.pop();
        }
    }

    /// To the main page.
    pub fn home(&mut self) {
        *self = Self::default();
    }

    /// After saving: closes the confirmation, and whoever came from the restart page is back there.
    pub fn after_save(&mut self, saved: bool) {
        if matches!(self.page(), Page::Overwrite(_)) {
            self.back();
        }
        let from_restart = self.stack.iter().any(|s| s.0 == Page::Restart);
        if saved && from_restart && self.page() == Page::Save {
            self.back();
        }
    }

    /// The menu turns pages by itself; everything else is carried out by the game.
    pub fn choose(&mut self, action: Action, context: &Context) -> Option<Action> {
        match action {
            Action::Open(page) => self.open(page, context),
            Action::Back => self.back(),
            other => return Some(other),
        }
        None
    }

    /// A key press; returns what it chose.
    pub fn press(&mut self, key: Key, context: &Context) -> Option<Action> {
        let rows = self.screen(context).rows;
        let (row, column) = self.cursor();
        let count = rows.len().max(1);
        let row = row.min(count - 1);
        let items = rows.get(row).map_or(&[][..], Vec::as_slice);
        let column = column.min(items.len().saturating_sub(1));
        let setting = match items.first().and_then(|i| i.action) {
            Some(Action::Step(entry, _)) => Some(entry),
            _ => None,
        };
        match key {
            Key::Up => self.select((row + count - 1) % count, column),
            Key::Down => self.select((row + 1) % count, column),
            Key::Left | Key::Right => {
                let right = key == Key::Right;
                if let Some(entry) = setting {
                    return Some(Action::Step(entry, right));
                }
                let next = if right { column + 1 } else { column.saturating_sub(1) };
                self.select(row, next.min(items.len().saturating_sub(1)));
            }
            Key::Enter => {
                let action = items.get(column).and_then(|i| i.action)?;
                return self.choose(action, context);
            }
            Key::Back if self.page() == Page::Main => {
                return (!context.waiting).then_some(Action::Resume);
            }
            Key::Back => self.back(),
            Key::Delete => {
                let action = items.get(1).and_then(|i| i.action)?;
                if let Action::Open(Page::Delete(_)) = action {
                    return self.choose(action, context);
                }
            }
        }
        None
    }

    /// Title, explanation and buttons of the current page.
    pub fn screen(&self, context: &Context) -> Screen {
        let back = || vec![item(text::BACK.get(), Action::Back)];
        let (title, body, rows) = match self.page() {
            Page::Main => {
                let body = if context.waiting { text::TRANSLATING.get() } else { "" };
                let resume = (!context.waiting).then_some(Action::Resume);
                let mut rows = vec![vec![maybe(text::RESUME.get(), resume)]];
                for (label, page) in [
                    (text::SAVE.get(), Page::Save),
                    (text::LOAD.get(), Page::Load),
                    (text::SETTINGS.get(), Page::Settings),
                    (text::RESTART.get(), Page::Restart),
                ] {
                    if page == Page::Restart {
                        rows.push(vec![item(text::HELP.get(), Action::Help)]);
                    }
                    rows.push(vec![item(label, Action::Open(page))]);
                }
                rows.push(vec![item(text::QUIT.get(), Action::Quit)]);
                (text::TITLE_MAIN.get(), body.to_string(), rows)
            }
            Page::Save => {
                let mut rows: Vec<Vec<Item>> = (1..=PLACES)
                    .map(|n| {
                        let save = if occupied(context.places, n) {
                            Action::Open(Page::Overwrite(n))
                        } else {
                            Action::Save(n)
                        };
                        place_row(context, n, Some(save))
                    })
                    .collect();
                rows.push(back());
                let body = if context.crashed { text::NO_FLIGHT.get() } else { "" };
                (text::TITLE_SAVE.get(), body.to_string(), rows)
            }
            Page::Load => {
                let mut rows: Vec<Vec<Item>> = (0..=PLACES)
                    .map(|n| {
                        let used =
                            matches!(context.places.get(usize::from(n)), Some(Place::Used(_)));
                        place_row(context, n, used.then_some(Action::Open(Page::AskLoad(n))))
                    })
                    .collect();
                rows.push(back());
                (text::TITLE_LOAD.get(), String::new(), rows)
            }
            Page::Settings => {
                let mut rows = setting_rows(&Entry::ALL, context.settings);
                // Beside "Back", so that the long page gets no longer.
                let mut last = back();
                last.push(item(text::SOUND.get(), Action::Open(Page::Sound)));
                rows.push(last);
                (text::TITLE_SETTINGS.get(), String::new(), rows)
            }
            Page::Sound => {
                let mut rows = setting_rows(&Entry::SOUND, context.settings);
                rows.push(back());
                (text::TITLE_SOUND.get(), String::new(), rows)
            }
            Page::Overwrite(n) => {
                let body = format!("{}\n{}", text::ask_overwrite(n), describe(context.places, n));
                (text::TITLE_SAVE.get(), body, confirm(text::OVERWRITE.get(), Action::Save(n)))
            }
            Page::AskLoad(n) => {
                let body = format!("{}\n{}", text::ask_load(n), describe(context.places, n));
                (text::TITLE_LOAD.get(), body, confirm(text::LOAD.get(), Action::Load(n)))
            }
            Page::Delete(n) => {
                let body = format!("{}\n{}", text::ask_delete(n), describe(context.places, n));
                (text::TITLE_DELETE.get(), body, confirm(text::DELETE.get(), Action::Delete(n)))
            }
            Page::Restart => {
                let (body, erase, next) = if context.outage {
                    (text::ERASE_WARNING.get(), text::ERASE.get(), Action::Restart)
                } else {
                    let ships = Action::Open(Page::Ships);
                    (text::START_WARNING.get(), text::START_AGAIN.get(), ships)
                };
                let rows = vec![
                    vec![item(text::SAVE_FIRST.get(), Action::Open(Page::Save))],
                    vec![item(erase, next)],
                    vec![item(text::CANCEL.get(), Action::Back)],
                ];
                (text::TITLE_RESTART.get(), body.to_string(), rows)
            }
            Page::Ships => {
                let ships = SHIPS
                    .into_iter()
                    .map(|ship| item(design(ship).name.get(), Action::Start(ship)))
                    .collect();
                (shipyard::TITLE.get(), String::new(), vec![ships, back()])
            }
            Page::QuitFailed => {
                let rows = confirm(text::QUIT_ANYWAY.get(), Action::ForceQuit);
                (text::TITLE_QUIT.get(), text::QUIT_WARNING.get().to_string(), rows)
            }
        };
        let body = body.split('\n').flat_map(|line| wrap(line, COLUMNS)).collect();
        Screen { title, body, rows }
    }
}

/// Is it worth saving the flight to "Automatic"? Not as long as it is still as at the start with
/// `initial`: otherwise starting and quitting would overwrite the old save.
pub fn worth_keeping(voyage: &Voyage, initial: FlightConfig) -> bool {
    voyage.clock().elapsed() >= FRESH
        || voyage.mode() != Mode::Autopilot
        || voyage.pending != initial
        || voyage.flight().config != initial
}

#[cfg(test)]
mod tests;
