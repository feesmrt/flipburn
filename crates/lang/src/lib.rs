//! Die Sprache der Oberfläche. Beide Fassungen stehen nebeneinander im Code,
//! so meldet der Compiler, wenn eine fehlt.
//!
//! Es gilt eine Sprache für das ganze Spiel. Text erst beim Anzeigen erzeugen,
//! nicht aufheben: Er bliebe sonst nach dem Umschalten stehen.

use std::{
    cell::Cell,
    fmt,
    sync::atomic::{AtomicU8, Ordering},
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Lang {
    #[default]
    German,
    English,
}

impl Lang {
    pub const ALL: [Self; 2] = [Self::German, Self::English];

    /// Kürzel für Dateien und Umgebungsvariablen.
    pub fn code(self) -> &'static str {
        match self {
            Self::German => "de",
            Self::English => "en",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|l| l.code() == code)
    }

    /// In der Sprache selbst, damit man sie immer findet.
    pub fn name(self) -> &'static str {
        match self {
            Self::German => "Deutsch",
            Self::English => "English",
        }
    }
}

static CURRENT: AtomicU8 = AtomicU8::new(0);

thread_local! {
    static OVERRIDE: Cell<Option<Lang>> = const { Cell::new(None) };
}

pub fn current() -> Lang {
    OVERRIDE.get().unwrap_or_else(|| Lang::ALL[usize::from(CURRENT.load(Ordering::Relaxed))])
}

pub fn set(lang: Lang) {
    CURRENT.store(lang as u8, Ordering::Relaxed);
}

/// Nur in diesem Thread und nur während `f`, etwa für Tests.
pub fn with<T>(lang: Lang, f: impl FnOnce() -> T) -> T {
    struct Restore(Option<Lang>);
    impl Drop for Restore {
        fn drop(&mut self) {
            OVERRIDE.set(self.0);
        }
    }
    let _restore = Restore(OVERRIDE.replace(Some(lang)));
    f()
}

/// Ein fester Text in beiden Sprachen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Text {
    pub de: &'static str,
    pub en: &'static str,
}

impl Text {
    pub const fn new(de: &'static str, en: &'static str) -> Self {
        Self { de, en }
    }

    pub fn get(self) -> &'static str {
        self.pick(current())
    }

    pub fn pick(self, lang: Lang) -> &'static str {
        match lang {
            Lang::German => self.de,
            Lang::English => self.en,
        }
    }
}

impl fmt::Display for Text {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.pad(self.get())
    }
}

/// Der Ausdruck der aktuellen Sprache, auch mit `format!`:
/// `t!(format!("{n} Tage"), format!("{n} days"))`.
#[macro_export]
macro_rules! t {
    ($de:expr, $en:expr $(,)?) => {
        match $crate::current() {
            $crate::Lang::German => $de,
            $crate::Lang::English => $en,
        }
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_language_picks_the_text() {
        const TEXT: Text = Text::new("Erde", "Earth");
        assert_eq!(TEXT.get(), "Erde");
        with(Lang::English, || {
            assert_eq!(TEXT.to_string(), "Earth");
            assert_eq!(t!(format!("{} Tage", 2), format!("{} days", 2)), "2 days");
            with(Lang::German, || assert_eq!(TEXT.get(), "Erde"));
            assert_eq!(current(), Lang::English);
        });
        assert_eq!(current(), Lang::German);
        for lang in Lang::ALL {
            assert_eq!(Lang::from_code(lang.code()), Some(lang));
        }
        assert_eq!(Lang::from_code("fr"), None);
    }
}
