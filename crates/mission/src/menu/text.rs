//! Alle Texte des Pausenmenüs an einer Stelle, in beiden Sprachen.

use lang::{Text, t};

/// Die Zeile zur Sprache heißt in beiden gleich, damit man sie immer findet.
pub const LANGUAGE: &str = "Sprache / Language";
/// Die Rückfrage vor dem Löschen kommt von zwei Seiten.
pub const TITLE_DELETE: Text = Text::new("LÖSCHEN", "DELETE");

pub const HINT: Text = Text::new("Esc: Menü", "Esc: Menu");

pub const TITLE_MAIN: Text = Text::new("PAUSE", "PAUSED");
pub const TITLE_SAVE: Text = Text::new("SPEICHERN", "SAVE");
pub const TITLE_LOAD: Text = Text::new("LADEN", "LOAD");
pub const TITLE_SETTINGS: Text = Text::new("EINSTELLUNGEN", "SETTINGS");
pub const TITLE_RESTART: Text = Text::new("KOMPLETTER NEUSTART", "FULL RESTART");
pub const TITLE_QUIT: Text = Text::new("BEENDEN", "QUIT");

pub const RESUME: Text = Text::new("Weiter", "Resume");
pub const SAVE: Text = Text::new("Speichern", "Save");
pub const LOAD: Text = Text::new("Laden", "Load");
pub const SETTINGS: Text = Text::new("Einstellungen", "Settings");
pub const HELP: Text = Text::new("Hilfe", "Help");
pub const RESTART: Text = Text::new("Kompletter Neustart", "Full Restart");
pub const QUIT: Text = Text::new("Beenden", "Quit");
pub const BACK: Text = Text::new("Zurück", "Back");
pub const CANCEL: Text = Text::new("Abbrechen", "Cancel");
pub const DELETE: Text = Text::new("Löschen", "Delete");
pub const OVERWRITE: Text = Text::new("Überschreiben", "Overwrite");
pub const SAVE_FIRST: Text = Text::new("Vorher speichern", "Save first");
pub const ERASE: Text = Text::new("Alles löschen", "Delete everything");
pub const START_AGAIN: Text = Text::new("Neu beginnen", "Start over");
pub const QUIT_ANYWAY: Text = Text::new("Trotzdem beenden", "Quit anyway");

pub const AUTO: Text = Text::new("Automatisch", "Autosave");
pub const EMPTY: Text = Text::new("leer", "empty");
pub const UNREADABLE: Text = Text::new("nicht lesbar", "unreadable");

pub const TRANSLATING: Text = Text::new("Programme werden übersetzt …", "Compiling programs …");
pub const NO_FLIGHT: Text = Text::new(
    "Nach dem Absturz wird kein Flug gespeichert: Geladen beginnt er von vorn.",
    "No flight is saved after a crash: after loading, it starts over.",
);
pub const ERASE_WARNING: Text = Text::new(
    "Alle Programme und der Fortschritt werden endgültig gelöscht. Die \
     Spielstände bleiben. Danach beginnt Kapitel 1 mit neuem Flug.",
    "All programs and your progress will be deleted for good. Save slots are kept. Then chapter 1 begins with a new flight.",
);
pub const START_WARNING: Text = Text::new(
    "Der Flug beginnt von vorn. Dateien und Spielstände bleiben.",
    "The flight starts over. Files and save slots are kept.",
);
pub const QUIT_WARNING: Text = Text::new(
    "Der jetzige Stand ließ sich nicht sichern.",
    "The current state could not be saved.",
);

pub const FULLSCREEN: Text = Text::new("Vollbild", "Fullscreen");
pub const VSYNC: Text = Text::new("VSync", "VSync");
pub const SHADOWS: Text = Text::new("Schatten", "Shadows");
pub const ANTIALIASING: Text = Text::new("Kantenglättung", "Antialiasing");
pub const UI_SCALE: Text = Text::new("Größe der Anzeigen", "HUD size");
pub const CODE_SCALE: Text = Text::new("Schriftgröße im Terminal", "Terminal font size");
pub const MOUSE: Text = Text::new("Mausempfindlichkeit", "Mouse sensitivity");
pub const PERFORMANCE: Text = Text::new("Leistungsanzeige", "Performance display");
pub const ON: Text = Text::new("an", "on");
pub const OFF: Text = Text::new("aus", "off");

pub fn slot(number: u8) -> String {
    if number == 0 {
        AUTO.get().into()
    } else {
        t!(format!("Platz {number}"), format!("Slot {number}"))
    }
}

pub fn ask_overwrite(number: u8) -> String {
    let slot = slot(number);
    t!(format!("{slot} überschreiben?"), format!("Overwrite {slot}?"))
}

pub fn ask_load(number: u8) -> String {
    let slot = slot(number);
    t!(
        format!("{slot} laden? Der jetzige Stand wandert vorher nach „{AUTO}“."),
        format!("Load {slot}? The current state moves to “{AUTO}” first.")
    )
}

pub fn ask_delete(number: u8) -> String {
    let slot = slot(number);
    t!(format!("{slot} endgültig löschen?"), format!("Delete {slot} for good?"))
}

/// Das laufende Kapitel; `None`: alle geschafft.
pub fn chapter(number: Option<usize>) -> String {
    number.map_or_else(
        || t!("alle Kapitel", "all chapters").into(),
        |n| t!(format!("Kapitel {n}"), format!("Chapter {n}")),
    )
}

pub const WITHOUT_FLIGHT: Text = Text::new("ohne Flug", "no flight");

pub fn flight_label(date: &str, destination: &str) -> String {
    format!("{date} {destination}")
}

pub fn saved(number: u8, crashed: bool) -> String {
    let slot = slot(number);
    let text = t!(format!("Gespeichert in {slot}."), format!("Saved to {slot}."));
    let tail = t!(
        " Ohne Flug: Er beginnt nach dem Laden von vorn.",
        " Without a flight: it starts over after loading."
    );
    if crashed { text + tail } else { text }
}

pub fn loaded(number: u8, crashed: bool) -> String {
    let slot = slot(number);
    let text = t!(format!("Geladen: {slot}."), format!("Loaded: {slot}."));
    let tail = t!(" Der Flug beginnt von vorn.", " The flight starts over.");
    if crashed { text + tail } else { text }
}

pub fn deleted(number: u8) -> String {
    let slot = slot(number);
    t!(format!("{slot} gelöscht."), format!("{slot} deleted."))
}

pub const ERASED: Text = Text::new(
    "Alles gelöscht. Mit „Weiter“ beginnt Kapitel 1.",
    "Everything deleted. “Resume” starts chapter 1.",
);
pub const STARTED_AGAIN: Text = Text::new("Der Flug beginnt von vorn.", "The flight starts over.");

pub fn save_failed(why: &str) -> String {
    t!(format!("Nicht gespeichert: {why}"), format!("Not saved: {why}"))
}

pub fn load_failed(why: &str) -> String {
    t!(format!("Nicht geladen: {why}"), format!("Not loaded: {why}"))
}

pub fn delete_failed(why: &str) -> String {
    t!(format!("Nicht gelöscht: {why}"), format!("Not deleted: {why}"))
}

pub fn erase_failed(why: &str) -> String {
    t!(format!("Nicht alles gelöscht: {why}"), format!("Not everything was deleted: {why}"))
}

pub fn restore_failed(why: &str) -> String {
    t!(
        format!(
            "Nicht geladen: {why}. Ein Teil der Programmdateien kann schon ersetzt sein; der \
             vorige Stand liegt unter „{AUTO}“."
        ),
        format!(
            "Not loaded: {why}. Some program files may already have been replaced; the previous \
             state is in “{AUTO}”."
        )
    )
}

pub fn settings_failed(why: &str) -> String {
    t!(format!("Einstellungen nicht gespeichert: {why}"), format!("Settings not saved: {why}"))
}
