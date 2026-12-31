//! The choice of ship before a new journey: what each card says and where it lies. The menu's state
//! machine handles keys and mouse (`menu::Page::Ships`), `game` draws.

use crate::{fleet::design, hud, screen::Rect};
use lang::{Text, t};
use sim::{ShipId, ship::Ship};

/// The ships on offer, from the smallest to the largest.
pub const SHIPS: [ShipId; 4] = [ShipId::Swift, ShipId::Kestrel, ShipId::Heron, ShipId::Albatross];

/// Lines of facts on a card.
pub const FACTS: usize = 6;
/// Characters in a line of the sentence on a card.
pub const COLUMNS: usize = 26;
/// Lines reserved for the sentence.
pub const LINES: usize = 4;

/// Title of the page.
pub const TITLE: Text = Text::new("SCHIFF WÄHLEN", "CHOOSE YOUR SHIP");
/// How to choose.
pub const HINT: Text = Text::new(
    "Pfeile wählen · Enter oder Klick startet · Esc zurück",
    "Arrows choose · Enter or click starts · Esc back",
);

/// What a card says about a ship.
#[derive(Clone, Debug, PartialEq)]
pub struct Card {
    /// Name of the ship.
    pub name: &'static str,
    /// One sentence about it.
    pub sentence: &'static str,
    /// Name and value: length, range, thrust, agility, guns, solar area.
    pub facts: [(&'static str, String); FACTS],
}

/// The card of `ship` in the current language.
pub fn card(ship: ShipId) -> Card {
    let (design, spec) = (design(ship), ship.spec());
    let length = hud::grouped(design.nose_x - design.tail_x, 0);
    let range = hud::grouped(Ship::new(ship).delta_v() / 1e3, 0);
    let thrust = hud::grouped(spec.thrust_g.1, 1);
    let turn = hud::grouped(spec.limits.rate.to_degrees(), 0);
    let guns = design.mounts.len();
    let ahead = design.mounts.iter().all(|m| m.forward_limit.is_some());
    let guns = if ahead {
        t!(format!("{guns}, nur vorn"), format!("{guns}, ahead only"))
    } else {
        guns.to_string()
    };
    let area: f64 = spec.arrays.iter().map(|a| a.area).sum();
    let area = hud::grouped(area, 0);
    Card {
        name: design.name.get(),
        sentence: design.sentence.get(),
        facts: [
            (t!("Länge", "Length"), format!("{length} m")),
            (t!("Reichweite Δv", "Range Δv"), format!("{range} km/s")),
            (t!("Schub bis", "Thrust up to"), format!("{thrust} g")),
            (t!("Drehrate", "Turn rate"), format!("{turn}°/s")),
            (t!("Geschütze", "Guns"), guns),
            (t!("Solarfläche", "Solar area"), format!("{area} m²")),
        ],
    }
}

/// Areas of one card.
#[derive(Clone, Debug, PartialEq)]
pub struct CardBox {
    /// The whole card, which is the button.
    pub frame: Rect,
    /// Name.
    pub name: Rect,
    /// Picture, 16:9.
    pub picture: Rect,
    /// Lines of facts.
    pub facts: [Rect; FACTS],
    /// The sentence.
    pub sentence: Rect,
}

/// Areas of the whole page.
#[derive(Clone, Debug, PartialEq)]
pub struct Page {
    /// Heading.
    pub title: Rect,
    /// One per ship of [`SHIPS`].
    pub cards: [CardBox; 4],
    /// The button back.
    pub back: Rect,
    /// The line about the keys.
    pub hint: Rect,
    /// A line for a message.
    pub message: Rect,
    /// Font of the cards, px.
    pub font: f64,
    /// Font of the names.
    pub name_font: f64,
    /// Font of the heading.
    pub title_font: f64,
}

/// Size of the page at the smallest window; larger ones scale it up.
const BASE: [f64; 2] = [640.0, 360.0];
const CARD: [f64; 2] = [150.0, 270.0];
const GAP: f64 = 8.0;

/// Where everything lies in a window in logical pixels.
pub fn page(window: [f64; 2]) -> Page {
    let fits = (window[0] / BASE[0]).min(window[1] / BASE[1]);
    // Large windows grow at a reduced rate, small ones keep what fits.
    let k = if fits > 1.6 { 1.6 + 0.6 * (fits - 1.6) } else { fits };
    let middle = [window[0] / 2.0, window[1] / 2.0];
    // In base units from the middle of the window.
    let at = |x: f64, y: f64, w: f64, h: f64| Rect {
        min: [middle[0] + x * k, middle[1] + y * k],
        size: [w * k, h * k],
    };
    let width = 4.0 * CARD[0] + 3.0 * GAP;
    let (left, top) = (-width / 2.0, -144.0);
    let cards = std::array::from_fn(|i| {
        let x = left + i as f64 * (CARD[0] + GAP);
        let inner = |y: f64, h: f64| at(x + 6.0, top + y, CARD[0] - 12.0, h);
        CardBox {
            frame: at(x, top, CARD[0], CARD[1]),
            name: inner(8.0, 18.0),
            picture: inner(30.0, (CARD[0] - 12.0) * 9.0 / 16.0),
            facts: std::array::from_fn(|line| inner(115.0 + 16.0 * line as f64, 14.0)),
            sentence: inner(216.0, 12.0 * LINES as f64),
        }
    });
    Page {
        title: at(left, -170.0, width, 20.0),
        cards,
        back: at(-60.0, 134.0, 120.0, 22.0),
        hint: at(left, 160.0, width, 12.0),
        message: at(left, 171.0, width, 9.0),
        font: 8.5 * k,
        name_font: 14.0 * k,
        title_font: 16.0 * k,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu::wrap;
    use lang::Lang;

    /// Fira Mono is 0.6 of the font size wide.
    fn width(text: &str, font: f64) -> f64 {
        0.6 * font * text.chars().count() as f64
    }

    #[test]
    fn everything_fits_in_both_languages() {
        for lang in Lang::ALL {
            lang::with(lang, || {
                for window in [[640.0, 360.0], [1600.0, 900.0], [1920.0, 1080.0], [3840.0, 2160.0]]
                {
                    let p = page(window);
                    assert!(width(TITLE.get(), p.title_font) <= p.title.size[0]);
                    assert!(width(HINT.get(), p.font) <= p.hint.size[0]);
                    for r in p.cards.iter().map(|c| c.frame).chain([p.title, p.back, p.message]) {
                        assert!(r.min[0] >= 0.0 && r.min[1] >= 0.0, "{window:?} {r:?}");
                        assert!(r.min[0] + r.size[0] <= window[0], "{window:?} {r:?}");
                        assert!(r.min[1] + r.size[1] <= window[1], "{window:?} {r:?}");
                    }
                    assert!(p.font >= 8.0);
                    for (ship, area) in SHIPS.into_iter().zip(&p.cards) {
                        let card = card(ship);
                        for ((label, value), line) in card.facts.iter().zip(area.facts) {
                            let both = width(label, p.font) + width(value, p.font);
                            assert!(both + p.font <= line.size[0], "{label} {value}");
                        }
                        let lines = wrap(card.sentence, COLUMNS);
                        assert!(lines.len() <= LINES, "{lines:?}");
                        for line in lines {
                            assert!(width(&line, p.font) <= area.sentence.size[0], "{line}");
                        }
                    }
                }
            });
        }
    }

    #[test]
    fn every_ship_is_on_offer() {
        let all: Vec<ShipId> =
            ShipId::ALL.iter().copied().filter(|s| s.code() != "probe").collect();
        assert_eq!(all, SHIPS);
    }

    #[test]
    fn the_small_one_has_the_shortest_range() {
        let range = |ship| Ship::new(ship).delta_v();
        assert!(range(ShipId::Swift) < range(ShipId::Albatross));
        assert!(range(ShipId::Albatross) < range(ShipId::Kestrel));
        assert!(range(ShipId::Kestrel) < range(ShipId::Heron));
    }
}
