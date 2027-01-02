//! The other ships as part of a [`Voyage`]: where they are for the displays, the ports they take
//! and leave to the player, their greetings and their saves. The prologue has none.

use super::{Hold, Legs, SHIPS, Sail, Timetable, give_way};
use crate::{
    Stage, Voyage,
    save::{bad, list},
    station::Site,
    story::Message,
};
use lang::{Text, t};
use serde_json::{Value, json};
use sim::{State, Vec3, time::DAY};
use std::cell::RefCell;

/// Seed of the timetable of the free flight.
const FREE_SEED: u64 = 0x0074_7261_6666_6963;
/// A ship greets within this distance, m.
pub const GREETING_RANGE: f64 = 100e3;
/// A greeting stays this long, s of real time.
const GREETING_TIME: f64 = 8.0;
/// A hold since before this has been since ever.
const EVER: f64 = -1e12;
/// A closed hold is forgotten after this many seconds: no stay lasts as long.
const REMEMBER: f64 = 15.0 * DAY;
/// Most holds kept.
const MOST_HOLDS: usize = 64;
/// Hint: the port has another ship.
pub const TAKEN_HINT: Text =
    Text::new("Dock belegt: nächstes freies gewählt", "Dock taken: chose the next free one");

/// What the ships say, the last ones with a hint of the story.
const LINES: [Text; 8] = [
    Text::new("Guten Flug da drüben.", "Fly well over there."),
    Text::new("Schön, dich zu sehen. Wir sind gleich weg.", "Good to see you. We are off shortly."),
    Text::new("Halte Abstand von unserer Flamme.", "Mind our exhaust."),
    Text::new("Hier alles ruhig. Bei dir auch?", "All quiet here. With you as well?"),
    Text::new(
        "Seit dem letzten Update rechnet unser Kompass komisch. Bei euch auch?",
        "Since the last update our compass reckons oddly. Yours too?",
    ),
    Text::new(
        "Auf Vesta verkauft jemand Steuerprogramme ohne Herkunft. Wir lassen die Finger davon.",
        "Somebody at Vesta sells control programs of no known origin. We leave them alone.",
    ),
    Text::new(
        "Wir haben nachts einen Funkspruch mit deiner Schiffsnummer gehört.",
        "We heard a call with your ship's number in the night.",
    ),
    Text::new(
        "Bei Ceres fehlen zwei Frachter auf dem Plan. Niemand fragt nach.",
        "Two freighters are missing from the schedule at Ceres. Nobody asks.",
    ),
];

/// A ship's word on the radio.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Greeting {
    /// Which ship.
    pub ship: usize,
    /// Which line.
    line: usize,
    /// Seconds of real time it still shows.
    left: f64,
}

impl Greeting {
    /// The sender and the words in the current language.
    pub fn text(self) -> String {
        let name = super::name(self.ship);
        let line = LINES[self.line].get();
        t!(format!("Funk von der {name}: {line}"), format!("Radio, {name}: {line}"))
    }
}

/// What a [`Voyage`] keeps about the other ships.
#[derive(Debug)]
pub struct Traffic {
    /// The ports the player has held, the newest last.
    pub(crate) holds: Vec<Hold>,
    greeting: Option<Greeting>,
    /// The day on which each ship greeted last. Not saved: after loading a ship may greet again.
    greeted: [i64; SHIPS],
    memory: RefCell<Legs>,
}

impl Default for Traffic {
    fn default() -> Self {
        Self {
            holds: Vec::new(),
            greeting: None,
            greeted: [i64::MIN; SHIPS],
            memory: RefCell::default(),
        }
    }
}

impl Voyage {
    /// The timetable of the other ships; `None` in the prologue.
    pub fn timetable(&self) -> Option<Timetable<'_>> {
        if self.stage == Stage::Outage {
            return None;
        }
        let seed = if self.stage == Stage::Open { self.market_seed() } else { FREE_SEED };
        Some(Timetable {
            seed,
            stations: Site::ALL.map(|site| self.station(site)),
            player: self.ship_id(),
            holds: &self.traffic.holds,
            memory: &self.traffic.memory,
        })
    }

    /// The other ships as they are shown now: by the timetable, and moved aside where one would
    /// pass the player too close. Empty in the prologue.
    pub fn sails(&self) -> Vec<Sail> {
        self.sails_from(self.render_state().0)
    }

    /// The same at the time and seen from the place of `player`: for a picture of another moment.
    pub fn sails_from(&self, player: State) -> Vec<Sail> {
        let Some(table) = self.timetable() else { return Vec::new() };
        // Docked or on the way in, the ships of that station keep to their ports.
        let mine = self.vessel.docking().map(|d| Site::of(&d.station));
        let mut sails = table.sails(player.t).to_vec();
        for sail in &mut sails {
            if sail.at().is_some_and(|v| mine == Some(v.site)) {
                continue;
            }
            let share = super::smooth(sail.port_distance / super::OUT);
            sail.pos = give_way::place(sail.pos, player.pos, sail.vel - player.vel, share);
        }
        sails
    }

    /// The ports of `site` that other ships are using now.
    pub fn ports_taken(&self, site: Site) -> Vec<usize> {
        let Some(table) = self.timetable() else { return Vec::new() };
        let t = self.clock.time();
        (0..SHIPS)
            .filter_map(|k| table.sail(k, t).berth())
            .filter(|b| b.0 == site)
            .map(|b| b.1)
            .collect()
    }

    /// The first free port of `site` from `index` on, going `step` (1 or the count less 1).
    pub(crate) fn free_port(&self, site: Site, index: usize, step: usize) -> usize {
        let taken = self.ports_taken(site);
        let count = site.ports().len();
        (0..count).map(|i| (index + i * step) % count).find(|p| !taken.contains(p)).unwrap_or(index)
    }

    /// Notes which port the player holds now: the one docked at or flown to.
    pub(crate) fn hold_port(&mut self) {
        let now = self.clock.time();
        let held = self.vessel.docking().map(|d| {
            let site = Site::of(&d.station);
            let port = site.ports().iter().position(|p| *p == d.port).unwrap_or(0);
            (site, port)
        });
        let holds = &mut self.traffic.holds;
        let open = holds.last().filter(|h| h.to.is_none()).map(|h| (h.site, h.port));
        if held == open {
            return;
        }
        if open.is_some()
            && let Some(mut last) = holds.pop()
            // Chosen and dropped at the same instant, as with the clock standing: never held.
            && last.from < now
        {
            last.to = Some(now);
            holds.push(last);
        }
        if let Some((site, port)) = held {
            holds.push(Hold { site, port, from: now, to: None });
        }
        holds.retain(|h| h.to.is_none_or(|to| to > now - REMEMBER));
        // Saves take no more; so many can still matter only if the key is hammered.
        let excess = holds.len().saturating_sub(MOST_HOLDS);
        holds.drain(..excess);
    }

    /// Which ship has greeted with which line and how long it still shows, also while a story
    /// message hides it: for the chime of the radio.
    pub(crate) fn last_greeting(&self) -> Option<(usize, usize, f64)> {
        self.traffic.greeting.map(|g| (g.ship, g.line, g.left))
    }

    /// The greeting on the radio, unless a message of the story is there to be read.
    pub fn greeting(&self) -> Option<Greeting> {
        self.traffic.greeting.filter(|_| self.story_message().is_none())
    }

    /// Lets a ship near by greet, each at most once a day.
    pub(crate) fn tend_greeting(&mut self, dt: f64) {
        if let Some(greeting) = &mut self.traffic.greeting {
            greeting.left -= dt;
            if greeting.left <= 0.0 {
                self.traffic.greeting = None;
            }
            return;
        }
        let story: Option<Message> = self.story_message();
        if story.is_some() || self.crash.is_some() {
            return;
        }
        let Some(table) = self.timetable() else { return };
        let (player, _) = self.render_state();
        let day = (player.t / DAY).floor() as i64;
        let near = (0..SHIPS).find(|&k| {
            self.traffic.greeted[k] != day && {
                let at: Vec3 = table.sail(k, player.t).pos;
                (at - player.pos).length() <= GREETING_RANGE
            }
        });
        let Some(ship) = near else { return };
        let line = super::hash(&[table.seed, 9, ship as u64, day as u64]) as usize % LINES.len();
        self.traffic.greeted[ship] = day;
        self.traffic.greeting = Some(Greeting { ship, line, left: GREETING_TIME });
    }

    /// For the save: only what the timetable cannot know from the ship.
    pub(crate) fn write_traffic(&self) -> Option<Value> {
        let holds = &self.traffic.holds;
        let usual = matches!(holds.as_slice(), [h] if h.to.is_none() && h.from <= EVER);
        if holds.is_empty() || usual {
            return None;
        }
        let holds: Vec<Value> = holds
            .iter()
            .map(|h| {
                let site = Site::ALL.iter().position(|&s| s == h.site);
                json!([site, h.port, h.from, h.to])
            })
            .collect();
        Some(json!({ "holds": holds }))
    }

    /// Reads what [`Voyage::write_traffic`] wrote. A save without it that is docked or docking has
    /// held its port since ever.
    pub(crate) fn read_traffic(&mut self, v: Option<&Value>) -> Result<(), String> {
        let Some(v) = v else {
            self.hold_port();
            if let Some(hold) = self.traffic.holds.last_mut() {
                hold.from = EVER;
            }
            return Ok(());
        };
        for x in list(v, "holds", MOST_HOLDS)? {
            let Some([site, port, from, to]) = x.as_array().map(Vec::as_slice) else {
                return Err(bad("holds"));
            };
            let site = site.as_u64().and_then(|i| Site::ALL.get(i as usize).copied());
            let site = site.ok_or_else(|| bad("holds"))?;
            let port = port.as_u64().filter(|&p| (p as usize) < site.ports().len());
            let port = port.ok_or_else(|| bad("holds"))? as usize;
            let from = from.as_f64().ok_or_else(|| bad("holds"))?;
            let to =
                if to.is_null() { None } else { Some(to.as_f64().ok_or_else(|| bad("holds"))?) };
            self.traffic.holds.push(Hold { site, port, from, to });
        }
        Ok(())
    }
}
