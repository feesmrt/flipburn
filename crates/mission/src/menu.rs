//! Zustandsautomat des Pausenmenüs: Seiten, Auswahl, Rückfragen und welche
//! Zeilen es gibt. `game` zeichnet sie und führt die Aktionen aus.

pub mod text;

use crate::{
    FlightConfig, Voyage,
    settings::{Entry, Settings},
};
use sim::Mode;

/// Nummerierte Plätze; der Platz 0 ist „Automatisch“.
pub const PLACES: u8 = 5;
/// So viele Zeichen hat eine Zeile der Erklärungen höchstens.
pub const COLUMNS: usize = 52;
/// So lange nach dem Start gilt ein unveränderter Flug als Ausgangszustand, in s
/// Flugzeit.
const FRESH: f64 = 60.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Main,
    Save,
    Load,
    Settings,
    Overwrite(u8),
    AskLoad(u8),
    Delete(u8),
    Restart,
    QuitFailed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Resume,
    Open(Page),
    Back,
    Save(u8),
    Load(u8),
    Delete(u8),
    Step(Entry, bool),
    /// Die Hilfe über dem Menü.
    Help,
    /// Kompletter Neustart, bestätigt.
    Restart,
    Quit,
    ForceQuit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Up,
    Down,
    Left,
    Right,
    Enter,
    /// Esc.
    Back,
    Delete,
}

/// Was in einem Platz liegt.
#[derive(Clone, Debug, PartialEq)]
pub enum Place {
    Empty,
    Unreadable,
    /// Mit der Beschreibung.
    Used(String),
}

/// Was das Menü vom Spiel wissen muss.
#[derive(Clone, Copy, Debug)]
pub struct Context<'a> {
    /// Lernmodus.
    pub outage: bool,
    pub crashed: bool,
    /// Nach dem Laden: Programme werden noch übersetzt.
    pub waiting: bool,
    /// „Automatisch“ und die Plätze 1 bis [`PLACES`].
    pub places: &'a [Place],
    pub settings: &'a Settings,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub label: String,
    /// `None`: gedämpft, tut nichts.
    pub action: Option<Action>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Screen {
    pub title: &'static str,
    /// Umbrochene Zeilen unter dem Titel.
    pub body: Vec<String>,
    /// Je Zeile ein breiter Knopf und höchstens zwei schmale daneben.
    pub rows: Vec<Vec<Item>>,
}

/// Seite samt Auswahl; darunter die, zu denen „Zurück“ führt.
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

/// Umbruch an Leerzeichen.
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
        // Ein Pfad ohne Leerzeichen wird geteilt.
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

/// Die Zeile eines Platzes mit dem Knopf zum Löschen.
fn place_row(context: &Context, number: u8, action: Option<Action>) -> Vec<Item> {
    let name = if number == 0 { text::AUTO.get().to_string() } else { number.to_string() };
    let label = format!("{name}  {}", describe(context.places, number));
    let delete = occupied(context.places, number).then_some(Action::Open(Page::Delete(number)));
    vec![maybe(label, action), maybe(text::DELETE.get(), delete)]
}

/// Ja oder Abbrechen; das zweite ist vorausgewählt.
fn confirm(yes: &str, action: Action) -> Vec<Vec<Item>> {
    vec![vec![item(yes, action)], vec![item(text::CANCEL.get(), Action::Back)]]
}

impl Menu {
    pub fn page(&self) -> Page {
        self.stack.last().map_or(Page::Main, |s| s.0)
    }

    /// Zeile und Spalte der Auswahl.
    pub fn cursor(&self) -> (usize, usize) {
        self.stack.last().map_or((0, 0), |s| (s.1, s.2))
    }

    /// Die Maus zeigt auf einen Knopf.
    pub fn select(&mut self, row: usize, column: usize) {
        if let Some(top) = self.stack.last_mut() {
            (top.1, top.2) = (row, column);
        }
    }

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
        self.select(row, 0);
    }

    pub fn back(&mut self) {
        if self.stack.len() > 1 {
            self.stack.pop();
        }
    }

    /// Zur Hauptseite.
    pub fn home(&mut self) {
        *self = Self::default();
    }

    /// Nach dem Speichern: die Rückfrage schließen, und wer vom Neustart kam,
    /// steht wieder dort.
    pub fn after_save(&mut self, saved: bool) {
        if matches!(self.page(), Page::Overwrite(_)) {
            self.back();
        }
        let from_restart = self.stack.iter().any(|s| s.0 == Page::Restart);
        if saved && from_restart && self.page() == Page::Save {
            self.back();
        }
    }

    /// Blättern erledigt das Menü selbst; alles andere führt das Spiel aus.
    pub fn choose(&mut self, action: Action, context: &Context) -> Option<Action> {
        match action {
            Action::Open(page) => self.open(page, context),
            Action::Back => self.back(),
            other => return Some(other),
        }
        None
    }

    /// Ein Tastendruck; liefert, was dadurch gewählt ist.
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
                let mut rows: Vec<Vec<Item>> = Entry::ALL
                    .into_iter()
                    .map(|e| {
                        let label = format!("{}: {}", e.label(), context.settings.value(e));
                        vec![
                            item(label, Action::Step(e, true)),
                            item("<", Action::Step(e, false)),
                            item(">", Action::Step(e, true)),
                        ]
                    })
                    .collect();
                rows.push(back());
                (text::TITLE_SETTINGS.get(), String::new(), rows)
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
                let (body, erase) = if context.outage {
                    (text::ERASE_WARNING.get(), text::ERASE.get())
                } else {
                    (text::START_WARNING.get(), text::START_AGAIN.get())
                };
                let rows = vec![
                    vec![item(text::SAVE_FIRST.get(), Action::Open(Page::Save))],
                    vec![item(erase, Action::Restart)],
                    vec![item(text::CANCEL.get(), Action::Back)],
                ];
                (text::TITLE_RESTART.get(), body.to_string(), rows)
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

/// Lohnt es, den Flug nach „Automatisch“ zu sichern? Nicht, solange er noch so
/// ist wie beim Start mit `initial`: Sonst überschriebe ein Start und Beenden
/// den alten Stand.
pub fn worth_keeping(voyage: &Voyage, initial: FlightConfig) -> bool {
    voyage.clock().elapsed() >= FRESH
        || voyage.mode() != Mode::Autopilot
        || voyage.pending != initial
        || voyage.flight().config != initial
}

#[cfg(test)]
mod tests;
