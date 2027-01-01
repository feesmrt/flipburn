//! The list of destinations that drops down from the line about the next leg at the top left:
//! what is in it ([`entries`]), whether it is open ([`Picker`]), where its rows go ([`arrange`])
//! and what a click means ([`List::hit`]). `game` only draws it.
//!
//! Choosing a row does what the key Z does, through [`Voyage::choose_destination`]; it does not set
//! off. Nothing of the list is saved.

use crate::{
    DESTINATIONS, Destination, Voyage, hud,
    layout::MARGIN,
    screen::{Rect, ViewKind},
};
use lang::{Text, t};

/// A group of destinations under one heading.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    /// Stations.
    Stations,
    /// Planets.
    Planets,
    /// The large asteroids themselves.
    Asteroids,
    /// The mining fields.
    Fields,
}

impl Group {
    /// The groups in the order of the list.
    pub const ALL: [Self; 4] = [Self::Stations, Self::Planets, Self::Asteroids, Self::Fields];

    /// The group of a destination.
    pub fn of(destination: Destination) -> Self {
        match destination {
            Destination::Station(_) => Self::Stations,
            Destination::Field(_) => Self::Fields,
            Destination::Planet(body) if body.is_small() => Self::Asteroids,
            Destination::Planet(_) => Self::Planets,
        }
    }

    /// The heading.
    pub const fn heading(self) -> Text {
        match self {
            Self::Stations => Text::new("Stationen", "Stations"),
            Self::Planets => Text::new("Planeten", "Planets"),
            Self::Asteroids => Text::new("Asteroiden", "Asteroids"),
            Self::Fields => Text::new("Abbaufelder", "Mining fields"),
        }
    }
}

/// One line of the list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Entry {
    /// The heading of a group.
    Heading(Group),
    /// A destination.
    Row(Destination),
}

/// The lines of the list from top to bottom: every destination that is offered, once, under the
/// heading of its group, in the order in which Z goes through them. A group without one is left
/// out.
pub fn entries(voyage: &Voyage) -> Vec<Entry> {
    let mut out = Vec::new();
    for group in Group::ALL {
        let rows: Vec<Entry> = DESTINATIONS
            .into_iter()
            .filter(|&d| Group::of(d) == group && voyage.offers(d))
            .map(Entry::Row)
            .collect();
        if !rows.is_empty() {
            out.push(Entry::Heading(group));
            out.extend(rows);
        }
    }
    out
}

/// What a row says on its right: how far it is, or that the ship is there already.
pub fn note(voyage: &Voyage, destination: Destination) -> String {
    if voyage.there(destination) {
        t!("du bist da", "you are there").into()
    } else {
        hud::distance(voyage.destination_distance(destination))
    }
}

/// The mark behind the destination in the line, which shows that it opens a list.
pub const MARK: &str = "▼";

/// The line about the next leg with the mark: behind the name of the destination, or at the end of
/// its first line if that does not name it in full.
pub fn marked(line: &str, destination: Destination) -> String {
    let name = destination.name();
    let first = line.find('\n').unwrap_or(line.len());
    let at = line[..first].find(&name).map_or(first, |i| i + name.len());
    format!("{} {MARK}{}", &line[..at], &line[at..])
}

/// Whether the list is open.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Picker {
    /// The view it was opened in.
    open: Option<ViewKind>,
}

/// What a press of the left button does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Press {
    /// It is none of the list's business.
    Pass,
    /// The list takes it: nothing behind may see it.
    Taken,
    /// Taken, and this destination is chosen.
    Choose(Destination),
}

/// What is under the cursor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hit {
    /// The line that opens the list.
    Button,
    /// A destination in the list.
    Row(Destination),
    /// Elsewhere in the list.
    Panel,
    /// Anything else.
    Outside,
}

impl Picker {
    /// Whether the list shows.
    pub fn is_open(&self) -> bool {
        self.open.is_some()
    }

    /// Closes the list; `true` if it was open (then Esc has done its work).
    pub fn close(&mut self) -> bool {
        self.open.take().is_some()
    }

    /// Every frame: `allowed` says whether the line can be used now (it shows, and neither menu,
    /// help, trade page nor terminal is open); otherwise, and after a change of view, the list
    /// closes.
    pub fn keep(&mut self, allowed: bool, view: ViewKind) {
        if !allowed || self.open.is_some_and(|v| v != view) {
            self.open = None;
        }
    }

    /// A press of the left button on `hit` while the view is `view`.
    pub fn press(&mut self, hit: Hit, view: ViewKind) -> Press {
        match (self.is_open(), hit) {
            (false, Hit::Button) => {
                self.open = Some(view);
                Press::Taken
            }
            (false, _) => Press::Pass,
            (true, Hit::Panel) => Press::Taken,
            (true, hit) => {
                self.open = None;
                match hit {
                    Hit::Row(destination) => Press::Choose(destination),
                    _ => Press::Taken,
                }
            }
        }
    }
}

/// Where the open list goes.
#[derive(Clone, Debug, PartialEq)]
pub struct List {
    /// The whole panel.
    pub panel: Rect,
    /// Every line with its place, as in [`entries`].
    pub lines: Vec<(Entry, Rect)>,
    /// Font size in logical pixels.
    pub font: f64,
}

/// Characters of a row: the longest name, two blanks and the longest distance.
pub const CHARS: usize = 20 + 2 + 18;
/// Width of a character per point of font size; the font is monospaced.
const CHAR_WIDTH: f64 = 0.6;
/// Height of a line per point of font size: as wanted and the least.
const LINE: [f64; 2] = [1.7, 1.25];
/// Between the button and the panel.
const GAP: f64 = 4.0;
/// Below this font size writing is not made smaller any more.
const SMALLEST_FONT: f64 = 5.0;

/// Places the list of `entries` beside the `button`, never over it if there is room: below it, else
/// to its right, each time in one column or, in a low window, in two (stations and planets, then
/// asteroids and fields). `font` is the wanted font size.
pub fn arrange(window: [f64; 2], button: Rect, font: f64, entries: &[Entry]) -> List {
    let [w, h] = window;
    let pad = 0.5 * font;
    let column = CHARS as f64 * CHAR_WIDTH * font + 2.0 * pad;
    // Where the second column starts: at the heading of the asteroids.
    let split = entries
        .iter()
        .position(|&e| e == Entry::Heading(Group::Asteroids))
        .unwrap_or(entries.len().div_ceil(2));
    let below = button.min[1] + button.size[1] + GAP;
    let beside = button.min[0] + button.size[0] + GAP;
    // Columns, lines of the longest one and the top left corner.
    let place = |two: bool, left: f64, top: f64| -> Option<List> {
        let columns = if two { 2 } else { 1 };
        let lines = if two { split.max(entries.len() - split) } else { entries.len() };
        let height = (h - MARGIN - top - 2.0 * pad) / lines as f64;
        let width = columns as f64 * column;
        if height < LINE[1] * font || left + width > w - MARGIN {
            return None;
        }
        let height = height.min(LINE[0] * font);
        let placed = entries
            .iter()
            .enumerate()
            .map(|(i, &entry)| {
                let (x, y) = if two && i >= split { (1, i - split) } else { (0, i) };
                let min = [left + x as f64 * column, top + pad + y as f64 * height];
                (entry, Rect { min, size: [column, height] })
            })
            .collect();
        let size = [width, lines as f64 * height + 2.0 * pad];
        Some(List { panel: Rect { min: [left, top], size }, lines: placed, font })
    };
    // Further left if the window ends before the panel does.
    let left = |columns: f64| button.min[0].min(w - MARGIN - columns * column).max(0.0);
    place(false, left(1.0), below)
        .or_else(|| place(true, left(2.0), below))
        .or_else(|| place(false, beside, MARGIN))
        .or_else(|| place(true, beside, MARGIN))
        .or_else(|| place(true, left(2.0), MARGIN))
        .unwrap_or_else(|| {
            // Smaller writing until it fits; in a window without room, a minimised one, nothing.
            if font > SMALLEST_FONT {
                arrange(window, button, 0.9 * font, entries)
            } else {
                let panel = Rect { min: [0.0; 2], size: [0.0; 2] };
                List { panel, lines: Vec::new(), font }
            }
        })
}

fn contains(rect: &Rect, at: [f64; 2]) -> bool {
    (0..2).all(|i| (rect.min[i]..rect.min[i] + rect.size[i]).contains(&at[i]))
}

/// What is under the cursor at `at`; `list` is `None` while it is closed.
pub fn hit(button: Rect, list: Option<&List>, at: [f64; 2]) -> Hit {
    if let Some(list) = list.filter(|l| contains(&l.panel, at)) {
        let row = list.lines.iter().find_map(|(entry, r)| match entry {
            Entry::Row(d) if contains(r, at) => Some(Hit::Row(*d)),
            _ => None,
        });
        row.unwrap_or(Hit::Panel)
    } else if contains(&button, at) {
        Hit::Button
    } else {
        Hit::Outside
    }
}

#[cfg(test)]
mod tests;
