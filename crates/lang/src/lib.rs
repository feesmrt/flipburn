//! The language of the user interface, German or English. Both versions stand
//! side by side in the code, so the compiler reports a missing one.
//!
//! One language holds for the whole game; [`with`] overrides it for one thread,
//! so systems on other threads do not see the override. Create text only when
//! showing it, do not keep it: it would stay as it is after switching.

#![warn(missing_docs)]

use std::{
    cell::Cell,
    fmt,
    sync::atomic::{AtomicU8, Ordering},
};

/// A language of the game.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Lang {
    /// German, the default.
    #[default]
    German,
    /// English.
    English,
}

impl Lang {
    /// All languages.
    pub const ALL: [Self; 2] = [Self::German, Self::English];

    /// Short code for files and environment variables.
    pub fn code(self) -> &'static str {
        match self {
            Self::German => "de",
            Self::English => "en",
        }
    }

    /// The language of a [`Lang::code`].
    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|l| l.code() == code)
    }

    /// Name in the language itself, so that one can always find it.
    pub fn name(self) -> &'static str {
        match self {
            Self::German => "Deutsch",
            Self::English => "English",
        }
    }
}

// The global language as index into [`Lang::ALL`].
static CURRENT: AtomicU8 = AtomicU8::new(0);

thread_local! {
    static OVERRIDE: Cell<Option<Lang>> = const { Cell::new(None) };
}

/// The language in effect on this thread.
pub fn current() -> Lang {
    OVERRIDE.get().unwrap_or_else(|| Lang::ALL[usize::from(CURRENT.load(Ordering::Relaxed))])
}

/// Sets the language of the whole game.
pub fn set(lang: Lang) {
    CURRENT.store(lang as u8, Ordering::Relaxed);
}

/// Runs `f` in the language `lang`, only on this thread and only during `f`,
/// for instance for tests.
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

/// A fixed text in both languages.
///
/// `Display` picks the language in effect at the time of printing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Text {
    /// German version.
    pub de: &'static str,
    /// English version.
    pub en: &'static str,
}

impl Text {
    /// A text from its German and English version.
    pub const fn new(de: &'static str, en: &'static str) -> Self {
        Self { de, en }
    }

    /// The version of the current language.
    pub fn get(self) -> &'static str {
        self.pick(current())
    }

    /// The version of the given language.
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

/// The expression of the current language; only that one is evaluated, so it
/// also works with `format!`:
///
/// ```
/// let n = 2;
/// let text = lang::with(lang::Lang::English, || {
///     lang::t!(format!("{n} Tage"), format!("{n} days"))
/// });
/// assert_eq!(text, "2 days");
/// ```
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
