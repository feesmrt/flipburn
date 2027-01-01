//! The three switches at the right edge of the screen that say who flies the ship: autopilot (key
//! P), manual and coasting (both key N). [`switches`] tells from the [`Voyage`] which one is lit
//! and which can be used, [`arrange`] where they go and [`hit`] which one a click means; [`choose`]
//! does what it asks for. Keys and labels are those of [`Kind`], for the switches as for the help.

use crate::{Voyage, layout::Layout, screen::Rect};
use lang::Text;
use sim::Mode;

/// What a switch stands for, from top to bottom.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// The autopilot; also lit while another program steers the main engine.
    Autopilot,
    /// Flying by hand.
    Manual,
    /// Engines off.
    Coast,
}

impl Kind {
    /// The switches from top to bottom.
    pub const ALL: [Self; 3] = [Self::Autopilot, Self::Manual, Self::Coast];

    /// The key of the switch. Manual and coasting share one.
    pub const fn key(self) -> char {
        match self {
            Self::Autopilot => 'P',
            Self::Manual | Self::Coast => 'N',
        }
    }

    /// The usual label.
    pub const fn label(self) -> Text {
        match self {
            Self::Autopilot => Text::new("AUTOPILOT", "AUTOPILOT"),
            Self::Manual => Text::new("MANUELL", "MANUAL"),
            Self::Coast => Text::new("ANTRIEBSLOS", "COASTING"),
        }
    }
}

/// Label of the top switch in orbit.
const ORBIT: Text = Text::new("ORBIT", "ORBIT");
/// Label of the top switch while the player's autopilot flies.
const OWN: Text = Text::new("DEIN AUTOPILOT", "YOUR AUTOPILOT");
/// Label of the top switch while a flight is being planned.
const PLANNING: Text = Text::new("PLANT …", "PLANNING …");
/// Characters of the longest label.
const LONGEST: usize = 14;

/// How a switch looks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    /// This is how the ship flies.
    Active,
    /// Can be chosen.
    Available,
    /// Cannot be chosen now; a click says why.
    Blocked,
}

/// One switch as it is to be shown.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Switch {
    /// Which one.
    pub kind: Kind,
    /// Its label now.
    pub label: Text,
    /// Lit, usable or not.
    pub state: State,
}

/// The switches from top to bottom; `None` while there is nothing to switch: docked or crashed.
///
/// While the player's docking program flies, none is lit: it is neither hand nor autopilot.
pub fn switches(voyage: &Voyage) -> Option<[Switch; 3]> {
    if voyage.crash().is_some() || voyage.docked() {
        return None;
    }
    let mode = voyage.mode();
    let planning = voyage.is_replanning();
    let departing = voyage.departing();
    let flown = matches!(mode, Mode::Autopilot | Mode::Orbit | Mode::Program);
    let active = if planning || departing || flown {
        Some(Kind::Autopilot)
    } else if voyage.program_flying() {
        None
    } else if mode == Mode::Manual {
        Some(Kind::Manual)
    } else {
        Some(Kind::Coast)
    };
    Some(Kind::ALL.map(|kind| {
        let label = match kind {
            Kind::Autopilot if planning => PLANNING,
            Kind::Autopilot if mode == Mode::Orbit && !departing => ORBIT,
            Kind::Autopilot if mode == Mode::Program && !departing => OWN,
            _ => kind.label(),
        };
        let blocked = match kind {
            Kind::Autopilot => voyage.autopilot_down(),
            Kind::Manual => voyage.manual_down(),
            Kind::Coast => voyage.approach_held(),
        };
        let state = if active == Some(kind) {
            State::Active
        } else if blocked {
            State::Blocked
        } else {
            State::Available
        };
        Switch { kind, label, state }
    }))
}

/// A click on a switch: it leads into that mode and never away from it. The top one does what the
/// key P does, except in orbit and under the own autopilot, where both hand over to the built-in
/// one.
pub fn choose(voyage: &mut Voyage, kind: Kind) {
    match kind {
        Kind::Autopilot => voyage.choose_autopilot(),
        Kind::Manual => voyage.choose_manual(),
        Kind::Coast => voyage.choose_coast(),
    }
}

/// Size of a switch and the gap between two, in design points.
const WIDTH: f64 = 140.0;
const HEIGHT: f64 = 28.0;
const GAP: f64 = 4.0;
/// Smallest font of the HUD and the smallest height of a switch, in logical pixels.
const SMALL_FONT: f64 = 9.5;
const SMALL_HEIGHT: f64 = 13.0;
/// Furthest left that the switches give way, as a share of the window width.
const LEFTMOST: f64 = 0.4;
/// Characters of room: the longest label, the key and the space around them.
const ROOM: usize = LONGEST + 4;

/// Font size of the labels in a switch of this rectangle.
pub fn font(layout: &Layout, rect: Rect) -> f64 {
    let wanted = layout.font(11.0);
    let fits = (rect.size[0] / (0.6 * ROOM as f64)).min(rect.size[1] / 1.3);
    wanted.min(fits).max(SMALL_FONT)
}

/// Where the switches go: stacked at the right edge, below the destination and everything else in
/// `taken`. Where there is no room they get narrower and lower, then move left beside what is in
/// the way, never further left than two fifths of the window; `None` if even that fails.
pub fn place(layout: &Layout, taken: &[Rect]) -> Option<[Rect; 3]> {
    let [window_w, window_h] = layout.window;
    let s = layout.scale;
    let margin = crate::layout::MARGIN;
    let small = 0.6 * SMALL_FONT * ROOM as f64;
    let width = (WIDTH * s).max(0.6 * layout.font(11.0) * ROOM as f64);
    let height = (HEIGHT * s).max(1.6 * layout.font(11.0));
    // Width, height and the gap between two.
    let sizes =
        [[width, height, GAP], [small, height.min(20.0), GAP], [small, SMALL_HEIGHT, 0.5 * GAP]];
    let target = layout.target(0.0);
    let top = target.min[1] + target.size[1] + GAP;

    let stack = |x: f64, y: f64, [w, h, gap]: [f64; 3]| -> [Rect; 3] {
        std::array::from_fn(|i| Rect { min: [x, y + i as f64 * (h + gap)], size: [w, h] })
    };
    // The highest free place of a column that starts at `x`.
    let at = |x: f64, size: [f64; 3]| -> Option<[Rect; 3]> {
        let below = taken.iter().map(|r| r.min[1] + r.size[1] + GAP).filter(|&y| y > top);
        let mut heights: Vec<f64> = below.chain([top]).collect();
        heights.sort_by(f64::total_cmp);
        heights.into_iter().map(|y| stack(x, y, size)).find(|column| {
            column[2].min[1] + column[2].size[1] <= window_h - margin
                && column.iter().all(|a| !taken.iter().any(|b| a.overlaps(b)))
        })
    };
    let edge = sizes.into_iter().find_map(|size| at(window_w - margin - size[0], size));
    edge.or_else(|| {
        sizes.into_iter().find_map(|size| {
            let mut columns: Vec<f64> = taken
                .iter()
                .map(|r| r.min[0] - GAP - size[0])
                .filter(|&x| x >= LEFTMOST * window_w && x + size[0] <= window_w - margin)
                .collect();
            columns.sort_by(|a, b| b.total_cmp(a));
            columns.into_iter().find_map(|x| at(x, size))
        })
    })
}

/// [`place`] clear of what is shown and, if there is room for that too, of what [`reserved`]
/// keeps free.
pub fn arrange(layout: &Layout, shown: &[Rect], reserved: &[Rect]) -> Option<[Rect; 3]> {
    place(layout, &[shown, reserved].concat()).or_else(|| place(layout, shown))
}

/// The switch at this point in logical pixels.
pub fn hit(places: &[Rect; 3], at: [f64; 2]) -> Option<Kind> {
    let point = Rect { min: at, size: [0.0; 2] };
    places.iter().zip(Kind::ALL).find(|(r, _)| r.overlaps(&point)).map(|(_, kind)| kind)
}

/// Room that stays free for things that come and go, so that the switches do not jump: the panel
/// of the defence as large as in a swarm (if the ship has guns in the player's hand), and two
/// messages whose lower edge is `messages`.
pub fn reserved(layout: &Layout, below: f64, armed: bool, messages: f64) -> Vec<Rect> {
    let mut out = vec![layout.alerts_area(messages, 2)];
    if armed {
        out.push(layout.defence(below, true).panel);
    }
    out
}

/// Whether `rect` is one of the instruments that only the ship view shows.
pub fn ship_only(layout: &Layout, rect: &Rect) -> bool {
    rect == &layout.lens()
        || layout.columns().contains(rect)
        || (0..crate::layout::BUTTONS).any(|i| rect == &layout.button(i))
}

#[cfg(test)]
mod tests;
