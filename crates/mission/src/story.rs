//! The story after the prologue: short messages of the board computer and the stations, told
//! through one channel. Each comes only once; a message is a kind ([`Message`]), so its sender and
//! text are built in the language of the moment they are shown, and saves keep only the kind. The
//! game shows the oldest unread one until it is dismissed; the terminal keeps the log.
//!
//! Messages are told in [`Stage::Open`](crate::Stage::Open) only. The first one is Harbor 1's at
//! the end of the prologue.

use crate::station::Site;
use lang::t;

/// One message of the story.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Message {
    /// The prologue is over: Harbor 1 sends the emergency autopilot.
    Harbor,
    /// First docking at Harbor 1.
    SecondShip,
    /// First sale.
    FirstSale,
    /// First docking at Mars.
    Wreck,
    /// The scanner has been solved by the player.
    Recordings,
    /// The defence has been solved.
    Handwriting,
    /// First docking at Ceres.
    CheapOre,
    /// First docking at Vesta.
    Container,
    /// All three projects solved.
    Key,
    /// The first piece is in the hold.
    FirstPiece,
}

/// What the station tells at the first docking there.
pub fn first_docking(site: Site) -> Message {
    match site {
        Site::Harbor1 => Message::SecondShip,
        Site::Depot2 => Message::Wreck,
        Site::CeresPort => Message::CheapOre,
        Site::VestaPost => Message::Container,
    }
}

impl Message {
    /// All of them.
    pub const ALL: [Self; 10] = [
        Self::Harbor,
        Self::SecondShip,
        Self::FirstSale,
        Self::Wreck,
        Self::Recordings,
        Self::Handwriting,
        Self::CheapOre,
        Self::Container,
        Self::Key,
        Self::FirstPiece,
    ];

    /// The word in saves.
    pub fn code(self) -> &'static str {
        match self {
            Self::Harbor => "harbor",
            Self::SecondShip => "second_ship",
            Self::FirstSale => "first_sale",
            Self::Wreck => "wreck",
            Self::Recordings => "recordings",
            Self::Handwriting => "handwriting",
            Self::CheapOre => "cheap_ore",
            Self::Container => "container",
            Self::Key => "key",
            Self::FirstPiece => "first_piece",
        }
    }

    /// The message of that word.
    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|m| m.code() == code)
    }

    /// Who says it, in the current language.
    pub fn sender(self) -> &'static str {
        match self {
            Self::Harbor | Self::SecondShip => t!("Hafen 1", "Harbor 1"),
            Self::Wreck => t!("Depot 2", "Depot 2"),
            Self::CheapOre => t!("Ceres-Hafen", "Ceres Port"),
            Self::Container => t!("Vesta-Kontor", "Vesta Post"),
            Self::FirstSale
            | Self::Recordings
            | Self::Handwriting
            | Self::Key
            | Self::FirstPiece => {
                t!("Bordcomputer", "Board computer")
            }
        }
    }

    /// What is said, at most two sentences, in the current language.
    pub fn text(self) -> &'static str {
        match self {
            Self::Harbor => t!(
                "Wir haben deine Triebwerksflamme gesehen und schicken dir einen Notautopiloten. \
                 Er schafft höchstens 0,1 g, das Andocken bleibt dir.",
                "We saw your engine flare and are sending you an emergency autopilot. It does \
                 0.1 g at most; docking is up to you."
            ),
            Self::SecondShip => t!(
                "Du bist das dritte Schiff ohne Programme in diesem Monat. Die anderen zwei sind \
                 nicht zurückgekommen.",
                "You are the third ship this month without programs. The other two did not come \
                 back."
            ),
            Self::FirstSale => t!(
                "Wir können wieder etwas bezahlen. Trotzdem hätte ich lieber meine eigenen \
                 Programme zurück.",
                "We can pay for things again. I would like my own programs better, though."
            ),
            Self::Wreck => t!(
                "Die Nummer deines Schiffs wurde als Wrack gemeldet. Und zwar drei Tage vor \
                 deinem Ausfall.",
                "Your ship's number was reported as a wreck. That was three days before your \
                 failure."
            ),
            Self::Recordings => t!(
                "Ich habe meine alten Aufzeichnungen durchgesehen. In jener Nacht war jemand \
                 neben uns.",
                "I looked through my old recordings. Somebody was beside us that night."
            ),
            Self::Handwriting => t!(
                "Der Fehler in der Zielrechnung war kein Versehen. Er trägt dieselbe Handschrift \
                 wie der im Kompass.",
                "The mistake in the targeting was no accident. It has the same handwriting as the \
                 one in the compass."
            ),
            Self::CheapOre => t!(
                "Billiges Erz? Frag bei Vesta, aber dort fragt niemand, woher es kommt.",
                "Cheap ore? Ask at Vesta, but nobody there asks where it comes from."
            ),
            Self::Container => t!(
                "Hier steht ein Container mit der Nummer deines Schiffs. „In gutem Glauben \
                 gekauft“, steht darauf.",
                "A container with your ship's number stands here. It is marked \"bought in good \
                 faith\"."
            ),
            Self::Key => t!(
                "Wer das geschrieben hat, kennt unsere Systeme von innen. Ich habe jetzt einen \
                 Schlüssel, aber noch keinen Namen.",
                "Whoever wrote that knows our systems from inside. I have a key now, but no name \
                 yet."
            ),
            Self::FirstPiece => t!(
                "Das erste Stück ist an Bord. Wer Felder abbaut, braucht von niemandem Geld.",
                "The first piece is aboard. Whoever works the fields needs nobody's money."
            ),
        }
    }
}

/// What has been told so far.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Story {
    /// In the order they were told, each once.
    pub(crate) told: Vec<Message>,
    /// How many of them have been dismissed.
    pub(crate) read: usize,
    /// The project tabs (scanner, defence, arrays) that have been opened.
    pub(crate) tabs: [bool; 3],
}

impl Story {
    /// Tells `message`, unless it has been told before.
    pub fn tell(&mut self, message: Message) {
        if !self.told.contains(&message) {
            self.told.push(message);
        }
    }

    /// The oldest message not yet dismissed.
    pub fn message(&self) -> Option<Message> {
        self.told.get(self.read).copied()
    }

    /// Dismisses it.
    pub fn dismiss(&mut self) {
        self.read = (self.read + 1).min(self.told.len());
    }

    /// Everything told, the oldest first.
    pub fn log(&self) -> &[Message] {
        &self.told
    }

    /// Notes that the tab of project `n` (0 scanner, 1 defence, 2 arrays) is open; `true` the
    /// first time.
    pub fn open_tab(&mut self, n: usize) -> bool {
        match self.tabs.get_mut(n) {
            Some(seen) => !std::mem::replace(seen, true),
            None => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_once_and_in_order() {
        let mut story = Story::default();
        assert_eq!(story.message(), None);
        story.tell(Message::Harbor);
        story.tell(Message::Wreck);
        story.tell(Message::Harbor);
        assert_eq!(story.log(), [Message::Harbor, Message::Wreck]);
        assert_eq!(story.message(), Some(Message::Harbor));
        story.dismiss();
        assert_eq!(story.message(), Some(Message::Wreck));
        story.dismiss();
        story.dismiss();
        assert_eq!(story.message(), None);
        story.tell(Message::Harbor);
        assert_eq!(story.message(), None);
        assert!(story.open_tab(1) && !story.open_tab(1) && !story.open_tab(7));
    }

    #[test]
    fn codes_and_texts() {
        for message in Message::ALL {
            assert_eq!(Message::from_code(message.code()), Some(message));
            for language in lang::Lang::ALL {
                lang::with(language, || {
                    let text = message.text();
                    let sentences = text.matches(['.', '?', '!']).count();
                    // "0,1 g" is German; in English "0.1 g" has a dot of its own.
                    let sentences = sentences - text.matches("0.1").count();
                    assert!((1..=2).contains(&sentences), "{message:?}: {text}");
                    assert!(!message.sender().is_empty());
                });
            }
        }
    }
}
